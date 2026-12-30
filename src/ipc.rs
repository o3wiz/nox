//! Cross-platform local IPC bridge connecting `nox --mcp` and secondary `nox` CLI invocations
//! to a running Nox GUI process.
use crate::config::{self, SearchMode};
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{self, BufRead, BufReader, Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, Sender},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

/// Environment variable overriding the default IPC endpoint path (useful for tests/isolation).
pub const IPC_SOCKET_ENV: &str = "NOX_IPC_SOCKET";

/// Environment variable disabling automatic Nox GUI launch when `nox --mcp` cannot connect.
pub const MCP_NO_LAUNCH_ENV: &str = "NOX_MCP_NO_LAUNCH";

/// Maximum accepted single IPC message size (1 MiB).
const MAX_IPC_MESSAGE_BYTES: u64 = 1024 * 1024;
const SERVER_IO_TIMEOUT: Duration = Duration::from_secs(5);
const CLIENT_READ_TIMEOUT: Duration = Duration::from_secs(10);
const CLIENT_WRITE_TIMEOUT: Duration = Duration::from_secs(3);
const LAUNCH_WAIT_TIMEOUT: Duration = Duration::from_secs(6);
const LAUNCH_POLL_INTERVAL: Duration = Duration::from_millis(50);

/// How bookmarks supplied in [`ShowRequest::mark`] are applied to the target tab.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MarkMode {
    /// Replace all existing bookmarks on the tab with the provided lines.
    #[default]
    Replace,
    /// Add the provided lines to existing bookmarks.
    Add,
    /// Remove the provided lines from existing bookmarks.
    Remove,
}

/// Which log pane to focus.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PaneTarget {
    Main,
    Results,
}

/// Ephemeral session-only highlight rule applied on top of `highlighting.json`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HighlightSpec {
    /// Regex pattern to match against each displayed line.
    pub pattern: String,
    /// `#RRGGBB` hex foreground color.
    pub color: String,
    /// Whether the regex is case-sensitive (default: `false`).
    #[serde(default)]
    pub case_sensitive: bool,
}

impl HighlightSpec {
    /// Validates the color and regex pattern and returns the compiled `(Regex, rgb_u32)`.
    pub fn compile(&self) -> Result<(regex::Regex, u32)> {
        let rgb = config::color(&self.color)
            .with_context(|| format!("Invalid highlight color {:?}", self.color))?;
        let regex = regex::RegexBuilder::new(&self.pattern)
            .case_insensitive(!self.case_sensitive)
            .build()
            .with_context(|| format!("Invalid highlight regex {:?}", self.pattern))?;
        Ok((regex, rgb))
    }
}

/// Declarative request to open/focus a log and present findings in Nox in one call.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShowRequest {
    /// File path to open or switch to. Omit to act on the currently active tab.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    /// Filter/search query. Pass `""` to clear the active search.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub query: Option<String>,
    /// Search mode (`"regex"` or `"literal"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<SearchMode>,
    /// Case-sensitive search toggle.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub case_sensitive: Option<bool>,
    /// Whole-word search toggle.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub whole_word: Option<bool>,
    /// Invert search (exclude matching lines).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub invert: Option<bool>,
    /// Highlight matching substrings / capture groups inline.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub highlight_matches: Option<bool>,
    /// Number of context lines around each match in the Results pane (`0..=100`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context_lines: Option<usize>,
    /// 1-based line number to jump to and center in the main pane.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<usize>,
    /// 1-based inclusive `[start, end]` line range to select in the main pane.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub select_lines: Option<[usize; 2]>,
    /// 1-based line numbers to bookmark (see [`Self::mark_mode`]). Pass `[]` to clear.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mark: Option<Vec<usize>>,
    /// How `mark` updates bookmarks: `"replace"` (default), `"add"`, or `"remove"`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mark_mode: Option<MarkMode>,
    /// Ephemeral per-tab regex highlight rules (takes precedence over `highlighting.json`).
    /// Pass `[]` to clear ephemeral highlights.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub highlights: Option<Vec<HighlightSpec>>,
    /// Focus `"main"` or `"results"` pane.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pane: Option<PaneTarget>,
    /// Resize the results pane height in pixels (`0..=1200`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub results_height: Option<f32>,
    /// Enable or disable live tailing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub follow: Option<bool>,
    /// Concise finding summary displayed in Nox's status bar. Pass `""` to clear.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
}

