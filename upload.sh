#!/usr/bin/env bash
set -euo pipefail

PORT="${1:-${PORT:-}}"
CHIP="esp32c6"
TARGET="riscv32imac-unknown-none-elf"
BIN="target/${TARGET}/release/env-mon-pms5003"

detect_serial_port() {
  local ports=()
  local os
  os="$(uname -s)"

  shopt -s nullglob
  case "$os" in
    Darwin)
      ports=(
        /dev/cu.usbmodem*
        /dev/cu.usbserial*
        /dev/cu.SLAB_USBtoUART*
        /dev/cu.wchusbserial*
      )
      ;;
    Linux)
      ports=(
        /dev/ttyACM*
        /dev/ttyUSB*
      )
      ;;
    *)
      shopt -u nullglob
      return 1
      ;;
  esac
  shopt -u nullglob

  if (( ${#ports[@]} == 0 )); then
    return 1
  fi

  if (( ${#ports[@]} == 1 )); then
    printf '%s\n' "${ports[0]}"
    return 0
  fi

  printf 'Multiple serial ports. Select one with ./upload.sh PORT: %s\n' "${ports[@]}" >&2
  return 1
}

if [[ -z "$PORT" ]]; then
  if ! PORT="$(detect_serial_port)"; then
    echo "Could not auto-detect USB serial port. Set PORT=/dev/..." >&2
    exit 1
  fi
  echo "Auto-detected USB serial port: $PORT"
fi

if [[ "${WIFI:-0}" == 1 ]]; then
  if [[ "${ANTENNA:-internal}" == external ]]; then
    cargo build --manifest-path wifi/Cargo.toml --release --locked --features external-antenna
  else
    cargo build --manifest-path wifi/Cargo.toml --release --locked
  fi
  BIN="wifi/$BIN"
else
  cargo build --release --locked
fi
espflash flash --monitor --chip "$CHIP" --port "$PORT" "$BIN"
