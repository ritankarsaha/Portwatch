use anyhow::Result;

use crate::display;
use crate::platform::{ConnectionState, Platform, PortInfo, Protocol};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProtocolFilter {
    Tcp,
    Udp,
    All,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StateFilter {
    Listen,
    Established,
    All,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SortField {
    Port,
    Pid,
    Name,
}

pub struct ListArgs {
    pub protocol: ProtocolFilter,
    pub state: StateFilter,
    pub json: bool,
    pub no_color: bool,
    pub sort: SortField,
}

pub fn run(platform: &dyn Platform, args: ListArgs) -> Result<()> {
    let mut ports = platform.list_ports()?;

    ports.retain(|p| match args.protocol {
        ProtocolFilter::Tcp => p.protocol == Protocol::Tcp,
        ProtocolFilter::Udp => p.protocol == Protocol::Udp,
        ProtocolFilter::All => true,
    });

    ports.retain(|p| match args.state {
        StateFilter::Listen => p.state == ConnectionState::Listen,
        StateFilter::Established => p.state == ConnectionState::Established,
        StateFilter::All => true,
    });

    sort_ports(&mut ports, &args.sort);

    if args.json {
        display::render_json(&ports);
    } else {
        display::render_table(&ports, args.no_color);
    }

    Ok(())
}

fn sort_ports(ports: &mut [PortInfo], field: &SortField) {
    match field {
        SortField::Port => ports.sort_by_key(|p| p.port),
        SortField::Pid => ports.sort_by_key(|p| p.pid.unwrap_or(u32::MAX)),
        SortField::Name => ports.sort_by(|a, b| {
            let na = a.process_name.as_deref().unwrap_or("");
            let nb = b.process_name.as_deref().unwrap_or("");
            na.cmp(nb)
        }),
    }
}
