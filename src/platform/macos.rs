use anyhow::Result;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::process::Command;
use std::str::FromStr;

use crate::error::PortwatchError;
use crate::platform::{ConnectionState, KillResult, KillSignal, Platform, PortInfo, Protocol};

pub struct MacosPlatform;

impl MacosPlatform {
    pub fn new() -> Self {
        MacosPlatform
    }

    fn get_process_path(pid: u32) -> Option<String> {
        let mut buf = vec![0u8; 4096];
        let ret = unsafe {
            libc::proc_pidpath(
                pid as libc::pid_t,
                buf.as_mut_ptr() as *mut libc::c_void,
                buf.len() as u32,
            )
        };
        if ret <= 0 {
            return None;
        }
        let s = std::str::from_utf8(&buf[..ret as usize]).ok()?;
        Some(s.trim_end_matches('\0').to_string())
    }

    fn parse_lsof_output(output: &str) -> Vec<PortInfo> {
        // Collect fd blocks. lsof outputs fields in this per-fd order:
        //   f<fd>  P<proto>  n<addr>  TST=<state>  TQR=...
        // State arrives after the address, so we buffer each block.
        struct FdBlock {
            pid: u32,
            name: Option<String>,
            proto: Option<Protocol>,
            net_addr: Option<String>,
            state: Option<ConnectionState>,
        }

        let mut ports = Vec::new();
        let mut cur_pid: Option<u32> = None;
        let mut cur_name: Option<String> = None;
        let mut pending: Option<FdBlock> = None;

        let flush = |pending: Option<FdBlock>, ports: &mut Vec<PortInfo>| {
            if let Some(b) = pending {
                let addr = match b.net_addr {
                    Some(a) => a,
                    None => return,
                };
                if addr == "*:*" {
                    return;
                }
                let proto = match b.proto {
                    Some(p) => p,
                    None => return,
                };
                let state = b.state.unwrap_or(ConnectionState::Other("UNKNOWN".into()));
                if let Some((local_addr, local_port, remote_addr, remote_port)) =
                    parse_network_addr(&addr)
                {
                    let process_path = Self::get_process_path(b.pid);
                    ports.push(PortInfo {
                        port: local_port,
                        protocol: proto,
                        state,
                        pid: Some(b.pid),
                        process_name: b.name,
                        process_path,
                        local_addr,
                        remote_addr,
                        remote_port,
                    });
                }
            }
        };

        for line in output.lines() {
            if line.is_empty() {
                continue;
            }
            let Some(field) = line.chars().next() else {
                continue;
            };
            let value = &line[field.len_utf8()..];
            match field {
                'p' => {
                    flush(pending.take(), &mut ports);
                    cur_pid = value.parse().ok();
                    cur_name = None;
                }
                'c' => {
                    cur_name = Some(value.to_string());
                }
                'f' => {
                    flush(pending.take(), &mut ports);
                    if let Some(pid) = cur_pid {
                        pending = Some(FdBlock {
                            pid,
                            name: cur_name.clone(),
                            proto: None,
                            net_addr: None,
                            state: None,
                        });
                    }
                }
                'P' => {
                    if let Some(b) = pending.as_mut() {
                        b.proto = match value.to_uppercase().as_str() {
                            "TCP" => Some(Protocol::Tcp),
                            "UDP" => Some(Protocol::Udp),
                            _ => None,
                        };
                    }
                }
                'n' => {
                    if let Some(b) = pending.as_mut() {
                        b.net_addr = Some(value.to_string());
                    }
                }
                'T' => {
                    if let Some(state_str) = value.strip_prefix("ST=") {
                        if let Some(b) = pending.as_mut() {
                            b.state = Some(match state_str.to_uppercase().as_str() {
                                "LISTEN" => ConnectionState::Listen,
                                "ESTABLISHED" => ConnectionState::Established,
                                "TIME_WAIT" => ConnectionState::TimeWait,
                                "CLOSE_WAIT" => ConnectionState::CloseWait,
                                other => ConnectionState::Other(other.to_string()),
                            });
                        }
                    }
                }
                _ => {}
            }
        }
        flush(pending.take(), &mut ports);
        ports
    }
}

fn parse_network_addr(addr: &str) -> Option<(IpAddr, u16, Option<IpAddr>, Option<u16>)> {
    // Format: local->remote  or  local
    let (local_str, remote_str) = if let Some(idx) = addr.find("->") {
        (&addr[..idx], Some(&addr[idx + 2..]))
    } else {
        (addr, None)
    };

    let (local_ip, local_port) = parse_addr_port(local_str)?;
    let (remote_ip, remote_port) = if let Some(r) = remote_str {
        let (ip, port) = parse_addr_port(r)?;
        (Some(ip), Some(port))
    } else {
        (None, None)
    };

    Some((local_ip, local_port, remote_ip, remote_port))
}

fn parse_addr_port(s: &str) -> Option<(IpAddr, u16)> {
    // Handle *:port
    if let Some(port_str) = s.strip_prefix("*:") {
        let port = port_str.parse().ok()?;
        return Some((IpAddr::V4(Ipv4Addr::UNSPECIFIED), port));
    }
    // Handle [::1]:port (IPv6)
    if s.starts_with('[') {
        if let Some(bracket_end) = s.find(']') {
            let ip_str = &s[1..bracket_end];
            let rest = &s[bracket_end + 1..];
            let port_str = rest.strip_prefix(':').unwrap_or(rest);
            let port = port_str.parse().ok()?;
            let ip = Ipv6Addr::from_str(ip_str).ok()?;
            return Some((IpAddr::V6(ip), port));
        }
        return None;
    }
    // Handle addr:port (IPv4 or hostname)
    if let Some(colon) = s.rfind(':') {
        let ip_str = &s[..colon];
        let port_str = &s[colon + 1..];
        let port = port_str.parse().ok()?;
        let ip = if ip_str == "*" || ip_str.is_empty() {
            IpAddr::V4(Ipv4Addr::UNSPECIFIED)
        } else if let Ok(ip4) = Ipv4Addr::from_str(ip_str) {
            IpAddr::V4(ip4)
        } else if let Ok(ip6) = Ipv6Addr::from_str(ip_str) {
            IpAddr::V6(ip6)
        } else {
            IpAddr::V4(Ipv4Addr::UNSPECIFIED)
        };
        return Some((ip, port));
    }
    None
}

impl Platform for MacosPlatform {
    fn list_ports(&self) -> Result<Vec<PortInfo>> {
        let output = Command::new("lsof")
            .args(["-i", "-n", "-P", "-F", "pPcsTfn"])
            .output()
            .map_err(|e| {
                if e.kind() == std::io::ErrorKind::NotFound {
                    anyhow::Error::from(PortwatchError::LsofNotFound)
                } else {
                    anyhow::Error::from(e).context("running lsof")
                }
            })?;

        let text = String::from_utf8_lossy(&output.stdout);
        let mut ports = Self::parse_lsof_output(&text);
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

        use nix::sys::signal::{kill, Signal};
        use nix::unistd::Pid;

        let sig = match signal {
            KillSignal::Term => Signal::SIGTERM,
            KillSignal::Kill => Signal::SIGKILL,
        };

        kill(Pid::from_raw(pid as i32), sig).map_err(|e| PortwatchError::KillFailed {
            pid,
            reason: e.to_string(),
        })?;

        Ok(KillResult {
            pid,
            process_name: info.process_name.unwrap_or_else(|| "unknown".into()),
            success: true,
        })
    }
}