impl ShowRequest {
    /// Validates parameters before dispatching to the GUI.
    pub fn validate(&self) -> Result<()> {
        if let Some(ctx) = self.context_lines {
            ensure!(ctx <= 100, "context_lines must be 0..=100, got {ctx}");
        }
        if let Some(line) = self.line {
            ensure!(line >= 1, "line must be >= 1 (1-based), got 0");
        }
        if let Some([start, end]) = self.select_lines {
            ensure!(
                start >= 1 && end >= 1,
                "select_lines must use 1-based line numbers >= 1"
            );
        }
        if let Some(marks) = &self.mark {
            ensure!(
                marks.iter().all(|&line| line >= 1),
                "mark must contain 1-based line numbers >= 1"
            );
        }
        if let Some(height) = self.results_height {
            ensure!(
                height.is_finite() && (0.0..=1200.0).contains(&height),
                "results_height must be 0..=1200"
            );
        }
        if let Some(rules) = &self.highlights {
            for rule in rules {
                rule.compile()?;
            }
        }
        Ok(())
    }
}

/// Action to perform on a tab.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TabAction {
    /// Switch to the matching tab.
    Switch,
    /// Close the matching tab (default: active tab).
    Close,
    /// Force reindex of the matching tab.
    Reload,
    /// Clear search query, bookmarks, ephemeral highlights, and status banner on the tab.
    Clear,
    /// Export visible results (matches + context + bookmarks) to `destination`.
    Export,
}

/// Request targeting tab lifecycle or view reset.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TabRequest {
    pub action: TabAction,
    /// 0-based tab index (optional).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub index: Option<usize>,
    /// File path or filename match (optional).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    /// Output path for `action: "export"` (must not already exist).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub destination: Option<String>,
}

/// Request from another `nox` CLI invocation to open files (or focus the window)
/// in an already-running Nox GUI process.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OpenRequest {
    /// Absolute file paths to open as tabs (empty focuses an existing window or opens one).
    #[serde(default)]
    pub paths: Vec<String>,
    /// Open a new workspace window inside the running Nox process instead of reusing one.
    #[serde(default)]
    pub new_window: bool,
    /// Effective configuration save directory requested by the caller. If it differs from the
    /// running instance's configuration directory, the server declines (`accepted: false`) so the
    /// CLI can launch an isolated instance with that configuration instead.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub config_dir: Option<String>,
}

/// Top-level IPC request envelope.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum IpcRequest {
    Open(OpenRequest),
    Show(ShowRequest),
    State,
    Tab(TabRequest),
}

/// Compact summary returned by `nox_show`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShowResponse {
    pub tab: usize,
    pub file: String,
    pub lines: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub matches: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visible: Option<usize>,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub marks: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<usize>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub truncated: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub loading: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub searching: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// Compact per-tab entry in `nox_state`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TabSummary {
    pub i: usize,
    pub path: String,
    pub lines: usize,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub query: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<SearchMode>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub matches: Option<usize>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub marks: Vec<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<usize>,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub highlights: usize,
    #[serde(default, skip_serializing_if = "is_false")]
    pub follow: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// Compact workspace snapshot returned by `nox_state`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct StateResponse {
    pub running: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active: Option<usize>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tabs: Vec<TabSummary>,
}

/// Compact confirmation returned by `nox_tab`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TabResponse {
    pub ok: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tab: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tabs: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exported: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lines: Option<usize>,
}

