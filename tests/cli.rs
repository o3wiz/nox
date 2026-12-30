use std::{
    io::Write,
    process::{Command, Stdio},
};

#[test]
fn help_version_and_configuration_validation_do_not_require_a_window() {
    let help = Command::new(env!("CARGO_BIN_EXE_nox"))
        .arg("--help")
        .output()
        .unwrap();
    assert!(help.status.success());
    let help_stdout = String::from_utf8_lossy(&help.stdout);
    assert!(help_stdout.contains("--config-dir"));
    assert!(help_stdout.contains("--new-window"));
    assert!(help_stdout.contains("--mcp"));
    assert!(help_stdout.contains("--migrate-config"));
    assert!(help_stdout.contains("--version"));
    assert!(help_stdout.contains("[FILE | - ...]"));
    assert!(help_stdout.contains("standard input"));

    for flag in ["--version", "-V"] {
        let version = Command::new(env!("CARGO_BIN_EXE_nox"))
            .arg(flag)
            .output()
            .unwrap();
        assert!(version.status.success(), "{flag} failed");
        assert_eq!(
            String::from_utf8_lossy(&version.stdout).trim(),
            format!("nox {}", env!("CARGO_PKG_VERSION"))
        );
    }

    let check = Command::new(env!("CARGO_BIN_EXE_nox"))
        .env_remove("NOX_CONFIG_DIR")
        .arg("--check-config")
        .output()
        .unwrap();
    assert!(check.status.success());
    assert!(String::from_utf8_lossy(&check.stdout).contains("Configuration valid"));
}

#[test]
fn init_config_and_write_schemas_round_trip_through_cli() {
    let dir = tempfile::tempdir().unwrap();
    let cfg_dir = dir.path().join("cfg");
    let init = Command::new(env!("CARGO_BIN_EXE_nox"))
        .arg("--init-config")
        .arg(&cfg_dir)
        .output()
        .unwrap();
    assert!(init.status.success());
    assert!(cfg_dir.join("window.json").is_file());
    assert!(cfg_dir.join("schemas/common.schema.json").is_file());
    assert!(cfg_dir.join("schemas/session.schema.json").is_file());

    let check = Command::new(env!("CARGO_BIN_EXE_nox"))
        .args(["--check-config", "--config-dir"])
        .arg(&cfg_dir)
        .output()
        .unwrap();
    assert!(check.status.success());

    let schema_dir = dir.path().join("schemas");
    let schemas = Command::new(env!("CARGO_BIN_EXE_nox"))
        .arg("--write-schemas")
        .arg(&schema_dir)
        .output()
        .unwrap();
    assert!(schemas.status.success());
    assert!(schema_dir.join("window.schema.json").is_file());
    assert!(schema_dir.join("common.schema.json").is_file());
    assert!(schema_dir.join("session.schema.json").is_file());
}

#[test]
fn invalid_cli_or_keyboard_config_exits_with_actionable_errors() {
    let invalid = Command::new(env!("CARGO_BIN_EXE_nox"))
        .arg("--unknown")
        .output()
        .unwrap();
    assert!(!invalid.status.success());
    assert!(String::from_utf8_lossy(&invalid.stderr).contains("Unknown option"));

    let dir = tempfile::tempdir().unwrap();
    let missing = Command::new(env!("CARGO_BIN_EXE_nox"))
        .args(["--check-config", "--config-dir"])
        .arg(dir.path().join("does-not-exist"))
        .output()
        .unwrap();
    assert!(!missing.status.success());
    assert!(String::from_utf8_lossy(&missing.stderr).contains("does not exist"));

    std::fs::write(
        dir.path().join("keyboard.json"),
        r#"{"bindings":[{"keys":"invalidmodifier-x","context":"Log","action":"open"}]}"#,
    )
    .unwrap();
    let invalid = Command::new(env!("CARGO_BIN_EXE_nox"))
        .args(["--check-config", "--config-dir"])
        .arg(dir.path())
        .output()
        .unwrap();
    assert!(!invalid.status.success());
    assert!(String::from_utf8_lossy(&invalid.stderr).contains("Invalid keyboard.json"));
}

