#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cargo fetch --locked --manifest-path wifi/Cargo.toml --target riscv32imc-unknown-none-elf
