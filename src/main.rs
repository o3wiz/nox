mod ui;
use anyhow::{Context, Result, bail, ensure};
use nox::{
    config::{self, Config},
    ipc::{self, IpcRequest, IpcResponse, OpenRequest, OpenResponse},
    stdin::{self, StdinSpool},
};
use std::{
    ffi::OsString,
    path::{Path, PathBuf},
};

const USAGE: &str = "\
Nox — native log explorer

Usage: nox [--config-dir DIR] [-n | --new-window] [FILE | - ...]
       nox --mcp [--config-dir DIR]
       nox --init-config DIR
       nox --migrate-config [DIR]
       nox --write-schemas DIR
       nox --check-config [--config-dir DIR]
       nox --version

Opening log files while Nox is already running adds them as new tabs in the
last-focused Nox window. Pass -n / --new-window to open a new window instead.
NOX_CONFIG_DIR selects a configuration directory. Missing files/fields use built-in defaults.
--mcp runs the Nox Model Context Protocol (MCP) server over stdio so AI coding agents
(Claude Code, Codex, Cursor, Antigravity, etc.) can filter, mark, highlight, and present
log findings directly in Nox.
--migrate-config adds missing config files/fields/keybindings and updates schemas in an existing
configuration directory (default: $NOX_CONFIG_DIR, ~/.config/nox on macOS/Linux, or
%APPDATA%/nox on Windows) without removing existing fields.
Piped or redirected standard input is opened automatically when no files are given,
or explicitly with -. Use -- before filenames starting with a dash.";

#[derive(Clone, Debug, PartialEq, Eq)]
enum CliInput {
    File(PathBuf),
    Stdin,
}

#[derive(Debug, PartialEq, Eq)]
enum CliAction {
    Help,
    Version,
    Mcp {
        directory: Option<PathBuf>,
    },
    InitConfig(PathBuf),
    WriteSchemas(PathBuf),
    MigrateConfig {
        directory: Option<PathBuf>,
        explicit_config_dir: bool,
        migrate_dir: Option<PathBuf>,
    },
    CheckConfig {
        directory: Option<PathBuf>,
    },
    Run {
        directory: Option<PathBuf>,
        inputs: Vec<CliInput>,
        new_window: bool,
        macos_launch_services: bool,
    },
}

fn parse_cli_args(
    args: impl IntoIterator<Item = OsString>,
    env_config_dir: Option<OsString>,
) -> Result<CliAction> {
    let mut args = args.into_iter().peekable();
    let mut directory = env_config_dir
        .filter(|value| !value.is_empty())
        .map(PathBuf::from);
    let mut explicit_config_dir = false;
    let mut inputs = Vec::new();
    let mut new_window = false;
    let mut macos_launch_services = false;
    let mut validate = false;
    let mut migrate = false;
    let mut migrate_dir = None;
    let mut mcp = false;

    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--help" | "-h") => return Ok(CliAction::Help),
            Some("--version" | "-V") => return Ok(CliAction::Version),
            Some("--mcp") => mcp = true,
            Some("--new-window" | "-n") => new_window = true,
            Some("--config-dir") => {
                directory = Some(PathBuf::from(
                    args.next().context("--config-dir requires a directory")?,
                ));
                explicit_config_dir = true;
            }
            Some("--init-config") => {
                let path =
                    PathBuf::from(args.next().context("--init-config requires a directory")?);
                return Ok(CliAction::InitConfig(path));
            }
            Some("--migrate-config") => {
                migrate = true;
                if let Some(next) = args.peek()
                    && !next.to_str().is_some_and(|option| option.starts_with('-'))
                {
                    migrate_dir = Some(PathBuf::from(args.next().unwrap()));
                }
            }
            Some("--write-schemas") => {
                let path = PathBuf::from(
                    args.next()
                        .context("--write-schemas requires a directory")?,
                );
                return Ok(CliAction::WriteSchemas(path));
            }
            Some("--check-config") => validate = true,
            Some("--") => {
                inputs.extend(args.map(|path| CliInput::File(PathBuf::from(path))));
                break;
            }
            Some("-") => {
                if !inputs.contains(&CliInput::Stdin) {
                    inputs.push(CliInput::Stdin);
                }
            }
            // macOS LaunchServices may pass `-psn_0_*` when opening a `.app` bundle.
            Some(option) if cfg!(target_os = "macos") && option.starts_with("-psn_") => {
                macos_launch_services = true;
            }
            Some(option) if option.starts_with('-') => {
                bail!("Unknown option: {option}. Use --help.")
            }
            _ => inputs.push(CliInput::File(PathBuf::from(arg))),
        }
    }

    if mcp {
        ensure!(
            !migrate && !validate && !new_window,
            "--mcp cannot be combined with --migrate-config, --check-config, or --new-window"
        );
        ensure!(inputs.is_empty(), "--mcp does not accept file arguments");
        return Ok(CliAction::Mcp { directory });
    }

    if migrate {
        ensure!(
            !validate && !new_window,
            "--migrate-config cannot be combined with --check-config or --new-window"
        );
        ensure!(
            inputs.is_empty(),
            "--migrate-config accepts at most one directory"
        );
        return Ok(CliAction::MigrateConfig {
            directory,
            explicit_config_dir,
            migrate_dir,
        });
    }

    if validate {
        ensure!(
            !new_window,
            "--check-config cannot be combined with --new-window"
        );
        return Ok(CliAction::CheckConfig { directory });
    }

    Ok(CliAction::Run {
        directory,
        inputs,
        new_window,
        macos_launch_services,
    })
}

