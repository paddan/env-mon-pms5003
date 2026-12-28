#![no_std]
#![no_main]

use core::cell::RefCell;

mod logger;
#[cfg(wifi)]
mod network;

use ::bme280::i2c::BME280;
use embedded_hal_bus::{i2c::RefCellDevice, spi::ExclusiveDevice};
use esp_hal::{
    clock::CpuClock,
    delay::Delay,
    gpio::{Level, Output, OutputConfig},
    i2c::master::{Config as I2cConfig, I2c},
    main,
    spi::master::{Config as SpiConfig, Spi},
    spi::Mode as HalSpiMode,
    time::{Duration, Instant, Rate},
    timer::timg::{MwdtStage, TimerGroup},
    uart::{Config as UartConfig, TxError, Uart},
};
use mipidsi::{
    interface::SpiInterface,
    models::ILI9341Rgb565,
    options::{ColorOrder, Orientation, Rotation},
    Builder,
};
use panic_halt as _;

#[cfg(wifi)]
use env_mon_pms5003::{
    config,
    net_status::{NetStatus, WifiState},
};

use env_mon_pms5003::pms5003::Startup;
use env_mon_pms5003::{
    air_quality::AqiReading,
    bme280::{detect_bme_address, BmeReading},
    display::{
        render_boot, render_tft, BootCache, BootStatus, Dashboard, DisplayCache, SensorState,
    },
    pm_rolling::Pm24hRollingAverage,
    pms_parser::PmsParser,
};

#[cfg(feature = "graphics-bench")]
use env_mon_pms5003::pm_rolling::CHART_BINS;

esp_bootloader_esp_idf::esp_app_desc!();

// ===== Timing =====
const BME_MEASURE_INTERVAL: Duration = Duration::from_secs(5);
const DISPLAY_REFRESH_INTERVAL: Duration = Duration::from_millis(50);
const DISPLAY_FORCE_REFRESH_INTERVAL: Duration = Duration::from_secs(60);
// The startup screen gives way to the readings even if a step keeps failing.
const BOOT_SCREEN_MAX: Duration = Duration::from_secs(30);
const BOOT_SCREEN_READY: Duration = Duration::from_secs(3);
/// Building with `TFT_SLOW=1` lowers the display clock, to tell bad signals from
/// wrong wiring.
const TFT_SPI_MHZ: u32 = if option_env!("TFT_SLOW").is_some() {
    8
} else {
    40
};
const PMS_REPLY_TIMEOUT: Duration = Duration::from_secs(10);
const PMS_STALE_TIMEOUT: Duration = Duration::from_secs(30);

const BME_STALE_TIMEOUT: Duration = Duration::from_secs(30);
const RETRY: Duration = Duration::from_secs(60);

#[cfg(all(wifi, feature = "esp32c3"))]
const RADIO_HEAP: usize = 72 * 1024;
#[cfg(all(wifi, feature = "esp32c6"))]
const RADIO_HEAP: usize = 100 * 1024;

#[derive(Default, Debug)]
struct Diagnostics {
    rejected: u32,
    uart_errors: u32,
    bme_errors: u32,
    draw_errors: u32,
    restarts: u32,
}

fn write_all(uart: &mut Uart<'_, esp_hal::Blocking>, buf: &[u8]) -> Result<(), TxError> {
    let mut written = 0;
    while written < buf.len() {
        written += uart.write(&buf[written..])?;
    }
    uart.flush()?;
    Ok(())
}

