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
            "licencify-annotate-{}-{}",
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

fn write(root: &Path, rel: &str, body: &str) {
    let path = root.join(rel);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, body).unwrap();
}

#[test]
fn annotate_header_makes_the_project_compliant_and_is_idempotent() {
    let project = Project::git();
    write(&project.root, "src/foo.rs", "fn foo() {}\n");

    let output = project.run(&[
        "annotate",
        "src/foo.rs",
        "--style",
        "header",
        "--licence",
        "MIT",
        "--author",
        "Ada Lovelace",
        "--year",
        "2026",
        "--yes",
    ]);

    assert_eq!(code(&output), 0, "{}", text(&output.stderr));
    assert!(
        !text(&output.stderr).contains("Error:"),
        "{}",
        text(&output.stderr)
    );
    let body = fs::read_to_string(project.root.join("src/foo.rs")).unwrap();
    assert!(
        body.contains("// SPDX-FileCopyrightText: 2026 Ada Lovelace\n"),
        "{body}"
    );
    assert!(body.contains("// SPDX-License-Identifier: MIT\n"), "{body}");
    assert!(body.contains("fn foo() {}\n"), "{body}");
    assert_eq!(body.matches("SPDX-License-Identifier").count(), 1, "{body}");
    let licence = fs::read_to_string(project.root.join("LICENSES/MIT.txt")).unwrap();
    assert!(licence.contains("MIT License"), "{licence}");
    assert!(licence.contains("Ada Lovelace"), "{licence}");

    let check = project.run(&["check"]);
    assert_eq!(
        code(&check),
        0,
        "stdout:\n{}\nstderr:\n{}",
        text(&check.stdout),
        text(&check.stderr)
    );

    let again = project.run(&[
        "annotate",
        "src/foo.rs",
        "--style",
        "header",
        "--licence",
        "MIT",
        "--author",
        "Ada Lovelace",
        "--year",
        "2026",
        "--yes",
    ]);
    assert_eq!(code(&again), 0, "{}", text(&again.stderr));
    assert!(
        text(&again.stdout).contains("No changes."),
        "{}",
        text(&again.stdout)
    );
    assert_eq!(
        fs::read_to_string(project.root.join("src/foo.rs")).unwrap(),
        body
    );
    assert_eq!(
        fs::read_to_string(project.root.join("LICENSES/MIT.txt")).unwrap(),
        licence
    );
}

#[test]
fn annotate_auto_uses_headers_or_license_files() {
    let project = Project::git();
    write(&project.root, "src/foo.rs", "fn foo() {}\n");
    write(&project.root, "assets/blob.dat", "raw\n");
    let original_blob = fs::read(project.root.join("assets/blob.dat")).unwrap();

    let auto = project.run(&[
        "annotate",
        "src/foo.rs",
        "assets/blob.dat",
        "--style",
        "auto",
        "--licence",
        "MIT",
        "--author",
        "Ada Lovelace",
        "--year",
        "2026",
        "--yes",
    ]);
    assert_eq!(code(&auto), 0, "{}", text(&auto.stderr));
    let rust = fs::read_to_string(project.root.join("src/foo.rs")).unwrap();
    assert!(rust.contains("SPDX-License-Identifier: MIT"), "{rust}");
    assert!(!project.root.join("src/foo.rs.license").exists());
    assert_eq!(
        fs::read(project.root.join("assets/blob.dat")).unwrap(),
        original_blob
    );
    let sidecar = fs::read_to_string(project.root.join("assets/blob.dat.license")).unwrap();
    assert!(
        sidecar.contains("SPDX-FileCopyrightText: 2026 Ada Lovelace\n"),
        "{sidecar}"
    );
    assert!(
        sidecar.contains("SPDX-License-Identifier: MIT\n"),
        "{sidecar}"
    );

    let forced = project.run(&[
        "annotate",
        "src/bar.rs",
        "--style",
        "license-file",
        "--licence",
        "MIT",
        "--author",
        "Ada Lovelace",
        "--year",
        "2026",
        "--yes",
    ]);
    assert_eq!(code(&forced), 2, "{}", text(&forced.stderr));

    write(&project.root, "src/bar.rs", "fn bar() {}\n");
    let bar_before = fs::read(project.root.join("src/bar.rs")).unwrap();
    let forced = project.run(&[
        "annotate",
        "src/bar.rs",
        "--style",
        "license-file",
        "--licence",
        "MIT",
        "--author",
        "Ada Lovelace",
        "--year",
        "2026",
        "--yes",
    ]);
    assert_eq!(code(&forced), 0, "{}", text(&forced.stderr));
    assert_eq!(
        fs::read(project.root.join("src/bar.rs")).unwrap(),
        bar_before
    );
    assert!(project.root.join("src/bar.rs.license").is_file());

    let rejected = project.run(&[
        "annotate",
        "assets/blob.dat",
        "--style",
        "header",
        "--licence",
        "MIT",
        "--author",
        "Ada Lovelace",
        "--year",
        "2026",
        "--yes",
    ]);
    assert_eq!(code(&rejected), 1, "{}", text(&rejected.stdout));
    assert!(
        text(&rejected.stderr).contains("no comment header"),
        "{}",
        text(&rejected.stderr)
    );
    assert_eq!(
        fs::read(project.root.join("assets/blob.dat")).unwrap(),
        original_blob
    );

    let check = project.run(&["check"]);
    assert_eq!(
        code(&check),
        0,
        "stdout:\n{}\nstderr:\n{}",
        text(&check.stdout),
        text(&check.stderr)
    );
}

