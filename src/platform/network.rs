//! Backend de red: adaptadores activos, IP/puerta de enlace, tráfico y señal Wi-Fi.
//!
//! Un hilo propio muestrea IpHelper + WLAN API y publica `NetworkSnapshot`.

use std::collections::HashMap;
use std::ffi::c_void;
use std::net::Ipv4Addr;
use std::ptr;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use eframe::egui;
use windows::Win32::Foundation::{HANDLE, WIN32_ERROR};
use windows::Win32::NetworkManagement::IpHelper::{
    FreeMibTable, GAA_FLAG_INCLUDE_GATEWAYS, GAA_FLAG_SKIP_ANYCAST, GAA_FLAG_SKIP_DNS_SERVER,
    GAA_FLAG_SKIP_MULTICAST, GetAdaptersAddresses, GetIfTable2, IP_ADAPTER_ADDRESSES_LH,
    MIB_IF_TABLE2,
};
use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
use windows::Win32::NetworkManagement::WiFi::{
    WLAN_CONNECTION_ATTRIBUTES, WLAN_INTERFACE_INFO_LIST, WlanCloseHandle, WlanEnumInterfaces,
    WlanFreeMemory, WlanOpenHandle, WlanQueryInterface, wlan_interface_state_connected,
    wlan_intf_opcode_current_connection,
};
use windows::Win32::Networking::WinSock::{AF_INET, SOCKADDR, SOCKADDR_IN};
use windows::core::PWSTR;

use crate::state::{NetworkAdapter, NetworkKind, NetworkSnapshot};

#[derive(Debug, Clone, Copy)]
pub enum NetworkCommand {
    Refresh,
    SetPollInterval(Duration),
    Shutdown,
}

pub struct NetworkService {
    commands: Sender<NetworkCommand>,
    snapshots: Receiver<NetworkSnapshot>,
    thread: Option<JoinHandle<()>>,
}

impl NetworkService {
    pub fn spawn(ctx: egui::Context, poll_interval: Duration, paused: Arc<AtomicBool>) -> Self {
        let (command_tx, command_rx) = mpsc::channel();
        let (snapshot_tx, snapshot_rx) = mpsc::channel();
        let thread = thread::Builder::new()
            .name("traypop-network".to_owned())
            .spawn(move || network_worker(ctx, command_rx, snapshot_tx, poll_interval, paused))
            .ok();
        Self {
            commands: command_tx,
            snapshots: snapshot_rx,
            thread,
        }
    }

    pub fn send(&self, command: NetworkCommand) {
        let _ = self.commands.send(command);
    }

    pub fn latest_snapshot(&self) -> Option<NetworkSnapshot> {
        let mut latest = None;
        while let Ok(snapshot) = self.snapshots.try_recv() {
            latest = Some(snapshot);
        }
        latest
    }
}

