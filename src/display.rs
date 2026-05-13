use colored::Colorize;
use tabled::{settings::Style, Table, Tabled};

use crate::platform::{ConnectionState, PortInfo};
use crate::services;

#[derive(Tabled)]
struct Row {
    #[tabled(rename = "PORT")]
    port: String,
    #[tabled(rename = "PROTO")]
    proto: String,
    #[tabled(rename = "STATE")]
    state: String,
    #[tabled(rename = "PID")]
    pid: String,
    #[tabled(rename = "PROCESS")]
    process: String,
    #[tabled(rename = "SERVICE")]
    service: String,
}

pub fn render_table(ports: &[PortInfo], no_color: bool) {
    if ports.is_empty() {
        println!("No ports found.");
        return;
    }

    let rows: Vec<Row> = ports
        .iter()
        .map(|p| {
            let state_str = p.state.to_string();
            let state_display = if no_color {
                state_str.clone()
            } else {
                match &p.state {
                    ConnectionState::Listen => state_str.green().to_string(),
                    ConnectionState::Established => state_str.yellow().to_string(),
                    _ => state_str.bright_black().to_string(),
                }
            };
            Row {
                port: p.port.to_string(),
                proto: p.protocol.to_string(),
                state: state_display,
                pid: p.pid.map(|id| id.to_string()).unwrap_or_else(|| "—".into()),
                process: p.process_name.clone().unwrap_or_else(|| "unknown".into()),
                service: services::lookup(p.port).unwrap_or("—").to_string(),
            }
        })
        .collect();

    let table = Table::new(rows).with(Style::sharp()).to_string();
    println!("{table}");

    let has_missing_pid = ports.iter().any(|p| p.pid.is_none());
    if has_missing_pid {
        let note = "Some PIDs hidden — run with sudo for full results";
        if no_color {
            eprintln!("\n{note}");
        } else {
            eprintln!("\n{}", note.yellow());
        }
    }
}

pub fn render_json(ports: &[PortInfo]) {
    match serde_json::to_string_pretty(ports) {
        Ok(json) => println!("{json}"),
        Err(e) => eprintln!("JSON serialization error: {e}"),
    }
}

pub fn render_single(info: Option<&PortInfo>, port: u16, no_color: bool) {
    let width: usize = 50;
    let top = format!(
        "┌─ portwatch: {port} {}",
        "─".repeat(width.saturating_sub(16 + port.to_string().len()))
    );
    let bot = format!("└{}", "─".repeat(width));

    println!("{top}");

    if let Some(p) = info {
        let svc = services::lookup(p.port).unwrap_or("—");
        let state_str = p.state.to_string();
        let state_colored = if no_color {
            state_str.clone()
        } else {
            match &p.state {
                ConnectionState::Listen => state_str.green().to_string(),
                ConnectionState::Established => state_str.yellow().to_string(),
                _ => state_str.bright_black().to_string(),
            }
        };

        let pid_str = p.pid.map(|id| id.to_string()).unwrap_or_else(|| "—".into());
        let proc_str = p.process_name.clone().unwrap_or_else(|| "unknown".into());
        let path_str = p
            .process_path
            .as_deref()
            .map(|path| format!("  ({path})"))
            .unwrap_or_default();

        println!("│ {:<10} {state_colored}", "Status");
        println!("│ {:<10} {}", "Protocol", p.protocol);
        println!("│ {:<10} {pid_str}", "PID");
        println!("│ {:<10} {proc_str}{path_str}", "Process");
        println!("│ {:<10} {svc}", "Service");

        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default();
        let secs = now.as_secs();
        let h = (secs % 86400) / 3600;
        let m = (secs % 3600) / 60;
        let s = secs % 60;
        println!("│ {:<10} {h:02}:{m:02}:{s:02}", "Updated");
    } else {
        let msg = format!("● No process listening on port {port}");
        if no_color {
            println!("│ {msg}");
        } else {
            println!("│ {}", msg.red());
        }
    }

    println!("{bot}");
}