#[test]
fn annotate_reuse_toml_records_the_file_and_can_override() {
    let project = Project::git();
    write(&project.root, "src/foo.rs", "fn foo() {}\n");
    let source = fs::read(project.root.join("src/foo.rs")).unwrap();
    let args = [
        "annotate",
        "src/foo.rs",
        "--style",
        "reuse-toml",
        "--override-reuse",
        "--licence",
        "MIT",
        "--author",
        "Ada Lovelace",
        "--year",
        "2026",
        "--yes",
    ];

    let output = project.run(&args);
    assert_eq!(code(&output), 0, "{}", text(&output.stderr));
    assert_eq!(fs::read(project.root.join("src/foo.rs")).unwrap(), source);
    let reuse = fs::read_to_string(project.root.join("REUSE.toml")).unwrap();
    assert!(reuse.contains("version = 1"), "{reuse}");
    assert!(reuse.contains("path = \"src/foo.rs\""), "{reuse}");
    assert!(
        reuse.contains("SPDX-FileCopyrightText = \"2026 Ada Lovelace\""),
        "{reuse}"
    );
    assert!(
        reuse.contains("SPDX-License-Identifier = \"MIT\""),
        "{reuse}"
    );
    assert!(reuse.contains("precedence = \"override\""), "{reuse}");
    assert_eq!(reuse.matches("path = \"src/foo.rs\"").count(), 1, "{reuse}");

    let check = project.run(&["check"]);
    assert_eq!(
        code(&check),
        0,
        "stdout:\n{}\nstderr:\n{}",
        text(&check.stdout),
        text(&check.stderr)
    );

    let again = project.run(&args);
    assert_eq!(code(&again), 0, "{}", text(&again.stderr));
    assert!(
        text(&again.stdout).contains("No changes."),
        "{}",
        text(&again.stdout)
    );
    assert_eq!(
        fs::read_to_string(project.root.join("REUSE.toml")).unwrap(),
        reuse
    );

    let plain = Project::git();
    write(&plain.root, "src/foo.rs", "fn foo() {}\n");
    let output = plain.run(&[
        "annotate",
        "src/foo.rs",
        "--style",
        "reuse-toml",
        "--licence",
        "MIT",
        "--author",
        "Ada Lovelace",
        "--year",
        "2026",
        "--yes",
    ]);
    assert_eq!(code(&output), 0, "{}", text(&output.stderr));
    let reuse = fs::read_to_string(plain.root.join("REUSE.toml")).unwrap();
    assert!(!reuse.contains("precedence"), "{reuse}");
}