#[test]
fn migrate_config_cli_updates_explicit_and_default_directories_and_skips_missing_default() {
    let dir = tempfile::tempdir().unwrap();

    // Explicit directory migration.
    let explicit = dir.path().join("explicit");
    std::fs::create_dir_all(&explicit).unwrap();
    std::fs::write(
        explicit.join("window.json"),
        r#"{"width":1500,"deprecated_opt":"keep"}"#,
    )
    .unwrap();
    std::fs::create_dir_all(explicit.join("schemas")).unwrap();
    std::fs::write(explicit.join("schemas/window.schema.json"), r#"{"old":1}"#).unwrap();

    let first = Command::new(env!("CARGO_BIN_EXE_nox"))
        .env_remove("NOX_CONFIG_DIR")
        .arg("--migrate-config")
        .arg(&explicit)
        .output()
        .unwrap();
    assert!(
        first.status.success(),
        "migrate failed: {}",
        String::from_utf8_lossy(&first.stderr)
    );
    assert!(String::from_utf8_lossy(&first.stdout).contains("Migrated configuration"));
    assert!(explicit.join("files.json").is_file());
    assert!(explicit.join("schemas/common.schema.json").is_file());
    assert!(explicit.join("schemas/session.schema.json").is_file());

    let window: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(explicit.join("window.json")).unwrap())
            .unwrap();
    assert_eq!(window["width"], 1500);
    assert_eq!(window["deprecated_opt"], "keep");
    assert_eq!(window["$schema"], "schemas/window.schema.json");
    assert_eq!(window["show_status_bar"], true);

    // Second run is idempotent and also works with `--config-dir`.
    let second = Command::new(env!("CARGO_BIN_EXE_nox"))
        .env_remove("NOX_CONFIG_DIR")
        .args(["--migrate-config", "--config-dir"])
        .arg(&explicit)
        .output()
        .unwrap();
    assert!(second.status.success());
    assert!(String::from_utf8_lossy(&second.stdout).contains("up to date"));

    // Explicit missing directory errors cleanly.
    let missing_explicit = Command::new(env!("CARGO_BIN_EXE_nox"))
        .env_remove("NOX_CONFIG_DIR")
        .arg("--migrate-config")
        .arg(dir.path().join("does-not-exist"))
        .output()
        .unwrap();
    assert!(!missing_explicit.status.success());
    assert!(String::from_utf8_lossy(&missing_explicit.stderr).contains("does not exist"));

    // Default resolution via NOX_CONFIG_DIR skips when the directory does not exist.
    let missing_env_dir = dir.path().join("env-missing");
    let skipped = Command::new(env!("CARGO_BIN_EXE_nox"))
        .env("NOX_CONFIG_DIR", &missing_env_dir)
        .arg("--migrate-config")
        .output()
        .unwrap();
    assert!(skipped.status.success());
    assert!(String::from_utf8_lossy(&skipped.stdout).contains("skipping migration"));
    assert!(!missing_env_dir.exists());

    // Default resolution via NOX_CONFIG_DIR migrates when the directory exists.
    let env_dir = dir.path().join("env-existing");
    std::fs::create_dir_all(&env_dir).unwrap();
    std::fs::write(env_dir.join("viewer.json"), r#"{"tab_width":2}"#).unwrap();
    let env_migrated = Command::new(env!("CARGO_BIN_EXE_nox"))
        .env("NOX_CONFIG_DIR", &env_dir)
        .arg("--migrate-config")
        .output()
        .unwrap();
    assert!(env_migrated.status.success());
    assert!(String::from_utf8_lossy(&env_migrated.stdout).contains("Migrated configuration"));
    let viewer: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(env_dir.join("viewer.json")).unwrap())
            .unwrap();
    assert_eq!(viewer["tab_width"], 2);
    assert_eq!(viewer["cursor_surrounding_lines"], 0);
    assert_eq!(viewer["copy_on_select"], false);
    assert!(env_dir.join("schemas/viewer.schema.json").is_file());

    // Default platform directory (without NOX_CONFIG_DIR) skips when missing and migrates when present.
    let fake_home = dir.path().join("home");
    std::fs::create_dir_all(&fake_home).unwrap();
    #[cfg(target_os = "windows")]
    let platform_default = fake_home.join("nox");
    #[cfg(not(target_os = "windows"))]
    let platform_default = fake_home.join(".config/nox");

    let mut skip_platform = Command::new(env!("CARGO_BIN_EXE_nox"));
    skip_platform
        .env_remove("NOX_CONFIG_DIR")
        .env_remove("XDG_CONFIG_HOME")
        .env("HOME", &fake_home)
        .env("APPDATA", &fake_home)
        .arg("--migrate-config");
    let skip_platform_out = skip_platform.output().unwrap();
    assert!(skip_platform_out.status.success());
    assert!(String::from_utf8_lossy(&skip_platform_out.stdout).contains("skipping migration"));
    assert!(!platform_default.exists());

    std::fs::create_dir_all(&platform_default).unwrap();
    std::fs::write(platform_default.join("window.json"), r#"{"width":1400}"#).unwrap();
    let mut migrate_platform = Command::new(env!("CARGO_BIN_EXE_nox"));
    migrate_platform
        .env_remove("NOX_CONFIG_DIR")
        .env_remove("XDG_CONFIG_HOME")
        .env("HOME", &fake_home)
        .env("APPDATA", &fake_home)
        .arg("--migrate-config");
    let migrate_platform_out = migrate_platform.output().unwrap();
    assert!(migrate_platform_out.status.success());
    assert!(
        String::from_utf8_lossy(&migrate_platform_out.stdout).contains("Migrated configuration")
    );
    assert!(
        platform_default
            .join("schemas/window.schema.json")
            .is_file()
    );
    let check_migrated = Command::new(env!("CARGO_BIN_EXE_nox"))
        .env_remove("NOX_CONFIG_DIR")
        .args(["--check-config", "--config-dir"])
        .arg(&platform_default)
        .output()
        .unwrap();
    assert!(check_migrated.status.success());

    // Conflicting or invalid CLI combinations fail cleanly.
    for args in [
        vec!["--migrate-config", "a", "b"],
        vec!["--migrate-config", "a", "--config-dir", "b"],
        vec!["--migrate-config", "--check-config"],
        vec!["--migrate-config", "--unknown"],
    ] {
        let out = Command::new(env!("CARGO_BIN_EXE_nox"))
            .env_remove("NOX_CONFIG_DIR")
            .args(&args)
            .output()
            .unwrap();
        assert!(!out.status.success(), "unexpectedly succeeded for {args:?}");
    }
}

#[test]
fn check_config_warns_when_preset_select_text_is_missing_from_pattern() {
    let dir = tempfile::tempdir().unwrap();
    let search_path = dir.path().join("search.json");
    std::fs::write(
        &search_path,
        r#"{
            "presets": [
                {
                    "name": "Port request",
                    "pattern": "GET .* port 8080",
                    "mode": "regex",
                    "select_text": "PORT_NUMBER"
                }
            ]
        }"#,
    )
    .unwrap();

    let warned = Command::new(env!("CARGO_BIN_EXE_nox"))
        .env_remove("NOX_CONFIG_DIR")
        .args(["--check-config", "--config-dir"])
        .arg(dir.path())
        .output()
        .unwrap();
    assert!(warned.status.success());
    let stdout = String::from_utf8_lossy(&warned.stdout);
    let stderr = String::from_utf8_lossy(&warned.stderr);
    assert!(stdout.contains("Configuration valid"));
    assert!(stdout.contains("1 warning(s)"));
    assert!(stderr.contains("warning:"));
    assert!(stderr.contains("Port request"));
    assert!(stderr.contains("PORT_NUMBER"));

    std::fs::write(
        &search_path,
        r#"{
            "presets": [
                {
                    "name": "Port request",
                    "pattern": "GET .* port PORT_NUMBER",
                    "mode": "regex",
                    "select_text": "PORT_NUMBER"
                }
            ]
        }"#,
    )
    .unwrap();

    let clean = Command::new(env!("CARGO_BIN_EXE_nox"))
        .env_remove("NOX_CONFIG_DIR")
        .args(["--check-config", "--config-dir"])
        .arg(dir.path())
        .output()
        .unwrap();
    assert!(clean.status.success());
    assert!(String::from_utf8_lossy(&clean.stdout).contains("Configuration valid (7 sections)"));
    assert!(String::from_utf8_lossy(&clean.stderr).is_empty());
}