/// Confirmation returned by `IpcRequest::Open`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpenResponse {
    pub accepted: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tabs: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

/// Top-level IPC response envelope.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum IpcResponse {
    Open(OpenResponse),
    Show(ShowResponse),
    State(StateResponse),
    Tab(TabResponse),
    Error { message: String },
}

impl IpcResponse {
    pub fn error(message: impl Into<String>) -> Self {
        Self::Error {
            message: message.into(),
        }
    }
}

fn is_zero(value: &usize) -> bool {
    *value == 0
}

fn is_false(value: &bool) -> bool {
    !*value
}

/// Distinguishes "Nox GUI is not running" from other client transport failures.
#[derive(Debug)]
pub enum ClientError {
    NotRunning(String),
    Other(anyhow::Error),
}

impl std::fmt::Display for ClientError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotRunning(msg) => write!(f, "{msg}"),
            Self::Other(err) => write!(f, "{err:#}"),
        }
    }
}

impl std::error::Error for ClientError {}

/// An incoming IPC request paired with a one-shot response channel.
pub struct IncomingIpc {
    pub request: IpcRequest,
    pub reply: Sender<IpcResponse>,
}

/// Resolves `path` into a normalized absolute path, canonicalizing the deepest existing ancestor
/// so symlinks (such as `/var` -> `/private/var` on macOS) match even when the leaf path does
/// not exist on disk yet.
pub fn normalize_path_for_comparison(path: &Path) -> PathBuf {
    if let Ok(canonical) = path.canonicalize() {
        return canonical;
    }
    let abs = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .map(|cwd| cwd.join(path))
            .unwrap_or_else(|_| path.to_path_buf())
    };
    let mut suffix = Vec::new();
    let mut current = abs.as_path();
    while !current.exists() {
        if let Some(name) = current.file_name() {
            suffix.push(name.to_os_string());
        } else {
            break;
        }
        match current.parent() {
            Some(parent) => current = parent,
            None => break,
        }
    }
    let mut resolved = current
        .canonicalize()
        .unwrap_or_else(|_| current.to_path_buf());
    for part in suffix.into_iter().rev() {
        resolved.push(part);
    }
    resolved
}

/// Returns the default IPC endpoint path, honoring `NOX_IPC_SOCKET`.
pub fn default_endpoint_path() -> PathBuf {
    if let Some(path) = std::env::var_os(IPC_SOCKET_ENV).filter(|v| !v.is_empty()) {
        return PathBuf::from(path);
    }
    #[cfg(unix)]
    {
        if let Some(runtime) = std::env::var_os("XDG_RUNTIME_DIR").filter(|v| !v.is_empty()) {
            let candidate = PathBuf::from(runtime).join("nox").join("ipc.sock");
            if candidate.as_os_str().len() <= 96 {
                return candidate;
            }
        }
        let user = std::env::var("USER")
            .or_else(|_| std::env::var("LOGNAME"))
            .unwrap_or_else(|_| "user".to_owned());
        let safe_user: String = user
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'))
            .take(24)
            .collect();
        let dir_name = format!(
            "nox-{}",
            if safe_user.is_empty() {
                "user"
            } else {
                &safe_user
            }
        );
        let candidate = std::env::temp_dir().join(&dir_name).join("ipc.sock");
        // Unix `sockaddr_un.sun_path` is 104 bytes on macOS and 108 on Linux.
        if candidate.as_os_str().len() <= 96 {
            candidate
        } else {
            PathBuf::from("/tmp").join(dir_name).join("ipc.sock")
        }
    }
    #[cfg(windows)]
    {
        let base = std::env::var_os("LOCALAPPDATA")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        base.join("nox").join("ipc.json")
    }
}

