//! Wake-on-LAN. This computer tells the server its network cards (address,
//! prefix, MAC: `AgentMessage::Sources` `interfaces`), so the server can
//! wake it when it is off; and it sends the packets that wake another
//! computer on its own networks when the server asks
//! (`ServerToAgentMessage::Wake`).
//!
//! The server names MACs only: where the packets go is decided here (the
//! broadcast address of each of this computer's networks and
//! 255.255.255.255), so the server cannot make this computer send to
//! anything else. A few asks per minute at most.

use std::net::{Ipv4Addr, SocketAddr};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use common::NetInterface;
use tracing::{info, warn};

/// Cards found by the last `refresh`.
static KNOWN: Mutex<Vec<NetInterface>> = Mutex::new(Vec::new());
/// When packets were last sent (asks closer together are dropped).
static LAST_SENT: Mutex<Option<Instant>> = Mutex::new(None);
const MIN_INTERVAL: Duration = Duration::from_secs(2);
/// The ports Wake-on-LAN listeners use (the discard and echo ports).
const PORTS: [u16; 2] = [9, 7];
/// Each packet is sent this many times (UDP may drop one).
const REPEAT: usize = 3;

/// Names of virtual cards (containers, VMs): their MACs wake nothing here.
#[cfg(target_os = "linux")]
const VIRTUAL: [&str; 10] = ["docker", "br-", "veth", "virbr", "lxcbr", "lxdbr", "podman", "cni", "vmnet", "vboxnet"];

/// The cards found last (empty before the first `refresh`).
pub fn known_interfaces() -> Vec<NetInterface> {
    KNOWN.lock().unwrap().clone()
}

/// Looks up this computer's cards again: when a connection to a server starts.
pub async fn refresh() {
    let found = interfaces().await;
    *KNOWN.lock().unwrap() = found;
}

/// The physical cards with an IPv4 address, each with its MAC.
#[cfg(target_os = "linux")]
pub async fn interfaces() -> Vec<NetInterface> {
    let net = webrtc_util::vnet::net::Net::new(None);
    let mut out = Vec::new();
    for iface in net.get_interfaces().await {
        let name = iface.name().to_string();
        if name == "lo" || VIRTUAL.iter().any(|p| name.starts_with(p)) || name.contains('/') || name.contains("..") {
            continue;
        }
        let Some(mac) = std::fs::read_to_string(format!("/sys/class/net/{name}/address"))
            .ok()
            .and_then(|m| common::parse_mac(&m))
        else {
            continue;
        };
        for net in iface.addrs() {
            if let std::net::IpAddr::V4(v4) = net.addr() {
                if usable(v4) {
                    out.push(NetInterface { ip: v4.to_string(), prefix: net.prefix_len(), mac: common::format_mac(&mac) });
                }
            }
        }
    }
    tidy(out)
}

#[cfg(windows)]
pub async fn interfaces() -> Vec<NetInterface> {
    tokio::task::spawn_blocking(windows_interfaces).await.unwrap_or_default()
}

