//! Poll Wi-Fi, DHCP and the MQTT connection without waiting for network I/O.
extern crate alloc;

use self::alloc::vec;
use core::sync::atomic::{AtomicU16, Ordering};
use env_mon_pms5003::{
    config::NetworkConfig,
    mqtt::{Publisher, MAX_PACKET},
    mqtt_payload::Snapshot,
    net_status::{MqttState, NetStatus, WifiState},
};
use esp_hal::{peripherals::WIFI, rng::Rng, time::Instant};
use esp_radio::wifi::{
    self,
    event::{EventExt, StaDisconnected},
    ClientConfig, ModeConfig, ScanMethod, WifiController, WifiDevice,
};
use smoltcp::{
    iface::{Config, Interface, SocketHandle, SocketSet},
    socket::{dhcpv4, tcp},
    time::{Duration, Instant as NetTime},
    wire::{EthernetAddress, IpCidr, Ipv4Address},
};

const RETRY_MS: u64 = 10_000;
const IO_TIMEOUT_MS: u64 = 20_000;
const RSSI_MS: u64 = 5_000;

/// Reason (high byte) and signal strength of the latest disconnect event, or 0.
/// Written by the Wi-Fi task and consumed by `poll`.
static DISCONNECT: AtomicU16 = AtomicU16::new(0);

pub struct Network<'a> {
    controller: WifiController<'a>,
    device: WifiDevice<'a>,
    iface: Interface,
    sockets: SocketSet<'static>,
    dhcp: SocketHandle,
    tcp: SocketHandle,
    broker: (Ipv4Address, u16),
    publisher: Publisher<'a>,
    linked: bool,
    wifi_retry: u64,
    tcp_retry: u64,
    deadline: u64,
    connecting: bool,
    rssi_due: u64,
    status: NetStatus,
}

impl<'a> Network<'a> {
    pub fn new(
        radio: &'a esp_radio::Controller<'a>,
        peripheral: WIFI<'a>,
        settings: &NetworkConfig<'a>,
    ) -> Option<Self> {
        let (mut controller, interfaces) = wifi::new(radio, peripheral, Default::default()).ok()?;
        let client = ClientConfig::default()
            .with_ssid(settings.ssid.into())
            .with_password(settings.wifi_password.into())
            // Compare every access point with this name and use the strongest.
            .with_scan_method(ScanMethod::AllChannels);
        StaDisconnected::update_handler(|event| {
            let packed = u16::from_be_bytes([event.reason(), event.rssi() as u8]);
            DISCONNECT.store(packed, Ordering::Relaxed);
        });
        controller.set_config(&ModeConfig::Client(client)).ok()?;
        controller.start().ok()?;

        let mut device = interfaces.sta;
        let mac = device.mac_address();
        let mut config = Config::new(EthernetAddress(mac).into());
        config.random_seed = u64::from(Rng::new().random());
        let iface = Interface::new(config, &mut device, NetTime::from_millis(0));
        let mut sockets = SocketSet::new(vec![]);
        let dhcp = sockets.add(dhcpv4::Socket::new());
        let mut socket = tcp::Socket::new(
            tcp::SocketBuffer::new(vec![0; 512]),
            tcp::SocketBuffer::new(vec![0; 4096]),
        );
        socket.set_timeout(Some(Duration::from_millis(IO_TIMEOUT_MS)));
        let tcp = sockets.add(socket);
        Some(Self {
            controller,
            device,
            iface,
            sockets,
            dhcp,
            tcp,
            broker: (settings.broker, settings.port),
            publisher: Publisher::new(mac, settings.monitor_name, settings.login),
            linked: false,
            wifi_retry: 0,
            tcp_retry: 0,
            deadline: 0,
            connecting: false,
            rssi_due: 0,
            status: NetStatus::new(WifiState::Connecting),
        })
    }

    fn clear_address(&mut self) {
        self.sockets.get_mut::<tcp::Socket>(self.tcp).abort();
        self.iface.update_ip_addrs(|ips| ips.clear());
        self.iface.routes_mut().remove_default_ipv4_route();
        self.tcp_retry = 0;
        self.connecting = false;
        self.status.address = None;
        self.status.mqtt = MqttState::Waiting;
    }

    pub fn status(&self) -> NetStatus {
        self.status
    }

