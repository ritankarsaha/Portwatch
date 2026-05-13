use anyhow::Result;
use clap::{Parser, Subcommand, ValueEnum};

mod commands;
mod display;
mod error;
mod platform;
mod services;

use platform::{CurrentPlatform, Platform};

#[derive(Parser)]
#[command(
    name = "portwatch",
    about = "Smart cross-platform port and process monitor",
    version
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// List all open ports
    List {
        #[arg(long, default_value = "all", value_enum)]
        protocol: ProtocolArg,

        #[arg(long, default_value = "all", value_enum)]
        state: StateArg,

        #[arg(long, help = "Output as JSON array")]
        json: bool,

        #[arg(long, help = "Disable colored output")]
        no_color: bool,

        #[arg(long, default_value = "port", value_enum)]
        sort: SortArg,
    },
    /// Live-refresh monitor for a port
    Watch {
        port: u16,

        #[arg(
            long,
            default_value_t = 1000,
            help = "Refresh interval in milliseconds"
        )]
        interval: u64,

        #[arg(long, help = "Stream JSON lines instead of TUI")]
        json: bool,

        #[arg(long, help = "Disable colored output")]
        no_color: bool,
    },
    /// Kill process holding a port
    Kill {
        port: u16,

        #[arg(long, help = "Use SIGKILL instead of SIGTERM")]
        force: bool,

        #[arg(long, help = "Skip confirmation prompt")]
        yes: bool,

        #[arg(long, help = "Output result as JSON")]
        json: bool,
    },
}

#[derive(Clone, ValueEnum)]
enum ProtocolArg {
    Tcp,
    Udp,
    All,
}

#[derive(Clone, ValueEnum)]
enum StateArg {
    Listen,
    Established,
    All,
}

#[derive(Clone, ValueEnum)]
enum SortArg {
    Port,
    Pid,
    Name,
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let platform = CurrentPlatform::new();
    run(cli, &platform)
}

fn run(cli: Cli, platform: &dyn Platform) -> Result<()> {
    match cli.command {
        Commands::List {
            protocol,
            state,
            json,
            no_color,
            sort,
        } => {
            let args = commands::list::ListArgs {
                protocol: match protocol {
                    ProtocolArg::Tcp => commands::list::ProtocolFilter::Tcp,
                    ProtocolArg::Udp => commands::list::ProtocolFilter::Udp,
                    ProtocolArg::All => commands::list::ProtocolFilter::All,
                },
                state: match state {
                    StateArg::Listen => commands::list::StateFilter::Listen,
                    StateArg::Established => commands::list::StateFilter::Established,
                    StateArg::All => commands::list::StateFilter::All,
                },
                json,
                no_color,
                sort: match sort {
                    SortArg::Port => commands::list::SortField::Port,
                    SortArg::Pid => commands::list::SortField::Pid,
                    SortArg::Name => commands::list::SortField::Name,
                },
            };
            commands::list::run(platform, args)?;
        }

        Commands::Watch {
            port,
            interval,
            json,
            no_color,
        } => {
            let args = commands::watch::WatchArgs {
                port,
                interval_ms: interval,
                json,
                no_color,
            };
            commands::watch::run(platform, args)?;
        }

        Commands::Kill {
            port,
            force,
            yes,
            json,
        } => {
            let args = commands::kill::KillArgs {
                port,
                force,
                yes,
                json,
            };
            commands::kill::run(platform, args)?;
        }
    }

    Ok(())
}