#[test]
fn annotate_preserves_copyright_and_rejects_licence_lists() {
    let project = Project::git();
    write(
        &project.root,
        "src/keep.rs",
        "// SPDX-FileCopyrightText: 2020 Old Holder\nfn keep() {}\n",
    );
    let output = project.run(&[
        "annotate",
        "src/keep.rs",
        "--style",
        "header",
        "--licence",
        "MIT",
        "--author",
        "Ada Lovelace",
        "--year",
        "2026",
        "--yes",
    ]);
    assert_eq!(code(&output), 0, "{}", text(&output.stderr));
    let body = fs::read_to_string(project.root.join("src/keep.rs")).unwrap();
    assert!(
        body.contains("SPDX-FileCopyrightText: 2020 Old Holder\n"),
        "{body}"
    );
    assert!(body.contains("SPDX-License-Identifier: MIT\n"), "{body}");
    assert!(!body.contains("Ada Lovelace"), "{body}");
    assert_eq!(body.matches("SPDX-FileCopyrightText").count(), 1, "{body}");

    let again = project.run(&[
        "annotate",
        "src/keep.rs",
        "--style",
        "header",
        "--licence",
        "MIT",
        "--author",
        "Ada Lovelace",
        "--year",
        "2026",
        "--yes",
    ]);
    assert_eq!(code(&again), 0, "{}", text(&again.stderr));
    assert!(
        text(&again.stdout).contains("No changes."),
        "{}",
        text(&again.stdout)
    );
    assert_eq!(
        fs::read_to_string(project.root.join("src/keep.rs")).unwrap(),
        body
    );

    write(
        &project.root,
        "src/holder.rs",
        "// SPDX-License-Identifier: MIT\nfn holder() {}\n",
    );
    write(&project.root, "LICENSES/MIT.txt", "MIT\n");
    let before = fs::read(project.root.join("src/holder.rs")).unwrap();
    let missing = project.run(&[
        "annotate",
        "src/holder.rs",
        "--style",
        "header",
        "--licence",
        "MIT",
        "--author",
        "Ada Lovelace",
        "--yes",
    ]);
    assert_eq!(code(&missing), 1, "{}", text(&missing.stdout));
    assert!(
        text(&missing.stderr).contains("copyright holder required"),
        "{}",
        text(&missing.stderr)
    );
    assert_eq!(
        fs::read(project.root.join("src/holder.rs")).unwrap(),
        before
    );

    let filled = project.run(&[
        "annotate",
        "src/holder.rs",
        "--style",
        "header",
        "--licence",
        "MIT",
        "--copyright",
        "2024 Keep Me",
        "--yes",
    ]);
    assert_eq!(code(&filled), 0, "{}", text(&filled.stderr));
    let held = fs::read_to_string(project.root.join("src/holder.rs")).unwrap();
    assert!(
        held.contains("SPDX-FileCopyrightText: 2024 Keep Me\n"),
        "{held}"
    );
    assert_eq!(held.matches("SPDX-License-Identifier").count(), 1, "{held}");

    write(&project.root, "src/list.rs", "fn list() {}\n");
    let listed = project.run(&[
        "annotate",
        "src/list.rs",
        "--licence",
        "MIT",
        "--licence",
        "Apache-2.0",
        "--author",
        "Ada Lovelace",
        "--yes",
    ]);
    assert_eq!(code(&listed), 2, "{}", text(&listed.stdout));
    assert!(
        text(&listed.stderr).contains("does not infer AND or OR"),
        "{}",
        text(&listed.stderr)
    );
    assert_eq!(
        fs::read_to_string(project.root.join("src/list.rs")).unwrap(),
        "fn list() {}\n"
    );
    assert!(!project.root.join("LICENSES/Apache-2.0.txt").exists());
}