#[cfg(windows)]
fn windows_interfaces() -> Vec<NetInterface> {
    use windows::Win32::NetworkManagement::IpHelper::{
        GetAdaptersAddresses, GAA_FLAG_SKIP_ANYCAST, GAA_FLAG_SKIP_DNS_SERVER, GAA_FLAG_SKIP_MULTICAST, IF_TYPE_SOFTWARE_LOOPBACK,
        IF_TYPE_TUNNEL, IP_ADAPTER_ADDRESSES_LH,
    };
    use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
    use windows::Win32::Networking::WinSock::{AF_INET, SOCKADDR_IN};

    let flags = GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST | GAA_FLAG_SKIP_DNS_SERVER;
    let mut size: u32 = 16 * 1024;
    let mut buffer: Vec<u64> = Vec::new();
    // The list can grow between the two calls: a few tries.
    for _ in 0..3 {
        buffer = vec![0u64; (size as usize).div_ceil(8)];
        let first = buffer.as_mut_ptr() as *mut IP_ADAPTER_ADDRESSES_LH;
        // SAFETY: `buffer` holds `size` bytes, 8-byte aligned, for the list.
        let result = unsafe { GetAdaptersAddresses(AF_INET.0 as u32, flags, None, Some(first), &mut size) };
        match result {
            0 => break,
            // ERROR_BUFFER_OVERFLOW: `size` now says how much is needed.
            111 => continue,
            other => {
                warn!("Wake-on-LAN: the network cards could not be listed (error {})", other);
                return Vec::new();
            }
        }
    }
    let mut out = Vec::new();
    let mut adapter = buffer.as_ptr() as *const IP_ADAPTER_ADDRESSES_LH;
    // SAFETY: a list GetAdaptersAddresses wrote into `buffer`, which lives
    // until the end of this function; each `Next` is null or in it.
    unsafe {
        while let Some(a) = adapter.as_ref() {
            adapter = a.Next;
            if a.IfType == IF_TYPE_SOFTWARE_LOOPBACK || a.IfType == IF_TYPE_TUNNEL || a.OperStatus != IfOperStatusUp {
                continue;
            }
            if a.PhysicalAddressLength != 6 {
                continue;
            }
            let mut raw = [0u8; 6];
            raw.copy_from_slice(&a.PhysicalAddress[..6]);
            let Some(mac) = common::parse_mac(&common::format_mac(&raw)) else { continue };
            let mut unicast = a.FirstUnicastAddress;
            while let Some(u) = unicast.as_ref() {
                unicast = u.Next;
                let sockaddr = u.Address.lpSockaddr;
                if sockaddr.is_null() || (*sockaddr).sa_family != AF_INET {
                    continue;
                }
                let v4 = &*(sockaddr as *const SOCKADDR_IN);
                let ip = Ipv4Addr::from(u32::from_be(v4.sin_addr.S_un.S_addr));
                if usable(ip) {
                    out.push(NetInterface { ip: ip.to_string(), prefix: u.OnLinkPrefixLength, mac: common::format_mac(&mac) });
                }
            }
        }
    }
    tidy(out)
}

/// macOS: getifaddrs gives each card's MAC (its AF_LINK entry) and its IPv4
/// addresses; tunnels, Apple's peer-to-peer links and VM bridges are left out.
#[cfg(target_os = "macos")]
pub async fn interfaces() -> Vec<NetInterface> {
    tokio::task::spawn_blocking(macos_interfaces).await.unwrap_or_default()
}