/// Sends a single [`IpcRequest`] to the running Nox GUI, optionally auto-launching Nox if needed.
pub fn send_or_launch(
    endpoint: &Path,
    request: &IpcRequest,
    auto_launch: bool,
    config_dir: Option<&Path>,
) -> std::result::Result<IpcResponse, ClientError> {
    match send_request(endpoint, request) {
        Ok(resp) => Ok(resp),
        Err(ClientError::NotRunning(_)) if auto_launch && !launch_disabled() => {
            spawn_nox_gui(endpoint, config_dir).map_err(ClientError::Other)?;
            let deadline = Instant::now() + LAUNCH_WAIT_TIMEOUT;
            loop {
                match send_request(endpoint, request) {
                    Ok(resp) => return Ok(resp),
                    Err(ClientError::NotRunning(reason)) => {
                        if Instant::now() >= deadline {
                            return Err(ClientError::NotRunning(format!(
                                "Timed out waiting for Nox GUI to start ({reason})"
                            )));
                        }
                        thread::sleep(LAUNCH_POLL_INTERVAL);
                    }
                    Err(other) => return Err(other),
                }
            }
        }
        Err(err) => Err(err),
    }
}

fn launch_disabled() -> bool {
    std::env::var_os(MCP_NO_LAUNCH_ENV)
        .is_some_and(|v| matches!(v.to_str(), Some("1" | "true" | "TRUE" | "yes")))
}

fn spawn_nox_gui(endpoint: &Path, config_dir: Option<&Path>) -> Result<()> {
    let exe = std::env::current_exe().context("Cannot locate current nox executable")?;
    let mut cmd = Command::new(exe);
    if let Some(dir) = config_dir {
        cmd.arg("--config-dir").arg(dir);
    }
    cmd.env(IPC_SOCKET_ENV, endpoint)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    cmd.spawn().context("Failed to launch Nox GUI")?;
    Ok(())
}

fn read_json_line<R: Read>(reader: R) -> Result<String> {
    let mut limited = BufReader::new(reader.take(MAX_IPC_MESSAGE_BYTES + 1));
    let mut line = String::new();
    let n = limited.read_line(&mut line)?;
    ensure!(n > 0, "Empty IPC message");
    ensure!(
        line.len() as u64 <= MAX_IPC_MESSAGE_BYTES,
        "IPC message exceeds {MAX_IPC_MESSAGE_BYTES} bytes"
    );
    Ok(line)
}

