# Repository Guidelines

## Project Structure

This repository builds a single `no_std` Rust firmware binary for the Seeed XIAO ESP32C6 (default) and the ESP32-C3 Super Mini. The polling loop, pin assignments, and timing constants live in `src/main.rs`. Keep the wiring tables in `README.md` in sync with pin changes.

- `src/pms5003.rs` and `src/bme280.rs` handle UART and I2C sensor communication.
- `src/pm_rolling.rs` maintains 24-hour particulate averages. `src/air_quality.rs` maps readings to air quality levels.
- `src/display.rs` coordinates partial redraws. Keep geometry and field widths in `src/display/layout.rs`.
- The repository root contains the LCD reference photo and `PMS5003Case.step` enclosure model.

## Build and Development

Install the pinned `esp` toolchain with `espup install` and install the flasher with `cargo +stable install espflash --locked`. Run `source ~/export-esp.sh` before invoking Cargo directly.

- `cargo build` builds debug firmware for the XIAO ESP32C6. See `README.md` for the ESP32-C3 options.
- `cargo build --release` builds optimized firmware without flashing.
- `./upload.sh` builds release firmware with Wi-Fi (`WIFI=0` for the offline build), flashes the connected board, and opens the serial monitor. Override port detection with `PORT=/dev/cu.usbmodemXXX ./upload.sh`.

## Coding Style and Naming

Follow rustfmt defaults with four-space indentation. Use `snake_case` for modules and functions, `UpperCamelCase` for types, and `SCREAMING_SNAKE_CASE` for constants. Keep display labels in Swedish. Use the EU AQI and climate tables in `README.md` for threshold changes.

## Testing

Place Rust unit tests beside the implementation in a `#[cfg(test)]` module. Name tests for the condition and expected outcome, such as `exact_full_window_gap_keeps_newest_bucket`.

The binary disables Cargo tests, and the rolling-average tests depend on ESP timing types. Plain `cargo test` does not run them. Review those cases before changing bucket eviction. Build release firmware and verify affected behavior on hardware. For display changes, check partial redraws and recovery after sensor data goes stale.

## Commits and Pull Requests

Follow recent commits with a short imperative subject, such as `Avoid full screen clear on periodic refresh`. Describe the behavior change, link relevant issues, and report build and board checks separately. Include a display photo for visible changes and identify any untested hardware behavior.
