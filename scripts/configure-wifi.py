#!/usr/bin/env python3
"""Store Wi-Fi and MQTT settings in the board's flash memory.

Usage: scripts/configure-wifi.py [PORT]
The settings survive firmware updates. Run again to change them.
The record format is defined in src/config.rs.
"""
import getpass
import glob
import ipaddress
import os
import shutil
import socket
import struct
import subprocess
import sys
import tempfile
import zlib

FLASH_OFFSET = "0x9000"
RECORD_SIZE = 1024


def ask(prompt, check, hidden=False, default=None):
    while True:
        value = (getpass.getpass if hidden else input)(prompt + ": ") or default or ""
        try:
            error = check(value)
        except ValueError as exc:
            error = str(exc)
        if not error:
            return value
        print(f"  {error}")


def size(low, high):
    def check(value):
        n = len(value.encode())
        return None if low <= n <= high else f"Ange {low}-{high} byte (nu {n})."
    return check


def address(value):
    ipaddress.IPv4Address(value)


def port_number(value):
    return None if value.isdigit() and 0 < int(value) < 65536 else "Ange 1-65535."


def monitor_name(value):
    if not value.strip() or any(c in '"\\' or not c.isprintable() for c in value):
        return 'Namnet får inte vara tomt eller innehålla " eller \\.'
    return size(1, 64)(value)


def field(text):
    data = text.encode()
    return struct.pack(">H", len(data)) + data


def mqtt_login(host, port, user, password):
    """Return the broker's reply code, or None if it cannot be reached."""
    flags = 2 | (0xC0 if user else 0)
    body = field("MQTT") + bytes([4, flags, 0, 30]) + field("envmon-configure")
    if user:
        body += field(user) + field(password)
    n = len(body)
    length = bytes([n]) if n < 128 else bytes([n & 127 | 128, n >> 7])
    try:
        with socket.create_connection((host, int(port)), timeout=5) as conn:
            conn.sendall(b"\x10" + length + body)
            reply = b""
            while len(reply) < 4:
                part = conn.recv(4 - len(reply))
                if not part:
                    return None
                reply += part
            conn.sendall(b"\xe0\x00")
            return reply[3] if reply[:2] == b"\x20\x02" else None
    except OSError:
        return None


def encode(fields):
    payload = b"".join(bytes([len(f.encode())]) + f.encode() for f in fields)
    record = b"EMC1" + struct.pack("<HI", len(payload), zlib.crc32(payload)) + payload
    return record.ljust(RECORD_SIZE, b"\xff")


def serial_port():
    if len(sys.argv) > 1:
        return sys.argv[1]
    patterns = ("cu.usbmodem*", "cu.usbserial*", "cu.SLAB_USBtoUART*",
                "cu.wchusbserial*", "ttyACM*", "ttyUSB*")
    ports = [p for pattern in patterns for p in glob.glob("/dev/" + pattern)]
    if len(ports) != 1:
        sys.exit(f"Ange serieporten som argument. Hittade: {', '.join(ports) or 'ingen'}")
    return ports[0]


def main():
    port = serial_port()
    if not shutil.which("espflash"):
        sys.exit("espflash hittades inte. Lägg till ~/.cargo/bin i PATH eller installera "
                 "enligt README.")
    print("Uppgifterna sparas först när alla frågor är besvarade.")
    print("Lösenorden visas inte när du skriver.")
    ssid = ask("Wi-Fi-namn (SSID, 2,4 GHz)", size(1, 32))
    wifi_password = ask("Wi-Fi-lösenord", size(8, 63), hidden=True)
    while True:
        broker = ask("MQTT-serverns IPv4-adress", address)
        broker_port = ask("MQTT-port [1883]", port_number, default="1883")
        user = ask("MQTT-användare (tomt = ingen inloggning)", size(0, 64))
        password = ask("MQTT-lösenord", size(0, 128), hidden=True) if user else ""
        code = mqtt_login(broker, broker_port, user, password)
        if code == 0:
            print("  MQTT-inloggningen fungerar.")
            break
        print("  MQTT-servern svarar inte." if code is None
              else f"  MQTT-servern nekade inloggningen (kod {code}).")
        if input("  Tryck Enter för att försöka igen, eller skriv s för att "
                 "spara ändå: ").strip().lower() == "s":
            break
    name = ask("Monitorns namn [Miljömonitor]", monitor_name, default="Miljömonitor")

    record = encode([ssid, wifi_password, broker, broker_port, user, password, name])
    # mkstemp creates the file readable only by the current user.
    handle, path = tempfile.mkstemp()
    try:
        with os.fdopen(handle, "wb") as file:
            file.write(record)
        command = ["espflash", "write-bin", "--port", port]
        result = subprocess.run([*command, FLASH_OFFSET, path]).returncode
    finally:
        os.remove(path)
    if result:
        sys.exit("Uppgifterna kunde inte sparas på kortet.")
    print("Klart. Uppgifterna är sparade på kortet.")


if __name__ == "__main__":
    try:
        main()
    except (KeyboardInterrupt, EOFError):
        sys.exit("\nAvbrutet. Inga nya uppgifter sparades på kortet.")