fn write_json_line<W: Write, T: Serialize>(mut writer: W, value: &T) -> Result<()> {
    let mut encoded = serde_json::to_string(value)?;
    encoded.push('\n');
    writer.write_all(encoded.as_bytes())?;
    writer.flush()?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Unix domain socket implementation (macOS / Linux)
// ---------------------------------------------------------------------------

#[cfg(unix)]
mod transport {
    use super::*;
    use std::os::unix::{
        fs::{MetadataExt, PermissionsExt},
        net::{UnixListener, UnixStream},
    };

    /// Background IPC server owned by the Nox GUI process.
    pub struct IpcServer {
        path: PathBuf,
        inode: u64,
        shutdown: Arc<AtomicBool>,
        thread: Option<JoinHandle<()>>,
    }

    impl IpcServer {
        /// Binds the IPC listener at `path` and spawns the accept thread.
        pub fn bind(path: PathBuf) -> Result<(Self, Receiver<IncomingIpc>)> {
            let parent = path
                .parent()
                .filter(|p| !p.as_os_str().is_empty())
                .unwrap_or_else(|| Path::new("."));
            fs::create_dir_all(parent)
                .with_context(|| format!("Cannot create IPC directory {}", parent.display()))?;
            let _ = fs::set_permissions(parent, fs::Permissions::from_mode(0o700));

            if path.exists() {
                match UnixStream::connect(&path) {
                    Ok(_) => {
                        bail!(
                            "Another Nox instance is already listening on {}",
                            path.display()
                        );
                    }
                    Err(err)
                        if matches!(
                            err.kind(),
                            io::ErrorKind::ConnectionRefused | io::ErrorKind::NotFound
                        ) =>
                    {
                        let _ = fs::remove_file(&path);
                    }
                    Err(err) => {
                        return Err(err).with_context(|| {
                            format!("Cannot probe existing IPC socket {}", path.display())
                        });
                    }
                }
            }

            let listener = UnixListener::bind(&path)
                .with_context(|| format!("Cannot bind IPC socket {}", path.display()))?;
            let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o600));
            let inode = fs::metadata(&path)?.ino();
            listener.set_nonblocking(true)?;

            let (tx, rx) = mpsc::channel::<IncomingIpc>();
            let shutdown = Arc::new(AtomicBool::new(false));
            let thread_shutdown = Arc::clone(&shutdown);
            let thread = thread::Builder::new()
                .name("nox-ipc".to_owned())
                .spawn(move || accept_loop(listener, tx, thread_shutdown))
                .context("Cannot spawn IPC thread")?;

            Ok((
                Self {
                    path,
                    inode,
                    shutdown,
                    thread: Some(thread),
                },
                rx,
            ))
        }

        pub fn path(&self) -> &Path {
            &self.path
        }
    }

    impl Drop for IpcServer {
        fn drop(&mut self) {
            self.shutdown.store(true, Ordering::Relaxed);
            if let Some(handle) = self.thread.take() {
                let _ = handle.join();
            }
            if let Ok(meta) = fs::metadata(&self.path)
                && meta.ino() == self.inode
            {
                let _ = fs::remove_file(&self.path);
            }
        }
    }

    fn accept_loop(listener: UnixListener, tx: Sender<IncomingIpc>, shutdown: Arc<AtomicBool>) {
        while !shutdown.load(Ordering::Relaxed) {
            match listener.accept() {
                Ok((stream, _)) => {
                    let tx = tx.clone();
                    thread::spawn(move || handle_client(stream, tx));
                }
                Err(err) if err.kind() == io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(20));
                }
                Err(_) => {
                    thread::sleep(Duration::from_millis(50));
                }
            }
        }
    }

    fn handle_client(mut stream: UnixStream, tx: Sender<IncomingIpc>) {
        let _ = stream.set_nonblocking(false);
        let _ = stream.set_read_timeout(Some(SERVER_IO_TIMEOUT));
        let _ = stream.set_write_timeout(Some(SERVER_IO_TIMEOUT));

        let response = match read_json_line(&stream)
            .and_then(|line| serde_json::from_str::<IpcRequest>(&line).context("Invalid IPC JSON"))
        {
            Ok(request) => {
                let (reply_tx, reply_rx) = mpsc::channel();
                if tx
                    .send(IncomingIpc {
                        request,
                        reply: reply_tx,
                    })
                    .is_err()
                {
                    IpcResponse::error("Nox window is closing")
                } else {
                    reply_rx
                        .recv_timeout(CLIENT_READ_TIMEOUT)
                        .unwrap_or_else(|_| IpcResponse::error("Timed out waiting for Nox UI"))
                }
            }
            Err(err) => IpcResponse::error(err.to_string()),
        };

        let _ = write_json_line(&mut stream, &response);
    }

    /// Sends one request to an existing Nox GUI IPC socket.
    pub fn send_request(
        endpoint: &Path,
        request: &IpcRequest,
    ) -> std::result::Result<IpcResponse, ClientError> {
        let mut stream = UnixStream::connect(endpoint).map_err(|err| match err.kind() {
            io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused => {
                ClientError::NotRunning(format!("Nox is not running ({})", endpoint.display()))
            }
            _ => ClientError::Other(
                anyhow::Error::new(err)
                    .context(format!("Cannot connect to {}", endpoint.display())),
            ),
        })?;
        let _ = stream.set_write_timeout(Some(CLIENT_WRITE_TIMEOUT));
        let _ = stream.set_read_timeout(Some(CLIENT_READ_TIMEOUT));
        write_json_line(&mut stream, request).map_err(ClientError::Other)?;
        let line = read_json_line(&stream).map_err(ClientError::Other)?;
        serde_json::from_str::<IpcResponse>(&line)
            .context("Invalid IPC response from Nox")
            .map_err(ClientError::Other)
    }
}

