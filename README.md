# portwatch

A smart, cross-platform port and process monitor that replaces `lsof`, `netstat`, and `ss` with a single clean interface. Works on **Linux** and **macOS**.

```
┌───────┬───────┬─────────────┬───────┬──────────────┬─────────────────────┐
│ PORT  │ PROTO │ STATE       │ PID   │ PROCESS      │ SERVICE             │
├───────┼───────┼─────────────┼───────┼──────────────┼─────────────────────┤
│ 22    │ TCP   │ LISTEN      │ 1234  │ sshd         │ SSH                 │
│ 3000  │ TCP   │ LISTEN      │ 9981  │ node         │ Dev server (common) │
│ 5432  │ TCP   │ LISTEN      │ 3310  │ postgres     │ PostgreSQL          │
│ 8080  │ TCP   │ ESTABLISHED │ 4421  │ python3      │ HTTP Alt            │
└───────┴───────┴─────────────┴───────┴──────────────┴─────────────────────┘
```

---

## Features

- **`portwatch list`** — table of all open ports with PID, process name, and service label
- **`portwatch watch <port>`** — live-refresh TUI panel for a single port (press `q` to quit)
- **`portwatch kill <port>`** — send SIGTERM/SIGKILL to the process holding a port
- Colored output: LISTEN = green, ESTABLISHED = yellow
- JSON output on every command (`--json`)
- Graceful degradation without `sudo` — shows ports, marks unknown PIDs with `—`
- Zero `unwrap` / `panic` in library code — all errors propagate via `anyhow`

---

## Installation

### Prerequisites

| Platform | Requirement |
|---|---|
| macOS | `lsof` (ships with macOS; reinstall via `xcode-select --install` if missing) |
| Linux | Access to `/proc/net/` (standard on all Linux kernels) |

### Build from source

```bash
# requires Rust 1.75+ (edition 2021)
cargo build --release

# the binary lands at:
./target/release/portwatch
```

To install system-wide:

```bash
cargo install --path .
# or copy manually:
sudo cp target/release/portwatch /usr/local/bin/
```

---

## Usage

### `list` — Show all open ports

```bash
portwatch list
portwatch list --protocol tcp
portwatch list --state listen
portwatch list --sort pid
portwatch list --json
portwatch list --no-color
```

**Flags:**

| Flag | Values | Default | Description |
|---|---|---|---|
| `--protocol` | `tcp`, `udp`, `all` | `all` | Filter by protocol |
| `--state` | `listen`, `established`, `all` | `all` | Filter by connection state |
| `--sort` | `port`, `pid`, `name` | `port` | Sort column |
| `--json` | — | off | Output a JSON array |
| `--no-color` | — | off | Disable ANSI color |

**Example output:**

```
┌───────┬───────┬─────────────┬───────┬──────────────────┬─────────────────────┐
│ PORT  │ PROTO │ STATE       │ PID   │ PROCESS          │ SERVICE             │
├───────┼───────┼─────────────┼───────┼──────────────────┼─────────────────────┤
│ 3000  │ TCP   │ LISTEN      │ 9981  │ node             │ Dev server (common) │
│ 5432  │ TCP   │ LISTEN      │ 3310  │ postgres         │ PostgreSQL          │
│ 6379  │ TCP   │ LISTEN      │ 2201  │ redis-server     │ Redis               │
│ 8080  │ TCP   │ ESTABLISHED │ 4421  │ python3          │ HTTP Alt            │
└───────┴───────┴─────────────┴───────┴──────────────────┴─────────────────────┘
```

---

### `watch` — Live TUI monitor for a single port

```bash
portwatch watch 3000
portwatch watch 3000 --interval 500     # refresh every 500ms
portwatch watch 3000 --json             # stream JSON lines instead
```

**Flags:**

| Flag | Default | Description |
|---|---|---|
| `--interval <ms>` | `1000` | Refresh interval in milliseconds |
| `--json` | off | Stream one JSON object per line (no TUI) |
| `--no-color` | off | Disable ANSI color |

**TUI panel:**

```
┌─ portwatch: 3000 ────────────────────────────────────
│ Status     LISTEN
│ Protocol   TCP
│ PID        9981
│ Process    node  (/opt/homebrew/bin/node)
│ Service    Dev server (common)
│ Updated    14:32:01
└──────────────────────────────────────────────────────
```

