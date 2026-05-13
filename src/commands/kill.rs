use anyhow::Result;

use crate::error::PortwatchError;
use crate::platform::{KillSignal, Platform};

pub struct KillArgs {
    pub port: u16,
    pub force: bool,
    pub yes: bool,
    pub json: bool,
}

pub fn run(platform: &dyn Platform, args: KillArgs) -> Result<()> {
    let info = platform
        .get_port(args.port)?
        .ok_or(PortwatchError::NoListener(args.port))?;

    let proc_name = info
        .process_name
        .clone()
        .unwrap_or_else(|| "unknown".into());
    let pid = info.pid.ok_or(PortwatchError::PermissionDenied)?;

    if !args.yes {
        eprint!(
            "Kill process \"{}\" (PID {}) on port {}? [y/N] ",
            proc_name, pid, args.port
        );
        let mut line = String::new();
        std::io::stdin().read_line(&mut line)?;
        if !matches!(line.trim().to_lowercase().as_str(), "y" | "yes") {
            println!("Aborted.");
            return Ok(());
        }
    }

    let signal = if args.force {
        KillSignal::Kill
    } else {
        KillSignal::Term
    };
    let sig_name = if args.force { "SIGKILL" } else { "SIGTERM" };

    let result = platform.kill_port(args.port, signal)?;

    if args.json {
        let val = serde_json::json!({
            "pid": result.pid,
            "process": result.process_name,
            "port": args.port,
            "signal": sig_name,
            "success": result.success,
        });
        println!("{}", serde_json::to_string_pretty(&val)?);
        return Ok(());
    }

    if result.success {
        println!(
            "✓ Sent {} to {} (PID {}) — checking port {}...",
            sig_name, result.process_name, result.pid, args.port
        );

        // Check if port was re-bound within 500ms
        std::thread::sleep(std::time::Duration::from_millis(500));
        if let Ok(Some(_)) = platform.get_port(args.port) {
            eprintln!(
                "⚠  Process killed but port {} was re-bound within 500ms",
                args.port
            );
        } else {
            println!("✓ port {} is now free", args.port);
        }
    } else {
        eprintln!(
            "✗ Failed to kill PID {}: operation failed (try with sudo)",
            result.pid
        );
    }

    Ok(())
}