#[test]
fn annotate_previews_changes_and_accepts_git_author_explicitly() {
    let project = Project::git();
    write(&project.root, "src/foo.rs", "fn foo() {}\n");
    let before = fs::read(project.root.join("src/foo.rs")).unwrap();
    let preview = project.run(&[
        "--json",
        "annotate",
        "src/foo.rs",
        "--licence",
        "MIT",
        "--author",
        "Ada Lovelace",
        "--year",
        "2026",
        "--dry-run",
    ]);
    assert_eq!(code(&preview), 0, "{}", text(&preview.stderr));
    let stdout = text(&preview.stdout);
    assert!(stdout.contains("\"dry_run\":true"), "{stdout}");
    assert!(stdout.contains("src/foo.rs"), "{stdout}");
    assert_eq!(fs::read(project.root.join("src/foo.rs")).unwrap(), before);
    assert!(!project.root.join("LICENSES/MIT.txt").exists());

    fs::write(
        project.parent.join("gitconfig"),
        "[user]\n\tname = Ada Lovelace\n\temail = ada@example.com\n",
    )
    .unwrap();
    write(&project.root, "src/git.rs", "fn git_name() {}\n");
    let refused = project.run(&[
        "--no-input",
        "annotate",
        "src/git.rs",
        "--licence",
        "MIT",
        "--year",
        "2026",
    ]);
    assert_eq!(code(&refused), 2, "{}", text(&refused.stdout));
    assert!(
        text(&refused.stderr).contains("Git author"),
        "{}",
        text(&refused.stderr)
    );
    assert_eq!(
        fs::read_to_string(project.root.join("src/git.rs")).unwrap(),
        "fn git_name() {}\n"
    );

    let accepted = project.run(&[
        "annotate",
        "src/git.rs",
        "--licence",
        "MIT",
        "--year",
        "2026",
        "--yes",
    ]);
    assert_eq!(code(&accepted), 0, "{}", text(&accepted.stderr));
    let body = fs::read_to_string(project.root.join("src/git.rs")).unwrap();
    assert!(
        body.contains("SPDX-FileCopyrightText: 2026 Ada Lovelace <ada@example.com>\n"),
        "{body}"
    );
}

#[test]
fn annotate_augments_or_replaces_a_conflicting_header() {
    let project = Project::git();
    let original = "\
// SPDX-FileCopyrightText: 2020 Old Holder
// SPDX-License-Identifier: Apache-2.0

fn foo() {}
";
    write(&project.root, "src/foo.rs", original);
    let conflict = project.run(&[
        "annotate",
        "src/foo.rs",
        "--licence",
        "MIT",
        "--author",
        "Ada Lovelace",
        "--year",
        "2026",
        "--yes",
    ]);
    assert_eq!(code(&conflict), 1, "{}", text(&conflict.stdout));
    assert!(
        text(&conflict.stderr).contains("--augment"),
        "{}",
        text(&conflict.stderr)
    );
    assert_eq!(
        fs::read_to_string(project.root.join("src/foo.rs")).unwrap(),
        original
    );

    let augmented = project.run(&[
        "annotate",
        "src/foo.rs",
        "--licence",
        "MIT",
        "--author",
        "Ada Lovelace",
        "--year",
        "2026",
        "--augment",
        "--yes",
    ]);
    assert_eq!(code(&augmented), 0, "{}", text(&augmented.stderr));
    let body = fs::read_to_string(project.root.join("src/foo.rs")).unwrap();
    assert!(body.contains("2020 Old Holder"), "{body}");
    assert!(body.contains("Apache-2.0"), "{body}");
    assert!(body.contains("SPDX-License-Identifier: MIT\n"), "{body}");
    assert!(!body.contains("Ada Lovelace"), "{body}");
    assert_eq!(body.matches("SPDX-License-Identifier: MIT").count(), 1);

    let preview = project.run(&[
        "annotate",
        "src/foo.rs",
        "--licence",
        "MIT",
        "--author",
        "Ada Lovelace",
        "--year",
        "2026",
        "--replace",
        "--dry-run",
    ]);
    assert_eq!(code(&preview), 0, "{}", text(&preview.stderr));
    let stdout = text(&preview.stdout);
    assert!(stdout.contains("2020 Old Holder"), "{stdout}");
    assert!(stdout.contains("Apache-2.0"), "{stdout}");
    assert!(stdout.contains("2026 Ada Lovelace"), "{stdout}");
    assert!(stdout.contains("MIT"), "{stdout}");
    assert_eq!(
        fs::read_to_string(project.root.join("src/foo.rs")).unwrap(),
        body
    );

    let replaced = project.run(&[
        "annotate",
        "src/foo.rs",
        "--licence",
        "MIT",
        "--author",
        "Ada Lovelace",
        "--year",
        "2026",
        "--replace",
        "--yes",
    ]);
    assert_eq!(code(&replaced), 0, "{}", text(&replaced.stderr));
    let body = fs::read_to_string(project.root.join("src/foo.rs")).unwrap();
    assert!(
        body.contains("SPDX-FileCopyrightText: 2026 Ada Lovelace\n"),
        "{body}"
    );
    assert!(body.contains("SPDX-License-Identifier: MIT\n"), "{body}");
    assert!(!body.contains("Apache-2.0"), "{body}");
    assert!(!body.contains("2020 Old Holder"), "{body}");
    assert!(body.contains("fn foo() {}"), "{body}");

    let again = project.run(&[
        "annotate",
        "src/foo.rs",
        "--licence",
        "MIT",
        "--author",
        "Ada Lovelace",
        "--year",
        "2026",
        "--replace",
        "--yes",
    ]);
    assert_eq!(code(&again), 0, "{}", text(&again.stderr));
    assert_eq!(
        fs::read_to_string(project.root.join("src/foo.rs")).unwrap(),
        body
    );
}