Press **`q`**, **`Esc`**, or **`Ctrl+C`** to exit.

When nothing is listening:

```
│ ● No process listening on port 3000
```

**JSON streaming mode** (one object per refresh, useful for logging/scripting):

```bash
portwatch watch 3000 --json | jq .state
```

---

### `kill` — Kill the process holding a port

```bash
portwatch kill 3000
portwatch kill 3000 --force     # SIGKILL instead of SIGTERM
portwatch kill 3000 --yes       # skip confirmation prompt
portwatch kill 3000 --json      # machine-readable result
```

**Flags:**

| Flag | Description |
|---|---|
| `--force` | Send `SIGKILL` instead of `SIGTERM` |
| `--yes` | Skip the `[y/N]` confirmation |
| `--json` | Output kill result as JSON |

**Interactive session:**

```
Kill process "node" (PID 9981) on port 3000? [y/N] y
✓ Sent SIGTERM to node (PID 9981) — checking port 3000...
✓ port 3000 is now free
```

If the process is restarted by a supervisor within 500ms:

```
⚠  Process killed but port 3000 was re-bound within 500ms
```

**JSON output:**

```json
{
  "pid": 9981,
  "process": "node",
  "port": 3000,
  "signal": "SIGTERM",
  "success": true
}
```

---

## JSON Schema

`portwatch list --json` returns an array of objects:

```jsonc
[
  {
    "port": 3000,
    "protocol": "TCP",          // "TCP" | "UDP"
    "state": "LISTEN",          // "LISTEN" | "ESTABLISHED" | "TIME_WAIT" | "CLOSE_WAIT" | <other>
    "pid": 9981,                // null if permission denied
    "process_name": "node",     // null if unknown
    "process_path": "/opt/homebrew/bin/node",  // null if unavailable
    "local_addr": "127.0.0.1",
    "remote_addr": null,        // null for LISTEN sockets
    "remote_port": null
  }
]
```

---

## Without sudo

Running without elevated privileges is fully supported. Ports are still listed; PIDs that require root to inspect appear as `—`, and a footer note is printed:

```
Some PIDs hidden — run with sudo for full results
```

---

## Well-Known Service Labels

| Port(s) | Label |
|---|---|
| 20, 21 | FTP / FTP Data |
| 22 | SSH |
| 25 | SMTP |
| 53 | DNS |
| 80 | HTTP |
| 443 | HTTPS |
| 3000 | Dev server (common) |
| 3306 | MySQL |
| 5432 | PostgreSQL |
| 6379 | Redis |
| 8080 | HTTP Alt |
| 9200 | Elasticsearch |
| 27017 | MongoDB |

Full list in [`src/services.rs`](src/services.rs).

---

## Project Structure

```
src/
├── main.rs               CLI entry point (clap subcommands)
├── commands/
│   ├── list.rs           list subcommand — filter, sort, render
│   ├── watch.rs          watch subcommand — crossterm TUI + JSON stream
│   └── kill.rs           kill subcommand — confirm, signal, re-bind check
├── platform/
│   ├── mod.rs            PortInfo, Protocol, ConnectionState, Platform trait
│   ├── linux.rs          /proc/net/tcp* + /proc/<pid>/fd inode mapping
│   └── macos.rs          lsof -F parser + proc_pidpath for exe path
├── display.rs            table (tabled), colored output, JSON, single-port panel
├── services.rs           port → service name lookup
└── error.rs              PortwatchError types
```

---

## Dependencies

| Crate | Purpose |
|---|---|
| `clap` | CLI argument parsing (derive API) |
| `anyhow` | Error propagation with context |
| `serde` / `serde_json` | JSON serialization |
| `crossterm` | Cross-platform terminal control (TUI, alternate screen) |
| `tabled` | Aligned table rendering |
| `colored` | ANSI color output |
| `libc` | `kill(2)`, `proc_pidpath` (macOS) |
| `signal-hook` | Graceful signal handling in JSON watch mode |
| `procfs` *(Linux only)* | `/proc` filesystem parsing |
| `nix` *(macOS only)* | POSIX signal sending |