#[cfg(target_os = "macos")]
fn macos_interfaces() -> Vec<NetInterface> {
    use std::collections::HashMap;
    const SKIP: [&str; 10] = ["lo", "utun", "awdl", "llw", "bridge", "ap", "gif", "stf", "anpi", "vmnet"];
    let mut macs: HashMap<String, [u8; 6]> = HashMap::new();
    let mut ips: Vec<(String, Ipv4Addr, u8)> = Vec::new();
    let mut list: *mut libc::ifaddrs = std::ptr::null_mut();
    // SAFETY: getifaddrs fills `list`, freed below; every entry is read
    // while the list lives.
    unsafe {
        if libc::getifaddrs(&mut list) != 0 {
            warn!("Wake-on-LAN: the network cards could not be listed");
            return Vec::new();
        }
        let mut cur = list;
        while let Some(ifa) = cur.as_ref() {
            cur = ifa.ifa_next;
            if ifa.ifa_addr.is_null() || ifa.ifa_name.is_null() {
                continue;
            }
            let name = std::ffi::CStr::from_ptr(ifa.ifa_name).to_string_lossy().into_owned();
            if SKIP.iter().any(|p| name.starts_with(p)) || ifa.ifa_flags & libc::IFF_UP as u32 == 0 {
                continue;
            }
            match (*ifa.ifa_addr).sa_family as i32 {
                libc::AF_LINK => {
                    let dl = &*(ifa.ifa_addr as *const libc::sockaddr_dl);
                    if dl.sdl_alen == 6 {
                        let start = dl.sdl_nlen as usize;
                        let data = std::slice::from_raw_parts(dl.sdl_data.as_ptr() as *const u8, start + 6);
                        let mut mac = [0u8; 6];
                        mac.copy_from_slice(&data[start..start + 6]);
                        macs.insert(name, mac);
                    }
                }
                libc::AF_INET => {
                    let addr = &*(ifa.ifa_addr as *const libc::sockaddr_in);
                    let ip = Ipv4Addr::from(u32::from_be(addr.sin_addr.s_addr));
                    let prefix = if ifa.ifa_netmask.is_null() {
                        24
                    } else {
                        let mask = &*(ifa.ifa_netmask as *const libc::sockaddr_in);
                        u32::from_be(mask.sin_addr.s_addr).count_ones() as u8
                    };
                    ips.push((name, ip, prefix));
                }
                _ => {}
            }
        }
        libc::freeifaddrs(list);
    }
    let out = ips
        .into_iter()
        .filter(|(_, ip, _)| usable(*ip))
        .filter_map(|(name, ip, prefix)| {
            let mac = macs.get(&name)?;
            let mac = common::parse_mac(&common::format_mac(mac))?;
            Some(NetInterface { ip: ip.to_string(), prefix, mac: common::format_mac(&mac) })
        })
        .collect();
    tidy(out)
}

#[cfg(not(any(target_os = "linux", windows, target_os = "macos")))]
pub async fn interfaces() -> Vec<NetInterface> {
    Vec::new()
}

fn usable(ip: Ipv4Addr) -> bool {
    !ip.is_loopback() && !ip.is_link_local() && !ip.is_unspecified() && !ip.is_multicast()
}

/// MAC prefixes of virtual cards (Hyper-V, VMware, VirtualBox, Docker,
/// QEMU/KVM): waking them wakes nothing.
const VIRTUAL_OUIS: [[u8; 3]; 8] = [
    [0x00, 0x15, 0x5d],
    [0x00, 0x50, 0x56],
    [0x00, 0x0c, 0x29],
    [0x00, 0x05, 0x69],
    [0x08, 0x00, 0x27],
    [0x0a, 0x00, 0x27],
    [0x02, 0x42, 0xac],
    [0x52, 0x54, 0x00],
];

fn is_virtual_mac(mac: &str) -> bool {
    common::parse_mac(mac).is_some_and(|m| VIRTUAL_OUIS.iter().any(|oui| m[..3] == oui[..]))
}

fn tidy(mut cards: Vec<NetInterface>) -> Vec<NetInterface> {
    cards.retain(|c| !is_virtual_mac(&c.mac));
    cards.sort_by(|a, b| (&a.ip, &a.mac).cmp(&(&b.ip, &b.mac)));
    cards.dedup();
    cards.truncate(16);
    cards
}

/// Where the packets go: 255.255.255.255 and each network's broadcast address.
pub fn targets(cards: &[NetInterface]) -> Vec<Ipv4Addr> {
    let mut out = vec![Ipv4Addr::BROADCAST];
    for b in cards.iter().filter_map(NetInterface::broadcast) {
        if !out.contains(&b) {
            out.push(b);
        }
    }
    out
}

/// The MACs of an ask that are ones (at most `MAX_WAKE_MACS`).
pub fn macs_of(asked: &[String]) -> Vec<[u8; 6]> {
    let mut out: Vec<[u8; 6]> = Vec::new();
    for mac in asked.iter().filter_map(|m| common::parse_mac(m)) {
        if !out.contains(&mac) {
            out.push(mac);
        }
        if out.len() == common::ServerToAgentMessage::MAX_WAKE_MACS {
            break;
        }
    }
    out
}

