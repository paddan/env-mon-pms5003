# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Project

`no_std` ESP32-C3 firmware (Rust, RISC-V `riscv32imc-unknown-none-elf`) that reads a PMS5003 particulate sensor over UART1 and a BME280 over I2C, and renders an air-quality dashboard on a 2.8" ILI9341 SPI TFT. See `README.md` for the full wiring diagram and EU-AQI / EN 16798-1 colour bands the firmware mirrors on screen — those tables are the source of truth, do not invent thresholds.

All on-screen labels are in **Swedish** (see `air_quality::level_text_sv`). Keep that locale when editing display strings.

## Toolchain

Pinned via `rust-toolchain.toml` to `channel = "esp"`, installed by espup. ESP32-C3 is RISC-V (`riscv32imc-unknown-none-elf`), so stable Rust + that target would in principle suffice — but this project uses the `esp` channel that espup installs and assumes `rust-src` is available (`build-std = ["core"]` is set in `.cargo/config.toml`, which requires it). Install once with:

```bash
cargo +stable install espup --locked && espup install
cargo +stable install espflash --locked
```

`upload.sh` sources `~/export-esp.sh` automatically; for ad-hoc `cargo` invocations source it first or they will fail to find the `esp` toolchain.

## Common commands

- **Build**: `cargo build` (debug) or `cargo build --release`.
- **Flash + monitor**: `./upload.sh` — auto-detects the USB serial port (override with `PORT=/dev/cu.usbmodemXXX ./upload.sh`), builds release, and runs `espflash flash --monitor`.
- **Alternative**: `.cargo/config.toml` sets the default target to RISC-V and configures `runner = "espflash flash --monitor"`, so plain `cargo run [--release]` also flashes + opens a monitor (espflash picks the port itself). Use `upload.sh` when you need its port-detection fallbacks; `cargo run` is fine otherwise.
- **Tests**: `pm_rolling.rs` has a `#[cfg(test)]` module, but `cargo test` has nowhere to run it — the default target in `.cargo/config.toml` is RISC-V, the bin has `test = false` in `Cargo.toml`, and the test code depends on `esp_hal::time` which does not build for host. Treat those tests as executable specification of the ring-buffer gap handling; do not assume `cargo test` works out of the box.

`build.rs` injects `-Tlinkall.x`; do not remove it.

## Architecture

Single binary (`src/main.rs`) running a cooperative super-loop on bare metal. There is no RTOS / async runtime — timing is driven by polling `Instant::now()` against the constants at the top of `main.rs` (`BME_MEASURE_INTERVAL`, `DISPLAY_REFRESH_INTERVAL`, `DISPLAY_FORCE_REFRESH_INTERVAL`, `PMS_STALE_TIMEOUT`). Adjust cadence there, not inside individual modules.

Module responsibilities:

- `pms5003.rs` — frame parser + command helpers (wake / active-mode) for the PMS5003 UART protocol.
- `pm_rolling.rs` — 1440-bucket (24 h) rolling average of PM1/PM2.5/PM10. Buckets are minute-aligned via `Instant`; gap handling (`missed_bucket_count`, `evict_oldest`) is non-obvious and is what the in-file tests pin down. Read those tests before touching the ring logic.
- `bme280.rs` — probes both `0x76` and `0x77`, accepts only chip ID `0x60` (real BME280, not BMP280).
- `air_quality.rs` — EU AQI band classification + Swedish labels + the PM10→PM2.5-equivalent mapping used to drive the gauge needle when PM10 is the worse pollutant.
- `display.rs` + `display/{gauge,layout,text}.rs` — `DisplayCache`-based partial redraws on an ILI9341 via `mipidsi`. `render_tft` only repaints fields whose values changed since the last frame; a periodic full refresh (`DISPLAY_FORCE_REFRESH_INTERVAL`) reseats the cache to recover from corruption without a full screen clear on every tick. Geometry constants and per-field clear widths live in `display/layout.rs` — change them there, not inline at draw sites.
- `logger.rs` — `log` implementation over `esp_println`. Only emits when the USB Serial/JTAG endpoint has a listening host (polls the `EP1_CONF` MMIO register's `SERIAL_IN_EP_DATA_FREE` bit) — without that check, writes block when no USB cable is attached. Keep the gate if you refactor this file.

Pin map is declared once at the top of `main()` in `main.rs`; the README wiring table must stay in sync with those assignments.

## Conventions

- `panic_halt` is the panic strategy — there is no unwinding or backtrace. Prefer `expect("…")` with a message describing the hardware-init step that failed (matches existing style in `main.rs`).
- Heap-free: use `heapless::String` / fixed arrays. Do not introduce `alloc`.
- Display colour constants are `Rgb565` literals (5/6/5 bit components, not 0–255). When adding a colour, follow the existing `DisplayColor::new(r5, g6, b5)` pattern in `display.rs`.
