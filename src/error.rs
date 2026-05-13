use std::fmt;

#[derive(Debug)]
pub enum PortwatchError {
    NoListener(u16),
    PermissionDenied,
    LsofNotFound,
    KillFailed { pid: u32, reason: String },
}

impl fmt::Display for PortwatchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoListener(port) => write!(f, "No process listening on port {port}"),
            Self::PermissionDenied => write!(f, "Permission denied — try running with sudo"),
            Self::LsofNotFound => write!(
                f,
                "lsof not found — install Xcode Command Line Tools: xcode-select --install"
            ),
            Self::KillFailed { pid, reason } => {
                write!(f, "Failed to kill PID {pid}: {reason}")
            }
        }
    }
}

impl std::error::Error for PortwatchError {}
