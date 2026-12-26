//! Poll Wi-Fi, DHCP and the MQTT connection without waiting for network I/O.
extern crate alloc;

use self::alloc::vec;
use env_mon_pms5003::{
    mqtt::{Publisher, MAX_PACKET},
    mqtt_payload::Snapshot,
};
use esp_hal::{peripherals::WIFI, rng::Rng, time::Instant};
use esp_radio::wifi::{self, ClientConfig, ModeConfig, WifiController, WifiDevice};
use smoltcp::{
    iface::{Config, Interface, SocketHandle, SocketSet},
    socket::{dhcpv4, tcp},
    time::{Duration, Instant as NetTime},
    wire::{EthernetAddress, IpCidr, Ipv4Address},
};

const RETRY_MS: u64 = 10_000;
const IO_TIMEOUT_MS: u64 = 20_000;

pub struct Network<'a> {
    controller: WifiController<'a>,
    device: WifiDevice<'a>,
    iface: Interface,
    sockets: SocketSet<'static>,
    dhcp: SocketHandle,
    tcp: SocketHandle,
    broker: (Ipv4Address, u16),
    publisher: Publisher,
    linked: bool,
    wifi_retry: u64,
    tcp_retry: u64,
    deadline: u64,
}

impl<'a> Network<'a> {
    pub fn new(radio: &'a esp_radio::Controller<'a>, peripheral: WIFI<'a>) -> Option<Self> {
        let [a, b, c, d] = env!("MQTT_IP")
            .parse::<core::net::Ipv4Addr>()
            .ok()?
            .octets();
        let port = option_env!("MQTT_PORT").unwrap_or("1883").parse().ok()?;
        if port == 0
            || (option_env!("MQTT_PASSWORD").is_some() && option_env!("MQTT_USER").is_none())
        {
            return None;
        }
        let (mut controller, interfaces) = wifi::new(radio, peripheral, Default::default()).ok()?;
        let client = ClientConfig::default()
            .with_ssid(env!("WIFI_SSID").try_into().ok()?)
            .with_password(env!("WIFI_PASSWORD").try_into().ok()?);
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
            broker: (Ipv4Address::new(a, b, c, d), port),
            publisher: Publisher::new(mac),
            linked: false,
            wifi_retry: 0,
            tcp_retry: 0,
            deadline: 0,
        })
    }

    fn clear_address(&mut self) {
        self.sockets.get_mut::<tcp::Socket>(self.tcp).abort();
        self.iface.update_ip_addrs(|ips| ips.clear());
        self.iface.routes_mut().remove_default_ipv4_route();
        self.tcp_retry = 0;
    }

    pub fn poll(&mut self, snapshot: Snapshot<'_>) {
        let now = Instant::now().duration_since_epoch().as_millis();
        if !self.controller.is_connected().unwrap_or(false) {
            if self.linked {
                self.linked = false;
                self.clear_address();
                self.sockets.get_mut::<dhcpv4::Socket>(self.dhcp).reset();
                log::warn!("Wi-Fi disconnected");
            }
            if now >= self.wifi_retry && self.controller.is_started().unwrap_or(false) {
                self.wifi_retry = now + RETRY_MS;
                let _ = self.controller.connect();
            }
            return;
        }
        self.linked = true;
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
        if !self.iface.ip_addrs().is_empty() && !self.poll_mqtt(now, snapshot) {
            self.sockets.get_mut::<tcp::Socket>(self.tcp).abort();
            self.tcp_retry = now + RETRY_MS;
            log::warn!("MQTT connection failed, retrying in 10 s");
        }
    }

    fn poll_mqtt(&mut self, now: u64, snapshot: Snapshot<'_>) -> bool {
        let socket = self.sockets.get_mut::<tcp::Socket>(self.tcp);
        match socket.state() {
            tcp::State::Closed => {
                if now < self.tcp_retry {
                    return true;
                }
                self.tcp_retry = now + RETRY_MS;
                self.deadline = now + IO_TIMEOUT_MS;
                self.publisher.reset();
                let port = 49152 + (Rng::new().random() % 16384) as u16;
                return socket
                    .connect(self.iface.context(), self.broker, port)
                    .is_ok();
            }
            tcp::State::SynSent => return now < self.deadline,
            tcp::State::Established => {}
            _ => return false,
        }
        if now >= self.deadline {
            return false;
        }
        if socket.can_recv() {
            let mut buf = [0; 4];
            let Ok(n) = socket.recv_slice(&mut buf) else {
                return false;
            };
            if !self.publisher.receive(&buf[..n]) {
                return false;
            }
        }
        if socket.send_capacity() - socket.send_queue() >= MAX_PACKET {
            match self.publisher.next(
                now,
                snapshot,
                option_env!("MQTT_USER"),
                option_env!("MQTT_PASSWORD"),
            ) {
                Ok(Some(packet)) => {
                    if socket.send_slice(&packet) != Ok(packet.len()) {
                        return false;
                    }
                    self.deadline = now + IO_TIMEOUT_MS;
                }
                Ok(None) => {}
                Err(_) => return false,
            }
        }
        true
    }
}