struct DirMode {
    path: PathBuf,
}

impl Drop for DirMode {
    fn drop(&mut self) {
        if let Ok(meta) = fs::metadata(&self.path) {
            let mut perms = meta.permissions();
            perms.set_mode(0o755);
            let _ = fs::set_permissions(&self.path, perms);
        }
    }
}

#[test]
fn annotate_continues_after_one_file_fails() {
    let project = Project::git();
    write(&project.root, "src/ok.rs", "fn ok() {}\n");
    let bad = "\
// SPDX-FileCopyrightText: 2020 Old Holder
// SPDX-License-Identifier: Apache-2.0

fn bad() {}
";
    write(&project.root, "src/bad.rs", bad);
    let output = project.run(&[
        "annotate",
        "src/ok.rs",
        "src/bad.rs",
        "--licence",
        "MIT",
        "--author",
        "Ada Lovelace",
        "--year",
        "2026",
        "--yes",
    ]);
    assert_eq!(code(&output), 1, "{}", text(&output.stdout));
    assert!(
        text(&output.stderr).contains("src/bad.rs"),
        "{}",
        text(&output.stderr)
    );
    let ok = fs::read_to_string(project.root.join("src/ok.rs")).unwrap();
    assert!(ok.contains("SPDX-License-Identifier: MIT"), "{ok}");
    assert_eq!(
        fs::read_to_string(project.root.join("src/bad.rs")).unwrap(),
        bad
    );

    let keep = "fn keep() {}\n";
    write(&project.root, "src/locked/keep.rs", keep);
    let locked = project.root.join("src/locked");
    let mut perms = fs::metadata(&locked).unwrap().permissions();
    perms.set_mode(0o555);
    fs::set_permissions(&locked, perms).unwrap();
    let _restore = DirMode { path: locked };
    let failed = project.run(&[
        "annotate",
        "src/locked/keep.rs",
        "--licence",
        "MIT",
        "--author",
        "Ada Lovelace",
        "--year",
        "2026",
        "--yes",
    ]);
    assert_eq!(code(&failed), 1, "{}", text(&failed.stdout));
    assert!(
        text(&failed.stderr).contains("could not write"),
        "{}",
        text(&failed.stderr)
    );
    assert_eq!(
        fs::read_to_string(project.root.join("src/locked/keep.rs")).unwrap(),
        keep
    );
}

