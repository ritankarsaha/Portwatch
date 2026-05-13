use anyhow::Result;
use crossterm::{
    cursor,
    event::{self, Event, KeyCode, KeyEvent, KeyModifiers},
    terminal::{self, ClearType},
    ExecutableCommand, QueueableCommand,
};
use std::io::{self, Write as IoWrite};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use crate::display;
use crate::platform::Platform;

pub struct WatchArgs {
    pub port: u16,
    pub interval_ms: u64,
    pub json: bool,
    pub no_color: bool,
}

pub fn run(platform: &dyn Platform, args: WatchArgs) -> Result<()> {
    if args.json {
        return run_json(platform, &args);
    }
    run_tui(platform, &args)
}

fn run_json(platform: &dyn Platform, args: &WatchArgs) -> Result<()> {
    let stop = Arc::new(AtomicBool::new(false));
    signal_hook::flag::register(signal_hook::consts::SIGINT, Arc::clone(&stop))?;
    signal_hook::flag::register(signal_hook::consts::SIGTERM, Arc::clone(&stop))?;

    while !stop.load(Ordering::Relaxed) {
        let info = platform.get_port(args.port)?;
        let val = match &info {
            Some(p) => serde_json::to_value(p)?,
            None => serde_json::Value::Null,
        };
        println!("{}", serde_json::to_string(&val)?);

        let deadline = std::time::Instant::now() + Duration::from_millis(args.interval_ms);
        while std::time::Instant::now() < deadline {
            if stop.load(Ordering::Relaxed) {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }
    Ok(())
}

fn run_tui(platform: &dyn Platform, args: &WatchArgs) -> Result<()> {
    let mut stdout = io::stdout();
    terminal::enable_raw_mode()?;
    stdout.execute(terminal::EnterAlternateScreen)?;
    stdout.execute(cursor::Hide)?;

    let result = tui_loop(platform, args, &mut stdout);

    stdout.execute(cursor::Show)?;
    stdout.execute(terminal::LeaveAlternateScreen)?;
    terminal::disable_raw_mode()?;

    result
}

fn tui_loop(platform: &dyn Platform, args: &WatchArgs, stdout: &mut impl IoWrite) -> Result<()> {
    loop {
        let info = platform.get_port(args.port).ok().flatten();

        stdout.queue(terminal::Clear(ClearType::All))?;
        stdout.queue(cursor::MoveTo(0, 0))?;
        stdout.flush()?;

        display::render_single(info.as_ref(), args.port, args.no_color);

        let deadline = std::time::Instant::now() + Duration::from_millis(args.interval_ms);
        loop {
            let remaining = deadline.saturating_duration_since(std::time::Instant::now());
            if remaining.is_zero() {
                break;
            }
            if event::poll(remaining.min(Duration::from_millis(50)))? {
                if let Event::Key(KeyEvent {
                    code, modifiers, ..
                }) = event::read()?
                {
                    match code {
                        KeyCode::Char('q') | KeyCode::Esc => return Ok(()),
                        KeyCode::Char('c') if modifiers.contains(KeyModifiers::CONTROL) => {
                            return Ok(());
                        }
                        _ => {}
                    }
                }
            }
        }
    }
}