fn resolve_explicit_inputs(cli_inputs: Vec<CliInput>, has_piped_stdin: bool) -> Vec<CliInput> {
    if !cli_inputs.is_empty() {
        return cli_inputs;
    }
    if has_piped_stdin {
        return vec![CliInput::Stdin];
    }
    Vec::new()
}

fn should_forward_to_running_instance(
    resolved: &[CliInput],
    new_window: bool,
    macos_app_bundle_empty_launch: bool,
) -> bool {
    if resolved
        .iter()
        .any(|input| matches!(input, CliInput::Stdin))
    {
        return false;
    }
    if resolved.is_empty() && !new_window && macos_app_bundle_empty_launch {
        return false;
    }
    true
}

fn is_macos_app_bundle_launch(saw_psn: bool) -> bool {
    #[cfg(target_os = "macos")]
    {
        use std::io::IsTerminal;
        if saw_psn {
            return true;
        }
        if std::io::stdin().is_terminal() {
            return false;
        }
        std::env::current_exe()
            .ok()
            .is_some_and(|exe| exe.to_string_lossy().contains(".app/Contents/MacOS/"))
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = saw_psn;
        false
    }
}

fn try_forward_to_running_instance(
    resolved: &[CliInput],
    new_window: bool,
    save_dir: Option<&Path>,
) -> bool {
    let mut paths = Vec::with_capacity(resolved.len());
    for input in resolved {
        let CliInput::File(path) = input else {
            return false;
        };
        let normalized = ipc::normalize_path_for_comparison(path);
        let Some(utf8) = normalized.to_str() else {
            return false;
        };
        paths.push(utf8.to_owned());
    }
    let config_dir = match save_dir {
        Some(dir) => {
            let normalized = ipc::normalize_path_for_comparison(dir);
            let Some(utf8) = normalized.to_str() else {
                return false;
            };
            Some(utf8.to_owned())
        }
        None => None,
    };
    let endpoint = ipc::default_endpoint_path();
    let request = IpcRequest::Open(OpenRequest {
        paths,
        new_window,
        config_dir,
    });
    matches!(
        ipc::send_request(&endpoint, &request),
        Ok(IpcResponse::Open(OpenResponse { accepted: true, .. }))
    )
}

fn main() {
    if let Err(error) = start() {
        eprintln!("nox: {error:#}");
        std::process::exit(1);
    }
}