// ---------------------------------------------------------------------------
// Windows localhost TCP + discovery token file implementation
// ---------------------------------------------------------------------------

#[cfg(windows)]
mod transport {
    use super::*;
    use std::{
        collections::hash_map::RandomState,
        hash::{BuildHasher, Hasher},
        net::{TcpListener, TcpStream},
    };

    #[derive(Serialize, Deserialize)]
    struct DiscoveryFile {
        port: u16,
        token: String,
    }

    #[derive(Serialize, Deserialize)]
    struct AuthenticatedRequest {
        token: String,
        request: IpcRequest,
    }

    fn generate_token() -> String {
        let mut out = String::with_capacity(32);
        for _ in 0..2 {
            let mut hasher = RandomState::new().build_hasher();
            hasher.write_u32(std::process::id());
            let _ = std::fmt::Write::write_fmt(&mut out, format_args!("{:016x}", hasher.finish()));
        }
        out
    }

    pub struct IpcServer {
        path: PathBuf,
        token: String,
        shutdown: Arc<AtomicBool>,
        thread: Option<JoinHandle<()>>,
    }

    impl IpcServer {
        pub fn bind(path: PathBuf) -> Result<(Self, Receiver<IncomingIpc>)> {
            let parent = path
                .parent()
                .filter(|p| !p.as_os_str().is_empty())
                .unwrap_or_else(|| Path::new("."));
            fs::create_dir_all(parent)?;

            if let Ok(raw) = fs::read_to_string(&path)
                && let Ok(info) = serde_json::from_str::<DiscoveryFile>(&raw)
                && TcpStream::connect(("127.0.0.1", info.port)).is_ok()
            {
                bail!(
                    "Another Nox instance is already listening on {}",
                    path.display()
                );
            }

            let listener = TcpListener::bind(("127.0.0.1", 0))?;
            let port = listener.local_addr()?.port();
            let token = generate_token();
            let info = DiscoveryFile {
                port,
                token: token.clone(),
            };
            let mut temp = tempfile::NamedTempFile::new_in(parent)?;
            serde_json::to_writer(temp.as_file_mut(), &info)?;
            temp.as_file().sync_all()?;
            temp.persist(&path)?;
            listener.set_nonblocking(true)?;

            let (tx, rx) = mpsc::channel::<IncomingIpc>();
            let shutdown = Arc::new(AtomicBool::new(false));
            let thread_shutdown = Arc::clone(&shutdown);
            let thread_token = token.clone();
            let thread = thread::Builder::new()
                .name("nox-ipc".to_owned())
                .spawn(move || accept_loop(listener, thread_token, tx, thread_shutdown))
                .context("Cannot spawn IPC thread")?;

            Ok((
                Self {
                    path,
                    token,
                    shutdown,
                    thread: Some(thread),
                },
                rx,
            ))
        }

        pub fn path(&self) -> &Path {
            &self.path
        }
    }

    impl Drop for IpcServer {
        fn drop(&mut self) {
            self.shutdown.store(true, Ordering::Relaxed);
            if let Some(handle) = self.thread.take() {
                let _ = handle.join();
            }
            if let Ok(raw) = fs::read_to_string(&self.path)
                && let Ok(info) = serde_json::from_str::<DiscoveryFile>(&raw)
                && info.token == self.token
            {
                let _ = fs::remove_file(&self.path);
            }
        }
    }

