# XIAO ESP32C6 + PMS5003 + BME280 + 2.8in TFT (Rust)

`no_std` ESP32-C6 firmware using:

- `PMS5003` over UART1 for PM readings
- `BME280` over I2C for temperature, humidity, pressure
- `2.8" SPI TFT 240x320` (ILI9341-compatible) over SPI for on-device display

## Clear Wiring Diagram

Use the labels printed on the board (`D0`–`D10`). They differ from the GPIO
numbers in the code. Seen from above with the USB port up:

```text
              USB-C
           ┌─────────┐
TFT RESET  │ D0   5V │  PMS5003 VCC
TFT DC     │ D1  GND │  shared ground
TFT LED    │ D2  3V3 │  BME280 VCC, TFT VCC
(free)     │ D3  D10 │  TFT SDI (MOSI)
BME280 SDA │ D4   D9 │  leave unconnected
BME280 SCL │ D5   D8 │  TFT SCK
PMS RXD    │ D6   D7 │  PMS TXD
           └─────────┘
```

| Board pin | GPIO     | Connects to                            | Notes                           |
|:----------|:---------|:---------------------------------------|:--------------------------------|
| `5V`      | -        | PMS5003 `VCC`                          | PMS5003 power (5V from USB)     |
| `GND`     | -        | PMS5003 `GND`, BME280 `GND`, TFT `GND` | Shared ground                   |
| `3V3`     | -        | BME280 `VIN/VCC`, TFT `VCC`            | 3.3V rail                       |
| `D0`      | `GPIO0`  | TFT `RESET`                            | Display reset                   |
| `D1`      | `GPIO1`  | TFT `DC`                               | Data/command                    |
| `D2`      | `GPIO2`  | TFT `LED`/`BLK`                        | Backlight enable (active high)  |
| `D3`      | `GPIO21` | Not connected                          | Free                            |
| `D4`      | `GPIO22` | BME280 `SDA`                           | I2C SDA                         |
| `D5`      | `GPIO23` | BME280 `SCL`                           | I2C SCL                         |
| `D6`      | `GPIO16` | PMS5003 `RXD`                          | UART1 TX (wake/active commands) |
| `D7`      | `GPIO17` | PMS5003 `TXD`                          | UART1 RX                        |
| `D8`      | `GPIO19` | TFT `SCK`/`CLK`                        | SPI SCK                         |
| `D9`      | `GPIO20` | Not connected                          | Dummy CS in firmware only       |
| `D10`     | `GPIO18` | TFT `SDI(MOSI)`                        | SPI MOSI                        |

Do not swap `D6` and `D7`. The chip's boot messages come out on `D6`, which
must not meet the sensor's output.

### Antenna

The board has a built-in antenna and a U.FL connector for an external 2.4 GHz
antenna. The firmware uses the built-in one unless you flash with
`ANTENNA=external WIFI=1 ./upload.sh`. Without an antenna in the connector that
build has very poor reception. `GPIO3` and `GPIO14` control the switch on the
board and are not on the pin header.

### Mermaid wiring overview

```mermaid
flowchart LR
  subgraph ESP32[XIAO ESP32C6]
    E5V[5V]
    E33[3V3]
    EGND[GND]
    D0[D0 TFT RST]
    D1[D1 TFT DC]
    D2[D2 TFT LED]
    D4[D4 SDA]
    D5[D5 SCL]
    D6[D6 UART TX]
    D7[D7 UART RX]
    D8[D8 TFT SCK]
    D10[D10 TFT MOSI]
  end

  subgraph HUB[Perfboard - 3 rails]
    B5[5V rail]
    B33[3V3 rail]
    BG[GND rail]
  end

  E5V --> B5
  E33 --> B33
  EGND --> BG

  subgraph PMS[PMS5003]
    PVCC[VCC 5V]
    PGND[GND]
    PTX[TXD]
    PRX[RXD]
  end

  B5 --> PVCC
  BG --> PGND
  PTX --> D7
  D6 --> PRX

  subgraph BME[BME280]
    BVCC[VCC 3V3]
    BGND[GND]
    BSDA[SDA]
    BSCL[SCL]
  end

  B33 --> BVCC
  BG --> BGND
  D4 --- BSDA
  D5 --- BSCL

  subgraph TFT[TFT 2.8in ILI9341]
    TVCC[VCC 3V3]
    TGND[GND]
    TRST[RESET]
    TDC[DC]
    TMOSI[SDI MOSI]
    TSCK[SCK]
    TLED[LED]
    TMISO[SDO MISO not connected]
  end

  B33 --> TVCC
  BG --> TGND
  D0 --> TRST
  D1 --> TDC
  D10 --> TMOSI
  D8 --> TSCK
  D2 --> TLED
```

### TFT connector order (module side)

Given your module pin order:

- `GND`
- `VCC`
- `CLK`
- `SDI (MOSI)`
- `RESET`
- `DC`
- `BLK`
- `SDO (MISO)`

Use this mapping:

