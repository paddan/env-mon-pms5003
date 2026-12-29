# ESP32 + PMS5003 + BME280 + 2.8in TFT (Rust)

`no_std` firmware for the **Seeed XIAO ESP32C6** and the **ESP32-C3 Super Mini**, using:

- `PMS5003` over UART1 for PM readings
- `BME280` over I2C for temperature, humidity, pressure
- `2.8" SPI TFT 240x320` (ILI9341-compatible) over SPI for on-device display

## Wiring

Follow the section for your board: [Seeed XIAO ESP32C6](#seeed-xiao-esp32c6) or
[ESP32-C3 Super Mini](#esp32-c3-super-mini). The sensors and the display are the same.

### PMS5003 connector

The connector is the same for both boards. Looking into the socket on the sensor,
with the connector in the left half of the side:

```text
┌──────────────────────────────────────────────┐
│   ┌─────────────────┐                        │
│   │ 8 7 6 5 4 3 2 1 │                        │
│   └─────────────────┘                        │
└──────────────────────────────────────────────┘
  corner            ↑ pin 1, nearest the middle of the sensor
```

| Pin | Name  | XIAO ESP32C6    | ESP32-C3 Super Mini |
|:----|:------|:----------------|:--------------------|
| 1   | VCC   | `5V`            | `5V`                |
| 2   | GND   | `GND`           | `GND`               |
| 3   | SET   | Not connected   | Not connected       |
| 4   | RXD   | `D6`            | `GPIO3`             |
| 5   | TXD   | `D7`            | `GPIO2`             |
| 6   | RESET | Not connected   | Not connected       |
| 7   | NC    | Do not connect  | Do not connect      |
| 8   | NC    | Do not connect  | Do not connect      |

Wire colours vary and some cables reverse the order. Follow each wire from the
sensor's socket with a multimeter before soldering. The sensor's RXD receives
from the board and its TXD sends to the board. Source: "Pin Definition" in the
[Plantower PMS5003 data manual](https://cdn-shop.adafruit.com/product-files/3686/plantower-pms5003-manual_v2-3.pdf).

### BME280 connector

Match the names printed on the module, since the pin order varies:

| Module pin       | XIAO ESP32C6 | ESP32-C3 Super Mini |
|:-----------------|:-------------|:--------------------|
| `VCC`/`VIN`      | `3V3`        | `3V3`               |
| `GND`            | `GND`        | `GND`               |
| `SCL`/`SCK`      | `D5`         | `GPIO1`             |
| `SDA`/`SDI`      | `D4`         | `GPIO0`             |
| `CSB` (6 pins)   | `3V3`        | `3V3`               |
| `SDO` (6 pins)   | `GND`        | `GND`               |

Modules with four pins have no `CSB` or `SDO`, so skip those rows. On modules with
six pins, `CSB` to `3V3` selects I2C, and `SDO` to `GND` gives address `0x76`.
`SDO` to `3V3` gives `0x77`, which also works because the firmware tries both.
Many modules already have resistors for this, but wiring both pins is always safe.

Only a real `BME280` (chip ID `0x60`) is accepted, not a `BMP280`.

### TFT connector

| Module pin          | XIAO ESP32C6  | ESP32-C3 Super Mini |
|:--------------------|:--------------|:--------------------|
| `GND`               | `GND`         | `GND`               |
| `VCC`               | `3V3`         | `3V3`               |
| `CLK`/`SCK`         | `D8`          | `GPIO9`             |
| `SDI (MOSI)`        | `D10`         | `GPIO8`             |
| `RESET`             | `D0`          | `GPIO6`             |
| `DC`                | `D1`          | `GPIO7`             |
| `BLK`/`LED`         | `D2`          | `GPIO10`            |
| `SDO (MISO)`        | Not connected | Not connected       |

### Seeed XIAO ESP32C6

Use the labels printed on the board (`D0`–`D10`). They differ from the GPIO
numbers in the code. Seen from above with the USB port up:

```text
              USB-C
           ┌─────────┐
TFT RESET  │ D0   5V │  PMS5003 pin 1 VCC
TFT DC     │ D1  GND │  shared ground
TFT LED    │ D2  3V3 │  BME280 VCC, TFT VCC
(free)     │ D3  D10 │  TFT SDI (MOSI)
BME280 SDA │ D4   D9 │  leave unconnected
BME280 SCL │ D5   D8 │  TFT SCK
PMS 4 RXD  │ D6   D7 │  PMS5003 pin 5 TXD
           └─────────┘
```

| Board pin | GPIO     | Connects to                            | Notes                           |
|:----------|:---------|:---------------------------------------|:--------------------------------|
| `5V`      | -        | PMS5003 pin 1 `VCC`                    | PMS5003 power (5V from USB)     |
| `GND`     | -        | PMS5003 pin 2 `GND`, BME280 and TFT `GND` | Shared ground                   |
| `3V3`     | -        | BME280 `VIN/VCC`, TFT `VCC`            | 3.3V rail                       |
| `D0`      | `GPIO0`  | TFT `RESET`                            | Display reset                   |
| `D1`      | `GPIO1`  | TFT `DC`                               | Data/command                    |
| `D2`      | `GPIO2`  | TFT `LED`/`BLK`                        | Backlight enable (active high)  |
| `D3`      | `GPIO21` | Not connected                          | Free                            |
| `D4`      | `GPIO22` | BME280 `SDA`                           | I2C SDA                         |
| `D5`      | `GPIO23` | BME280 `SCL`                           | I2C SCL                         |
| `D6`      | `GPIO16` | PMS5003 pin 4 `RXD`                    | UART1 TX (wake/active commands) |
| `D7`      | `GPIO17` | PMS5003 pin 5 `TXD`                    | UART1 RX                        |
| `D8`      | `GPIO19` | TFT `SCK`/`CLK`                        | SPI SCK                         |
| `D9`      | `GPIO20` | Not connected                          | TFT CS, not used by this module |
| `D10`     | `GPIO18` | TFT `SDI(MOSI)`                        | SPI MOSI                        |

Do not swap `D6` and `D7`. The chip's boot messages come out on `D6`, which
must not meet the sensor's output.

#### Antenna

The board has a built-in antenna and a U.FL connector for an external 2.4 GHz
antenna. The firmware uses the built-in one unless you flash with
`ANTENNA=external ./upload.sh`. Without an antenna in the connector that
build has very poor reception. `GPIO3` and `GPIO14` control the switch on the
board and are not on the pin header.

#### Get started with the XIAO ESP32C6

1. Install the tools once, see [Toolchain setup](#toolchain-setup-once).
2. Wire the board as above and connect it to the computer over USB.
3. Store the Wi-Fi and MQTT settings on the board. This is needed once per
   board, so a new XIAO needs it even if the old board had the settings:

   ```bash
   ./scripts/configure-wifi.py
   ```

4. Build and flash. The script detects the board:

   ```bash
   ./upload.sh
   ```

| Variation                      | Command                        |
|:-------------------------------|:-------------------------------|
| External antenna connected     | `ANTENNA=external ./upload.sh` |
| Board not detected as a XIAO   | `BOARD=c6 ./upload.sh`         |
| Offline, without Wi-Fi or MQTT | `WIFI=0 ./upload.sh`           |
| Several serial ports           | `./upload.sh PORT`             |

If the computer does not find the board at all, hold `BOOT` while plugging in
USB, release it and flash again. The startup screen shows whether the sensors,
Wi-Fi and MQTT work. More details are under
[Home Assistant via MQTT](#home-assistant-via-mqtt).

#### Mermaid wiring overview

```mermaid
flowchart LR
  subgraph ESP32[XIAO ESP32C6]
    E5V[5V]
    E33[3V3]
    EGND[GND]
    D4[D4 SDA]
    D5[D5 SCL]
    D6[D6 UART TX]
    D7[D7 UART RX]
    D0[D0 TFT RST]
    D1[D1 TFT DC]
    D10[D10 TFT MOSI]
    D8[D8 TFT SCK]
    D2[D2 TFT LED]
  end

  subgraph HUB[Perfboard - 3 rails]
    B5[5V rail]
    B33[3V3 rail]
    BG[GND rail]
  end

  E5V --> B5
  E33 --> B33
  EGND --> BG

  subgraph PMS[PMS5003 connector]
    PVCC[1 VCC 5V]
    PGND[2 GND]
    PRX[4 RXD]
    PTX[5 TXD]
  end

  B5 --> PVCC
  BG --> PGND
  D6 -->|to sensor| PRX
  D7 ---|from sensor| PTX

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

### ESP32-C3 Super Mini

ESP32-C3 Super Mini side:

`Left side:` `5V`, `GND`, `3V3`, `GPIO4`, `GPIO3`, `GPIO2`, `GPIO1`, `GPIO0`  
`Right side:` `GPIO5`, `GPIO6`, `GPIO7`, `GPIO8`, `GPIO9`, `GPIO10`, `GPIO20`, `GPIO21`

| ESP32-C3 pin | Connects to                              | Notes                           |
|:---------------|:---------------------------------------|:--------------------------------|
| `5V`           | PMS5003 pin 1 `VCC`                    | PMS5003 power (5V)              |
| `GND`          | PMS5003 pin 2 `GND`, BME280 and TFT `GND` | Shared ground                   |
| `GPIO2`        | PMS5003 pin 5 `TXD`                    | UART1 RX                        |
| `GPIO3`        | PMS5003 pin 4 `RXD`                    | UART1 TX (wake/active commands) |
| `3V3`          | BME280 `VIN/VCC`, TFT `VCC`            | 3.3V rail                       |
| `GPIO0`        | BME280 `SDA`                           | I2C SDA                         |
| `GPIO1`        | BME280 `SCL`                           | I2C SCL                         |
| `GPIO5`        | Not connected                          | TFT CS, not used by this module |
| `GPIO6`        | TFT `RESET`                            | Display reset                   |
| `GPIO7`        | TFT `DC`                               | Data/command                    |
| `GPIO8`        | TFT `SDI(MOSI)`                        | SPI MOSI                        |
| `GPIO9`        | TFT `SCK`                              | SPI SCK                         |
| `GPIO10`       | TFT `LED`                              | Backlight enable (active high)  |

#### Mermaid wiring overview

```mermaid
flowchart LR
  subgraph ESP32[ESP32-C3 Super Mini]
    E5V[5V]
    E33[3V3]
    EGND[GND]
    G0[GPIO0 SDA]
    G1[GPIO1 SCL]
    G3[GPIO3 UART TX]
    G2[GPIO2 UART RX]
    G6[GPIO6 TFT RST]
    G7[GPIO7 TFT DC]
    G8[GPIO8 TFT MOSI]
    G9[GPIO9 TFT SCK]
    G10[GPIO10 TFT LED]
  end

  subgraph HUB[Perfboard - 3 rails]
    B5[5V rail]
    B33[3V3 rail]
    BG[GND rail]
  end

  E5V --> B5
  E33 --> B33
  EGND --> BG

  subgraph PMS[PMS5003 connector]
    PVCC[1 VCC 5V]
    PGND[2 GND]
    PRX[4 RXD]
    PTX[5 TXD]
  end

  B5 --> PVCC
  BG --> PGND
  G3 -->|to sensor| PRX
  G2 ---|from sensor| PTX

  subgraph BME[BME280]
    BVCC[VCC 3V3]
    BGND[GND]
    BSDA[SDA]
    BSCL[SCL]
  end

  B33 --> BVCC
  BG --> BGND
  G0 --- BSDA
  G1 --- BSCL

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
  G6 --> TRST
  G7 --> TDC
  G8 --> TMOSI
  G9 --> TSCK
  G10 --> TLED
```

### TFT module pins not used by firmware

- `CS`: this 8-pin module has no such pin, so leave `D9` (XIAO) or `GPIO5` (Super Mini) unconnected. If your module does have a display `CS` pin, connect it to that board pin, which the firmware drives as chip select
- `SDO(MISO)` (display readback)
- `T_CLK`, `T_CS`, `T_DIN`, `T_DO`, `T_IRQ` (touch controller)
- SD-card pins (`SD_CS`, `SD_MOSI`, `SD_MISO`, `SD_SCK`)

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
  - PM1.0 / PM2.5 / PM10 from the latest frame. PM2.5 is humidity compensated (see [Humidity compensation](#humidity-compensation) below), PM1.0 and PM10 are the sensor's raw ATM values
  - Particle counts per 0.1 litre (0.3, 0.5 µm bins)
  - PM2.5 chart of the last 24 hours in 20-minute bars coloured by EU AQI band, with the highest bar's value below. The chart starts empty after reset
  - Temperature and humidity, colour-coded by comfort level (see [Climate indicator colours](#climate-indicator-colours) below), and pressure

## Humidity compensation

The PMS5003 reads high in humid air. The firmware corrects PM2.5 with the US EPA
formula for Plantower sensors (Barkjohn et al. 2021) and the BME280's humidity:

```text
PM2.5 = 0.524 × PM2.5 (CF1) − 0.0862 × RH + 5.75    (never below 0)
```

The display, 24-hour average, AQI, chart and MQTT all use the corrected value.
The formula covers only PM2.5, so PM1.0 and PM10 stay raw and PM1.0 can read higher
than PM2.5. Without a current humidity reading PM2.5 falls back to the sensor's ATM
value. It also does so when the sensor reports 0, because the constant in the formula
would otherwise show about 3 µg/m³ in clean air. The value therefore steps from 0 to
about 3–4 at normal indoor humidity. The serial log shows both raw and corrected values. The formula was fitted
to outdoor air in the USA, so treat it as an approximation indoors.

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

The firmware uses Wi-Fi only, not the XIAO's Zigbee radio. If you already use Zigbee2MQTT, you can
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
./upload.sh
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
rustup toolchain install stable --component rustfmt,clippy --target riscv32imc-unknown-none-elf,riscv32imac-unknown-none-elf
cargo +stable install espflash --locked
```

## Build

`upload.sh` builds for the connected board. Building by hand defaults to the XIAO ESP32C6:

```bash
cargo build --locked --release
```

For the ESP32-C3 Super Mini:

```bash
cargo build --locked --release --target riscv32imc-unknown-none-elf --no-default-features --features esp32c3
```

The same options work with `--manifest-path wifi/Cargo.toml`.

## Verification

Run the library tests on your development machine. Cargo defaults to the board target.

```bash
cargo test --locked --lib --target "$(rustc -vV | sed -n 's/^host: //p')"
cargo fmt --check
cargo clippy --locked --release -- -D warnings
cargo clippy --locked --release --target riscv32imc-unknown-none-elf --no-default-features --features esp32c3 -- -D warnings
bash -n upload.sh
```

## Flash and monitor

With multiple serial ports, select one explicitly, e.g. `./upload.sh /dev/cu.usbmodem101`. With one detected port run

```bash
./upload.sh
```

If a new board is not detected, hold `BOOT` while plugging in USB and release it
afterwards. Then flash again.

The script asks the connected board which chip it has and picks the matching build.
Set `BOARD=c3` or `BOARD=c6` to skip the detection.

Wi-Fi is included by default. Use `WIFI=0 ./upload.sh` for the offline firmware,
which sends nothing to Home Assistant.

### White display

A lit but white display has power and backlight but has not understood the setup.
The log cannot show this, because the display never answers. Unplug USB and check
each wire from the module to the board with a multimeter: `CLK`, `SDI`, `RESET` and
`DC`, using the [TFT connector](#tft-connector) table. On the XIAO, use the printed
`D` labels, not GPIO numbers: `D8` is the clock, while `GPIO8` is data on the Super Mini.

Then try a slower display clock:

```bash
TFT_SLOW=1 ./upload.sh
```

If the picture appears, the wiring is right but the signals are poor. Shorten the
wires and check the solder joints and ground. If it stays white, a wire is wrong or loose.

### Board checks

Check startup with each sensor absent, then reconnect and allow a minute for recovery. Interrupt each data stream for 30 seconds and verify placeholders replace stale readings. Confirm the coverage label clears and the marker returns on recovery. Check for overlap and flicker during minute refreshes, then run without USB logging for 48 hours and check uptime after reconnecting.

## Graphics timing

Build with `cargo build --release --locked --features graphics-bench` (XIAO ESP32C6) and flash that binary directly with `espflash flash --monitor --chip esp32c6 --port PORT target/riscv32imac-unknown-none-elf/release/env-mon-pms5003`. Replace PORT with the serial device. The optional startup sequence draws synthetic values and logs elapsed microseconds including SPI transfers. It measures single marker jumps without animation, including the redraw of the arc when the band changes. Run `./upload.sh` afterwards to restore the normal build. The largest text field uses approximately 12 KiB of temporary pixel storage. No full-screen buffer is allocated.