fn start() -> Result<()> {
    match parse_cli_args(
        std::env::args_os().skip(1),
        std::env::var_os("NOX_CONFIG_DIR"),
    )? {
        CliAction::Help => {
            println!("{USAGE}");
            Ok(())
        }
        CliAction::Version => {
            println!("nox {}", nox::APP_VERSION);
            Ok(())
        }
        CliAction::Mcp { directory } => nox::mcp::run_stdio(directory),
        CliAction::InitConfig(path) => {
            config::write_defaults(&path)?;
            println!("Created configuration in {}", path.display());
            Ok(())
        }
        CliAction::WriteSchemas(path) => {
            config::write_schemas(&path)?;
            println!("Generated schemas in {}", path.display());
            Ok(())
        }
        CliAction::MigrateConfig {
            directory,
            explicit_config_dir,
            migrate_dir,
        } => {
            if let Some(path) = migrate_dir {
                ensure!(
                    !explicit_config_dir,
                    "Specify either --migrate-config DIR or --config-dir DIR, not both"
                );
                let report = config::migrate_config(&path)?;
                println!("{}", report.summary(&path));
                return Ok(());
            }
            if explicit_config_dir {
                let path = directory.expect("explicit --config-dir sets directory");
                let report = config::migrate_config(&path)?;
                println!("{}", report.summary(&path));
                return Ok(());
            }
            let path = config::default_config_dir().context(
                "Unable to determine default configuration directory; pass --migrate-config DIR or set NOX_CONFIG_DIR",
            )?;
            if !path.exists() {
                println!(
                    "No existing configuration in {}; skipping migration",
                    path.display()
                );
                return Ok(());
            }
            let report = config::migrate_config(&path)?;
            println!("{}", report.summary(&path));
            Ok(())
        }
        CliAction::CheckConfig { directory } => {
            let config = Config::load(directory.as_deref())?;
            ui::keybindings(&config).context("Invalid keyboard.json")?;
            let warnings = config.warnings();
            for warning in &warnings {
                eprintln!("nox: warning: {warning}");
            }
            if warnings.is_empty() {
                println!("Configuration valid (7 sections)");
            } else {
                println!(
                    "Configuration valid (7 sections, {} warning(s))",
                    warnings.len()
                );
            }
            Ok(())
        }
        CliAction::Run {
            directory,
            inputs,
            new_window,
            macos_launch_services,
        } => {
            let (load_dir, save_dir) = config::resolve_run_config_dirs(directory);
            let has_piped_stdin = inputs.is_empty() && stdin::has_piped_input();
            let resolved = resolve_explicit_inputs(inputs, has_piped_stdin);
            if should_forward_to_running_instance(
                &resolved,
                new_window,
                is_macos_app_bundle_launch(macos_launch_services),
            ) && try_forward_to_running_instance(&resolved, new_window, save_dir.as_deref())
            {
                return Ok(());
            }
            let config = Config::load(load_dir.as_deref())?;
            ui::keybindings(&config).context("Invalid keyboard.json")?;
            for warning in config.warnings() {
                eprintln!("nox: warning: {warning}");
            }
            let mut sources = Vec::with_capacity(resolved.len());
            for input in resolved {
                match input {
                    CliInput::File(path) => sources.push(ui::InputSource::File(path)),
                    CliInput::Stdin => sources.push(ui::InputSource::Stdin(
                        StdinSpool::spawn_stdin().context("Cannot read piped standard input")?,
                    )),
                }
            }
            ui::run(config, save_dir, sources, new_window)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn os(args: &[&str]) -> Vec<OsString> {
        args.iter().map(OsString::from).collect()
    }

    #[test]
    fn parses_dash_as_stdin_and_deduplicates_repeated_dashes() {
        assert_eq!(
            parse_cli_args(os(&["-"]), None).unwrap(),
            CliAction::Run {
                directory: None,
                inputs: vec![CliInput::Stdin],
                new_window: false,
                macos_launch_services: false,
            }
        );

        assert_eq!(
            parse_cli_args(os(&["-", "app.log", "-"]), None).unwrap(),
            CliAction::Run {
                directory: None,
                inputs: vec![CliInput::Stdin, CliInput::File(PathBuf::from("app.log"))],
                new_window: false,
                macos_launch_services: false,
            }
        );

        assert_eq!(
            parse_cli_args(os(&["a.log", "-", "b.log"]), None).unwrap(),
            CliAction::Run {
                directory: None,
                inputs: vec![
                    CliInput::File(PathBuf::from("a.log")),
                    CliInput::Stdin,
                    CliInput::File(PathBuf::from("b.log")),
                ],
                new_window: false,
                macos_launch_services: false,
            }
        );
    }

    #[test]
    fn treats_dash_after_double_dash_as_literal_filename() {
        assert_eq!(
            parse_cli_args(os(&["--", "-"]), None).unwrap(),
            CliAction::Run {
                directory: None,
                inputs: vec![CliInput::File(PathBuf::from("-"))],
                new_window: false,
                macos_launch_services: false,
            }
        );
    }

    #[test]
    fn parses_multiple_log_files_with_options_and_double_dash() {
        assert_eq!(
            parse_cli_args(
                os(&["--config-dir", "cfg", "a.log", "b.log", "--", "-c.log"]),
                None,
            )
            .unwrap(),
            CliAction::Run {
                directory: Some(PathBuf::from("cfg")),
                inputs: vec![
                    CliInput::File(PathBuf::from("a.log")),
                    CliInput::File(PathBuf::from("b.log")),
                    CliInput::File(PathBuf::from("-c.log")),
                ],
                new_window: false,
                macos_launch_services: false,
            }
        );
    }

    #[test]
    fn parses_new_window_flag_and_rejects_incompatible_combinations() {
        assert_eq!(
            parse_cli_args(os(&["-n", "app.log"]), None).unwrap(),
            CliAction::Run {
                directory: None,
                inputs: vec![CliInput::File(PathBuf::from("app.log"))],
                new_window: true,
                macos_launch_services: false,
            }
        );
        assert_eq!(
            parse_cli_args(os(&["--new-window"]), None).unwrap(),
            CliAction::Run {
                directory: None,
                inputs: Vec::new(),
                new_window: true,
                macos_launch_services: false,
            }
        );
        assert!(parse_cli_args(os(&["--mcp", "--new-window"]), None).is_err());
        assert!(parse_cli_args(os(&["--check-config", "-n"]), None).is_err());
        assert!(parse_cli_args(os(&["--migrate-config", "--new-window"]), None).is_err());
    }

    #[test]
    fn forwarding_policy_skips_stdin_and_empty_macos_bundle_launches() {
        assert!(should_forward_to_running_instance(
            &[CliInput::File(PathBuf::from("a.log"))],
            false,
            true,
        ));
        assert!(should_forward_to_running_instance(&[], true, true));
        assert!(should_forward_to_running_instance(&[], false, false));
        assert!(!should_forward_to_running_instance(&[], false, true));
        assert!(!should_forward_to_running_instance(
            &[CliInput::Stdin],
            false,
            false,
        ));
        assert!(!should_forward_to_running_instance(
            &[CliInput::File(PathBuf::from("a.log")), CliInput::Stdin],
            false,
            false,
        ));
    }

    #[test]
    fn resolves_piped_stdin_only_when_no_cli_inputs_are_provided() {
        assert_eq!(resolve_explicit_inputs(vec![], true), vec![CliInput::Stdin]);
        assert_eq!(resolve_explicit_inputs(vec![], false), Vec::new());
        assert_eq!(
            resolve_explicit_inputs(vec![CliInput::File(PathBuf::from("cli.log"))], true),
            vec![CliInput::File(PathBuf::from("cli.log"))]
        );
        assert_eq!(
            resolve_explicit_inputs(
                vec![CliInput::Stdin, CliInput::File(PathBuf::from("cli.log"))],
                false,
            ),
            vec![CliInput::Stdin, CliInput::File(PathBuf::from("cli.log"))]
        );
    }

    #[test]
    fn rejects_dash_with_migrate_config() {
        assert!(parse_cli_args(os(&["--migrate-config", "-"]), None).is_err());
    }

    #[test]
    fn parses_mcp_flag_and_rejects_incompatible_arguments() {
        assert_eq!(
            parse_cli_args(os(&["--mcp"]), None).unwrap(),
            CliAction::Mcp { directory: None }
        );
        assert_eq!(
            parse_cli_args(os(&["--mcp", "--config-dir", "cfg"]), None).unwrap(),
            CliAction::Mcp {
                directory: Some(PathBuf::from("cfg")),
            }
        );
        assert!(parse_cli_args(os(&["--mcp", "app.log"]), None).is_err());
        assert!(parse_cli_args(os(&["--mcp", "--check-config"]), None).is_err());
        assert!(parse_cli_args(os(&["--mcp", "--migrate-config"]), None).is_err());
    }
}
