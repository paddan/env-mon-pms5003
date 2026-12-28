# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Project

`no_std` firmware (Rust, RISC-V) for two boards, the Seeed XIAO ESP32C6 (default, feature `esp32c6`, `riscv32imac-unknown-none-elf`) and the ESP32-C3 Super Mini (feature `esp32c3`, `riscv32imc-unknown-none-elf`), that reads a PMS5003 particulate sensor over UART1 and a BME280 over I2C, and renders an air-quality dashboard on a 2.8" ILI9341 SPI TFT. See `README.md` for the full wiring diagram and EU-AQI / EN 16798-1 colour bands the firmware mirrors on screen — those tables are the source of truth, do not invent thresholds.

All on-screen labels are in **Swedish** (see `air_quality::level_text_sv`). Keep that locale when editing display strings.

## Toolchain

Use stable Rust with the prebuilt RISC-V target. See README.md for setup, host tests, release build and board checks. Keep the binary linker argument in build.rs.

## Architecture

Firmware binary (`src/main.rs`) running a cooperative super-loop on bare metal. There is no RTOS / async runtime — timing is driven by polling `Instant::now()` against the constants at the top of `main.rs` (`BME_MEASURE_INTERVAL`, `DISPLAY_REFRESH_INTERVAL`, `DISPLAY_FORCE_REFRESH_INTERVAL`, `PMS_STALE_TIMEOUT`). Adjust cadence there, not inside individual modules.

Module responsibilities:

- `pms_parser.rs` — frame validation, resynchronization and per-frame callbacks. `compensate` applies the humidity correction to `pm2_5`, which the display, averages and MQTT use.
- `pms5003.rs` — command helpers (wake / active-mode) for the PMS5003 UART protocol.
- `pm_rolling.rs` — 1440-bucket (24 h) rolling average of PM1/PM2.5/PM10. The caller supplies monotonic minute indices. Empty slots have zero weight. Read those tests before touching the ring logic.
- `bme280.rs` — probes both `0x76` and `0x77`, accepts only chip ID `0x60` (real BME280, not BMP280).
- `air_quality.rs` — EU AQI band classification + Swedish labels + `AqiReading`, which picks the worse pollutant and places the gauge marker. The PM10→PM2.5-equivalent mapping only selects the MQTT label.
- `display.rs` + `display/{gauge,layout,font}` — `DisplayCache`-based partial redraws on an ILI9341 via `mipidsi`. `render_tft` only repaints fields whose values changed since the last frame; a periodic full refresh (`DISPLAY_FORCE_REFRESH_INTERVAL`) reseats the cache to recover from corruption without a full screen clear on every tick. Geometry constants and per-field clear widths live in `display/layout.rs` — change them there, not inline at draw sites.
- `display/boot.rs` — startup screen with one row per step. It must never delay sensor or network polling.
- `net_status.rs` — Wi-Fi/MQTT state with its Swedish texts, filled in by `network.rs` and shown by the display.
- `config.rs` — parses the Wi-Fi/MQTT record that `scripts/configure-wifi.py` writes to the `nvs` partition. Keep both sides of the format in sync. Never move credentials back into the build.
- `logger.rs` — `log` implementation over `esp_println`. Only emits when the USB Serial/JTAG endpoint has a listening host (polls the `EP1_CONF` MMIO register's `SERIAL_IN_EP_DATA_FREE` bit) — without that check, writes block when no USB cable is attached. Keep the gate if you refactor this file.

Build and check both boards after firmware changes. The ESP32-C3 lacks atomic read-modify-write instructions. Pin maps for both boards are declared at the top of `main()` in `main.rs`; the README wiring tables must stay in sync with those assignments.

## Conventions

- `panic_halt` is the panic strategy — there is no unwinding or backtrace. Prefer `expect("…")` with a message describing the hardware-init step that failed (matches existing style in `main.rs`).
- Heap-free: use `heapless::String` / fixed arrays. Do not introduce `alloc`.
- Display colour constants are `Rgb565` literals (5/6/5 bit components, not 0–255). When adding a colour, follow the existing `DisplayColor::new(r5, g6, b5)` pattern in `display.rs`.

## Enclosure models (SolidCraft)

- Use as few operations as possible. Prefer a shell, a shared cut or one pattern over many separate features.
- Make repeated features, such as air slots, screw holes and posts, as one seed feature plus a pattern. Never draw the copies one by one.
- Drive sizes, counts and spacing with named parameters. Reuse a parameter where the same value applies.
- After a change, rebuild with a few changed parameters and check for interference.
- Do not commit STL files. Prints are exported from the `.sc` file.
