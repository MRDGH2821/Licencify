use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

struct Project {
    parent: PathBuf,
    root: PathBuf,
    xdg_config: PathBuf,
    xdg_cache: PathBuf,
}

impl Project {
    fn git() -> Self {
        let project = Self::plain();
        let status = Command::new("git")
            .args(["init"])
            .current_dir(&project.root)
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .status()
            .unwrap();
        assert!(status.success(), "git init");
        project
    }

    fn plain() -> Self {
        let parent = std::env::temp_dir().join(format!(
            "licencify-check-{}-{}",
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
        Self {
            parent,
            root,
            xdg_config,
            xdg_cache,
        }
    }

    fn run(&self, args: &[&str]) -> Output {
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
        cmd.output().expect("run licencify")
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

fn snapshot(root: &Path) -> Vec<(String, Vec<u8>)> {
    let mut files = Vec::new();
    walk(root, root, &mut files);
    files.sort();
    files
}

fn walk(dir: &Path, root: &Path, files: &mut Vec<(String, Vec<u8>)>) {
    for entry in fs::read_dir(dir).unwrap() {
        let entry = entry.unwrap();
        let path = entry.path();
        let name = entry.file_name();
        if name == ".git" {
            continue;
        }
        if path.is_dir() {
            walk(&path, root, files);
        } else {
            let rel = path
                .strip_prefix(root)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            files.push((rel, fs::read(&path).unwrap()));
        }
    }
}

fn write(root: &Path, rel: &str, body: &str) {
    let path = root.join(rel);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, body).unwrap();
}

#[test]
fn check_stops_on_unversioned_and_subdir_config() {
    let unversioned = Project::plain();
    write(
        &unversioned.root,
        "licencify.toml",
        "[default]\nlicence = \"MIT\"\n",
    );
    let output = unversioned.run(&["check"]);
    assert_ne!(code(&output), 0, "{}", text(&output.stdout));
    assert!(
        text(&output.stderr).contains("config migrate"),
        "{}",
        text(&output.stderr)
    );
    assert!(!text(&output.stdout).contains("compliant"));

    let subdirs = Project::plain();
    write(
        &subdirs.root,
        ".config/licencify.toml",
        "version = 1\nlicencify-version = 1\n\n[[subdirs]]\npath = \"docs\"\nlicence = \"MIT\"\n",
    );
    let flagged = subdirs.run(&["--no-input", "check"]);
    assert_ne!(code(&flagged), 0, "{}", text(&flagged.stdout));
    assert!(
        text(&flagged.stderr).contains("config migrate"),
        "{}",
        text(&flagged.stderr)
    );
}

#[test]
fn check_reports_reuse_3_3_for_a_compliant_project_without_writing() {
    let project = Project::git();
    write(
        &project.root,
        "src/foo.rs",
        "// SPDX-FileCopyrightText: 2026 Ada Lovelace\n// SPDX-License-Identifier: MIT\n",
    );
    write(&project.root, "LICENSES/MIT.txt", "MIT licence text\n");
    let before = snapshot(&project.root);

    let output = project.run(&["check"]);

    assert_eq!(code(&output), 0, "{}", text(&output.stderr));
    let stdout = text(&output.stdout);
    assert!(stdout.contains("REUSE version: 3.3"), "{stdout}");
    assert!(stdout.contains("Scope: whole project"), "{stdout}");
    assert!(
        stdout.contains("compliant with version 3.3 of the REUSE Specification"),
        "{stdout}"
    );
    assert!(!stdout.contains("not compliant"), "{stdout}");
    assert_eq!(snapshot(&project.root), before);
}

fn mit_header() -> &'static str {
    "// SPDX-FileCopyrightText: 2026 Ada Lovelace\n// SPDX-License-Identifier: MIT\n"
}

fn assert_ok(output: &Output) -> String {
    assert_eq!(code(output), 0, "{}", text(&output.stderr));
    assert!(
        !text(&output.stderr).contains("Error:"),
        "{}",
        text(&output.stderr)
    );
    text(&output.stdout)
}

fn assert_findings(output: &Output) -> String {
    assert_eq!(code(output), 1, "stdout:\n{}", text(&output.stdout));
    assert!(
        !text(&output.stderr).contains("Error:"),
        "{}",
        text(&output.stderr)
    );
    text(&output.stdout)
}

#[test]
fn check_reports_missing_copyright_and_licence() {
    let project = Project::git();
    write(
        &project.root,
        "src/copyright.rs",
        "// SPDX-License-Identifier: MIT\n",
    );
    write(
        &project.root,
        "src/licence.rs",
        "// SPDX-FileCopyrightText: 2026 Ada Lovelace\n",
    );
    write(&project.root, "LICENSES/MIT.txt", "MIT licence text\n");

    let output = project.run(&["check"]);
    let stdout = assert_findings(&output);
    assert!(
        stdout.contains("src/copyright.rs: missing copyright"),
        "{stdout}"
    );
    assert!(
        stdout.contains("src/licence.rs: missing licence"),
        "{stdout}"
    );
    assert!(stdout.contains("not compliant"), "{stdout}");
    assert!(
        !stdout.contains("src/copyright.rs: missing licence"),
        "{stdout}"
    );
}

#[test]
fn check_reports_missing_invalid_deprecated_and_unused_licences() {
    let project = Project::git();
    write(
        &project.root,
        "src/missing.rs",
        "// SPDX-FileCopyrightText: 2026 Ada Lovelace\n// SPDX-License-Identifier: MIT\n",
    );
    write(
        &project.root,
        "src/bad.rs",
        "// SPDX-FileCopyrightText: 2026 Ada Lovelace\n// SPDX-License-Identifier: NotAReal-1.0\n",
    );
    write(
        &project.root,
        "src/old.rs",
        "// SPDX-FileCopyrightText: 2026 Ada Lovelace\n// SPDX-License-Identifier: GPL-2.0\n",
    );
    write(&project.root, "LICENSES/GPL-2.0.txt", "deprecated text\n");
    write(&project.root, "LICENSES/Apache-2.0.txt", "unused text\n");

    let output = project.run(&["check"]);
    let stdout = assert_findings(&output);
    assert!(
        stdout.contains("src/missing.rs: missing licence file LICENSES/MIT.txt"),
        "{stdout}"
    );
    assert!(
        stdout.contains("src/bad.rs: invalid SPDX expression `NotAReal-1.0`"),
        "{stdout}"
    );
    assert!(
        stdout.contains("src/old.rs: deprecated SPDX identifier GPL-2.0"),
        "{stdout}"
    );
    assert!(
        stdout.contains("LICENSES/Apache-2.0.txt: unused licence file"),
        "{stdout}"
    );
}

#[test]
fn check_accepts_a_compound_expression_and_rejects_a_broken_one() {
    let project = Project::git();
    write(
        &project.root,
        "src/either.rs",
        "// SPDX-FileCopyrightText: 2026 Ada Lovelace\n// SPDX-License-Identifier: MIT OR Apache-2.0\n",
    );
    write(&project.root, "LICENSES/MIT.txt", "MIT\n");
    write(&project.root, "LICENSES/Apache-2.0.txt", "Apache\n");
    let ok = assert_ok(&project.run(&["check"]));
    assert!(ok.contains("compliant with version 3.3"), "{ok}");

    write(
        &project.root,
        "src/either.rs",
        "// SPDX-FileCopyrightText: 2026 Ada Lovelace\n// SPDX-License-Identifier: MIT AND\n",
    );
    let bad = assert_findings(&project.run(&["check"]));
    assert!(bad.contains("invalid SPDX expression `MIT AND`"), "{bad}");
}

#[test]
fn check_flags_a_malformed_snippet_and_accepts_a_closed_one() {
    let project = Project::git();
    write(
        &project.root,
        "src/open.rs",
        "// SPDX-FileCopyrightText: 2026 Ada Lovelace\n// SPDX-License-Identifier: MIT\n// SPDX-SnippetBegin\n// SPDX-License-Identifier: MIT\n",
    );
    write(&project.root, "LICENSES/MIT.txt", "MIT\n");
    let open = assert_findings(&project.run(&["check"]));
    assert!(
        open.contains("src/open.rs: malformed snippet block"),
        "{open}"
    );

    write(
        &project.root,
        "src/open.rs",
        "// SPDX-FileCopyrightText: 2026 Ada Lovelace\n// SPDX-License-Identifier: MIT\n// SPDX-SnippetBegin\n// SPDX-License-Identifier: BSD-3-Clause\n// SPDX-FileCopyrightText: 2026 Grace Hopper\n// SPDX-SnippetEnd\n",
    );
    write(&project.root, "LICENSES/BSD-3-Clause.txt", "BSD\n");
    let closed = assert_ok(&project.run(&["check"]));
    assert!(!closed.contains("malformed"), "{closed}");
}

#[test]
fn check_json_reports_scope_and_findings() {
    let project = Project::git();
    write(
        &project.root,
        "src/foo.rs",
        "// SPDX-License-Identifier: MIT\n",
    );
    write(&project.root, "LICENSES/MIT.txt", "MIT\n");

    let output = project.run(&["check", "--json"]);
    let stdout = assert_findings(&output);
    assert!(stdout.contains("\"reuse_version\":\"3.3\""), "{stdout}");
    assert!(stdout.contains("\"scope\":\"whole-project\""), "{stdout}");
    assert!(stdout.contains("\"compliant\":false"), "{stdout}");
    assert!(
        stdout.contains("\"kind\":\"missing-copyright\""),
        "{stdout}"
    );
    assert!(stdout.contains("\"path\":\"src/foo.rs\""), "{stdout}");
    assert!(!stdout.contains("REUSE version"), "{stdout}");
}

#[test]
fn check_scopes_findings_to_selected_paths() {
    let project = Project::git();
    write(&project.root, "src/good.rs", mit_header());
    write(&project.root, "src/bad.rs", "fn bad() {}\n");
    write(&project.root, "LICENSES/MIT.txt", "MIT\n");

    let good = assert_ok(&project.run(&["check", "src/good.rs"]));
    assert!(
        good.contains("Scope: selected paths (src/good.rs)"),
        "{good}"
    );
    assert!(good.contains("Selected paths are compliant"), "{good}");
    assert!(!good.contains("src/bad.rs"), "{good}");

    let bad = assert_findings(&project.run(&["check", "src/bad.rs"]));
    assert!(bad.contains("Scope: selected paths (src/bad.rs)"), "{bad}");
    assert!(bad.contains("src/bad.rs: missing copyright"), "{bad}");
    assert!(bad.contains("src/bad.rs: missing licence"), "{bad}");
    assert!(!bad.contains("src/good.rs"), "{bad}");
    assert!(bad.contains("Selected paths are not compliant"), "{bad}");
}

#[test]
fn negated_ignore_patterns_cannot_unignore_gitignored_files() {
    let project = Project::git();
    write(
        &project.root,
        ".gitignore",
        "# SPDX-FileCopyrightText: 2026 Ada Lovelace\n# SPDX-License-Identifier: MIT\nsecret.txt\n",
    );
    write(&project.root, "secret.txt", "secret\n");
    write(&project.root, "src/ok.rs", mit_header());
    write(
        &project.root,
        "licencify.toml",
        "# SPDX-FileCopyrightText: 2026 Ada Lovelace\n# SPDX-License-Identifier: MIT\nversion = 1\nlicencify-version = 1\nignore-patterns = [\"!secret.txt\"]\n",
    );
    write(&project.root, "LICENSES/MIT.txt", "MIT\n");

    let stdout = assert_ok(&project.run(&["check"]));
    assert!(!stdout.contains("secret.txt"), "{stdout}");

    let skipped = assert_ok(&project.run(&["check", "secret.txt"]));
    assert!(
        skipped.contains("skipped secret.txt: ignored by Git"),
        "{skipped}"
    );
    assert!(!skipped.contains("missing copyright"), "{skipped}");
}

#[test]
fn ignore_patterns_can_reinclude_only_their_own_matches() {
    let project = Project::git();
    write(&project.root, "src/ok.rs", mit_header());
    write(&project.root, "debug.log", "noise\n");
    write(&project.root, "keep.log", mit_header());
    write(
        &project.root,
        "licencify.toml",
        "# SPDX-FileCopyrightText: 2026 Ada Lovelace\n# SPDX-License-Identifier: MIT\nversion = 1\nlicencify-version = 1\nignore-patterns = [\"*.log\", \"!keep.log\"]\n",
    );
    write(&project.root, "LICENSES/MIT.txt", "MIT\n");

    let stdout = assert_ok(&project.run(&["check"]));
    assert!(!stdout.contains("debug.log"), "{stdout}");
    assert!(stdout.contains("compliant"), "{stdout}");

    let skipped = assert_ok(&project.run(&["check", "debug.log"]));
    assert!(
        skipped.contains("skipped debug.log: ignored by ignore-patterns"),
        "{skipped}"
    );
}

#[test]
fn fossil_ignore_rules_apply_to_check_and_report() {
    let project = Project::plain();
    fs::create_dir_all(project.root.join(".fossil-settings")).unwrap();
    write(&project.root, ".fossil-settings/ignore-glob", "build/*\n");
    write(&project.root, "src/ok.rs", mit_header());
    write(&project.root, "build/secret.rs", "unlicensed\n");
    write(
        &project.root,
        "licencify.toml",
        "# SPDX-FileCopyrightText: 2026 Ada Lovelace\n# SPDX-License-Identifier: MIT\nversion = 1\nlicencify-version = 1\nignore-patterns = [\"!build/secret.rs\"]\n",
    );
    write(&project.root, "LICENSES/MIT.txt", "MIT\n");

    let stdout = assert_ok(&project.run(&["check"]));
    assert!(stdout.contains("compliant"), "{stdout}");
    assert!(!stdout.contains("build/secret.rs"), "{stdout}");

    let report = assert_ok(&project.run(&["report"]));
    assert!(!report.contains("./build/secret.rs"), "{report}");
}

#[test]
fn pijul_ignore_rules_apply_to_check_and_report() {
    let project = Project::plain();
    fs::create_dir_all(project.root.join(".pijul")).unwrap();
    write(&project.root, ".ignore", "build/**\n");
    write(&project.root, "src/ok.rs", mit_header());
    write(&project.root, "build/secret.rs", "unlicensed\n");
    write(
        &project.root,
        "licencify.toml",
        "# SPDX-FileCopyrightText: 2026 Ada Lovelace\n# SPDX-License-Identifier: MIT\nversion = 1\nlicencify-version = 1\nignore-patterns = [\"!build/secret.rs\"]\n",
    );
    write(&project.root, "LICENSES/MIT.txt", "MIT\n");

    let stdout = assert_ok(&project.run(&["check"]));
    assert!(stdout.contains("compliant"), "{stdout}");
    assert!(!stdout.contains("build/secret.rs"), "{stdout}");

    let report = assert_ok(&project.run(&["report"]));
    assert!(!report.contains("./build/secret.rs"), "{report}");
}

#[test]
fn jujutsu_ignore_rules_apply_to_check_and_report() {
    let project = Project::plain();
    fs::create_dir_all(project.root.join(".jj")).unwrap();
    write(&project.root, ".jjignore", "build/**\n");
    write(&project.root, "src/ok.rs", mit_header());
    write(&project.root, "build/secret.rs", "unlicensed\n");
    write(
        &project.root,
        "licencify.toml",
        "# SPDX-FileCopyrightText: 2026 Ada Lovelace\n# SPDX-License-Identifier: MIT\nversion = 1\nlicencify-version = 1\nignore-patterns = [\"!build/secret.rs\"]\n",
    );
    write(&project.root, "LICENSES/MIT.txt", "MIT\n");

    let stdout = assert_ok(&project.run(&["check"]));
    assert!(stdout.contains("compliant"), "{stdout}");
    assert!(!stdout.contains("build/secret.rs"), "{stdout}");

    let report = assert_ok(&project.run(&["report"]));
    assert!(!report.contains("./build/secret.rs"), "{report}");
}

#[test]
fn mercurial_ignore_rules_apply_to_check_and_report() {
    let project = Project::plain();
    fs::create_dir_all(project.root.join(".hg")).unwrap();
    write(&project.root, ".hgignore", "glob:build/**\n");
    write(&project.root, "src/ok.rs", mit_header());
    write(&project.root, "build/secret.rs", "unlicensed\n");
    write(
        &project.root,
        "licencify.toml",
        "# SPDX-FileCopyrightText: 2026 Ada Lovelace\n# SPDX-License-Identifier: MIT\nversion = 1\nlicencify-version = 1\nignore-patterns = [\"!build/secret.rs\"]\n",
    );
    write(&project.root, "LICENSES/MIT.txt", "MIT\n");

    let stdout = assert_ok(&project.run(&["check"]));
    assert!(stdout.contains("compliant"), "{stdout}");
    assert!(!stdout.contains("build/secret.rs"), "{stdout}");

    let report = assert_ok(&project.run(&["report"]));
    assert!(!report.contains("./build/secret.rs"), "{report}");
}

#[test]
fn malformed_vcs_ignore_rules_stop_check_and_report() {
    let mercurial = Project::plain();
    fs::create_dir_all(mercurial.root.join(".hg")).unwrap();
    write(&mercurial.root, ".hgignore", "syntax: unsupported\n");
    write(&mercurial.root, "src/ok.rs", mit_header());
    write(&mercurial.root, "LICENSES/MIT.txt", "MIT\n");

    let output = mercurial.run(&["check"]);
    let stdout = assert_findings(&output);
    assert!(
        stdout.contains(".hgignore: malformed Mercurial ignore syntax"),
        "{stdout}"
    );
    assert!(stdout.contains("not compliant"), "{stdout}");

    let report = mercurial.run(&["report"]);
    let report_stdout = assert_findings(&report);
    assert!(
        report_stdout.contains(".hgignore: malformed Mercurial ignore syntax"),
        "{report_stdout}"
    );

    let pijul = Project::plain();
    fs::create_dir_all(pijul.root.join(".pijul")).unwrap();
    fs::write(pijul.root.join(".ignore"), [0, 1, 2]).unwrap();
    write(&pijul.root, "src/ok.rs", mit_header());
    write(&pijul.root, "LICENSES/MIT.txt", "MIT\n");

    let output = pijul.run(&["check"]);
    let stdout = assert_findings(&output);
    assert!(
        stdout.contains(".ignore: malformed ignore rules: NUL byte"),
        "{stdout}"
    );
}

#[test]
fn unreadable_git_ignore_fails_and_a_project_without_vcs_does_not() {
    let git = Project::git();
    write(&git.root, "src/foo.rs", mit_header());
    write(&git.root, "LICENSES/MIT.txt", "MIT\n");
    let ignore = git.root.join(".gitignore");
    fs::write(&ignore, "secret.txt\n").unwrap();
    let mut blocked = fs::metadata(&ignore).unwrap().permissions();
    blocked.set_mode(0o0);
    fs::set_permissions(&ignore, blocked).unwrap();
    let output = git.run(&["check"]);
    let mut restored = fs::metadata(&ignore).unwrap().permissions();
    restored.set_mode(0o644);
    fs::set_permissions(&ignore, restored).unwrap();
    let stdout = assert_findings(&output);
    assert!(
        stdout.contains(".gitignore: unreadable ignore rules"),
        "{stdout}"
    );
    assert!(stdout.contains("not compliant"), "{stdout}");
    assert!(!stdout.contains("The project is compliant"), "{stdout}");

    let plain = Project::plain();
    write(&plain.root, "src/foo.rs", mit_header());
    write(&plain.root, "LICENSES/MIT.txt", "MIT\n");
    let stdout = assert_ok(&plain.run(&["check"]));
    assert!(stdout.contains("The project is compliant"), "{stdout}");
    assert!(!stdout.contains("unreadable"), "{stdout}");
}

#[test]
fn check_reports_reuse_declarations_that_exist_only_in_licencify_toml() {
    let project = Project::git();
    write(&project.root, "src/foo.rs", "fn foo() {}\n");
    write(&project.root, "LICENSES/MIT.txt", "MIT\n");
    let annotation = "[[annotations]]\npath = \"src/foo.rs\"\nprecedence = \"closest\"\nSPDX-FileCopyrightText = \"2026 Ada Lovelace\"\nSPDX-License-Identifier = \"MIT\"\n";
    write(
        &project.root,
        "licencify.toml",
        &format!(
            "# SPDX-FileCopyrightText: 2026 Ada Lovelace\n# SPDX-License-Identifier: MIT\nversion = 1\nlicencify-version = 1\n{annotation}"
        ),
    );

    let pending = assert_findings(&project.run(&["check"]));
    assert!(
        pending.contains("unsynchronised REUSE declaration for `src/foo.rs`"),
        "{pending}"
    );
    assert!(pending.contains("synchronisation is needed"), "{pending}");
    assert!(
        pending.contains("src/foo.rs: missing copyright"),
        "{pending}"
    );

    write(
        &project.root,
        "REUSE.toml",
        &format!(
            "# SPDX-FileCopyrightText: 2026 Ada Lovelace\n# SPDX-License-Identifier: MIT\nversion = 1\n{annotation}"
        ),
    );
    let synced = assert_ok(&project.run(&["check"]));
    assert!(!synced.contains("synchronisation"), "{synced}");
}

#[test]
fn check_reads_reuse_toml_dep5_and_license_sidecars() {
    let reuse = Project::git();
    write(&reuse.root, "src/foo.rs", "fn foo() {}\n");
    write(
        &reuse.root,
        "REUSE.toml",
        "version = 1\n\n[[annotations]]\npath = \"**\"\nprecedence = \"aggregate\"\nSPDX-FileCopyrightText = \"2026 Ada Lovelace\"\nSPDX-License-Identifier = \"MIT\"\n",
    );
    write(&reuse.root, "LICENSES/MIT.txt", "MIT\n");
    let stdout = assert_ok(&reuse.run(&["check"]));
    assert!(stdout.contains("The project is compliant"), "{stdout}");

    let dep5 = Project::git();
    write(&dep5.root, "src/foo.rs", "fn foo() {}\n");
    write(
        &dep5.root,
        ".reuse/dep5",
        "Format: https://www.debian.org/doc/packaging-manuals/copyright-format/1.0/\n\nFiles: *\nCopyright: 2026 Ada Lovelace\nLicense: MIT\n",
    );
    write(&dep5.root, "LICENSES/MIT.txt", "MIT\n");
    let stdout = assert_ok(&dep5.run(&["check"]));
    assert!(stdout.contains("The project is compliant"), "{stdout}");

    let side = Project::git();
    write(&side.root, "src/foo.bin", "not a header\n");
    write(
        &side.root,
        "src/foo.bin.license",
        "SPDX-FileCopyrightText: 2026 Ada Lovelace\nSPDX-License-Identifier: MIT\n",
    );
    write(&side.root, "LICENSES/MIT.txt", "MIT\n");
    let stdout = assert_ok(&side.run(&["check"]));
    assert!(stdout.contains("The project is compliant"), "{stdout}");
}

#[test]
fn report_writes_spdx_2_3_without_concluded_licences() {
    let project = Project::git();
    write(&project.root, "src/foo.rs", mit_header());
    write(&project.root, "LICENSES/MIT.txt", "MIT\n");
    let before = snapshot(&project.root);

    let stdout = assert_ok(&project.run(&["report"]));
    assert!(stdout.contains("SPDXVersion: SPDX-2.3\n"), "{stdout}");
    assert!(stdout.contains("DataLicense: CC0-1.0\n"), "{stdout}");
    assert!(stdout.contains("FileName: ./src/foo.rs\n"), "{stdout}");
    assert!(
        stdout.contains("FileCopyrightText: 2026 Ada Lovelace\n"),
        "{stdout}"
    );
    assert!(stdout.contains("LicenseInfoInFile: MIT\n"), "{stdout}");
    assert!(
        stdout.contains("Creator: Tool: licencify 0.2.0\n"),
        "{stdout}"
    );
    assert!(
        stdout.contains("Relationship: SPDXRef-DOCUMENT DESCRIBES "),
        "{stdout}"
    );
    assert!(!stdout.contains("LicenseConcluded"), "{stdout}");
    assert!(!stdout.contains("Creator: Person:"), "{stdout}");
    assert!(!stdout.contains("Creator: Organization:"), "{stdout}");
    assert_eq!(snapshot(&project.root), before);

    let creators = assert_ok(&project.run(&[
        "report",
        "--creator-person",
        "Ada Lovelace",
        "--creator-organization",
        "Analytical Engines",
    ]));
    assert!(
        creators.contains("Creator: Person: Ada Lovelace\n"),
        "{creators}"
    );
    assert!(
        creators.contains("Creator: Organization: Analytical Engines\n"),
        "{creators}"
    );
    assert!(!creators.contains("LicenseConcluded"), "{creators}");
    assert_eq!(snapshot(&project.root), before);
}

#[test]
fn report_output_file_is_the_only_write_and_includes_snippets() {
    let project = Project::git();
    write(
        &project.root,
        "src/foo.rs",
        "// SPDX-FileCopyrightText: 2026 Ada Lovelace\n// SPDX-License-Identifier: MIT\n// SPDX-SnippetBegin\n// SPDX-License-Identifier: BSD-3-Clause\n// SPDX-FileCopyrightText: 2026 Grace Hopper\n// SPDX-SnippetEnd\n",
    );
    write(&project.root, "LICENSES/MIT.txt", "MIT\n");
    write(&project.root, "LICENSES/BSD-3-Clause.txt", "BSD\n");
    let before = snapshot(&project.root);

    let output = project.run(&["report", "--output", "project.spdx"]);
    assert_eq!(code(&output), 0, "{}", text(&output.stderr));
    assert_eq!(text(&output.stdout), "");
    let mut after = snapshot(&project.root);
    let spdx = after
        .iter()
        .find(|(path, _)| path == "project.spdx")
        .map(|(_, bytes)| String::from_utf8_lossy(bytes).into_owned())
        .expect("report file");
    after.retain(|(path, _)| path != "project.spdx");
    assert_eq!(after, before);
    assert!(spdx.contains("SPDXVersion: SPDX-2.3\n"), "{spdx}");
    assert!(
        spdx.contains("SnippetSPDXID: SPDXRef-Snippet-0\n"),
        "{spdx}"
    );
    assert!(
        spdx.contains("SnippetFromFileSPDXID: SPDXRef-File-0\n"),
        "{spdx}"
    );
    assert!(spdx.contains("SnippetByteRange: "), "{spdx}");
    assert!(spdx.contains("SnippetLineRange: "), "{spdx}");
    assert!(
        spdx.contains("LicenseInfoInSnippet: BSD-3-Clause\n"),
        "{spdx}"
    );
    assert!(
        spdx.contains("SnippetCopyrightText: 2026 Grace Hopper\n"),
        "{spdx}"
    );
    assert!(!spdx.contains("LicenseConcluded"), "{spdx}");
    assert!(!spdx.contains("SnippetLicenseConcluded"), "{spdx}");
}

#[test]
fn closest_annotation_keeps_licence_information_in_the_file() {
    let project = Project::git();
    write(
        &project.root,
        "src/foo.rs",
        "// SPDX-FileCopyrightText: 2026 Ada Lovelace\n// SPDX-License-Identifier: Apache-2.0\n",
    );
    write(
        &project.root,
        "REUSE.toml",
        "# SPDX-FileCopyrightText: 2026 Ada Lovelace\n# SPDX-License-Identifier: Apache-2.0\nversion = 1\n\n[[annotations]]\npath = \"src/foo.rs\"\nprecedence = \"closest\"\nSPDX-FileCopyrightText = \"2026 Other Person\"\nSPDX-License-Identifier = \"MIT\"\n",
    );
    write(&project.root, "LICENSES/Apache-2.0.txt", "Apache\n");
    let stdout = assert_ok(&project.run(&["check"]));
    assert!(stdout.contains("The project is compliant"), "{stdout}");
}
