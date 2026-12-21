//! Installs the CLI bundled with the desktop app.
//!
//! Nothing is downloaded and no network request is made:
//!
//! * on macOS and Unix-like systems, `~/.local/bin/wtc` is a small launcher
//!   script that calls the bundled binary, so an app update updates the CLI too;
//! * on Windows, the bundled `wtc.exe` is copied to
//!   `%LOCALAPPDATA%\Worktree Cleaner\bin\wtc.exe`, because a Store-installed
//!   package lives under a versioned directory that changes on every update.
//!
//! An existing file that Worktree Cleaner did not install is reported as a
//! conflict instead of being overwritten. The replacement is written to a
//! temporary file in the destination directory and renamed into place, so a
//! failed write does not leave a half-written command behind.

use std::ffi::OsStr;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::Serialize;
use thiserror::Error;

/// Marker written into every Unix launcher, so a reinstall can tell its own
/// script from a user's executable with the same name.
pub const LAUNCHER_MARKER: &str = "worktree-cleaner-cli-launcher";

/// Companion file that records a Windows copy as ours. A copied `wtc.exe`
/// cannot carry a shebang header, and the user's `bin` folder is a shared
/// location, so the ownership record lives beside it.
const WINDOWS_OWNER_MARKER_FILE: &str = ".wtc-install-owner";
const WINDOWS_OWNER_MARKER: &str = "worktree-cleaner-cli-win";

const CLI_BINARY_NAME: &str = "wtc";
const LAUNCHER_NAME: &str = "wtc";

/// Where the CLI was installed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CliInstallOutcome {
    /// Full path of the installed command.
    pub path: String,
    /// Directory that holds the command, for the PATH hint.
    pub directory: String,
    /// Whether `directory` is already listed in the process's PATH.
    pub on_path: bool,
}

/// Why installing the CLI failed.
#[derive(Debug, Error)]
pub enum CliInstallError {
    #[error("the home directory could not be determined")]
    NoHome,
    #[error("the bundled CLI was not found or is not executable at {0}")]
    MissingBinary(String),
    #[error("{0} already exists and was not installed by Worktree Cleaner")]
    FileConflict(String),
    #[error("could not write {path}: {source}")]
    Io {
        path: String,
        #[source]
        source: std::io::Error,
    },
}

/// Whether this build's distribution channel cannot install the CLI.
///
/// The Mac App Store build is sandboxed and cannot write to the user's bin
/// folder. The desktop shell passes its compile-time channel, so a direct call
/// to the command is refused too, not only the disabled Settings button.
pub fn install_cli_unavailable_for_channel(channel: Option<&str>) -> bool {
    channel == Some("mas")
}

/// Installs the bundled CLI for the running application.
pub fn install_cli() -> Result<CliInstallOutcome, CliInstallError> {
    let executable = std::env::current_exe().map_err(|source| CliInstallError::Io {
        path: "current executable".to_string(),
        source,
    })?;
    let home = home_directory();
    let local_app_data = std::env::var_os("LOCALAPPDATA")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from);
    let path_env = std::env::var_os("PATH");
    install_cli_in(
        &executable,
        home.as_deref(),
        local_app_data.as_deref(),
        path_env.as_deref(),
        current_platform(),
    )
}

/// The platform whose command format and directory layout apply.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LauncherPlatform {
    Unix,
    Windows,
}

const fn current_platform() -> LauncherPlatform {
    if cfg!(windows) {
        LauncherPlatform::Windows
    } else {
        LauncherPlatform::Unix
    }
}

/// Where the CLI binary sits next to the running desktop executable.
pub fn bundled_cli_path(app_executable: &Path) -> PathBuf {
    let parent = app_executable.parent().unwrap_or_else(|| Path::new("."));
    parent.join(cli_binary_name(current_platform()))
}

