#!/usr/bin/env bash
set -euo pipefail

PORT="${1:-${PORT:-}}"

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

# BOARD=c3 or BOARD=c6 skips the detection.
if [[ -z "${BOARD:-}" ]]; then
  INFO="$(espflash board-info --port "$PORT")"
  case "$INFO" in
    *esp32c3*) BOARD=c3 ;;
    *esp32c6*) BOARD=c6 ;;
    *)
      echo "Could not detect the board. Set BOARD=c3 or BOARD=c6." >&2
      exit 1
      ;;
  esac
fi

case "$BOARD" in
  c3) TARGET="riscv32imc-unknown-none-elf" ;;
  c6) TARGET="riscv32imac-unknown-none-elf" ;;
  *)
    echo "Unknown BOARD=$BOARD. Use c3 or c6." >&2
    exit 1
    ;;
esac
CHIP="esp32$BOARD"
echo "Board: $CHIP"
FEATURES="$CHIP"
BIN="target/${TARGET}/release/env-mon-pms5003"
BUILD=(cargo build --release --locked --target "$TARGET" --no-default-features)

# WIFI=0 builds the offline firmware, which never connects to Home Assistant.
if [[ "${WIFI:-1}" == 1 ]]; then
  if [[ "${ANTENNA:-internal}" == external ]]; then
    if [[ "$BOARD" != c6 ]]; then
      echo "ANTENNA=external requires the XIAO ESP32C6." >&2
      exit 1
    fi
    FEATURES="$FEATURES,external-antenna"
  fi
  BUILD+=(--manifest-path wifi/Cargo.toml)
  BIN="wifi/$BIN"
  echo "Firmware: Wi-Fi"
else
  echo "Firmware: offline, without Wi-Fi"
fi
"${BUILD[@]}" --features "$FEATURES"
espflash flash --monitor --chip "$CHIP" --port "$PORT" "$BIN"