#[test]
fn annotate_converts_dep5_when_it_writes_reuse_toml() {
    let project = Project::git();
    write(&project.root, "src/foo.rs", "fn foo() {}\n");
    write(&project.root, "src/old.rs", "fn old() {}\n");
    write(&project.root, "LICENSES/Apache-2.0.txt", "Apache-2.0\n");
    let dep5 = "\
Format: https://www.debian.org/doc/packaging-manuals/copyright-format/1.0/

Files: src/old.rs
Copyright: 2020 Old Holder
License: Apache-2.0
";
    write(&project.root, ".reuse/dep5", dep5);
    let preview = project.run(&[
        "annotate",
        "src/foo.rs",
        "--style",
        "reuse-toml",
        "--licence",
        "MIT",
        "--author",
        "Ada Lovelace",
        "--year",
        "2026",
        "--dry-run",
    ]);
    assert_eq!(code(&preview), 0, "{}", text(&preview.stderr));
    assert!(
        text(&preview.stdout).contains(".reuse/dep5"),
        "{}",
        text(&preview.stdout)
    );
    assert_eq!(
        fs::read_to_string(project.root.join(".reuse/dep5")).unwrap(),
        dep5
    );
    assert!(!project.root.join("REUSE.toml").exists());

    let applied = project.run(&[
        "annotate",
        "src/foo.rs",
        "--style",
        "reuse-toml",
        "--licence",
        "MIT",
        "--author",
        "Ada Lovelace",
        "--year",
        "2026",
        "--yes",
    ]);
    assert_eq!(code(&applied), 0, "{}", text(&applied.stderr));
    assert!(!project.root.join(".reuse/dep5").exists());
    let reuse = fs::read_to_string(project.root.join("REUSE.toml")).unwrap();
    assert!(reuse.contains("src/old.rs"), "{reuse}");
    assert!(reuse.contains("Apache-2.0"), "{reuse}");
    assert!(reuse.contains("src/foo.rs"), "{reuse}");
    assert!(reuse.contains("MIT"), "{reuse}");
    let check = project.run(&["check"]);
    assert_eq!(code(&check), 0, "{}", text(&check.stdout));

    let header = Project::git();
    write(&header.root, "src/foo.rs", "fn foo() {}\n");
    write(&header.root, ".reuse/dep5", dep5);
    let kept = header.run(&[
        "annotate",
        "src/foo.rs",
        "--style",
        "header",
        "--licence",
        "MIT",
        "--author",
        "Ada Lovelace",
        "--year",
        "2026",
        "--yes",
    ]);
    assert_eq!(code(&kept), 0, "{}", text(&kept.stderr));
    assert_eq!(
        fs::read_to_string(header.root.join(".reuse/dep5")).unwrap(),
        dep5
    );
    assert!(!header.root.join("REUSE.toml").exists());

    let unsafe_project = Project::git();
    write(&unsafe_project.root, "src/foo.rs", "fn foo() {}\n");
    let unsafe_dep5 = "\
Files: src/foo.rs
Copyright: 2020 Old Holder
License: MIT
Comment: keep this
";
    write(&unsafe_project.root, ".reuse/dep5", unsafe_dep5);
    let blocked = unsafe_project.run(&[
        "annotate",
        "src/foo.rs",
        "--style",
        "reuse-toml",
        "--licence",
        "MIT",
        "--author",
        "Ada Lovelace",
        "--year",
        "2026",
        "--yes",
    ]);
    assert_eq!(code(&blocked), 1, "{}", text(&blocked.stdout));
    assert!(
        text(&blocked.stderr).contains("cannot preserve"),
        "{}",
        text(&blocked.stderr)
    );
    assert_eq!(
        fs::read_to_string(unsafe_project.root.join(".reuse/dep5")).unwrap(),
        unsafe_dep5
    );
    assert!(!unsafe_project.root.join("REUSE.toml").exists());
    assert_eq!(
        fs::read_to_string(unsafe_project.root.join("src/foo.rs")).unwrap(),
        "fn foo() {}\n"
    );
}