/// The server asks to wake `macs` (another computer on these networks).
pub async fn wake(macs: Vec<String>, requester: Option<String>) {
    let macs = macs_of(&macs);
    if macs.is_empty() {
        return;
    }
    {
        let mut last = LAST_SENT.lock().unwrap();
        if last.is_some_and(|t| t.elapsed() < MIN_INTERVAL) {
            info!("Wake-on-LAN: asked again too soon; not sent");
            return;
        }
        *last = Some(Instant::now());
    }
    let mut cards = known_interfaces();
    if cards.is_empty() {
        cards = interfaces().await;
    }
    let targets = targets(&cards);
    let socket = match tokio::net::UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).await {
        Ok(s) => s,
        Err(e) => {
            warn!("Wake-on-LAN: no socket: {}", e);
            return;
        }
    };
    if let Err(e) = socket.set_broadcast(true) {
        warn!("Wake-on-LAN: broadcasts not allowed: {}", e);
        return;
    }
    let mut sent = 0usize;
    for round in 0..REPEAT {
        if round > 0 {
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        for mac in &macs {
            let packet = common::magic_packet(mac);
            for ip in &targets {
                for port in PORTS {
                    if socket.send_to(&packet, SocketAddr::from((*ip, port))).await.is_ok() {
                        sent += 1;
                    }
                }
            }
        }
    }
    let names: Vec<String> = macs.iter().map(common::format_mac).collect();
    info!(
        "Wake-on-LAN for {} asked by {}: {} packet(s) to {:?}",
        names.join(", "),
        requester.as_deref().unwrap_or("the server"),
        sent,
        targets
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packets_go_to_this_computers_networks_only() {
        let cards = vec![
            NetInterface { ip: "192.168.10.45".into(), prefix: 24, mac: "aa:bb:cc:dd:ee:f0".into() },
            NetInterface { ip: "192.168.10.46".into(), prefix: 24, mac: "aa:bb:cc:dd:ee:f1".into() },
            NetInterface { ip: "10.8.0.2".into(), prefix: 32, mac: "aa:bb:cc:dd:ee:f2".into() },
        ];
        assert_eq!(targets(&cards), vec![Ipv4Addr::BROADCAST, Ipv4Addr::new(192, 168, 10, 255)]);
        assert_eq!(targets(&[]), vec![Ipv4Addr::BROADCAST]);
    }

    #[test]
    fn virtual_cards_are_left_out() {
        let card = |ip: &str, mac: &str| NetInterface { ip: ip.into(), prefix: 24, mac: mac.into() };
        let kept = tidy(vec![card("172.19.224.1", "00:15:5d:08:5a:95"), card("192.168.10.45", "04:42:1a:30:9f:29"), card("192.168.122.1", "52:54:00:12:34:56")]);
        assert_eq!(kept, vec![card("192.168.10.45", "04:42:1a:30:9f:29")]);
    }

    #[test]
    fn only_real_macs_and_not_too_many() {
        let asked: Vec<String> = ["aa:bb:cc:dd:ee:f0", "AA-BB-CC-DD-EE-F0", "ff:ff:ff:ff:ff:ff", "nonsense"]
            .iter()
            .map(|s| s.to_string())
            .chain((0..20).map(|i| format!("02:00:00:00:00:{i:02x}")))
            .collect();
        let macs = macs_of(&asked);
        assert_eq!(macs.len(), common::ServerToAgentMessage::MAX_WAKE_MACS);
        assert_eq!(macs[0], [0xaa, 0xbb, 0xcc, 0xdd, 0xee, 0xf0]);
        assert!(!macs.contains(&[0xff; 6]));
    }

    #[cfg(target_os = "linux")]
    #[tokio::test]
    async fn this_computers_cards_have_macs() {
        // Whatever this machine has: each card found is a real one.
        for card in interfaces().await {
            assert!(common::parse_mac(&card.mac).is_some(), "{card:?}");
            assert!(card.ip.parse::<Ipv4Addr>().is_ok(), "{card:?}");
        }
    }
}