#[main]
fn main() -> ! {
    // ===== Hardware init =====
    let config = esp_hal::Config::default().with_cpu_clock(CpuClock::max());
    let peripherals = esp_hal::init(config);

    logger::init(log::LevelFilter::Info);

    let mut delay = Delay::new();

    // ===== Pin map =====
    // ESP32-C3 Super Mini.
    #[cfg(feature = "esp32c3")]
    let (pms_rx, pms_tx, bme_sda, bme_scl) = (
        peripherals.GPIO2,
        peripherals.GPIO3,
        peripherals.GPIO0,
        peripherals.GPIO1,
    );
    #[cfg(feature = "esp32c3")]
    let (tft_sck, tft_mosi, tft_cs, tft_rst, tft_dc, tft_led) = (
        peripherals.GPIO9,
        peripherals.GPIO8,
        peripherals.GPIO5,
        peripherals.GPIO6,
        peripherals.GPIO7,
        peripherals.GPIO10,
    );

    // Seeed XIAO ESP32C6, with the board's labels. D3 is free.
    #[cfg(feature = "esp32c6")]
    let (pms_rx, pms_tx, bme_sda, bme_scl) = (
        peripherals.GPIO17, // D7
        peripherals.GPIO16, // D6
        peripherals.GPIO22, // D4
        peripherals.GPIO23, // D5
    );
    #[cfg(feature = "esp32c6")]
    let (tft_sck, tft_mosi, tft_cs, tft_rst, tft_dc, tft_led) = (
        peripherals.GPIO19, // D8
        peripherals.GPIO18, // D10
        peripherals.GPIO20, // D9
        peripherals.GPIO0,  // D0
        peripherals.GPIO1,  // D1
        peripherals.GPIO2,  // D2
    );

    // The XIAO's RF switch: GPIO3 low enables it, GPIO14 selects the antenna
    // (low = built in, high = U.FL connector). Neither pin is on the header.
    #[cfg(all(wifi, feature = "esp32c6"))]
    let _antenna = (
        Output::new(peripherals.GPIO3, Level::Low, OutputConfig::default()),
        Output::new(
            peripherals.GPIO14,
            if cfg!(feature = "external-antenna") {
                Level::High
            } else {
                Level::Low
            },
            OutputConfig::default(),
        ),
    );

    let uart_config = UartConfig::default().with_baudrate(9_600);
    let mut pms_uart = Uart::new(peripherals.UART1, uart_config)
        .expect("Failed to initialize UART1")
        .with_rx(pms_rx)
        .with_tx(pms_tx);

    let i2c_config = I2cConfig::default().with_frequency(Rate::from_khz(100));
    let i2c = I2c::new(peripherals.I2C0, i2c_config)
        .expect("Failed to initialize I2C0")
        .with_sda(bme_sda)
        .with_scl(bme_scl);
    let i2c_bus = RefCell::new(i2c);

    let spi_config = SpiConfig::default()
        .with_frequency(Rate::from_mhz(TFT_SPI_MHZ))
        .with_mode(HalSpiMode::_0);
    let spi_bus = Spi::new(peripherals.SPI2, spi_config)
        .expect("Failed to initialize SPI2")
        .with_sck(tft_sck)
        .with_mosi(tft_mosi);

    let tft_cs = Output::new(tft_cs, Level::High, OutputConfig::default());
    let mut tft_rst = Output::new(tft_rst, Level::Low, OutputConfig::default());
    let tft_dc = Output::new(tft_dc, Level::Low, OutputConfig::default());
    let _tft_led = Output::new(tft_led, Level::High, OutputConfig::default());

    let tft_spi =
        ExclusiveDevice::new_no_delay(spi_bus, tft_cs).expect("Failed to create SPI device");
    let mut tft_buf = [0u8; 2048];
    let mut tft_di = SpiInterface::new(tft_spi, tft_dc, &mut tft_buf);

    // The driver's own reset pulse is only 10 us, the shortest the ILI9341 accepts.
    delay.delay_millis(10);
    tft_rst.set_high();
    delay.delay_millis(120);

    let mut attempts = 0;
    let mut tft = loop {
        attempts += 1;
        match Builder::new(ILI9341Rgb565, &mut tft_di)
            .reset_pin(&mut tft_rst)
            .display_size(240, 320)
            .orientation(
                Orientation::new()
                    .rotate(Rotation::Deg180)
                    .flip_horizontal(),
            )
            .color_order(ColorOrder::Bgr)
            .init(&mut delay)
        {
            Ok(display) => {
                // The display cannot answer, so this does not prove that it is wired up.
                log::info!("2.8in TFT setup sent (ILI9341, {} MHz)", TFT_SPI_MHZ);
                break Some(display);
            }
            Err(err) => {
                log::warn!("2.8in TFT init failed: {:?}", err);
                if attempts >= 3 {
                    break None;
                }
                delay.delay_millis(200);
            }
        }
    };

    #[cfg(wifi)]
    let mut record = [0; config::RECORD_SIZE];
    #[cfg(wifi)]
    let settings = {
        // Read before the radio starts, since flash access stalls the CPU cache.
        let mut flash = esp_storage::FlashStorage::new(peripherals.FLASH);
        if embedded_storage::ReadStorage::read(&mut flash, config::FLASH_OFFSET, &mut record)
            .is_err()
        {
            log::warn!("Could not read network settings from flash");
        }
        config::NetworkConfig::parse(&record)
    };
    #[cfg(wifi)]
    if settings.is_none() {
        log::warn!("No network settings stored. Run scripts/configure-wifi.py");
    }
    #[cfg(wifi)]
    let ssid = settings.map_or("", |s| s.ssid);
    #[cfg(not(wifi))]
    let ssid = "";
    #[cfg(wifi)]
    let mut net_status = Some(NetStatus::new(if settings.is_some() {
        WifiState::Connecting
    } else {
        WifiState::NoSettings
    }));
    #[cfg(not(wifi))]
    let net_status = None;

    let mut boot_cache = BootCache::default();
    if let Some(display) = tft.as_mut() {
        let status = BootStatus {
            pms: SensorState::Waiting,
            bme: SensorState::Waiting,
            network: net_status,
            ssid,
        };
        render_boot(display, &mut boot_cache, &status);
    }

    let timers = TimerGroup::new(peripherals.TIMG0);
    #[cfg(wifi)]
    let radio = {
        use esp_hal::interrupt::software::SoftwareInterruptControl;
        esp_alloc::heap_allocator!(size: RADIO_HEAP);
        let interrupts = SoftwareInterruptControl::new(peripherals.SW_INTERRUPT);
        esp_rtos::start(timers.timer0, interrupts.software_interrupt0);
        esp_radio::init().ok()
    };
    #[cfg(wifi)]
    let mut network = radio
        .as_ref()
        .zip(settings.as_ref())
        .and_then(|(radio, settings)| network::Network::new(radio, peripherals.WIFI, settings));
    #[cfg(wifi)]
    if settings.is_some() && network.is_none() {
        net_status = Some(NetStatus::new(WifiState::RadioError));
        log::warn!("Network initialization failed, continuing offline");
    }
    let mut watchdog = timers.wdt;
    watchdog.set_timeout(MwdtStage::Stage0, Duration::from_secs(15));
    watchdog.enable();

    #[cfg(feature = "graphics-bench")]
    if let Some(display) = tft.as_mut() {
        let mut bench_cache = DisplayCache::new();
        for (case, pm, temp) in [
            ("initial", 0, 220),
            ("text", 0, 221),
            ("marker", 45, 221),
            ("marker", 90, 221),
            ("marker", 130, 221),
            ("text", 130, 222),
            ("refresh", 130, 222),
            ("idle", 130, 222),
        ] {
            if case == "refresh" {
                bench_cache.reset_dynamic();
            }
            let start = Instant::now();
            let ok = render_tft(
                display,
                &mut bench_cache,
                &Dashboard {
                    pms: None,
                    aqi: Some(AqiReading::from_averages(pm, 0)),
                    bme: Some(BmeReading {
                        temperature_c_x10: temp,
                        humidity_pct_x10: 450,
                        pressure_pa: 101325,
                    }),
                    minutes: 1,
                    chart: &[Some(pm); CHART_BINS],
                    network: None,
                },
            );
            let elapsed = start.elapsed().as_micros();
            log::info!("BENCH {} {} us ok={}", case, elapsed, ok);
            watchdog.feed();
        }
    }
    let mut startup = Startup::default();
    let mut last_pms_attempt = Instant::now();
    let mut cache = DisplayCache::animated();
    let mut coverage = 0;
    let mut stats = Diagnostics::default();
    let mut rx = [0; 64];
    let mut parser = PmsParser::new();
    let mut latest_pms = None;
    #[cfg(wifi)]
    let mut averages = None;
    let mut aqi = None;
    let mut history = Pm24hRollingAverage::default();
    let mut last_refresh = Instant::now();
    let mut last_report = Instant::now();
    let mut last_frame: Option<Instant> = None;
    let mut chart = history.pm25_chart(0);
    let mut dirty = true;
    let boot_start = Instant::now();
    let mut boot_ready: Option<Instant> = None;
    let mut booting = true;
    let mut poll_bme = climate_monitor(&i2c_bus);
    loop {
        // Before the particle frames, which need the current humidity.
        let (latest_bme, climate_changed) = poll_bme(&mut delay, &mut stats);
        dirty |= climate_changed;
        match pms_uart.read_buffered(&mut rx) {
            Ok(n) => {
                let now = Instant::now();
                let minute = now.duration_since_epoch().as_secs() / 60;
                let bad = parser.process_chunk(&rx[..n], |mut reading| {
                    reading.compensate(latest_bme.map(|b| b.humidity_pct_x10));
                    let avg = history.update(
                        reading.pm1_0_atm,
                        reading.pm2_5,
                        reading.pm10_atm,
                        minute,
                    );
                    coverage = avg.minutes;
                    latest_pms = Some(reading);
                    last_frame = Some(now);
                    aqi = Some(AqiReading::from_averages(avg.pm2_5, avg.pm10));
                    dirty = true;
                    log::info!(
                        "ATM PM1/2.5/10 raw={}/{}/{} mean={}/{}/{} ({}/1440 min) CF1={}/{}/{} PM2.5 comp={}",
                        reading.pm1_0_atm,
                        reading.pm2_5_atm,
                        reading.pm10_atm,
                        avg.pm1_0,
                        avg.pm2_5,
                        avg.pm10,
                        coverage,
                        reading.pm1_0_cf1,
                        reading.pm2_5_cf1,
                        reading.pm10_cf1,
                        reading.pm2_5
                    );
                    #[cfg(wifi)]
                    {
                        averages = Some(avg);
                    }
                });
                stats.rejected = stats.rejected.saturating_add(bad);
            }
            Err(err) => {
                parser = PmsParser::new();
                stats.uart_errors = stats.uart_errors.saturating_add(1);
                log::warn!("UART RX error: {:?}", err);
            }
        }

        if last_frame.is_some_and(|t| t.elapsed() >= PMS_STALE_TIMEOUT) {
            latest_pms = None;
            aqi = None;
            coverage = 0;
            last_frame = None;
            dirty = true;
            log::warn!("PMS5003 stale");
        }
        if startup.finished() && last_frame.is_none() && last_pms_attempt.elapsed() >= RETRY {
            parser = PmsParser::new();
            startup = Startup::default();
            stats.restarts = stats.restarts.saturating_add(1);
            last_pms_attempt = Instant::now();
        }

        if let Some(command) = startup.due(Instant::now().duration_since_epoch().as_millis()) {
            let result = write_all(&mut pms_uart, command);
            startup.record(
                Instant::now().duration_since_epoch().as_millis(),
                result.is_ok(),
            );
            if let Err(err) = result {
                log::warn!("PMS command 0x{:02X} failed: {:?}", command[2], err);
            } else {
                log::info!("PMS command 0x{:02X} sent", command[2]);
            }
        }

        #[cfg(wifi)]
        if let Some(network) = network.as_mut() {
            network.poll(env_mon_pms5003::mqtt_payload::Snapshot {
                pms: latest_pms.as_ref(),
                averages: averages.as_ref(),
                climate: latest_bme.as_ref(),
            });
            let status = Some(network.status());
            dirty |= status != net_status;
            net_status = status;
        }
        if last_report.elapsed() >= DISPLAY_FORCE_REFRESH_INTERVAL {
            log::info!(
                "uptime={}s {:?}",
                Instant::now().duration_since_epoch().as_secs(),
                stats
            );
            cache.reset_dynamic();
            last_report = Instant::now();
            dirty = true;
        }
        if booting && last_refresh.elapsed() >= DISPLAY_REFRESH_INTERVAL {
            last_refresh = Instant::now();
            let status = BootStatus {
                pms: if last_frame.is_some() {
                    SensorState::Ready
                } else if boot_start.elapsed() >= PMS_REPLY_TIMEOUT {
                    SensorState::Missing
                } else {
                    SensorState::Waiting
                },
                bme: if latest_bme.is_some() {
                    SensorState::Ready
                } else {
                    SensorState::Missing
                },
                network: net_status,
                ssid,
            };
            if let Some(display) = tft.as_mut() {
                render_boot(display, &mut boot_cache, &status);
            }
            if !status.ready() {
                boot_ready = None;
            } else if boot_ready.is_none() {
                boot_ready = Some(Instant::now());
            }
            booting = boot_start.elapsed() < BOOT_SCREEN_MAX
                && boot_ready.is_none_or(|t| t.elapsed() < BOOT_SCREEN_READY);
            dirty = true;
        }
        if !booting
            && (dirty || cache.is_animating())
            && last_refresh.elapsed() >= DISPLAY_REFRESH_INTERVAL
        {
            last_refresh = Instant::now();
            if dirty {
                let minute = Instant::now().duration_since_epoch().as_secs() / 60;
                chart = history.pm25_chart(minute);
            }
            if let Some(display) = tft.as_mut() {
                let data = Dashboard {
                    pms: latest_pms,
                    aqi,
                    bme: latest_bme,
                    minutes: coverage,
                    chart: &chart,
                    network: net_status,
                };
                dirty = !render_tft(display, &mut cache, &data);
                if dirty {
                    stats.draw_errors = stats.draw_errors.saturating_add(1);
                    log::warn!("Display redraw failed");
                }
            }
        }
        watchdog.feed();
        delay.delay_millis(5);
    }
}