fn install_cli_in(
    app_executable: &Path,
    home: Option<&Path>,
    local_app_data: Option<&Path>,
    path_env: Option<&OsStr>,
    platform: LauncherPlatform,
) -> Result<CliInstallOutcome, CliInstallError> {
    let sidecar = app_executable
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join(cli_binary_name(platform));
    ensure_sidecar_exists(&sidecar, platform)?;

    let directory =
        install_directory_for(platform, home, local_app_data).ok_or(CliInstallError::NoHome)?;
    let target = directory.join(launcher_name(platform));
    let marker = directory.join(WINDOWS_OWNER_MARKER_FILE);
    ensure_replaceable(&target, &marker, platform)?;

    fs::create_dir_all(&directory).map_err(|source| CliInstallError::Io {
        path: directory.display().to_string(),
        source,
    })?;
    match platform {
        LauncherPlatform::Unix => {
            let script = launcher_script(&sidecar);
            replace_file(&target, script.as_bytes(), platform, true)?;
        }
        LauncherPlatform::Windows => {
            // Record ownership before replacing the executable: if the copy
            // fails after this point, a retry still recognizes the directory
            // as ours instead of seeing an unowned file.
            replace_file(&marker, WINDOWS_OWNER_MARKER.as_bytes(), platform, false)?;
            let bytes = fs::read(&sidecar).map_err(|source| CliInstallError::Io {
                path: sidecar.display().to_string(),
                source,
            })?;
            replace_file(&target, &bytes, platform, false)?;
        }
    }

    let on_path = path_contains_directory(&directory, path_env, platform);
    Ok(CliInstallOutcome {
        path: target.display().to_string(),
        directory: directory.display().to_string(),
        on_path,
    })
}

const fn cli_binary_name(platform: LauncherPlatform) -> &'static str {
    match platform {
        LauncherPlatform::Unix => CLI_BINARY_NAME,
        LauncherPlatform::Windows => "wtc.exe",
    }
}

const fn launcher_name(platform: LauncherPlatform) -> &'static str {
    match platform {
        LauncherPlatform::Unix => LAUNCHER_NAME,
        LauncherPlatform::Windows => "wtc.exe",
    }
}

fn install_directory_for(
    platform: LauncherPlatform,
    home: Option<&Path>,
    local_app_data: Option<&Path>,
) -> Option<PathBuf> {
    match platform {
        LauncherPlatform::Unix => home.map(|home| home.join(".local").join("bin")),
        LauncherPlatform::Windows => local_app_data
            .map(Path::to_path_buf)
            .or_else(|| home.map(|home| home.join("AppData").join("Local")))
            .map(|base| base.join("Worktree Cleaner").join("bin")),
    }
}

fn ensure_sidecar_exists(
    sidecar: &Path,
    platform: LauncherPlatform,
) -> Result<(), CliInstallError> {
    let metadata = fs::metadata(sidecar)
        .map_err(|_| CliInstallError::MissingBinary(sidecar.display().to_string()))?;
    if !metadata.is_file() || !sidecar_is_executable(platform, &metadata) {
        return Err(CliInstallError::MissingBinary(
            sidecar.display().to_string(),
        ));
    }
    Ok(())
}

#[cfg(unix)]
fn sidecar_is_executable(platform: LauncherPlatform, metadata: &fs::Metadata) -> bool {
    use std::os::unix::fs::PermissionsExt;

    platform != LauncherPlatform::Unix || metadata.permissions().mode() & 0o111 != 0
}

#[cfg(not(unix))]
const fn sidecar_is_executable(_platform: LauncherPlatform, _metadata: &fs::Metadata) -> bool {
    true
}