impl Drop for NetworkService {
    fn drop(&mut self) {
        let _ = self.commands.send(NetworkCommand::Shutdown);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn network_worker(
    ctx: egui::Context,
    commands: Receiver<NetworkCommand>,
    snapshots: Sender<NetworkSnapshot>,
    mut poll_interval: Duration,
    paused: Arc<AtomicBool>,
) {
    let mut last_published: Option<NetworkSnapshot> = None;
    let mut prev_counters: HashMap<u32, (u64, u64, Instant)> = HashMap::new();
    let mut last_poll = Instant::now() - Duration::from_secs(60);

    loop {
        if paused.load(Ordering::Relaxed) {
            match commands.recv_timeout(Duration::from_millis(200)) {
                Ok(NetworkCommand::Shutdown) => break,
                Ok(NetworkCommand::SetPollInterval(interval)) => {
                    poll_interval = interval;
                    continue;
                }
                Ok(NetworkCommand::Refresh) | Err(RecvTimeoutError::Timeout) => continue,
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }

        let timeout = poll_interval.saturating_sub(last_poll.elapsed());
        let mut refresh = false;
        let mut exit = false;
        match commands.recv_timeout(timeout) {
            Ok(NetworkCommand::Shutdown) => exit = true,
            Ok(NetworkCommand::SetPollInterval(interval)) => poll_interval = interval,
            Ok(NetworkCommand::Refresh) => refresh = true,
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
        if exit {
            break;
        }
        while let Ok(cmd) = commands.try_recv() {
            match cmd {
                NetworkCommand::Shutdown => {
                    exit = true;
                    break;
                }
                NetworkCommand::SetPollInterval(interval) => poll_interval = interval,
                NetworkCommand::Refresh => refresh = true,
            }
        }
        if exit {
            break;
        }

        if refresh || last_poll.elapsed() >= poll_interval {
            let snapshot = sample_network(&mut prev_counters, Instant::now());
            if last_published.as_ref() != Some(&snapshot) {
                last_published = Some(snapshot.clone());
                if snapshots.send(snapshot).is_ok() {
                    ctx.request_repaint();
                }
            }
            last_poll = Instant::now();
        }
    }
}

// ---------------------------------------------------------------------------
// Muestreo
// ---------------------------------------------------------------------------

struct IpAdapter {
    if_index: u32,
    name: String,
    description: String,
    ipv4: Option<String>,
    gateway: Option<String>,
}

fn sample_network(
    prev_counters: &mut HashMap<u32, (u64, u64, Instant)>,
    now: Instant,
) -> NetworkSnapshot {
    let ip_adapters = match ipv4_adapters() {
        Ok(list) => list,
        Err(_) => return NetworkSnapshot::default(),
    };
    let mut by_index: HashMap<u32, IpAdapter> = ip_adapters
        .into_iter()
        .map(|adapter| (adapter.if_index, adapter))
        .collect();

    let Some(rows) = interface_rows() else {
        return NetworkSnapshot::default();
    };
    let wifi_signal = wifi_signal_quality();
    let mut adapters = Vec::new();
    let mut active_indices = Vec::new();

    for row in rows {
        if row.oper_up != IfOperStatusUp {
            continue;
        }
        if matches!(row.if_type, 24 | 131) {
            // loopback / tunnel
            continue;
        }
        let Some(ip) = by_index.remove(&row.if_index) else {
            continue;
        };
        let kind = adapter_kind(row.if_type, &row.description, &ip.description);
        let previous = prev_counters.get(&row.if_index).copied();
        let (download_bps, upload_bps) = previous
            .map(|(prev_in, prev_out, prev_time)| {
                rate_pair(
                    row.in_octets,
                    row.out_octets,
                    prev_in,
                    prev_out,
                    now.duration_since(prev_time),
                )
            })
            .unwrap_or((0, 0));
        prev_counters.insert(row.if_index, (row.in_octets, row.out_octets, now));

        let signal = if kind == NetworkKind::Wifi {
            wifi_signal
        } else {
            None
        };
        active_indices.push(row.if_index);
        adapters.push(NetworkAdapter {
            if_index: row.if_index,
            name: if ip.name.is_empty() {
                row.alias
            } else {
                ip.name
            },
            description: if ip.description.is_empty() {
                row.description
            } else {
                ip.description
            },
            kind,
            ipv4: ip.ipv4,
            gateway: ip.gateway,
            signal,
            download_bps,
            upload_bps,
            link_speed_mbps: row.receive_speed / 1_000_000,
        });
    }
    prev_counters.retain(|index, _| active_indices.contains(index));

    // Preferimos el adaptador con puerta de enlace; luego Ethernet/Wi-Fi sobre "Otro".
    adapters.sort_by_key(|a| {
        (
            a.gateway.is_none(),
            match a.kind {
                NetworkKind::Ethernet => 0,
                NetworkKind::Wifi => 1,
                NetworkKind::Other => 2,
            },
            a.if_index,
        )
    });
    let primary = adapters.first();
    NetworkSnapshot {
        available: !adapters.is_empty(),
        primary_kind: primary.map(|a| a.kind).unwrap_or_default(),
        primary_signal: primary.and_then(|a| a.signal),
        download_bps: adapters.iter().map(|a| a.download_bps).sum(),
        upload_bps: adapters.iter().map(|a| a.upload_bps).sum(),
        adapters,
    }
}

fn rate_pair(
    in_now: u64,
    out_now: u64,
    in_prev: u64,
    out_prev: u64,
    elapsed: Duration,
) -> (u64, u64) {
    let secs = elapsed.as_secs_f64();
    if secs <= 0.05 {
        return (0, 0);
    }
    let down = in_now.saturating_sub(in_prev) as f64 / secs;
    let up = out_now.saturating_sub(out_prev) as f64 / secs;
    (down as u64, up as u64)
}

fn adapter_kind(if_type: u32, description_a: &str, description_b: &str) -> NetworkKind {
    if if_type == 71 {
        return NetworkKind::Wifi;
    }
    let haystack = format!("{description_a} {description_b}").to_lowercase();
    if haystack.contains("wi-fi")
        || haystack.contains("wifi")
        || haystack.contains("wireless")
        || haystack.contains("wlan")
    {
        return NetworkKind::Wifi;
    }
    if if_type == 6
        || haystack.contains("ethernet")
        || haystack.contains("gbe")
        || haystack.contains("gigabit")
    {
        return NetworkKind::Ethernet;
    }
    NetworkKind::Other
}

struct IfRowView {
    if_index: u32,
    if_type: u32,
    description: String,
    alias: String,
    oper_up: windows::Win32::NetworkManagement::Ndis::IF_OPER_STATUS,
    in_octets: u64,
    out_octets: u64,
    receive_speed: u64,
}

fn interface_rows() -> Option<Vec<IfRowView>> {
    let mut table: *mut MIB_IF_TABLE2 = ptr::null_mut();
    // SAFETY: GetIfTable2 asigna la tabla; se libera con FreeMibTable.
    unsafe {
        let status = GetIfTable2(&mut table);
        if status != WIN32_ERROR(0) || table.is_null() {
            return None;
        }
        let count = (*table).NumEntries as usize;
        let rows = std::slice::from_raw_parts((*table).Table.as_ptr(), count);
        let out = rows
            .iter()
            .map(|row| IfRowView {
                if_index: row.InterfaceIndex,
                if_type: row.Type,
                description: wide_array_to_string(&row.Description),
                alias: wide_array_to_string(&row.Alias),
                oper_up: row.OperStatus,
                in_octets: row.InOctets,
                out_octets: row.OutOctets,
                receive_speed: row.ReceiveLinkSpeed,
            })
            .collect();
        FreeMibTable(table as *const c_void);
        Some(out)
    }
}

fn ipv4_adapters() -> Result<Vec<IpAdapter>, String> {
    let flags = GAA_FLAG_INCLUDE_GATEWAYS
        | GAA_FLAG_SKIP_ANYCAST
        | GAA_FLAG_SKIP_MULTICAST
        | GAA_FLAG_SKIP_DNS_SERVER;
    let mut size: u32 = 16 * 1024;
    let mut buffer: Vec<u64> = Vec::new();

    for _ in 0..4 {
        buffer = vec![0u64; (size as usize).div_ceil(8)];
        // SAFETY: buffer alineado a 8 bytes y con el tamaño indicado.
        let result = unsafe {
            GetAdaptersAddresses(
                AF_INET.0 as u32,
                flags,
                None,
                Some(buffer.as_mut_ptr().cast::<IP_ADAPTER_ADDRESSES_LH>()),
                &mut size,
            )
        };
        if result == 0 {
            break;
        }
        if result != 111 {
            // ERROR_BUFFER_OVERFLOW = 111
            return Err(format!("GetAdaptersAddresses falló ({result})"));
        }
    }

    let mut adapters = Vec::new();
    // SAFETY: recorrido de la lista enlazada devuelta por Windows dentro de `buffer`.
    unsafe {
        let mut current = buffer.as_ptr() as *const IP_ADAPTER_ADDRESSES_LH;
        while !current.is_null() {
            let adapter = &*current;
            if adapter.OperStatus == IfOperStatusUp {
                let ipv4 = first_unicast_ipv4(adapter.FirstUnicastAddress);
                let gateway = first_gateway_ipv4(adapter.FirstGatewayAddress);
                adapters.push(IpAdapter {
                    if_index: adapter.Anonymous1.Anonymous.IfIndex,
                    name: pwstr_to_string(adapter.FriendlyName),
                    description: pwstr_to_string(adapter.Description),
                    ipv4,
                    gateway,
                });
            }
            current = adapter.Next;
        }
    }
    Ok(adapters)
}

unsafe fn first_unicast_ipv4(
    mut current: *mut windows::Win32::NetworkManagement::IpHelper::IP_ADAPTER_UNICAST_ADDRESS_LH,
) -> Option<String> {
    let mut fallback = None;
    // SAFETY: lista enlazada válida mientras viva el buffer de GetAdaptersAddresses.
    while !current.is_null() {
        let node = unsafe { &*current };
        if let Some(ip) = unsafe { sockaddr_ipv4(node.Address.lpSockaddr) } {
            if !ip.starts_with("169.254.") {
                return Some(ip);
            }
            fallback.get_or_insert(ip);
        }
        current = node.Next;
    }
    fallback
}

unsafe fn first_gateway_ipv4(
    mut current: *mut windows::Win32::NetworkManagement::IpHelper::IP_ADAPTER_GATEWAY_ADDRESS_LH,
) -> Option<String> {
    // SAFETY: lista enlazada válida mientras viva el buffer de GetAdaptersAddresses.
    while !current.is_null() {
        let node = unsafe { &*current };
        if let Some(ip) = unsafe { sockaddr_ipv4(node.Address.lpSockaddr) } {
            return Some(ip);
        }
        current = node.Next;
    }
    None
}

unsafe fn sockaddr_ipv4(addr: *const SOCKADDR) -> Option<String> {
    if addr.is_null() {
        return None;
    }
    // SAFETY: `addr` apunta a una SOCKADDR válida; comprobamos la familia antes de convertir.
    unsafe {
        if (*addr).sa_family != AF_INET {
            return None;
        }
        let sin = &*(addr as *const SOCKADDR_IN);
        let octets = sin.sin_addr.S_un.S_addr.to_ne_bytes();
        Some(Ipv4Addr::new(octets[0], octets[1], octets[2], octets[3]).to_string())
    }
}

fn pwstr_to_string(ptr: PWSTR) -> String {
    if ptr.0.is_null() {
        return String::new();
    }
    // SAFETY: cadena terminada en NUL propiedad del buffer de GetAdaptersAddresses.
    unsafe {
        let mut len = 0usize;
        while *ptr.0.add(len) != 0 {
            len += 1;
        }
        String::from_utf16_lossy(std::slice::from_raw_parts(ptr.0, len))
    }
}

fn wide_array_to_string(buffer: &[u16]) -> String {
    let len = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
    String::from_utf16_lossy(&buffer[..len])
}

// ---------------------------------------------------------------------------
// WLAN API (señal Wi-Fi)
// ---------------------------------------------------------------------------

fn wifi_signal_quality() -> Option<u8> {
    // SAFETY: handle y buffers de WLAN liberados en la misma función.
    unsafe {
        let mut negotiated = 0u32;
        let mut handle = HANDLE::default();
        if WlanOpenHandle(2, None, &mut negotiated, &mut handle) != 0 {
            return None;
        }
        let mut list_ptr: *mut WLAN_INTERFACE_INFO_LIST = ptr::null_mut();
        let mut best: Option<u8> = None;
        if WlanEnumInterfaces(handle, None, &mut list_ptr) == 0 && !list_ptr.is_null() {
            let count = (*list_ptr).dwNumberOfItems as usize;
            let base = (*list_ptr).InterfaceInfo.as_ptr();
            for index in 0..count {
                let info = &*base.add(index);
                if info.isState != wlan_interface_state_connected {
                    continue;
                }
                let mut data_size = 0u32;
                let mut data: *mut c_void = ptr::null_mut();
                let status = WlanQueryInterface(
                    handle,
                    &info.InterfaceGuid,
                    wlan_intf_opcode_current_connection,
                    None,
                    &mut data_size,
                    &mut data,
                    None,
                );
                if status == 0 && !data.is_null() {
                    let connection = &*(data as *const WLAN_CONNECTION_ATTRIBUTES);
                    let quality = connection
                        .wlanAssociationAttributes
                        .wlanSignalQuality
                        .min(100) as u8;
                    best = Some(best.map_or(quality, |b| b.max(quality)));
                    WlanFreeMemory(data);
                }
            }
            WlanFreeMemory(list_ptr as *const c_void);
        }
        let _ = WlanCloseHandle(handle, None);
        best
    }
}