    fn accept_loop(
        listener: TcpListener,
        expected_token: String,
        tx: Sender<IncomingIpc>,
        shutdown: Arc<AtomicBool>,
    ) {
        while !shutdown.load(Ordering::Relaxed) {
            match listener.accept() {
                Ok((stream, _)) => {
                    let tx = tx.clone();
                    let expected = expected_token.clone();
                    thread::spawn(move || handle_client(stream, expected, tx));
                }
                Err(err) if err.kind() == io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(20));
                }
                Err(_) => {
                    thread::sleep(Duration::from_millis(50));
                }
            }
        }
    }

    fn handle_client(mut stream: TcpStream, expected_token: String, tx: Sender<IncomingIpc>) {
        let _ = stream.set_nonblocking(false);
        let _ = stream.set_read_timeout(Some(SERVER_IO_TIMEOUT));
        let _ = stream.set_write_timeout(Some(SERVER_IO_TIMEOUT));

        let response = match read_json_line(&stream).and_then(|line| {
            serde_json::from_str::<AuthenticatedRequest>(&line).context("Invalid IPC JSON")
        }) {
            Ok(auth) if auth.token == expected_token => {
                let (reply_tx, reply_rx) = mpsc::channel();
                if tx
                    .send(IncomingIpc {
                        request: auth.request,
                        reply: reply_tx,
                    })
                    .is_err()
                {
                    IpcResponse::error("Nox window is closing")
                } else {
                    reply_rx
                        .recv_timeout(CLIENT_READ_TIMEOUT)
                        .unwrap_or_else(|_| IpcResponse::error("Timed out waiting for Nox UI"))
                }
            }
            Ok(_) => IpcResponse::error("Unauthorized IPC client"),
            Err(err) => IpcResponse::error(err.to_string()),
        };

        let _ = write_json_line(&mut stream, &response);
    }

    pub fn send_request(
        endpoint: &Path,
        request: &IpcRequest,
    ) -> std::result::Result<IpcResponse, ClientError> {
        let raw = fs::read_to_string(endpoint).map_err(|err| match err.kind() {
            io::ErrorKind::NotFound => {
                ClientError::NotRunning(format!("Nox is not running ({})", endpoint.display()))
            }
            _ => ClientError::Other(anyhow::Error::new(err)),
        })?;
        let info: DiscoveryFile = serde_json::from_str(&raw)
            .context("Invalid IPC discovery file")
            .map_err(ClientError::Other)?;
        let mut stream = TcpStream::connect(("127.0.0.1", info.port)).map_err(|err| {
            if err.kind() == io::ErrorKind::ConnectionRefused {
                ClientError::NotRunning(format!("Nox is not running ({})", endpoint.display()))
            } else {
                ClientError::Other(anyhow::Error::new(err))
            }
        })?;
        let _ = stream.set_write_timeout(Some(CLIENT_WRITE_TIMEOUT));
        let _ = stream.set_read_timeout(Some(CLIENT_READ_TIMEOUT));
        let payload = AuthenticatedRequest {
            token: info.token,
            request: request.clone(),
        };
        write_json_line(&mut stream, &payload).map_err(ClientError::Other)?;
        let line = read_json_line(&stream).map_err(ClientError::Other)?;
        serde_json::from_str::<IpcResponse>(&line)
            .context("Invalid IPC response from Nox")
            .map_err(ClientError::Other)
    }
}