fn ensure_replaceable(
    target: &Path,
    marker: &Path,
    platform: LauncherPlatform,
) -> Result<(), CliInstallError> {
    match fs::symlink_metadata(target) {
        Ok(metadata) => {
            let path = target.display().to_string();
            if !metadata.is_file() || metadata.file_type().is_symlink() {
                return Err(CliInstallError::FileConflict(path));
            }
            let owned = match platform {
                LauncherPlatform::Unix => fs::read_to_string(target)
                    .is_ok_and(|existing| existing.starts_with(&launcher_header())),
                LauncherPlatform::Windows => windows_marker_is_ours(marker),
            };
            if !owned {
                return Err(CliInstallError::FileConflict(path));
            }
            Ok(())
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(source) => Err(CliInstallError::Io {
            path: target.display().to_string(),
            source,
        }),
    }
}

fn windows_marker_is_ours(marker: &Path) -> bool {
    let Ok(metadata) = fs::symlink_metadata(marker) else {
        return false;
    };
    if !metadata.is_file() || metadata.file_type().is_symlink() {
        return false;
    }
    fs::read_to_string(marker).is_ok_and(|content| content.trim() == WINDOWS_OWNER_MARKER)
}

fn launcher_header() -> String {
    format!("#!/bin/sh\n# {LAUNCHER_MARKER}\n")
}

fn launcher_script(sidecar: &Path) -> String {
    let quoted = shell_quote(&sidecar.to_string_lossy());
    format!(
        "{}# Runs the Worktree Cleaner CLI bundled with the desktop app.\nexec {quoted} \"$@\"\n",
        launcher_header()
    )
}

fn shell_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}

/// Writes `bytes` to a fresh temporary file and moves it over `target`.
///
/// A Unix rename replaces the directory entry atomically and never follows a
/// symlink that races into place. Windows does not replace an existing file by
/// rename, so its own file is removed first; the temporary file is already
/// complete before the target is touched.
fn replace_file(
    target: &Path,
    bytes: &[u8],
    platform: LauncherPlatform,
    executable: bool,
) -> Result<(), CliInstallError> {
    let directory = target.parent().unwrap_or_else(|| Path::new("."));
    let file_name = target
        .file_name()
        .and_then(OsStr::to_str)
        .unwrap_or(LAUNCHER_NAME);
    let temp = write_temp_file(directory, file_name, bytes)?;
    if let Err(error) = set_executable_if(&temp, executable) {
        let _ = fs::remove_file(&temp);
        return Err(error);
    }
    if let Err(error) = clear_target_for_rename(target, platform) {
        let _ = fs::remove_file(&temp);
        return Err(error);
    }
    if let Err(source) = fs::rename(&temp, target) {
        let _ = fs::remove_file(&temp);
        return Err(CliInstallError::Io {
            path: target.display().to_string(),
            source,
        });
    }
    Ok(())
}

fn write_temp_file(
    directory: &Path,
    file_name: &str,
    bytes: &[u8],
) -> Result<PathBuf, CliInstallError> {
    let pid = std::process::id();
    for attempt in 0..100u32 {
        let candidate = directory.join(format!(".{file_name}.{pid}.{attempt}.tmp"));
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&candidate)
        {
            Ok(mut file) => {
                let written = file.write_all(bytes).and_then(|()| file.sync_all());
                drop(file);
                if let Err(source) = written {
                    let _ = fs::remove_file(&candidate);
                    return Err(CliInstallError::Io {
                        path: candidate.display().to_string(),
                        source,
                    });
                }
                return Ok(candidate);
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(source) => {
                return Err(CliInstallError::Io {
                    path: candidate.display().to_string(),
                    source,
                });
            }
        }
    }
    Err(CliInstallError::Io {
        path: directory.display().to_string(),
        source: std::io::Error::new(
            std::io::ErrorKind::AlreadyExists,
            "could not create a unique temporary file",
        ),
    })
}

fn set_executable_if(path: &Path, executable: bool) -> Result<(), CliInstallError> {
    if executable {
        set_executable(path)
    } else {
        Ok(())
    }
}

fn clear_target_for_rename(
    target: &Path,
    platform: LauncherPlatform,
) -> Result<(), CliInstallError> {
    if platform != LauncherPlatform::Windows {
        return Ok(());
    }
    remove_existing_file(target).map_err(|source| CliInstallError::Io {
        path: target.display().to_string(),
        source,
    })
}