fn versioned_config(body: &str) -> String {
    format!(
        "# SPDX-FileCopyrightText: 2026 Ada Lovelace\n# SPDX-License-Identifier: MIT\nversion = 1\nlicencify-version = 1\n{body}"
    )
}

#[test]
fn sync_stops_on_a_subdir_config() {
    let project = Project::git();
    write(
        &project.root,
        "licencify.toml",
        "version = 1\nlicencify-version = 1\n\n[[subdirs]]\npath = \"docs\"\nlicence = \"MIT\"\n",
    );

    let output = project.run(&["sync", "--yes"]);

    assert_ne!(code(&output), 0, "{}", text(&output.stdout));
    assert!(
        text(&output.stderr).contains("config migrate"),
        "{}",
        text(&output.stderr)
    );
    assert!(!project.root.join("REUSE.toml").exists());
}

#[test]
fn sync_without_yes_does_not_write_when_stdin_is_not_a_terminal() {
    let project = Project::git();
    write(&project.root, "src/bar.rs", "fn bar() {}\n");
    write(&project.root, "LICENSES/MIT.txt", "MIT\n");
    write(
        &project.root,
        "licencify.toml",
        &versioned_config(
            "[[annotations]]\npath = \"src/bar.rs\"\nSPDX-FileCopyrightText = \"2026 Ada Lovelace\"\nSPDX-License-Identifier = \"MIT\"\n",
        ),
    );

    let output = project.run(&["sync"]);

    assert_eq!(code(&output), 2, "{}", text(&output.stderr));
    assert!(
        text(&output.stderr).contains("--yes"),
        "{}",
        text(&output.stderr)
    );
    assert!(!project.root.join("REUSE.toml").exists());
}