fn climate_monitor<I: embedded_hal::i2c::I2c>(
    i2c_bus: &RefCell<I>,
) -> impl FnMut(&mut Delay, &mut Diagnostics) -> (Option<BmeReading>, bool) + '_ {
    let mut bme = None;
    let mut last_probe: Option<Instant> = None;
    let mut last_measure: Option<Instant> = None;
    let mut last_bme_ok: Option<Instant> = None;
    let mut latest_bme = None;
    move |delay: &mut Delay, stats: &mut Diagnostics| {
        let mut dirty = false;
        if bme.is_none() && last_probe.is_none_or(|t| t.elapsed() >= RETRY) {
            last_probe = Some(Instant::now());
            bme = detect_bme_address(&mut RefCellDevice::new(i2c_bus)).and_then(|address| {
                let mut sensor = BME280::new(RefCellDevice::new(i2c_bus), address);
                sensor.init(delay).ok().map(|_| sensor)
            });
            if bme.is_none() {
                log::warn!("BME280 offline");
            }
        }
        if last_measure.is_none_or(|t| t.elapsed() >= BME_MEASURE_INTERVAL) {
            if let Some(sensor) = bme.as_mut() {
                last_measure = Some(Instant::now());
                match sensor.measure(delay) {
                    Ok(m) => {
                        last_bme_ok = Some(Instant::now());
                        latest_bme = Some(BmeReading::from_measurements(&m));
                        dirty = true;
                        log::info!(
                            "BME: T={:.1}C RH={:.1}% P={}Pa",
                            m.temperature,
                            m.humidity,
                            m.pressure
                        );
                    }
                    Err(_) => {
                        stats.bme_errors = stats.bme_errors.saturating_add(1);
                        bme = None;
                        log::warn!("BME280 measure failed");
                    }
                }
            }
        }
        if last_bme_ok.is_some_and(|t| t.elapsed() >= BME_STALE_TIMEOUT) {
            latest_bme = None;
            last_bme_ok = None;
            dirty = true;
        }

        (latest_bme, dirty)
    }
}
