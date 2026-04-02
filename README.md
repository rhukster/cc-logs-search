# cc-logs-search

A fast terminal UI (TUI) for searching through your [Claude Code](https://docs.anthropic.com/en/docs/claude-code) conversation history. Built in Rust with [ratatui](https://ratatui.rs/).

![Rust](https://img.shields.io/badge/rust-%23000000.svg?style=flat&logo=rust&logoColor=white)
![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)

## Why?

Claude Code stores every conversation as JSONL files in `~/.claude/projects/`. Over time this grows into hundreds of sessions across dozens of projects — potentially gigabytes of data. Finding *that one conversation* where you discussed a specific topic becomes impossible with plain `grep`.

**cc-logs-search** parses all your session logs (including subagent conversations), reconstructs them into a readable chat format, and lets you search, browse, and jump between matches — all in under a second.

## Features

- **Fast parallel search** — Uses [rayon](https://github.com/rayon-rs/rayon) for parallel scanning across all sessions. Searches ~1GB+ of logs in under a second.
- **Reconstructed chat view** — Messages displayed as a readable conversation with proper role labels (You / Claude / Tool / System).
- **Highlighted matches** — Search terms highlighted in yellow, current match in red. Match markers in the gutter for quick visual scanning.
- **Project-organized results** — Matches grouped by project, then by session, with match counts and dates.
- **Sortable results** — Sort by date (newest first), match count, or project name.
- **Subagent support** — Searches subagent/spawned agent session logs too.
- **CLI quick-search** — Pass a search term as an argument to jump straight to results.

## Installation

### From source

```bash
git clone https://github.com/rhukster/cc-logs-search.git
cd cc-logs-search
cargo install --path .
```

### Prerequisites

- [Rust toolchain](https://rustup.rs/) (1.70+)
- Claude Code installed (with session data in `~/.claude/projects/`)

## Usage

```bash
# Launch the TUI
cc-logs-search

# Search immediately for a term
cc-logs-search "some search term"

# Non-interactive test mode (prints results to stderr)
cc-logs-search --test "search term"
```

## Keyboard Shortcuts

### Search Screen

| Key | Action |
|-----|--------|
| `Enter` | Execute search |
| `Ctrl+I` | Toggle case sensitivity |
| `Ctrl+U` | Clear input |
| `Esc` | Quit (or back to results) |

### Results Screen

| Key | Action |
|-----|--------|
| `j` / `k` or `Up` / `Down` | Navigate list |
| `Enter` or `l` | Drill into project / open session |
| `s` | Cycle sort mode (date / matches / name) |
| `Esc` or `h` | Go back |
| `/` | New search |
| `q` | Quit |

### Chat View

| Key | Action |
|-----|--------|
| `n` | Jump to next match |
| `N` (Shift+n) | Jump to previous match |
| `j` / `k` or `Up` / `Down` | Scroll |
| `PgUp` / `PgDn` | Page scroll |
| `g` / `G` | Jump to top / bottom |
| `Esc` or `h` | Back to results |
| `/` | New search |
| `q` | Quit |

## How It Works

1. **Discovery** — Scans `~/.claude/projects/` for all project directories, reads `sessions-index.json` where available, and discovers JSONL session files (including nested subagent logs).

2. **Search** — Performs a fast two-pass search: first a raw string check on each file (skip files with no matches), then parses matching files into structured messages and identifies which messages contain the search term.

3. **Display** — Reconstructs conversations from JSONL into a chat format, correctly labeling messages as You (actual user input), Claude (assistant responses), Tool (tool results), or System.

## Data Location

Claude Code stores session data at:

```
~/.claude/projects/
├── <project-dir>/
│   ├── sessions-index.json        # Session metadata index
│   ├── <session-id>.jsonl         # Session conversation log
│   └── <session-id>/
│       └── subagents/
│           └── <agent-id>.jsonl   # Subagent conversation logs
```

## License

MIT License — see [LICENSE](LICENSE) for details.

## Authors

- [Andy Miller](https://github.com/rhukster)
- Co-authored with [Claude Code](https://docs.anthropic.com/en/docs/claude-code)