fn remove_existing_file(path: &Path) -> std::io::Result<()> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

#[cfg(unix)]
fn set_executable(path: &Path) -> Result<(), CliInstallError> {
    use std::os::unix::fs::PermissionsExt;

    let metadata = fs::metadata(path).map_err(|source| CliInstallError::Io {
        path: path.display().to_string(),
        source,
    })?;
    let mut permissions = metadata.permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(path, permissions).map_err(|source| CliInstallError::Io {
        path: path.display().to_string(),
        source,
    })
}

#[cfg(not(unix))]
fn set_executable(_path: &Path) -> Result<(), CliInstallError> {
    Ok(())
}

fn path_contains_directory(
    directory: &Path,
    path_env: Option<&OsStr>,
    platform: LauncherPlatform,
) -> bool {
    let Some(path_env) = path_env else {
        return false;
    };
    let separator = match platform {
        LauncherPlatform::Unix => ':',
        LauncherPlatform::Windows => ';',
    };
    let fold_case = platform == LauncherPlatform::Windows;
    let wanted = normalize_for_path_compare(&directory.to_string_lossy(), fold_case);
    path_env.to_string_lossy().split(separator).any(|entry| {
        let entry = entry.trim().trim_matches('"');
        !entry.is_empty() && normalize_for_path_compare(entry, fold_case) == wanted
    })
}

fn normalize_for_path_compare(raw: &str, fold_case: bool) -> String {
    let mut key = raw.replace('\\', "/");
    if key.len() > 1 {
        let trimmed = key.trim_end_matches('/');
        key = if trimmed.is_empty() {
            "/".to_string()
        } else {
            trimmed.to_string()
        };
    }
    if fold_case {
        key.to_lowercase()
    } else {
        key
    }
}