#[test]
fn sync_copies_annotations_and_annotate_offers_the_same_preview() {
    let project = Project::git();
    write(&project.root, "src/foo.rs", "fn foo() {}\n");
    write(&project.root, "src/bar.rs", "fn bar() {}\n");
    write(&project.root, "LICENSES/MIT.txt", "MIT\n");
    write(
        &project.root,
        "licencify.toml",
        &versioned_config(
            "[default]\nlicence = \"GPL-3.0-only\"\n\n[[annotations]]\npath = \"src/bar.rs\"\nprecedence = \"closest\"\nSPDX-FileCopyrightText = \"2026 Ada Lovelace\"\nSPDX-License-Identifier = \"MIT\"\n",
        ),
    );
    write(
        &project.root,
        "licencify.local.toml",
        &versioned_config(
            "[[annotations]]\npath = \"src/secret.rs\"\nSPDX-FileCopyrightText = \"2026 Ada Lovelace\"\nSPDX-License-Identifier = \"Apache-2.0\"\n",
        ),
    );
    write(
        &project.root,
        "REUSE.toml",
        "# SPDX-FileCopyrightText: 2026 Ada Lovelace\n# SPDX-License-Identifier: MIT\nversion = 1\n\n[[annotations]]\npath = \"src/foo.rs\"\nSPDX-FileCopyrightText = \"2026 Ada Lovelace\"\nSPDX-License-Identifier = \"MIT\"\n",
    );
    let before = fs::read_to_string(project.root.join("REUSE.toml")).unwrap();
    let preview = project.run(&["sync", "--dry-run"]);
    assert_eq!(code(&preview), 0, "{}", text(&preview.stderr));
    assert!(
        text(&preview.stdout).contains("REUSE.toml"),
        "{}",
        text(&preview.stdout)
    );
    assert_eq!(
        fs::read_to_string(project.root.join("REUSE.toml")).unwrap(),
        before
    );

    let applied = project.run(&["sync", "--yes"]);
    assert_eq!(code(&applied), 0, "{}", text(&applied.stderr));
    let reuse = fs::read_to_string(project.root.join("REUSE.toml")).unwrap();
    assert!(reuse.contains("src/bar.rs"), "{reuse}");
    assert!(reuse.contains("src/foo.rs"), "{reuse}");
    assert!(!reuse.contains("src/secret.rs"), "{reuse}");
    assert!(!reuse.contains("GPL-3.0-only"), "{reuse}");
    fs::remove_file(project.root.join("licencify.local.toml")).unwrap();
    let again = project.run(&["sync", "--yes"]);
    assert_eq!(code(&again), 0, "{}", text(&again.stderr));
    assert!(
        text(&again.stdout).contains("No changes."),
        "{}",
        text(&again.stdout)
    );
    let check = project.run(&["check"]);
    assert_eq!(code(&check), 0, "{}", text(&check.stdout));

    let conflict = Project::git();
    write(&conflict.root, "src/foo.rs", "fn foo() {}\n");
    let original = "# SPDX-FileCopyrightText: 2026 Ada Lovelace\n# SPDX-License-Identifier: Apache-2.0\nversion = 1\n\n[[annotations]]\npath = \"src/foo.rs\"\nSPDX-FileCopyrightText = \"2020 Old Holder\"\nSPDX-License-Identifier = \"Apache-2.0\"\n";
    write(&conflict.root, "REUSE.toml", original);
    write(
        &conflict.root,
        "licencify.toml",
        &versioned_config(
            "[[annotations]]\npath = \"src/foo.rs\"\nSPDX-FileCopyrightText = \"2026 Ada Lovelace\"\nSPDX-License-Identifier = \"MIT\"\n",
        ),
    );
    let blocked = conflict.run(&["sync", "--yes"]);
    assert_eq!(code(&blocked), 1, "{}", text(&blocked.stdout));
    assert!(
        text(&blocked.stderr).contains("conflicts"),
        "{}",
        text(&blocked.stderr)
    );
    assert_eq!(
        fs::read_to_string(conflict.root.join("REUSE.toml")).unwrap(),
        original
    );

    let settings = Project::git();
    write(
        &settings.root,
        "licencify.toml",
        &versioned_config(
            "[[annotations]]\npath = \"src/foo.rs\"\nSPDX-FileCopyrightText = \"2026 Ada Lovelace\"\nSPDX-License-Identifier = \"MIT\"\n\n[annotations.licencify]\nyear = \"2020\"\n\n[[annotations]]\npath = \"src/foo.rs\"\nSPDX-FileCopyrightText = \"2026 Ada Lovelace\"\nSPDX-License-Identifier = \"MIT\"\n\n[annotations.licencify]\nyear = \"2024\"\n",
        ),
    );
    let disagreed = settings.run(&["sync", "--yes"]);
    assert_eq!(code(&disagreed), 1, "{}", text(&disagreed.stdout));
    assert!(
        text(&disagreed.stderr).contains("licencify"),
        "{}",
        text(&disagreed.stderr)
    );
    assert!(!settings.root.join("REUSE.toml").exists());

    let offered = Project::git();
    write(&offered.root, "src/foo.rs", "fn foo() {}\n");
    write(&offered.root, "src/bar.rs", "fn bar() {}\n");
    write(
        &offered.root,
        "licencify.toml",
        &versioned_config(
            "[[annotations]]\npath = \"src/bar.rs\"\nSPDX-FileCopyrightText = \"2026 Ada Lovelace\"\nSPDX-License-Identifier = \"MIT\"\n",
        ),
    );
    let annotated = offered.run(&[
        "annotate",
        "src/foo.rs",
        "--style",
        "header",
        "--licence",
        "MIT",
        "--author",
        "Ada Lovelace",
        "--year",
        "2026",
        "--yes",
    ]);
    assert_eq!(code(&annotated), 0, "{}", text(&annotated.stderr));
    let header = fs::read_to_string(offered.root.join("src/foo.rs")).unwrap();
    assert!(header.contains("SPDX-License-Identifier: MIT"), "{header}");
    let reuse = fs::read_to_string(offered.root.join("REUSE.toml")).unwrap();
    assert!(reuse.contains("src/bar.rs"), "{reuse}");
    let check = offered.run(&["check"]);
    assert_eq!(code(&check), 0, "{}", text(&check.stdout));
}