- `GND` -> ESP `GND`
- `VCC` -> ESP `3V3`
- `CLK` -> ESP `D8`
- `RESET` -> ESP `D0`
- `DC` -> ESP `D1`
- `SDI (MOSI)` / `MOSI` -> ESP `D10`
- `BLK` -> ESP `D2`
- `SDO (MISO)` -> not connected (not used by firmware)

### TFT module pins not used by firmware

- `CS` (not present on this module; firmware keeps a dummy `CS` on `D9`, leave it unconnected)
- `SDO(MISO)` (display readback)
- `T_CLK`, `T_CS`, `T_DIN`, `T_DO`, `T_IRQ` (touch controller)
- SD-card pins (`SD_CS`, `SD_MOSI`, `SD_MISO`, `SD_SCK`)

### PMS5003 8-pin connector mapping (sensor-side)

- `PIN1 VCC` -> XIAO ESP32C6 `5V`
- `PIN2 GND` -> XIAO ESP32C6 `GND`
- `PIN4 RX` -> XIAO ESP32C6 `D6` (optional but recommended)
- `PIN5 TX` -> XIAO ESP32C6 `D7`
- `PIN3 SET`, `PIN6 RESET`, `PIN7/8 NC` -> leave unconnected

If your PMS cable has no markings:

- Use your known reference first: `PIN1 = 5V`, `PIN2 = GND`.
- Then count pins in the same direction from `PIN1/PIN2`:
  - `PIN3 = SET` (leave unconnected)
  - `PIN4 = RX` (connect to ESP `D6`)
  - `PIN5 = TX` (connect to ESP `D7`)
  - `PIN6 = RESET` (leave unconnected)
  - `PIN7 = NC` (leave unconnected)
  - `PIN8 = NC` (leave unconnected)

### BME280 notes

- Firmware probes both `0x76` and `0x77` automatically.
- Only a real `BME280` (chip ID `0x60`) is accepted.

## What the firmware does