    pub fn poll(&mut self, snapshot: Snapshot<'_>) {
        let now = Instant::now().duration_since_epoch().as_millis();
        if !self.controller.is_connected().unwrap_or(false) {
            // The ESP32-C3 has no atomic swap. An event between these two calls is
            // lost, but the next failed attempt reports again.
            let [reason, rssi] = DISCONNECT.load(Ordering::Relaxed).to_be_bytes();
            if reason != 0 {
                DISCONNECT.store(0, Ordering::Relaxed);
                self.status.wifi = WifiState::Failed(reason);
                log::warn!("Wi-Fi not connected: reason {}, {} dBm", reason, rssi as i8);
            }
            if self.linked {
                self.linked = false;
                self.status.rssi = None;
                if reason == 0 {
                    self.status.wifi = WifiState::Connecting;
                }
                self.clear_address();
                self.sockets.get_mut::<dhcpv4::Socket>(self.dhcp).reset();
            }
            if now >= self.wifi_retry && self.controller.is_started().unwrap_or(false) {
                self.wifi_retry = now + RETRY_MS;
                let _ = self.controller.connect();
            }
            return;
        }
        if !self.linked {
            self.linked = true;
            self.rssi_due = 0;
            self.status.wifi = WifiState::Connected;
        }
        if now >= self.rssi_due {
            let first = self.rssi_due == 0;
            self.rssi_due = now + RSSI_MS;
            self.status.rssi = self.controller.rssi().ok().map(|v| v.clamp(-128, 0) as i8);
            if first {
                log::info!("Wi-Fi connected, signal {:?} dBm", self.status.rssi);
            }
        }
        self.iface.poll(
            NetTime::from_millis(now as i64),
            &mut self.device,
            &mut self.sockets,
        );
        match self.sockets.get_mut::<dhcpv4::Socket>(self.dhcp).poll() {
            Some(dhcpv4::Event::Configured(config)) => {
                let address = config.address;
                let router = config.router;
                if self.iface.ip_addrs().first() != Some(&IpCidr::Ipv4(address)) {
                    self.clear_address();
                    self.iface
                        .update_ip_addrs(|ips| ips.push(IpCidr::Ipv4(address)).unwrap());
                    self.status.address = Some(address.address());
                    log::info!("Wi-Fi address: {}", address);
                }
                self.iface.routes_mut().remove_default_ipv4_route();
                if let Some(router) = router {
                    let _ = self.iface.routes_mut().add_default_ipv4_route(router);
                }
            }
            Some(dhcpv4::Event::Deconfigured) => self.clear_address(),
            None => {}
        }
        if self.iface.ip_addrs().is_empty() {
            return;
        }
        match self.poll_mqtt(now, snapshot) {
            Ok(()) if self.publisher.accepted() => self.status.mqtt = MqttState::Connected,
            // Keep showing the last failure while retrying.
            Ok(()) if self.status.mqtt.failed() => {}
            Ok(()) => self.status.mqtt = MqttState::Connecting,
            Err(state) => {
                self.sockets.get_mut::<tcp::Socket>(self.tcp).abort();
                self.publisher.reset();
                self.connecting = false;
                self.tcp_retry = now + RETRY_MS;
                self.status.mqtt = state;
                log::warn!("MQTT connection failed: {:?}, retrying in 10 s", state);
            }
        }
    }

    fn poll_mqtt(&mut self, now: u64, snapshot: Snapshot<'_>) -> Result<(), MqttState> {
        let socket = self.sockets.get_mut::<tcp::Socket>(self.tcp);
        match socket.state() {
            tcp::State::Closed => {
                // A refused or reset connection closes the socket by itself.
                if self.connecting {
                    return Err(if self.publisher.accepted() {
                        MqttState::Lost
                    } else {
                        MqttState::NoReply
                    });
                }
                if now < self.tcp_retry {
                    return Ok(());
                }
                self.tcp_retry = now + RETRY_MS;
                self.deadline = now + IO_TIMEOUT_MS;
                self.publisher.reset();
                let port = 49152 + (Rng::new().random() % 16384) as u16;
                self.connecting = true;
                return socket
                    .connect(self.iface.context(), self.broker, port)
                    .map_err(|_| MqttState::NoReply);
            }
            tcp::State::SynSent if now < self.deadline => return Ok(()),
            tcp::State::SynSent => return Err(MqttState::NoReply),
            tcp::State::Established => {}
            // The broker may close right after refusing, so read its reply first.
            _ if socket.can_recv() => {}
            _ => return Err(MqttState::Lost),
        }
        if now >= self.deadline {
            return Err(MqttState::NoReply);
        }
        if socket.can_recv() {
            let mut buf = [0; 4];
            let Ok(n) = socket.recv_slice(&mut buf) else {
                return Err(MqttState::Lost);
            };
            if !self.publisher.receive(&buf[..n]) {
                return Err(self
                    .publisher
                    .refused()
                    .map_or(MqttState::Lost, MqttState::Refused));
            }
        }
        if socket.send_capacity() - socket.send_queue() >= MAX_PACKET {
            match self.publisher.next(now, snapshot) {
                Ok(Some(packet)) => {
                    if socket.send_slice(&packet) != Ok(packet.len()) {
                        return Err(MqttState::Lost);
                    }
                    self.deadline = now + IO_TIMEOUT_MS;
                }
                Ok(None) => {}
                Err(_) => return Err(MqttState::Lost),
            }
        }
        Ok(())
    }
}
