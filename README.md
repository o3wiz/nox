# Nox

[![CI](https://github.com/o3wiz/nox/actions/workflows/ci.yml/badge.svg)](https://github.com/o3wiz/nox/actions/workflows/ci.yml)
[![Release](https://github.com/o3wiz/nox/actions/workflows/release.yml/badge.svg)](https://github.com/o3wiz/nox/actions/workflows/release.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)

A fast, native GPU-accelerated log explorer written in Rust with [GPUI Community Edition](https://gpui-ce.github.io/), inspired by the workflow of [Klogg](https://github.com/variar/klogg).

- **Split view**: Browse the full file on top and filtered search results below, with a clickable match overview along the side.
- **Fast on large files**: Background indexing and searching with virtualized rendering for both panes.
- **Built for daily log work**: Multiple tabs, regex & literal search, saved patterns & snippets, syntax highlighting, bookmarks, live tailing, and session restore.
- **AI agent integration (MCP)**: Built-in MCP server (`nox --mcp`) so coding agents can open logs, filter, highlight, bookmark, and pinpoint findings directly in Nox.

```sh
nox fixtures/demo.log
nox /var/log/app.log /var/log/worker.log
tail -f /var/log/app.log | nox
cat app.log | nox - /var/log/worker.log
```

## Installation

### Homebrew (macOS)

```sh
brew install --cask o3wiz/tap/nox
```

Installs **Nox.app** into `/Applications` and links the `nox` CLI onto your `PATH` (if Homebrew's Python `nox` formula is already installed, Homebrew keeps the formula binary and installs **Nox.app** alongside it). Release builds are ad-hoc signed, so if Gatekeeper blocks first launch, run `xattr -cr /Applications/Nox.app` or right-click **Nox.app** → **Open**.

### Pre-built releases

Download the latest archive for your platform from [GitHub Releases](https://github.com/o3wiz/nox/releases) (checksums are in `SHA256SUMS.txt`):

- **macOS (Apple Silicon / Intel)**: Open `Nox-<version>-<arch>.dmg` and drag **Nox.app** to **Applications** (or grab the standalone CLI `.tar.gz`).
  - Release builds are ad-hoc signed. If Gatekeeper blocks first launch, run `xattr -cr /Applications/Nox.app` or right-click **Nox.app** → **Open**.
- **Linux (`x86_64`)**: Extract the `.tar.gz`, put `nox` on your `PATH` (e.g. `~/.local/bin/nox`), and optionally copy `nox.desktop` and `nox.svg` to your local XDG directories.
- **Windows (`x86_64`)**: Extract the `.zip` and run `nox.exe` (or add its folder to `PATH`).

### Build from source

Requires Rust `1.95+` (edition 2024) and the [GPUI CE build prerequisites](https://github.com/gpui-ce/gpui-ce/blob/main/SETUP.md):

- **macOS**: Xcode Command Line Tools (`xcode-select --install`).
- **Linux (Ubuntu/Debian)**:
  ```sh
  sudo apt-get install -y pkg-config libfontconfig1-dev libfreetype6-dev \
    libwayland-dev libx11-dev libx11-xcb-dev libxcb-randr0-dev \
    libxcb-shape0-dev libxcb-xfixes0-dev libxcb-xinput-dev \
    libxkbcommon-dev libxkbcommon-x11-dev
  ```
- **Windows**: Visual Studio C++ Build Tools and Windows 10/11 SDK.

```sh
# Install directly with Cargo
cargo install --git https://github.com/o3wiz/nox --locked

# Or build and run from a local clone
cargo run -- fixtures/demo.log
```

## Using the viewer

Hover any toolbar icon to see its label and shortcut.

### Files & tabs
- **Open logs** via the folder icon (`Cmd/Ctrl+O`), drag-and-drop, recent/favorites history, piped `stdin`, or by typing/pasting a file path or `file://` URL into the editable file path bar (`Cmd/Ctrl+Shift+O`, with `Tab` filename completion, also available on the startup screen). Opening log files from the CLI or OS while Nox is already running adds them as new tabs in your last-focused window (use `nox -n` / `--new-window` to open a new window instead).
- **Manage tabs** by clicking or pressing `Ctrl+Tab` / `Ctrl+Shift+Tab` to switch, `Ctrl+Shift+PgUp` / `PgDn` to reorder, middle-click or `×` to close, and `Cmd/Ctrl+Shift+T` to reopen the last closed tab.
- **Open another window** with `Cmd/Ctrl+Shift+N` (or `nox -n`).

### Searching & saved patterns
- **Search**: Type a query and press `Enter`. Toggle **Regex**, **Match case**, **Whole words**, **Exclude matches**, and **Match highlighting** from the icons inside the search bar.
  - **Line range limits**: Optionally fill in the **Start** and/or **End** 1-based line numbers next to the search box (`Cmd/Ctrl+Alt+S` / `Cmd/Ctrl+Alt+E`) to restrict matching to an inclusive line window (leave either field blank for an open-ended range; when both are set, start must be less than or equal to end). Press `Shift+S` or `Shift+E` in a log pane to set the start or end limit to the current line.
  - In regex mode, match highlighting emphasizes capturing groups when present (or the whole match otherwise).
  - **Search history**: Past queries are remembered (up to 10 by default, configurable via `search.history_limit` or **Settings → Search**). Start typing or press `↓` in the search bar to open interactive fuzzy search history without pre-selecting a result—press `Enter` to search what you typed, or use `↑`/`↓` (or click) to pick a past query.
- **Saved patterns**: Press `Cmd/Ctrl+P` (or open **Patterns**) and type to fuzzy-filter your presets.
  - Presets can apply ready-to-run queries, pre-select a placeholder for quick editing, or enter interactive VS Code–style **snippet mode** (`Tab` / `Shift+Tab` to step through `$1`, `$2`, `$0` placeholders).
  - In regex mode, press `Cmd/Ctrl+Enter` (or click `✓`) to append a pattern as an `|` alternative; the picker stays open with checked items so you can combine multiple patterns or click again to undo before closing.

### Navigating, selecting & bookmarking
- **Move between panes**: Click any search result to jump the main pane to that line, and press `Tab` to switch focus between the main and results panes.
- **Select text or lines**: Drag across text (or double-/triple-click) to select characters inline. Use `Shift+Click`, `Cmd/Ctrl+Click`, or `Shift+Arrows` to multi-select lines (`Escape` clears the selection).
- **Bookmarks**: Click the gutter or press `m` to toggle bookmarks on selected lines, and jump between them with `b` / `Shift+B`.
- **Follow live logs**: Toggle following with `f` (or the follow icon). Selecting a line pauses following; file watching continues in the background, and reload (`Cmd/Ctrl+R`) forces a fresh reindex.

### Copying, exporting & layout
- **Copy**: Press `Cmd/Ctrl+C` to copy selected text or lines (or enable `viewer.copy_on_select` / **Settings → Viewer → Copy on select** to copy inline text selections automatically). Press `c` to copy only the matched text or capturing groups from selected lines (in regex mode) or the matched lines (in literal mode).
- **Export**: Press `Cmd/Ctrl+E` (or click Export) to save all displayed results—including context lines and bookmarks—to a new file without truncating long lines or overwriting existing files.
- **Resize & zoom**: Drag the split divider (double-click to reset) or press `-` / `Shift+-` to resize the results pane. Zoom with `Cmd/Ctrl+=`, `Cmd/Ctrl+-`, and `Cmd/Ctrl+0`.

### Keyboard shortcuts

`Cmd/Ctrl` means **Command** on macOS and **Control** on Linux and Windows.

| Shortcut | Action |
| --- | --- |
| `Cmd/Ctrl+O` / `Cmd/Ctrl+W` | Open file / close tab |
| `Cmd/Ctrl+Shift+O` | Focus editable file path bar |
| `Cmd/Ctrl+Shift+T` | Reopen last closed tab |
| `Cmd/Ctrl+Shift+N` | New window |
| `Cmd/Ctrl+,` | Open settings |
| `Ctrl+Tab` / `Ctrl+Shift+Tab` | Next / previous tab |
| `Cmd/Ctrl+F` / `Cmd/Ctrl+L` | Focus search / go to line |
| `Cmd/Ctrl+Alt+S` / `Cmd/Ctrl+Alt+E` | Focus search start / end line input |
| `Cmd/Ctrl+P` | Saved patterns picker |
| `Cmd/Ctrl+Alt+H` | Toggle match highlighting |
| `F3` / `Shift+F3` | Next / previous match |
| `Shift+S` / `Shift+E` | Set search start / end line limit to current line |
| `Tab` | Switch between main and results pane |
| `m`, `b` / `Shift+B` | Toggle bookmark, next / previous bookmark |
| `f` | Toggle live following |
| `Cmd/Ctrl+C` / `c` | Copy selected text or lines / copy match results |
| `Cmd/Ctrl+E` / `Cmd/Ctrl+R` | Export results / reload file |
| `-` / `Shift+-` | Make results pane taller / shorter |
| `Cmd/Ctrl+=` / `-` / `0` | Zoom in / out / reset |

<details>
<summary>More shortcuts (search toggles, text selection, snippets, path bar, settings)</summary>

| Context | Shortcut | Action |
| --- | --- | --- |
| Search bar | `Cmd/Ctrl+Alt+R` / `C` / `W` / `I` | Toggle regex / case / whole words / invert |
| Search bar | `Enter` / `Escape` | Apply search and focus results / close search history or return focus to log |
| Search bar | `↓` / `↑` | Open and navigate interactive fuzzy search history |
| Selected text | `f` | Put selected text into search box (regex-escaped in regex mode) |
| Selected text (Regex) | `a` | Append selected text to search with `\|` |
| Multi-line selection | `Alt+O` | Flip selection anchor between top and bottom |
| Log navigation | `←` / `→`, `Cmd/Ctrl+←` | Scroll horizontally / reset horizontal scroll |
| Tabs | `Ctrl+Shift+PgUp` / `PgDn` | Reorder current tab |
| Patterns (Regex) | `Cmd/Ctrl+Enter` | Toggle appending pattern to current search with `\|` |
| Snippet mode | `Tab` / `Shift+Tab`, `Escape` | Next / previous placeholder, exit snippet mode |
| File path bar | `Tab`, `Enter` / `Cmd/Ctrl+Enter` | Autocomplete / open in current or new tab |
| Settings window | `Escape` / `Cmd/Ctrl+,` | Close active popover or settings window |

</details>

## Configuration

Nox works out of the box with embedded defaults—no setup required. Open **Settings** from the gear icon, **Nox → Settings…**, or `Cmd/Ctrl+,` to edit any configuration section with live updates across open windows; changes save automatically to your active config directory (`~/.config/nox` on macOS/Linux, `%APPDATA%/nox` on Windows).

You can also manage and edit JSON config files directly:

```sh
# Create editable config files and JSON schemas in a new directory
nox --init-config ./my-config

# Launch Nox with a custom config directory
nox --config-dir ./my-config fixtures/demo.log

# Validate config files without opening a window
nox --check-config --config-dir ./my-config

# Upgrade an existing config directory after updating Nox (non-destructive)
nox --migrate-config ./my-config
```

`--config-dir` takes precedence over `NOX_CONFIG_DIR`; without either, Nox loads `~/.config/nox` (or `%APPDATA%/nox` on Windows) if present and falls back to embedded defaults. Restart Nox after editing JSON files manually. Objects overlay the defaults, while arrays replace the default array.

| File | What it configures |
| --- | --- |
| `window.json` | Window title, size, results-pane height, resize sensitivity, status bar |
| `appearance.json` | Fonts, font sizes, theme colors, selection and match highlight colors |
| `viewer.json` | Line numbers, row height, overview bar, tab width, display limit, copy-on-select, follow & polling |
| `search.json` | Default search options, context lines, match limit, saved patterns & snippets |
| `highlighting.json` | Ordered regex highlighting rules (first match wins) |
| `files.json` | Startup files, favorites, recent-file limit, session save/restore settings |
| `keyboard.json` | Custom keybindings per context (use `secondary` for `Cmd`/`Ctrl`) |

Every file includes a `$schema` reference for editor autocomplete and validation (generated directly from the Rust config types). For example, to override only window dimensions:

```json
{
  "$schema": "schemas/window.schema.json",
  "width": 1600,
  "height": 1000,
  "results_height": 320
}
```

## Session state

On a normal exit, Nox saves your open tabs, active queries, bookmarks, selected lines, follow state, recent files, pane height, and zoom level to a separate `session.json` file:

- **macOS**: `~/Library/Application Support/nox/session.json`
- **Linux**: `$XDG_STATE_HOME/nox/session.json` (fallback: `~/.local/state/nox/session.json`)
- **Windows**: `%LOCALAPPDATA%/nox/session.json`

Your last session restores automatically when Nox starts with no file arguments; passing files on the command line (or via OS open) opens those files instead. Override the state path with `NOX_STATE_DIR` or `files.state_file`, or toggle `save_session` / `restore_session` in `files.json`.

## MCP server (AI agents)

Nox includes a built-in, token-efficient [Model Context Protocol (MCP)](https://modelcontextprotocol.io/) server (`nox --mcp`) so AI coding agents can visually demonstrate log findings directly inside Nox—opening files, applying filters, bookmarking or selecting key lines, adding temporary color highlights, jumping to a line, and showing a status summary in a single call.

### Installing the MCP server

First install Nox (see [Installation](#installation)) and confirm the CLI works with `nox --version`. Then register `nox --mcp` in your AI client:

- **Claude Code**:
  ```sh
  claude mcp add nox -- nox --mcp
  ```
- **Codex CLI**:
  ```sh
  codex mcp add nox -- nox --mcp
  ```
- **Cursor / Antigravity / Claude Desktop / generic MCP JSON** (`mcp.json` / `mcp_config.json`):
  ```json
  {
    "mcpServers": {
      "nox": {
        "command": "nox",
        "args": ["--mcp"]
      }
    }
  }
  ```

- **If `nox` isn't on `PATH` (or conflicts with Python `nox`)**: Replace `nox` in the command above with the full binary path—for example, `/Applications/Nox.app/Contents/MacOS/nox` on macOS (when installed from the `.dmg` or alongside Homebrew's Python `nox` formula) or `C:\path\to\nox.exe` on Windows.
- **Custom config directory**: Pass `--config-dir DIR` after `--mcp` (for example, `["--mcp", "--config-dir", "/path/to/config"]`) or set `NOX_CONFIG_DIR`.

### Using the MCP server

You don't need to run `nox --mcp` manually in a terminal—once configured, your AI client starts and communicates with it over stdio automatically.

- **Auto-connect & auto-launch**: Calls update your already-open Nox window immediately; if Nox isn't open yet, `nox_show` launches it automatically.
- **Non-destructive presentation**: Temporary highlights and status banners stay session-only and never overwrite your saved `highlighting.json`.
- **Example prompts to try with your agent**:
  - *"Open `server.log` in Nox, filter for `ERROR|timeout`, bookmark the failing requests, and jump to the first failure."*
  - *"Highlight `payment-svc` in cyan and `504` in red in the active Nox tab, and select lines 410–425."*
  - *"Check what I currently have open in Nox, then export the visible results to `errors.log`."*
  - *"Clear the filter, bookmarks, and temporary highlights in Nox."*

<details>
<summary>MCP tools reference (<code>nox_show</code>, <code>nox_state</code>, <code>nox_tab</code>)</summary>

- **`nox_show`**: Open or focus a log file (or act on the active tab when `path` is omitted) and update the view in one call:
  - **Search & filter**: `query` (`""` clears), `mode` (`"regex"` / `"literal"`), `case_sensitive`, `whole_word`, `invert`, `highlight_matches`, `context_lines` (`0`–`100`).
  - **Navigation & emphasis**: `line` (1-based jump line), `select_lines` (`[start, end]`, 1-based), `mark` (1-based line numbers; `[]` clears), `mark_mode` (`"replace"`, `"add"`, or `"remove"`), `highlights` (session-only `{ pattern, color, case_sensitive? }` regex rules with `#RRGGBB` colors; `[]` clears).
  - **Layout & status**: `pane` (`"main"` / `"results"`), `results_height` (`0`–`1200`), `follow` (live tailing), `status` (banner text; `""` clears).
- **`nox_state`**: Read-only snapshot of whether Nox is running, open tabs, active filters, bookmarks, and cursor lines (does not auto-launch Nox).
- **`nox_tab`**: Manage a tab (targeted by `index`, `path`, or the active tab) with `action`: `"switch"`, `"close"`, `"reload"`, `"clear"` (resets filter, bookmarks, temporary highlights, and status banner), or `"export"` (writes visible results to a new `destination` file).

Example `nox_show` call:

```json
{
  "path": "/var/log/app.log",
  "query": "ERROR|timeout",
  "mode": "regex",
  "mark": [42, 108],
  "line": 42,
  "highlights": [{ "pattern": "req-7", "color": "#89DCEB" }],
  "status": "2 timeout errors found for req-7"
}
```

</details>

<details>
<summary>MCP CLI options & environment variables</summary>

- `nox --mcp [--config-dir DIR]`: Run the MCP stdio server (cannot be combined with file arguments, `--check-config`, or `--migrate-config`).
- `NOX_CONFIG_DIR`: Config directory used if Nox auto-launches (`--config-dir` takes precedence).
- `NOX_MCP_NO_LAUNCH=1`: Disable auto-launching the Nox GUI when no Nox window is running (`1`, `true`, or `yes`).
- `NOX_IPC_SOCKET`: Override the local IPC socket (macOS/Linux) or discovery file path (Windows) used to reach a running Nox instance.

</details>

## Good to know

- **UTF-8 text**: Files are decoded as UTF-8 (invalid bytes appear as replacement characters).
- **Regex engine**: Uses Rust's `regex` crate, so lookaround and backreferences are not supported.
- **Long lines**: Rendered lines are capped by `max_display_chars` for responsiveness, while searching, copying, and exporting always use the complete original lines.
- **Live updates**: File watching polls metadata and reindexes in the background; truncation or file replacement clears stale bookmarks while appends preserve them.
- **Scope vs. Klogg**: Focuses on Klogg's core local-file workflow; features like encoding switching, archive/URL loading, boolean query parsing, and scratchpads are not included.

## Development & releases

Run the full check suite (formatting, Clippy, tests, docs, and config validation):

```sh
make check
```

Build local packages into `dist/`:

```sh
make package-macos   # Nox.app, .dmg, .app.zip, CLI .tar.gz, SHA256SUMS.txt
make install-macos   # Build, install to /Applications/Nox.app, and migrate config
make package-linux   # Release .tar.gz with desktop entry, icon, and SHA256SUMS.txt
```

If you change Rust config or session structs, regenerate the checked-in schemas with `cargo run -- --write-schemas schemas`. To cut a GitHub release, bump `version` in `Cargo.toml`, verify `make check`, push to the default branch, and push a matching `vX.Y.Z` tag.

## License

Nox is licensed under the [MIT License](LICENSE).