- Continuously reads and validates PMS5003 frames.
- Maintains a 24-hour rolling average of PM1.0 / PM2.5 / PM10 (one minute-bucket per minute, 1440 buckets max).
- The text above the chart shows coverage (`18 av 24 h` means at least 18 hours of populated minute buckets, minutes are shown during the first hour). Each minute has equal weight, including the current one. Gaps are omitted. History starts empty after reset.
- Samples BME280 every 5 seconds. Both sensors clear stale values after 30 seconds. Offline sensors retry at most once per minute.
- After display initialization the main loop feeds a 15-second watchdog. A minute report logs uptime, rejected frames, UART, BME and drawing errors, and PMS restart attempts.
- Redraws changed fields and animation steps at most every 50 ms. The status label updates immediately on render while the marker eases towards its target:
  - Startup screen with one row each for the particle sensor, the climate sensor, Wi-Fi, IP address and MQTT, including the reason when a network step fails. It closes 3 seconds after every step has succeeded, or after 30 seconds. Measurement runs meanwhile, and connection attempts continue afterwards
  - Signal symbol at the top right in Wi-Fi builds: white when MQTT is connected, yellow when only Wi-Fi is, red without Wi-Fi. Four bars mean -55 dBm or better, three -67, two -75
  - EU AQI arc with six equally wide bands, driven by the 24 h PM2.5/PM10 average (worst band wins). The active band is lit and the 24 h average that set it is shown below
  - Air quality label in Swedish (see [EU AQI bands](#eu-aqi-bands) below)
  - PM1.0 / PM2.5 / PM10 (ATM, raw latest frame)
  - Particle counts per 0.1 litre (0.3, 0.5 µm bins)
  - PM2.5 chart of the last 24 hours in 20-minute bars coloured by EU AQI band, with the highest bar's value below. The chart starts empty after reset
  - Temperature and humidity, colour-coded by comfort level (see [Climate indicator colours](#climate-indicator-colours) below), and pressure

## Climate indicator colours

Temperature and humidity follow **EN 16798-1:2019 Category II** (normal residential/office). Pressure has no EU comfort standard and is always shown in white.

| Colour | Meaning | Temp | Humidity |
| :----- | :------ | :--- | :------- |
| Blue | Below normal | < 20 °C | < 25 % RH |
| Green | Normal | 20 – 26 °C | 25 – 60 % RH |
| Red | Above normal | > 26 °C | > 60 % RH |

## EU AQI bands

The gauge and status label follow the **European Air Quality Index** thresholds for PM2.5 and PM10 (24-hour averages). The worse of the two bands determines the gauge position and label.

| Band | Swedish label | PM2.5 (µg/m³) | PM10 (µg/m³) |
| :---- | :------------ | :------------ | :----------- |
| Good | GOD LUFTKVALITET | 0 – 5 | 0 – 10 |
| Fair | GANSKA GOD LUFTKVALITET | 6 – 15 | 11 – 25 |
| Moderate | MÅTTLIGT GOD LUFTKVALITET | 16 – 50 | 26 – 90 |
| Poor | DÅLIG LUFTKVALITET | 51 – 90 | 91 – 180 |
| Very poor | MYCKET DÅLIG LUFTKVALITET | 91 – 140 | 181 – 280 |
| Extremely poor | EXTREMT DÅLIG LUFTKVALITET | > 140 | > 280 |

The marker moves linearly within each band, using the thresholds of the pollutant that set the band. The display omits the word LUFTKVALITET. MQTT publishes the full label. Chart bars use the same PM2.5 colours for 20-minute means, as a guide only, since the EU bands apply to 24-hour averages.

All on-screen labels are in **Swedish**.

Large text uses antialiased glyphs rasterized from Fira Sans Bold (SIL Open Font License, see `src/display/font/OFL.txt`). To change sizes or characters, edit and run `scripts/generate-fonts.py`, which needs Pillow and the font file. Small labels and climate values use sharp one-bit Helvetica fonts from `u8g2-fonts`.

## Home Assistant via MQTT

The standard build runs offline. The Wi-Fi build uses the same polling loop and
a separate Cargo manifest and lockfile so offline builds need no radio crates.
Use a 2.4 GHz WPA2 network with DHCP and enable MQTT discovery in Home Assistant
on the same broker (default prefix `homeassistant`).

The firmware uses Wi-Fi only, not the board's Zigbee radio. If you already use Zigbee2MQTT, you can
reuse its MQTT broker. If you use ZHA alone, configure a broker such as
Mosquitto and connect the Home Assistant MQTT integration to it.

If several access points share the network name, the board connects to the
strongest one. The serial log shows the signal strength, or the ESP-IDF reason
code when Wi-Fi fails.

### Store the Wi-Fi and MQTT settings on the board

A new board needs its own settings. They live in the board's flash memory (the `nvs` partition), not in
the firmware. Enter them once with the board connected over USB:

```bash
./scripts/configure-wifi.py
```

The script asks for the 2.4 GHz network name (SSID) and password, the broker's
numeric IPv4 address and port, the MQTT login and the monitor's name. Leave the
MQTT user empty for anonymous access. It tests the MQTT login from the computer
before writing, and password input is hidden. Then build and flash as often as
you like without entering anything again:

```bash
WIFI=1 ./upload.sh
```

Run the script again to change the settings. Both steps restart the board, which
resets the rolling average. Without stored settings the monitor runs offline and
logs a warning at startup. `espflash erase-flash` also removes the settings.

Give each monitor its own name (default `Miljömonitor`). Use up to 64 UTF-8
bytes without double quotes, backslashes or control characters. The MAC address
determines MQTT topics and unique IDs, so renaming a monitor preserves its
existing entities and history. Home Assistant may keep a name you set manually.

To build without flashing, run
`cargo build --manifest-path wifi/Cargo.toml --release --locked`.

**The passwords are stored unencrypted in the board's flash memory.** Anyone with
physical access to the board can read them. The firmware and build files do not
contain them. MQTT uses plain TCP without TLS. Use a trusted LAN and a dedicated
account with publish access to the topics below.

The node ID is `envmon-` followed by the station MAC in lowercase hex without
separators. Each successful MQTT connection publishes 13 retained configs under
`homeassistant/sensor/<node>/<key>/config`, followed by retained `online` on
`env-mon/<node>/availability`. The broker publishes the retained `offline` Will
on connection loss. Live state on `env-mon/<node>/state` is sent immediately
and every 10 seconds at QoS 0 without retention. State expires after 30 seconds.

Check the device in the MQTT integration for current and 24-hour PM values,
particle counts, temperature, humidity, pressure, coverage and Swedish air
quality. Stale readings become JSON `null`. Disconnect Wi-Fi to check that
the display continues updating and that the entities recover on reconnection.

## Toolchain setup (once)

```bash
rustup toolchain install stable --component rustfmt,clippy --target riscv32imac-unknown-none-elf
cargo +stable install espflash --locked
```

## Build

```bash
cargo build --locked --release
```

## Verification

Run the library tests on your development machine. Cargo defaults to the board target.

```bash
cargo test --locked --lib --target "$(rustc -vV | sed -n 's/^host: //p')"
cargo fmt --check
cargo clippy --locked --release -- -D warnings
bash -n upload.sh
```

## Flash and monitor

With multiple serial ports, select one explicitly, e.g. `./upload.sh /dev/cu.usbmodem101`. With one detected port run

```bash
./upload.sh
```

If a new board is not detected, hold `BOOT` while plugging in USB and release it
afterwards. Then flash again.

### Board checks

Check startup with each sensor absent, then reconnect and allow a minute for recovery. Interrupt each data stream for 30 seconds and verify placeholders replace stale readings. Confirm the coverage label clears and the marker returns on recovery. Check for overlap and flicker during minute refreshes, then run without USB logging for 48 hours and check uptime after reconnecting.

## Graphics timing

Build with `cargo build --release --locked --features graphics-bench` and flash that binary directly with `espflash flash --monitor --chip esp32c6 --port PORT target/riscv32imac-unknown-none-elf/release/env-mon-pms5003`. Replace PORT with the serial device. The optional startup sequence draws synthetic values and logs elapsed microseconds including SPI transfers. It measures single marker jumps without animation, including the redraw of the arc when the band changes. Run `./upload.sh` afterwards to restore the normal build. The largest text field uses approximately 12 KiB of temporary pixel storage. No full-screen buffer is allocated.