fn home_directory() -> Option<PathBuf> {
    let variables: &[&str] = if cfg!(windows) {
        &["USERPROFILE", "HOME"]
    } else {
        &["HOME", "USERPROFILE"]
    };
    for variable in variables {
        if let Some(value) = std::env::var_os(variable).filter(|value| !value.is_empty()) {
            return Some(PathBuf::from(value));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    use std::os::unix::fs::PermissionsExt;

    #[cfg(unix)]
    fn write_executable(path: &Path, content: &[u8]) {
        fs::write(path, content).expect("write executable");
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).expect("make executable");
    }

    #[test]
    fn unix_launcher_quotes_the_sidecar_and_forwards_arguments() {
        let script = launcher_script(Path::new(
            "/Applications/Worktree Cleaner.app/Contents/MacOS/wtc",
        ));
        assert!(script.starts_with("#!/bin/sh\n"));
        assert!(script.starts_with(&launcher_header()));
        assert!(script.contains(LAUNCHER_MARKER));
        assert!(
            script.contains("exec '/Applications/Worktree Cleaner.app/Contents/MacOS/wtc' \"$@\"")
        );
    }

    #[test]
    fn unix_launcher_escapes_a_single_quote_in_the_path() {
        let script = launcher_script(Path::new(
            "/Users/o'neil/Worktree Cleaner.app/Contents/MacOS/wtc",
        ));
        assert!(script.contains("'/Users/o'\\''neil/Worktree Cleaner.app/Contents/MacOS/wtc'"));
    }

    #[test]
    fn windows_installs_the_bundled_exe_under_a_stable_name() {
        assert_eq!(launcher_name(LauncherPlatform::Unix), "wtc");
        assert_eq!(launcher_name(LauncherPlatform::Windows), "wtc.exe");
        assert_eq!(cli_binary_name(LauncherPlatform::Windows), "wtc.exe");
    }

    #[test]
    fn install_directories_follow_each_platform() {
        let home = Path::new("/Users/andy");
        assert_eq!(
            install_directory_for(LauncherPlatform::Unix, Some(home), None),
            Some(home.join(".local").join("bin"))
        );
        assert_eq!(
            install_directory_for(LauncherPlatform::Unix, None, None),
            None
        );
        let local = Path::new(r"C:\Users\Andy\AppData\Local");
        assert_eq!(
            install_directory_for(LauncherPlatform::Windows, Some(home), Some(local)),
            Some(local.join("Worktree Cleaner").join("bin"))
        );
        assert_eq!(
            install_directory_for(LauncherPlatform::Windows, None, Some(local)),
            Some(local.join("Worktree Cleaner").join("bin"))
        );
        assert_eq!(
            install_directory_for(LauncherPlatform::Windows, Some(home), None),
            Some(
                home.join("AppData")
                    .join("Local")
                    .join("Worktree Cleaner")
                    .join("bin")
            )
        );
        assert_eq!(
            install_directory_for(LauncherPlatform::Windows, None, None),
            None
        );
    }

    #[test]
    fn the_mas_channel_blocks_cli_installation() {
        assert!(install_cli_unavailable_for_channel(Some("mas")));
        assert!(!install_cli_unavailable_for_channel(Some("direct")));
        assert!(!install_cli_unavailable_for_channel(Some(
            "microsoft-store"
        )));
        assert!(!install_cli_unavailable_for_channel(None));
    }

    #[test]
    fn path_membership_handles_both_separators_and_case() {
        let unix_dir = Path::new("/home/andy/.local/bin");
        assert!(path_contains_directory(
            unix_dir,
            Some(OsStr::new("/usr/bin:/home/andy/.local/bin/")),
            LauncherPlatform::Unix
        ));
        assert!(!path_contains_directory(
            unix_dir,
            Some(OsStr::new("/usr/bin:/home/andy/.local/bin-other")),
            LauncherPlatform::Unix
        ));

        let windows_dir = Path::new(r"C:\Users\Andy\Worktree Cleaner\bin");
        assert!(path_contains_directory(
            windows_dir,
            Some(OsStr::new(
                r"C:\Windows;C:\Users\ANDY\Worktree Cleaner\bin\;"
            )),
            LauncherPlatform::Windows
        ));
        assert!(path_contains_directory(
            windows_dir,
            Some(OsStr::new(r#""C:\Users\Andy\Worktree Cleaner\bin""#)),
            LauncherPlatform::Windows
        ));
        assert!(!path_contains_directory(
            windows_dir,
            None,
            LauncherPlatform::Windows
        ));
    }

    #[cfg(unix)]
    #[test]
    fn install_writes_an_executable_launcher_and_reports_path_membership() {
        let temp = tempfile::TempDir::new().expect("temp dir");
        let home = temp.path().join("home");
        let app_dir = temp.path().join("app");
        fs::create_dir_all(&app_dir).expect("app dir");
        let app_exe = app_dir.join("worktree-cleaner");
        fs::write(&app_exe, b"app").expect("app exe");
        let sidecar = app_dir.join("wtc");
        write_executable(&sidecar, b"cli");

        let bin_dir = home.join(".local").join("bin");
        let path_value = format!("/usr/bin:{}", bin_dir.display());
        let path_env = OsStr::new(&path_value);
        let outcome = install_cli_in(
            &app_exe,
            Some(&home),
            None,
            Some(path_env),
            LauncherPlatform::Unix,
        )
        .expect("install");
        assert_eq!(PathBuf::from(&outcome.path), bin_dir.join("wtc"));
        assert!(outcome.on_path);
        let content = fs::read_to_string(bin_dir.join("wtc")).expect("read launcher");
        assert!(content.starts_with(&launcher_header()));
        assert!(content.contains(&sidecar.display().to_string()));

        let mode = fs::metadata(bin_dir.join("wtc"))
            .expect("metadata")
            .permissions()
            .mode();
        assert_ne!(mode & 0o111, 0);
    }

    #[cfg(unix)]
    #[test]
    fn reinstall_replaces_our_unix_launcher_with_the_new_target() {
        let temp = tempfile::TempDir::new().expect("temp dir");
        let home = temp.path().join("home");
        let first_app = temp.path().join("first");
        let second_app = temp.path().join("second");
        fs::create_dir_all(&first_app).expect("first app dir");
        fs::create_dir_all(&second_app).expect("second app dir");
        let first_exe = first_app.join("worktree-cleaner");
        let second_exe = second_app.join("worktree-cleaner");
        fs::write(&first_exe, b"app").expect("first exe");
        fs::write(&second_exe, b"app").expect("second exe");
        write_executable(&first_app.join("wtc"), b"cli");
        write_executable(&second_app.join("wtc"), b"cli");

        install_cli_in(
            &first_exe,
            Some(&home),
            None,
            Some(OsStr::new("/usr/bin")),
            LauncherPlatform::Unix,
        )
        .expect("first install");
        let outcome = install_cli_in(
            &second_exe,
            Some(&home),
            None,
            Some(OsStr::new("/usr/bin")),
            LauncherPlatform::Unix,
        )
        .expect("second install");
        let content =
            fs::read_to_string(home.join(".local").join("bin").join("wtc")).expect("read launcher");
        assert!(content.contains(&second_app.join("wtc").display().to_string()));
        assert!(!content.contains(&first_app.join("wtc").display().to_string()));
        assert_eq!(
            PathBuf::from(&outcome.path),
            home.join(".local").join("bin").join("wtc")
        );
    }

    #[cfg(unix)]
    #[test]
    fn install_refuses_to_overwrite_a_foreign_file() {
        let temp = tempfile::TempDir::new().expect("temp dir");
        let home = temp.path().join("home");
        let app_dir = temp.path().join("app");
        fs::create_dir_all(&app_dir).expect("app dir");
        fs::write(app_dir.join("worktree-cleaner"), b"app").expect("app exe");
        write_executable(&app_dir.join("wtc"), b"cli");
        let bin_dir = home.join(".local").join("bin");
        fs::create_dir_all(&bin_dir).expect("bin dir");
        fs::write(bin_dir.join("wtc"), "#!/bin/sh\necho mine\n").expect("foreign file");

        let error = install_cli_in(
            &app_dir.join("worktree-cleaner"),
            Some(&home),
            None,
            Some(OsStr::new("/usr/bin")),
            LauncherPlatform::Unix,
        )
        .expect_err("must refuse");
        assert!(matches!(error, CliInstallError::FileConflict(_)));
        assert_eq!(
            fs::read_to_string(bin_dir.join("wtc")).expect("read"),
            "#!/bin/sh\necho mine\n"
        );
    }

    #[cfg(unix)]
    #[test]
    fn install_refuses_a_file_that_only_mentions_the_marker_inside_its_body() {
        let temp = tempfile::TempDir::new().expect("temp dir");
        let home = temp.path().join("home");
        let app_dir = temp.path().join("app");
        fs::create_dir_all(&app_dir).expect("app dir");
        fs::write(app_dir.join("worktree-cleaner"), b"app").expect("app exe");
        write_executable(&app_dir.join("wtc"), b"cli");
        let bin_dir = home.join(".local").join("bin");
        fs::create_dir_all(&bin_dir).expect("bin dir");
        let foreign = format!("#!/bin/sh\necho {LAUNCHER_MARKER}\n");
        fs::write(bin_dir.join("wtc"), &foreign).expect("foreign file");

        let error = install_cli_in(
            &app_dir.join("worktree-cleaner"),
            Some(&home),
            None,
            Some(OsStr::new("/usr/bin")),
            LauncherPlatform::Unix,
        )
        .expect_err("must refuse");
        assert!(matches!(error, CliInstallError::FileConflict(_)));
        assert_eq!(
            fs::read_to_string(bin_dir.join("wtc")).expect("read"),
            foreign
        );
    }

    #[test]
    fn windows_install_copies_the_sidecar_and_recognizes_its_own_file() {
        let temp = tempfile::TempDir::new().expect("temp dir");
        let app_dir = temp.path().join("app");
        fs::create_dir_all(&app_dir).expect("app dir");
        let app_exe = app_dir.join("worktree-cleaner.exe");
        fs::write(&app_exe, b"app").expect("app exe");
        fs::write(app_dir.join("wtc.exe"), b"cli-v1").expect("sidecar");
        let local = temp.path().join("local");

        let outcome = install_cli_in(
            &app_exe,
            None,
            Some(&local),
            Some(OsStr::new(r"C:\Windows")),
            LauncherPlatform::Windows,
        )
        .expect("install uses LOCALAPPDATA without HOME");
        let bin_dir = local.join("Worktree Cleaner").join("bin");
        assert_eq!(PathBuf::from(&outcome.path), bin_dir.join("wtc.exe"));
        assert!(!outcome.on_path);
        assert_eq!(fs::read(bin_dir.join("wtc.exe")).expect("read"), b"cli-v1");
        assert!(windows_marker_is_ours(
            &bin_dir.join(WINDOWS_OWNER_MARKER_FILE)
        ));

        fs::write(app_dir.join("wtc.exe"), b"cli-v2").expect("updated sidecar");
        let outcome = install_cli_in(
            &app_exe,
            None,
            Some(&local),
            Some(OsStr::new(r"C:\Windows")),
            LauncherPlatform::Windows,
        )
        .expect("reinstall");
        assert_eq!(PathBuf::from(&outcome.path), bin_dir.join("wtc.exe"));
        assert_eq!(fs::read(bin_dir.join("wtc.exe")).expect("read"), b"cli-v2");
    }

    #[test]
    fn windows_install_refuses_an_unowned_exe() {
        let temp = tempfile::TempDir::new().expect("temp dir");
        let app_dir = temp.path().join("app");
        fs::create_dir_all(&app_dir).expect("app dir");
        let app_exe = app_dir.join("worktree-cleaner.exe");
        fs::write(&app_exe, b"app").expect("app exe");
        fs::write(app_dir.join("wtc.exe"), b"cli").expect("sidecar");
        let local = temp.path().join("local");
        let bin_dir = local.join("Worktree Cleaner").join("bin");
        fs::create_dir_all(&bin_dir).expect("bin dir");
        fs::write(bin_dir.join("wtc.exe"), b"foreign").expect("foreign exe");

        let error = install_cli_in(
            &app_exe,
            None,
            Some(&local),
            Some(OsStr::new(r"C:\Windows")),
            LauncherPlatform::Windows,
        )
        .expect_err("must refuse");
        assert!(matches!(error, CliInstallError::FileConflict(_)));
        assert_eq!(fs::read(bin_dir.join("wtc.exe")).expect("read"), b"foreign");
        assert!(!bin_dir.join(WINDOWS_OWNER_MARKER_FILE).exists());
    }

    #[cfg(unix)]
    #[test]
    fn install_reports_a_missing_or_non_executable_bundled_cli() {
        let temp = tempfile::TempDir::new().expect("temp dir");
        let app_dir = temp.path().join("app");
        fs::create_dir_all(&app_dir).expect("app dir");
        let app_exe = app_dir.join("worktree-cleaner");
        fs::write(&app_exe, b"app").expect("app exe");
        let error = install_cli_in(
            &app_exe,
            Some(temp.path()),
            None,
            Some(OsStr::new("/usr/bin")),
            LauncherPlatform::Unix,
        )
        .expect_err("missing sidecar");
        assert!(matches!(error, CliInstallError::MissingBinary(_)));

        let sidecar = app_dir.join("wtc");
        fs::write(&sidecar, b"cli").expect("sidecar");
        fs::set_permissions(&sidecar, fs::Permissions::from_mode(0o644)).expect("remove exec");
        let error = install_cli_in(
            &app_exe,
            Some(temp.path()),
            None,
            Some(OsStr::new("/usr/bin")),
            LauncherPlatform::Unix,
        )
        .expect_err("non-executable sidecar");
        assert!(matches!(error, CliInstallError::MissingBinary(_)));
    }
}
