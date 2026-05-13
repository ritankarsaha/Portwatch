use anyhow::{Context, Result};
use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use crate::error::PortwatchError;
use crate::platform::{ConnectionState, KillResult, KillSignal, Platform, PortInfo, Protocol};

pub struct LinuxPlatform;

impl LinuxPlatform {
    pub fn new() -> Self {
        LinuxPlatform
    }

    fn parse_hex_ip4(hex: &str) -> Result<IpAddr> {
        let n = u32::from_str_radix(hex, 16).with_context(|| format!("parsing hex IPv4: {hex}"))?;
        let bytes = n.to_le_bytes();
        Ok(IpAddr::V4(Ipv4Addr::new(
            bytes[0], bytes[1], bytes[2], bytes[3],
        )))
    }

    fn parse_hex_ip6(hex: &str) -> Result<IpAddr> {
        if hex.len() != 32 {
            anyhow::bail!("unexpected IPv6 hex length: {}", hex.len());
        }
        let mut segments = [0u8; 16];
        for i in 0..4 {
            let chunk = &hex[i * 8..(i + 1) * 8];
            let word = u32::from_str_radix(chunk, 16)
                .with_context(|| format!("parsing hex IPv6 word: {chunk}"))?;
            let bytes = word.to_le_bytes();
            segments[i * 4..(i + 1) * 4].copy_from_slice(&bytes);
        }
        Ok(IpAddr::V6(Ipv6Addr::from(segments)))
    }

    fn parse_hex_addr(addr: &str) -> Result<(IpAddr, u16)> {
        let parts: Vec<&str> = addr.split(':').collect();
        if parts.len() != 2 {
            anyhow::bail!("unexpected address format: {addr}");
        }
        let port = u16::from_str_radix(parts[1], 16)
            .with_context(|| format!("parsing port hex: {}", parts[1]))?;
        let ip = if parts[0].len() == 8 {
            Self::parse_hex_ip4(parts[0])?
        } else {
            Self::parse_hex_ip6(parts[0])?
        };
        Ok((ip, port))
    }

    fn hex_state_to_conn(state: &str) -> ConnectionState {
        match state {
            "0A" | "0a" => ConnectionState::Listen,
            "01" => ConnectionState::Established,
            "06" => ConnectionState::TimeWait,
            "08" => ConnectionState::CloseWait,
            other => ConnectionState::Other(format!("0x{other}")),
        }
    }

    fn build_inode_to_pid_map() -> HashMap<u64, u32> {
        let mut map = HashMap::new();
        let proc_dir = match std::fs::read_dir("/proc") {
            Ok(d) => d,
            Err(_) => return map,
        };
        for entry in proc_dir.flatten() {
            let name = entry.file_name();
            let name_str = name.to_string_lossy();
            let pid: u32 = match name_str.parse() {
                Ok(p) => p,
                Err(_) => continue,
            };
            let fd_path = format!("/proc/{pid}/fd");
            let fd_dir = match std::fs::read_dir(&fd_path) {
                Ok(d) => d,
                Err(_) => continue,
            };
            for fd_entry in fd_dir.flatten() {
                if let Ok(link) = std::fs::read_link(fd_entry.path()) {
                    let link_str = link.to_string_lossy();
                    if let Some(inode_str) = link_str
                        .strip_prefix("socket:[")
                        .and_then(|s| s.strip_suffix(']'))
                    {
                        if let Ok(inode) = inode_str.parse::<u64>() {
                            map.insert(inode, pid);
                        }
                    }
                }
            }
        }
        map
    }

    fn get_process_name(pid: u32) -> Option<String> {
        std::fs::read_to_string(format!("/proc/{pid}/comm"))
            .ok()
            .map(|s| s.trim().to_string())
    }

    fn get_process_path(pid: u32) -> Option<String> {
        std::fs::read_link(format!("/proc/{pid}/exe"))
            .ok()
            .map(|p| p.to_string_lossy().into_owned())
    }

    fn parse_proc_net_file(
        path: &str,
        protocol: Protocol,
        inode_map: &HashMap<u64, u32>,
    ) -> Vec<PortInfo> {
        let content = match std::fs::read_to_string(path) {
            Ok(c) => c,
            Err(_) => return vec![],
        };
        let mut ports = Vec::new();
        for line in content.lines().skip(1) {
            let fields: Vec<&str> = line.split_whitespace().collect();
            if fields.len() < 10 {
                continue;
            }
            let local = fields[1];
            let remote = fields[2];
            let state_hex = fields[3];
            let inode_str = fields[9];

            let (local_addr, local_port) = match Self::parse_hex_addr(local) {
                Ok(v) => v,
                Err(_) => continue,
            };
            let (remote_addr, remote_port) = match Self::parse_hex_addr(remote) {
                Ok(v) => v,
                Err(_) => continue,
            };
            let inode: u64 = match inode_str.parse() {
                Ok(v) => v,
                Err(_) => continue,
            };
            let state = Self::hex_state_to_conn(state_hex);
            let pid = inode_map.get(&inode).copied();
            let process_name = pid.and_then(Self::get_process_name);
            let process_path = pid.and_then(Self::get_process_path);

            let (rem_addr, rem_port) = if remote_port == 0 {
                (None, None)
            } else {
                (Some(remote_addr), Some(remote_port))
            };

            ports.push(PortInfo {
                port: local_port,
                protocol: protocol.clone(),
                state,
                pid,
                process_name,
                process_path,
                local_addr,
                remote_addr: rem_addr,
                remote_port: rem_port,
            });
        }
        ports
    }
}

impl Platform for LinuxPlatform {
    fn list_ports(&self) -> Result<Vec<PortInfo>> {
        let inode_map = Self::build_inode_to_pid_map();
        let mut ports = Vec::new();

        for (path, proto) in &[
            ("/proc/net/tcp", Protocol::Tcp),
            ("/proc/net/tcp6", Protocol::Tcp),
            ("/proc/net/udp", Protocol::Udp),
            ("/proc/net/udp6", Protocol::Udp),
        ] {
            ports.extend(Self::parse_proc_net_file(path, proto.clone(), &inode_map));
        }

        ports.sort_by_key(|p| p.port);
        Ok(ports)
    }

    fn get_port(&self, port: u16) -> Result<Option<PortInfo>> {
        let ports = self.list_ports()?;
        Ok(ports.into_iter().find(|p| p.port == port))
    }

    fn kill_port(&self, port: u16, signal: KillSignal) -> Result<KillResult> {
        let info = self
            .get_port(port)?
            .ok_or(PortwatchError::NoListener(port))?;

        let pid = info.pid.ok_or(PortwatchError::PermissionDenied)?;

        let sig = match signal {
            KillSignal::Term => libc::SIGTERM,
            KillSignal::Kill => libc::SIGKILL,
        };

        let ret = unsafe { libc::kill(pid as libc::pid_t, sig) };
        let success = ret == 0;

        if !success {
            let err = std::io::Error::last_os_error();
            return Err(PortwatchError::KillFailed {
                pid,
                reason: err.to_string(),
            }
            .into());
        }

        Ok(KillResult {
            pid,
            process_name: info.process_name.unwrap_or_else(|| "unknown".into()),
            success,
        })
    }
}