#[cfg(target_os = "macos")]
#[test]
fn ignores_macos_launch_services_psn_argument() {
    let check = Command::new(env!("CARGO_BIN_EXE_nox"))
        .env_remove("NOX_CONFIG_DIR")
        .args(["-psn_0_123456", "--check-config"])
        .output()
        .unwrap();
    assert!(check.status.success());
    assert!(String::from_utf8_lossy(&check.stdout).contains("Configuration valid"));
}

#[test]
fn non_gui_cli_flags_succeed_when_stdin_is_piped_and_migrate_rejects_dash() {
    for args in [vec!["--help"], vec!["--version"], vec!["--check-config"]] {
        let mut child = Command::new(env!("CARGO_BIN_EXE_nox"))
            .env_remove("NOX_CONFIG_DIR")
            .args(&args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut stdin = child.stdin.take().unwrap();
        let _ = stdin.write_all(b"piped log line\n");
        drop(stdin);
        let output = child.wait_with_output().unwrap();
        assert!(
            output.status.success(),
            "args {args:?} failed with piped stdin: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    let invalid = Command::new(env!("CARGO_BIN_EXE_nox"))
        .env_remove("NOX_CONFIG_DIR")
        .args(["--migrate-config", "-"])
        .output()
        .unwrap();
    assert!(!invalid.status.success());
    assert!(
        String::from_utf8_lossy(&invalid.stderr)
            .contains("--migrate-config accepts at most one directory")
    );
}

#[test]
fn check_config_handles_snippet_presets_exclusivity_and_select_text_warning() {
    let dir = tempfile::tempdir().unwrap();
    let search_path = dir.path().join("search.json");

    // Valid snippet preset passes cleanly with zero warnings.
    std::fs::write(
        &search_path,
        r#"{
            "presets": [
                {
                    "name": "main thread",
                    "snippet": "\\d{3}\\s+${1:PID} $1$0",
                    "mode": "regex"
                }
            ]
        }"#,
    )
    .unwrap();
    let valid = Command::new(env!("CARGO_BIN_EXE_nox"))
        .env_remove("NOX_CONFIG_DIR")
        .args(["--check-config", "--config-dir"])
        .arg(dir.path())
        .output()
        .unwrap();
    assert!(valid.status.success());
    assert!(String::from_utf8_lossy(&valid.stdout).contains("Configuration valid (7 sections)"));
    assert!(String::from_utf8_lossy(&valid.stderr).is_empty());

    // Snippet preset with `select_text` succeeds with a warning.
    std::fs::write(
        &search_path,
        r#"{
            "presets": [
                {
                    "name": "main thread",
                    "snippet": "\\d{3}\\s+${1:PID} $1$0",
                    "mode": "regex",
                    "select_text": "PID"
                }
            ]
        }"#,
    )
    .unwrap();
    let warned = Command::new(env!("CARGO_BIN_EXE_nox"))
        .env_remove("NOX_CONFIG_DIR")
        .args(["--check-config", "--config-dir"])
        .arg(dir.path())
        .output()
        .unwrap();
    assert!(warned.status.success());
    let stdout = String::from_utf8_lossy(&warned.stdout);
    let stderr = String::from_utf8_lossy(&warned.stderr);
    assert!(stdout.contains("1 warning(s)"));
    assert!(stderr.contains("warning:"));
    assert!(stderr.contains("main thread"));
    assert!(stderr.contains("select_text"));

    // Both `pattern` and `snippet`, neither, or placeholder on `$0` fail `--check-config`.
    for invalid in [
        r#"{"presets":[{"name":"Both","pattern":"a","snippet":"$1","mode":"regex"}]}"#,
        r#"{"presets":[{"name":"Neither","mode":"regex"}]}"#,
        r#"{"presets":[{"name":"ZeroVal","snippet":"${0:foo}","mode":"regex"}]}"#,
    ] {
        std::fs::write(&search_path, invalid).unwrap();
        let failed = Command::new(env!("CARGO_BIN_EXE_nox"))
            .env_remove("NOX_CONFIG_DIR")
            .args(["--check-config", "--config-dir"])
            .arg(dir.path())
            .output()
            .unwrap();
        assert!(
            !failed.status.success(),
            "--check-config unexpectedly succeeded for {invalid}"
        );
    }
}

#[test]
fn mcp_stdio_handshake_tools_list_and_ipc_round_trip() {
    use nox::ipc::{IpcRequest, IpcResponse, IpcServer, ShowResponse, TabResponse};
    use std::io::{BufRead, BufReader};

    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("nox-test.sock");

    // 1. Spawn `nox --mcp` with auto-launch disabled and no server running yet.
    let mut child = Command::new(env!("CARGO_BIN_EXE_nox"))
        .arg("--mcp")
        .env("NOX_IPC_SOCKET", &socket)
        .env("NOX_MCP_NO_LAUNCH", "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();

    let mut stdin = child.stdin.take().unwrap();
    let mut stdout = BufReader::new(child.stdout.take().unwrap());

    fn send_and_read(
        stdin: &mut impl Write,
        stdout: &mut impl BufRead,
        msg: &str,
    ) -> serde_json::Value {
        writeln!(stdin, "{msg}").unwrap();
        stdin.flush().unwrap();
        let mut line = String::new();
        stdout.read_line(&mut line).unwrap();
        serde_json::from_str(line.trim()).unwrap()
    }

    // Initialize + initialized notification.
    let init = send_and_read(
        &mut stdin,
        &mut stdout,
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"cli-test","version":"1.0"}}}"#,
    );
    assert_eq!(init["result"]["protocolVersion"], "2025-06-18");
    assert_eq!(init["result"]["serverInfo"]["name"], "nox");
    writeln!(
        stdin,
        r#"{{"jsonrpc":"2.0","method":"notifications/initialized"}}"#
    )
    .unwrap();
    stdin.flush().unwrap();

    // tools/list returns the minimal 3-tool surface.
    let listed = send_and_read(
        &mut stdin,
        &mut stdout,
        r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#,
    );
    let tools = listed["result"]["tools"].as_array().unwrap();
    assert_eq!(tools.len(), 3);

    // nox_state when Nox GUI is not running returns {"running":false}.
    let offline = send_and_read(
        &mut stdin,
        &mut stdout,
        r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"nox_state","arguments":{}}}"#,
    );
    assert_eq!(
        offline["result"]["content"][0]["text"],
        r#"{"running":false}"#
    );

    // 2. Start a real local IPC server and verify live nox_show + nox_tab round-trips.
    let (server, rx) = IpcServer::bind(socket.clone()).unwrap();
    let worker = std::thread::spawn(move || {
        let first = rx.recv_timeout(std::time::Duration::from_secs(3)).unwrap();
        match first.request {
            IpcRequest::Show(req) => {
                assert_eq!(req.query.as_deref(), Some("ERROR"));
                assert_eq!(req.mark, Some(vec![10, 20]));
                let _ = first.reply.send(IpcResponse::Show(ShowResponse {
                    tab: 0,
                    file: "demo.log".into(),
                    lines: 100,
                    matches: Some(5),
                    visible: Some(7),
                    marks: 2,
                    line: Some(10),
                    ..Default::default()
                }));
            }
            other => panic!("Unexpected first IPC request: {other:?}"),
        }

        let second = rx.recv_timeout(std::time::Duration::from_secs(3)).unwrap();
        match second.request {
            IpcRequest::Tab(_) => {
                let _ = second.reply.send(IpcResponse::Tab(TabResponse {
                    ok: true,
                    tab: Some(0),
                    tabs: Some(1),
                    ..Default::default()
                }));
            }
            other => panic!("Unexpected second IPC request: {other:?}"),
        }
    });

    let show = send_and_read(
        &mut stdin,
        &mut stdout,
        r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"nox_show","arguments":{"query":"ERROR","mark":[10,20],"line":10}}}"#,
    );
    let show_payload: serde_json::Value =
        serde_json::from_str(show["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
    assert_eq!(show_payload["file"], "demo.log");
    assert_eq!(show_payload["matches"], 5);
    assert_eq!(show_payload["marks"], 2);

    let tab = send_and_read(
        &mut stdin,
        &mut stdout,
        r#"{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"nox_tab","arguments":{"action":"clear"}}}"#,
    );
    let tab_payload: serde_json::Value =
        serde_json::from_str(tab["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
    assert_eq!(tab_payload["ok"], true);

    worker.join().unwrap();
    drop(server);
    drop(stdin);

    let status = child.wait().unwrap();
    assert!(status.success(), "nox --mcp did not exit cleanly on EOF");
}

#[test]
fn cli_open_forwards_files_and_new_window_to_running_instance_over_ipc() {
    use nox::ipc::{IpcRequest, IpcResponse, IpcServer, OpenResponse};

    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("nox-open-cli.sock");
    let cfg_dir = dir.path().join("cfg");
    std::fs::create_dir_all(&cfg_dir).unwrap();
    let sub_dir = dir.path().join("logs");
    std::fs::create_dir_all(&sub_dir).unwrap();
    let log_a = sub_dir.join("a.log");
    let log_b = sub_dir.join("b.log");
    std::fs::write(&log_a, "INFO a\n").unwrap();
    std::fs::write(&log_b, "INFO b\n").unwrap();

    let expected_a = log_a.canonicalize().unwrap().display().to_string();
    let expected_b = log_b.canonicalize().unwrap().display().to_string();
    let expected_cfg = cfg_dir.canonicalize().unwrap().display().to_string();
    let missing_cfg = dir.path().join("missing-cfg");

    let (server, rx) = IpcServer::bind(socket.clone()).unwrap();
    let expected_a_thread = expected_a.clone();
    let expected_b_thread = expected_b.clone();
    let expected_cfg_thread = expected_cfg.clone();
    let worker = std::thread::spawn(move || {
        // 1. Default open forwards resolved absolute paths with new_window=false.
        let first = rx.recv_timeout(std::time::Duration::from_secs(3)).unwrap();
        match first.request {
            IpcRequest::Open(req) => {
                assert_eq!(
                    req.paths,
                    vec![expected_a_thread.clone(), expected_b_thread]
                );
                assert!(!req.new_window);
                assert_eq!(
                    req.config_dir.as_deref(),
                    Some(expected_cfg_thread.as_str())
                );
                let _ = first.reply.send(IpcResponse::Open(OpenResponse {
                    accepted: true,
                    tabs: Some(2),
                    reason: None,
                }));
            }
            other => panic!("Unexpected first IPC request: {other:?}"),
        }

        // 2. `-n` sets new_window=true.
        let second = rx.recv_timeout(std::time::Duration::from_secs(3)).unwrap();
        match second.request {
            IpcRequest::Open(req) => {
                assert_eq!(req.paths, vec![expected_a_thread.clone()]);
                assert!(req.new_window);
                assert_eq!(
                    req.config_dir.as_deref(),
                    Some(expected_cfg_thread.as_str())
                );
                let _ = second.reply.send(IpcResponse::Open(OpenResponse {
                    accepted: true,
                    tabs: Some(1),
                    reason: None,
                }));
            }
            other => panic!("Unexpected second IPC request: {other:?}"),
        }

        // 3. Declined config_dir causes CLI to fall back to local launch/config loading.
        let third = rx.recv_timeout(std::time::Duration::from_secs(3)).unwrap();
        match third.request {
            IpcRequest::Open(req) => {
                assert_eq!(req.paths, vec![expected_a_thread]);
                assert!(!req.new_window);
                let _ = third.reply.send(IpcResponse::Open(OpenResponse {
                    accepted: false,
                    tabs: None,
                    reason: Some("Different configuration directory".into()),
                }));
            }
            other => panic!("Unexpected third IPC request: {other:?}"),
        }
    });

    let first = Command::new(env!("CARGO_BIN_EXE_nox"))
        .current_dir(dir.path())
        .env("NOX_IPC_SOCKET", &socket)
        .env("NOX_CONFIG_DIR", &cfg_dir)
        .args(["logs/a.log", "logs/b.log"])
        .output()
        .unwrap();
    assert!(
        first.status.success(),
        "first open failed: {}",
        String::from_utf8_lossy(&first.stderr)
    );
    assert!(first.stderr.is_empty());

    let second = Command::new(env!("CARGO_BIN_EXE_nox"))
        .current_dir(dir.path())
        .env("NOX_IPC_SOCKET", &socket)
        .env("NOX_CONFIG_DIR", &cfg_dir)
        .args(["-n", "logs/a.log"])
        .output()
        .unwrap();
    assert!(
        second.status.success(),
        "new-window open failed: {}",
        String::from_utf8_lossy(&second.stderr)
    );

    let third = Command::new(env!("CARGO_BIN_EXE_nox"))
        .current_dir(dir.path())
        .env("NOX_IPC_SOCKET", &socket)
        .env_remove("NOX_CONFIG_DIR")
        .args(["--config-dir"])
        .arg(&missing_cfg)
        .arg("logs/a.log")
        .output()
        .unwrap();
    assert!(!third.status.success());
    assert!(String::from_utf8_lossy(&third.stderr).contains("does not exist"));

    worker.join().unwrap();
    drop(server);
}
