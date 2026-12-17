use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::thread;
use std::time::{Duration, Instant};

struct Project {
    parent: PathBuf,
    root: PathBuf,
    xdg_config: PathBuf,
    xdg_cache: PathBuf,
}

impl Project {
    fn new() -> Self {
        let parent = std::env::temp_dir().join(format!(
            "licencify-runtime-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let root = parent.join("project");
        let xdg_config = parent.join("xdg-config");
        let xdg_cache = parent.join("xdg-cache");
        fs::create_dir_all(&root).unwrap();
        fs::create_dir_all(&xdg_config).unwrap();
        fs::create_dir_all(&xdg_cache).unwrap();
        let status = Command::new("git")
            .arg("init")
            .current_dir(&root)
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .status()
            .unwrap();
        assert!(status.success());
        Self {
            parent,
            root,
            xdg_config,
            xdg_cache,
        }
    }

    fn run(&self, args: &[&str]) -> Output {
        self.run_with(args, &[])
    }

    fn run_with(&self, args: &[&str], env: &[(&str, &str)]) -> Output {
        let mut cmd = self.command(args);
        for (key, value) in env {
            cmd.env(key, value);
        }
        cmd.output().expect("run licencify")
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_licencify"));
        cmd.args(args)
            .current_dir(&self.root)
            .env("XDG_CONFIG_HOME", &self.xdg_config)
            .env("XDG_CACHE_HOME", &self.xdg_cache)
            .env("GIT_CONFIG_GLOBAL", self.parent.join("gitconfig"))
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("LC_ALL", "en_US.UTF-8")
            .env_remove("LANG")
            .env_remove("LC_MESSAGES")
            .env_remove("LANGUAGE")
            .env_remove("PRJ_ROOT")
            .env_remove("PRJ_CONFIG_HOME")
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .env_remove("LICENCIFY_NO_INPUT")
            .env_remove("LICENCIFY_SPDX_URL")
            .env_remove("NO_COLOR")
            .env_remove("CLICOLOR_FORCE")
            .env_remove("FORCE_COLOR");
        cmd
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.parent);
    }
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn code(output: &Output) -> i32 {
    output.status.code().unwrap_or(127)
}

#[test]
fn verbose_and_quiet_are_global_and_mutually_exclusive() {
    let project = Project::new();

    let both = project.run(&["--verbose", "--quiet", "licence", "list", "--limit", "1"]);
    assert_eq!(code(&both), 2, "{}", text(&both.stderr));
    let stderr = text(&both.stderr);
    assert!(
        stderr.contains("verbose") && stderr.contains("quiet"),
        "{stderr}"
    );

    let shorts = project.run(&["licence", "list", "-v", "-q"]);
    assert_eq!(code(&shorts), 2, "{}", text(&shorts.stderr));

    fs::create_dir_all(project.root.join(".config/licencify")).unwrap();
    fs::write(
        project.root.join(".config/licencify/config.toml"),
        "version = 1\nlicencify-version = 1\n\n[default]\nauthor = \"Ada Lovelace\"\n",
    )
    .unwrap();
    let verbose = project.run(&["--verbose", "config", "list"]);
    assert_eq!(code(&verbose), 0, "{}", text(&verbose.stderr));
    assert!(
        text(&verbose.stderr).contains("setting ") && text(&verbose.stderr).contains("author"),
        "{}",
        text(&verbose.stderr)
    );
    assert!(!text(&verbose.stdout).contains("setting "));

    let quiet = project.run(&["config", "get", "not-a-real-key", "--quiet"]);
    assert_eq!(code(&quiet), 0, "{}", text(&quiet.stderr));
    assert!(
        !text(&quiet.stderr).to_ascii_lowercase().contains("warning"),
        "{}",
        text(&quiet.stderr)
    );
}

#[test]
fn year_and_format_are_long_only_and_help_has_examples() {
    let project = Project::new();

    let short_year = project.run(&["licence", "add", "MIT", "--year"]);
    assert_eq!(code(&short_year), 2, "{}", text(&short_year.stderr));
    let short_format = project.run(&["licence", "add", "MIT", "-f", "txt"]);
    assert_eq!(code(&short_format), 2, "{}", text(&short_format.stderr));

    let help = project.run(&["--help"]);
    assert_eq!(code(&help), 0, "{}", text(&help.stderr));
    let root = text(&help.stdout);
    assert!(root.contains("Examples:"), "{root}");
    assert!(root.contains("licencify init"), "{root}");
    assert!(root.contains("licencify licence list --limit 20"), "{root}");
    assert!(!root.contains("licencify add"), "{root}");

    let add_help = text(&project.run(&["licence", "add", "--help"]).stdout);
    assert!(add_help.contains("Examples:"), "{add_help}");
    assert!(add_help.contains("--year"), "{add_help}");
    assert!(add_help.contains("-y, --yes"), "{add_help}");
    assert!(add_help.contains("--dry-run"), "{add_help}");
    assert!(!add_help.contains("-y, --year"), "{add_help}");
    assert!(!add_help.contains("-f, --format"), "{add_help}");

    let refused = project.run(&[
        "licence",
        "add",
        "MIT",
        "--author",
        "Ada Lovelace",
        "--year",
        "2026",
    ]);
    assert_eq!(code(&refused), 2, "{}", text(&refused.stderr));
    assert!(!project.root.join("LICENSES/MIT.txt").exists());

    let preview = project.run(&[
        "--json",
        "licence",
        "add",
        "MIT",
        "--author",
        "Ada Lovelace",
        "--year",
        "2026",
        "--dry-run",
    ]);
    assert_eq!(code(&preview), 0, "{}", text(&preview.stderr));
    let preview_json: serde_json::Value = serde_json::from_str(text(&preview.stdout).trim())
        .unwrap_or_else(|err| panic!("{err}\n{}", text(&preview.stdout)));
    assert_eq!(preview_json["dry_run"], true);
    assert!(
        preview_json["files"][0]["path"]
            .as_str()
            .unwrap_or("")
            .contains("MIT.txt"),
        "{preview_json}"
    );
    assert!(!project.root.join("LICENSES").exists());

    let written = project.run(&[
        "licence",
        "add",
        "MIT",
        "--author",
        "Ada Lovelace",
        "--year",
        "2026",
        "--format",
        "txt",
        "--yes",
    ]);
    assert_eq!(code(&written), 0, "{}", text(&written.stderr));
    let licence = fs::read_to_string(project.root.join("LICENSES/MIT.txt")).unwrap();
    assert!(licence.contains("2026"), "{licence}");
    assert!(licence.contains("Ada Lovelace"), "{licence}");
}

#[test]
fn no_input_fails_fast_when_required_input_is_missing() {
    let project = Project::new();
    let args = ["cache", "clear", "--no-input"];

    let flagged = run_bounded(&project, &args);
    assert_eq!(code(&flagged), 2, "{}", text(&flagged.stderr));
    let stderr = text(&flagged.stderr);
    assert!(stderr.contains("--yes"), "{stderr}");

    let from_env = project.run_with(&["cache", "clear"], &[("LICENCIFY_NO_INPUT", "1")]);
    assert_eq!(code(&from_env), 2, "{}", text(&from_env.stderr));
    assert!(
        text(&from_env.stderr).contains("--yes"),
        "{}",
        text(&from_env.stderr)
    );
}

fn run_bounded(project: &Project, args: &[&str]) -> Output {
    let mut child = project
        .command(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn licencify");
    let started = Instant::now();
    loop {
        if let Some(status) = child.try_wait().unwrap() {
            let mut stdout = Vec::new();
            let mut stderr = Vec::new();
            if let Some(mut out) = child.stdout.take() {
                out.read_to_end(&mut stdout).ok();
            }
            if let Some(mut err) = child.stderr.take() {
                err.read_to_end(&mut stderr).ok();
            }
            return Output {
                status,
                stdout,
                stderr,
            };
        }
        if started.elapsed() > Duration::from_secs(5) {
            let _ = child.kill();
            panic!("licencify kept waiting for input");
        }
        thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn exit_codes_distinguish_success_failure_usage_and_upstream() {
    let project = Project::new();

    let ok = project.run(&["licence", "list", "--limit", "1"]);
    assert_eq!(code(&ok), 0, "{}", text(&ok.stderr));

    let missing = project.run(&["licence", "detect"]);
    assert_eq!(code(&missing), 1, "{}", text(&missing.stderr));
    assert!(text(&missing.stderr).contains("No license file found"));

    let usage = project.run(&["--not-a-flag"]);
    assert_eq!(code(&usage), 2, "{}", text(&usage.stderr));

    let refused = serve_once("503 Service Unavailable", "{\"error\":\"unavailable\"}");
    let transient = project.run_with(&["cache", "update"], &[("LICENCIFY_SPDX_URL", &refused)]);
    assert_eq!(code(&transient), 75, "{}", text(&transient.stderr));

    let missing_upstream = serve_once("404 Not Found", "{\"error\":\"missing\"}");
    let permanent = project.run_with(
        &["cache", "update"],
        &[("LICENCIFY_SPDX_URL", &missing_upstream)],
    );
    assert_eq!(code(&permanent), 1, "{}", text(&permanent.stderr));
}

#[test]
fn json_stdout_keeps_warnings_and_progress_on_stderr() {
    let project = Project::new();

    let listed = project.run(&["--json", "licence", "list", "--limit", "1"]);
    assert_eq!(code(&listed), 0, "{}", text(&listed.stderr));
    let stdout = text(&listed.stdout);
    let parsed: serde_json::Value = serde_json::from_str(stdout.trim()).expect(&stdout);
    let rows = parsed.as_array().expect(&stdout);
    assert_eq!(rows.len(), 1, "{stdout}");
    assert!(rows[0]["id"].as_str().is_some(), "{stdout}");
    assert!(!stdout.contains("licenses found"), "{stdout}");
    assert!(!text(&listed.stderr).contains("licenses found"));

    let warned = project.run(&["--json", "config", "get", "not-a-real-key"]);
    assert_eq!(code(&warned), 0, "{}", text(&warned.stderr));
    let warned_stdout = text(&warned.stdout);
    let body: serde_json::Value =
        serde_json::from_str(warned_stdout.trim()).unwrap_or_else(|_| panic!("{warned_stdout}"));
    assert_eq!(body["key"], "not-a-real-key");
    assert!(body["value"].is_null());
    assert!(text(&warned.stderr).contains("Warning:"));
    assert!(!text(&warned.stdout).contains("Warning"));

    let cache = project.xdg_cache.join("licencify").join("SPDX-Cache");
    fs::create_dir_all(&cache).unwrap();
    fs::write(
        cache.join("licenses.json"),
        r#"{"licenses":[{"licenseId":"MIT","name":"MIT License","isOsiApproved":true}]}"#,
    )
    .unwrap();
    let url = serve_once(
        "200 OK",
        r#"{"licenseId":"MIT","name":"MIT License","licenseText":"MIT test body"}"#,
    );
    let fetched = project.run_with(&["cache", "fetch"], &[("LICENCIFY_SPDX_URL", &url)]);
    assert_eq!(code(&fetched), 0, "{}", text(&fetched.stderr));
    assert!(
        text(&fetched.stderr).contains("Fetching"),
        "progress must be on stderr: {}",
        text(&fetched.stderr)
    );
    assert!(
        !text(&fetched.stdout).contains("Fetching"),
        "progress must not be on stdout: {}",
        text(&fetched.stdout)
    );
}

#[test]
fn no_color_disables_ansi_on_tty_and_non_tty() {
    let project = Project::new();

    let plain = project.run(&["licence", "detect"]);
    assert_eq!(code(&plain), 1);
    assert!(
        !text(&plain.stderr).contains('\u{1b}'),
        "{}",
        text(&plain.stderr)
    );

    let forced = project.run_with(&["licence", "detect"], &[("CLICOLOR_FORCE", "1")]);
    assert_eq!(code(&forced), 1);
    assert!(
        text(&forced.stderr).contains('\u{1b}'),
        "forced color on a pipe: {}",
        text(&forced.stderr)
    );

    let suppressed = project.run_with(
        &["licence", "detect"],
        &[("CLICOLOR_FORCE", "1"), ("NO_COLOR", "1")],
    );
    assert_eq!(code(&suppressed), 1);
    assert!(
        !text(&suppressed.stderr).contains('\u{1b}'),
        "NO_COLOR on a pipe: {}",
        text(&suppressed.stderr)
    );

    let tty = pty_detect(&project, false);
    assert!(tty.contains('\u{1b}'), "TTY output should use ANSI: {tty}");
    let tty_plain = pty_detect(&project, true);
    assert!(
        !tty_plain.contains('\u{1b}'),
        "NO_COLOR on a TTY: {tty_plain}"
    );
}

#[test]
fn failed_atomic_write_leaves_the_existing_file_intact() {
    let project = Project::new();
    let dir = project.root.join(".config/licencify");
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("config.toml");
    let original = "\
#:schema https://raw.githubusercontent.com/MRDGH2821/Licencify/main/schema/config.json

[default]
author = \"Keep me\"
";
    fs::write(&path, original).unwrap();

    let mode = fs::Permissions::from_mode(0o555);
    fs::set_permissions(&dir, mode).unwrap();
    let _restore = DirMode { dir: dir.clone() };

    let output = project.run(&["config", "set", "author=\"Changed\""]);
    assert_ne!(code(&output), 0, "{}", text(&output.stdout));
    assert_eq!(fs::read_to_string(&path).unwrap(), original);
}

#[test]
fn licence_add_failed_write_leaves_the_existing_file_intact() {
    let project = Project::new();
    let dir = project.root.join("LICENSES");
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("LicenseRef-Proprietary.txt");
    let original = "keep this notice\n";
    fs::write(&path, original).unwrap();
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o555)).unwrap();
    let _restore = DirMode { dir: dir.clone() };

    let output = project.run(&[
        "licence",
        "add",
        "proprietary",
        "--author",
        "Ada Lovelace",
        "--year",
        "2026",
        "--yes",
    ]);
    assert_ne!(code(&output), 0, "{}", text(&output.stdout));
    assert_eq!(fs::read_to_string(&path).unwrap(), original);
}

#[test]
fn licence_add_uses_the_author_from_every_nested_config_name() {
    for rel in [
        "licencify.toml",
        ".licencify.toml",
        ".config/licencify.toml",
        ".config/.licencify.toml",
        ".config/licencify/config.toml",
    ] {
        let project = Project::new();
        let path = project.root.join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(
            &path,
            "version = 1\nlicencify-version = 1\n\n[default]\nauthor = \"Ada Lovelace\"\nyear = \"2026\"\n",
        )
        .unwrap();

        let output = project.run(&["licence", "add", "proprietary", "--yes"]);

        assert_eq!(code(&output), 0, "{rel}: {}", text(&output.stderr));
        let licence =
            fs::read_to_string(project.root.join("LICENSES/LicenseRef-Proprietary.txt")).unwrap();
        assert!(
            licence.contains("Ada Lovelace"),
            "{rel} did not supply the author:\n{licence}"
        );
    }
}

#[test]
fn project_root_follows_each_supported_vcs_marker() {
    for marker in [".hg", ".jj", ".fossil-settings", ".pijul"] {
        let parent = std::env::temp_dir().join(format!(
            "licencify-root-{}-{}-{}",
            marker.trim_start_matches('.'),
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let root = parent.join("repo");
        let nested = root.join("src");
        let xdg = parent.join("xdg");
        fs::create_dir_all(&nested).unwrap();
        fs::create_dir_all(&xdg).unwrap();
        fs::create_dir_all(root.join(marker)).unwrap();
        fs::write(
            root.join(".licencify.toml"),
            "version = 1\nlicencify-version = 1\n\n[default]\nauthor = \"Ada Lovelace\"\n",
        )
        .unwrap();

        let output = Command::new(env!("CARGO_BIN_EXE_licencify"))
            .args(["config", "get", "author"])
            .current_dir(&nested)
            .env("XDG_CONFIG_HOME", &xdg)
            .env_remove("PRJ_ROOT")
            .env_remove("PRJ_CONFIG_HOME")
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .output()
            .unwrap();
        let _ = fs::remove_dir_all(&parent);
        assert_eq!(code(&output), 0, "{marker}: {}", text(&output.stderr));
        assert!(
            text(&output.stdout).contains("Ada Lovelace"),
            "{marker}: {}",
            text(&output.stdout)
        );
    }
}

struct DirMode {
    dir: PathBuf,
}

impl Drop for DirMode {
    fn drop(&mut self) {
        let _ = fs::set_permissions(&self.dir, fs::Permissions::from_mode(0o755));
    }
}

fn serve_once(status: &str, body: &str) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let status = status.to_string();
    let body = body.to_string();
    thread::spawn(move || {
        let _ = listener.set_nonblocking(false);
        if let Ok((mut stream, _)) = listener.accept() {
            let mut buf = [0u8; 2048];
            let _ = stream.read(&mut buf);
            let response = format!(
                "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = stream.write_all(response.as_bytes());
        }
    });
    format!("http://{addr}")
}

fn pty_detect(project: &Project, no_color: bool) -> String {
    let script = r#"
import os, pty, sys
bin, cwd, xdg_config, xdg_cache, no_color = sys.argv[1:]
env = os.environ.copy()
for key in ("NO_COLOR", "CLICOLOR_FORCE", "FORCE_COLOR", "LICENCIFY_NO_INPUT", "GIT_DIR", "GIT_WORK_TREE"):
    env.pop(key, None)
env["XDG_CONFIG_HOME"] = xdg_config
env["XDG_CACHE_HOME"] = xdg_cache
env["LC_ALL"] = "C"
if no_color == "1":
    env["NO_COLOR"] = "1"
pid, fd = pty.fork()
if pid == 0:
    os.chdir(cwd)
    os.execvpe(bin, [bin, "licence", "detect"], env)
os.waitpid(pid, 0)
data = b""
while True:
    try:
        chunk = os.read(fd, 4096)
    except OSError:
        break
    if not chunk:
        break
    data += chunk
sys.stdout.buffer.write(data)
"#;
    let output = Command::new("python3")
        .arg("-c")
        .arg(script)
        .arg(env!("CARGO_BIN_EXE_licencify"))
        .arg(&project.root)
        .arg(&project.xdg_config)
        .arg(&project.xdg_cache)
        .arg(if no_color { "1" } else { "0" })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .expect("python pty");
    assert!(
        output.status.success(),
        "pty helper failed: {}",
        text(&output.stderr)
    );
    text(&output.stdout)
}