pub use transport::{IpcServer, send_request};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn show_request_validation_rejects_zero_based_lines_and_invalid_colors() {
        assert!(
            ShowRequest {
                line: Some(0),
                ..Default::default()
            }
            .validate()
            .is_err()
        );

        assert!(
            ShowRequest {
                mark: Some(vec![1, 0]),
                ..Default::default()
            }
            .validate()
            .is_err()
        );

        assert!(
            ShowRequest {
                select_lines: Some([0, 5]),
                ..Default::default()
            }
            .validate()
            .is_err()
        );

        assert!(
            ShowRequest {
                context_lines: Some(101),
                ..Default::default()
            }
            .validate()
            .is_err()
        );

        assert!(
            ShowRequest {
                highlights: Some(vec![HighlightSpec {
                    pattern: "ERROR".into(),
                    color: "red".into(),
                    case_sensitive: false,
                }]),
                ..Default::default()
            }
            .validate()
            .is_err()
        );

        assert!(
            ShowRequest {
                highlights: Some(vec![HighlightSpec {
                    pattern: "[unclosed".into(),
                    color: "#F38BA8".into(),
                    case_sensitive: false,
                }]),
                ..Default::default()
            }
            .validate()
            .is_err()
        );

        assert!(
            ShowRequest {
                path: Some("/tmp/app.log".into()),
                query: Some("ERROR".into()),
                line: Some(10),
                select_lines: Some([10, 15]),
                mark: Some(vec![10, 20]),
                context_lines: Some(3),
                highlights: Some(vec![HighlightSpec {
                    pattern: "req-42".into(),
                    color: "#89DCEB".into(),
                    case_sensitive: true,
                }]),
                ..Default::default()
            }
            .validate()
            .is_ok()
        );
    }

    #[test]
    fn ipc_server_round_trips_requests_and_cleans_up_socket_on_drop() {
        let dir = tempfile::tempdir().unwrap();
        let endpoint = dir.path().join("nox.sock");

        let (server, rx) = IpcServer::bind(endpoint.clone()).unwrap();
        assert!(endpoint.exists());

        let worker = thread::spawn(move || {
            let incoming = rx.recv_timeout(Duration::from_secs(2)).unwrap();
            assert_eq!(incoming.request, IpcRequest::State);
            let _ = incoming.reply.send(IpcResponse::State(StateResponse {
                running: true,
                active: Some(0),
                tabs: vec![TabSummary {
                    i: 0,
                    path: "/tmp/demo.log".into(),
                    lines: 42,
                    query: "ERROR".into(),
                    mode: Some(SearchMode::Regex),
                    matches: Some(3),
                    marks: vec![10, 20],
                    line: Some(10),
                    highlights: 1,
                    follow: false,
                    error: None,
                }],
            }));
        });

        let response = send_request(&endpoint, &IpcRequest::State).unwrap();
        worker.join().unwrap();
        match response {
            IpcResponse::State(state) => {
                assert!(state.running);
                assert_eq!(state.tabs.len(), 1);
                assert_eq!(state.tabs[0].marks, vec![10, 20]);
            }
            other => panic!("Unexpected response: {other:?}"),
        }

        drop(server);
        assert!(!endpoint.exists());

        let err = send_request(&endpoint, &IpcRequest::State).unwrap_err();
        assert!(matches!(err, ClientError::NotRunning(_)));
    }

    #[test]
    fn open_request_round_trips_over_ipc_and_normalizes_nonexistent_paths() {
        let dir = tempfile::tempdir().unwrap();
        let canonical_dir = dir.path().canonicalize().unwrap();
        let missing_leaf = dir.path().join("future-config").join("nested");
        assert_eq!(
            normalize_path_for_comparison(&missing_leaf),
            canonical_dir.join("future-config").join("nested")
        );

        let endpoint = dir.path().join("nox-open.sock");
        let (server, rx) = IpcServer::bind(endpoint.clone()).unwrap();
        let worker = thread::spawn(move || {
            let incoming = rx.recv_timeout(Duration::from_secs(2)).unwrap();
            assert_eq!(
                incoming.request,
                IpcRequest::Open(OpenRequest {
                    paths: vec!["/tmp/a.log".into(), "/tmp/b.log".into()],
                    new_window: true,
                    config_dir: Some("/tmp/cfg".into()),
                })
            );
            let _ = incoming.reply.send(IpcResponse::Open(OpenResponse {
                accepted: true,
                tabs: Some(2),
                reason: None,
            }));
        });

        let response = send_request(
            &endpoint,
            &IpcRequest::Open(OpenRequest {
                paths: vec!["/tmp/a.log".into(), "/tmp/b.log".into()],
                new_window: true,
                config_dir: Some("/tmp/cfg".into()),
            }),
        )
        .unwrap();
        worker.join().unwrap();
        assert_eq!(
            response,
            IpcResponse::Open(OpenResponse {
                accepted: true,
                tabs: Some(2),
                reason: None,
            })
        );
        drop(server);
    }
}
