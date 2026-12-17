use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};

const VERSIONED: &str = "version = 1\nlicencify-version = 1\n";

struct Project {
    parent: PathBuf,
    root: PathBuf,
    git: bool,
}

impl Project {
    fn new() -> Self {
        Self::create(true)
    }

    fn without_git() -> Self {
        Self::create(false)
    }

    fn create(git: bool) -> Self {
        let parent = std::env::temp_dir().join(format!(
            "licencify-nested-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let root = parent.join("project");
        fs::create_dir_all(&root).unwrap();
        fs::create_dir_all(parent.join("xdg")).unwrap();
        if git {
            let status = Command::new("git")
                .arg("init")
                .current_dir(&root)
                .env_remove("GIT_DIR")
                .env_remove("GIT_WORK_TREE")
                .status()
                .unwrap();
            assert!(status.success());
        }
        Self { parent, root, git }
    }

    fn write(&self, rel: &str, contents: &str) {
        let path = self.root.join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, contents).unwrap();
    }

    fn run(&self, dir: &str, args: &[&str]) -> Output {
        self.run_with(dir, args, &[])
    }

    fn run_with(&self, dir: &str, args: &[&str], env: &[(&str, &str)]) -> Output {
        let mut command = Command::new(env!("CARGO_BIN_EXE_licencify"));
        command
            .args(args)
            .current_dir(self.root.join(dir))
            .env("XDG_CONFIG_HOME", self.parent.join("xdg"))
            .env_remove("PRJ_ROOT")
            .env_remove("PRJ_CONFIG_HOME")
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .env_remove("LICENCIFY_NO_INPUT");
        for (key, value) in env {
            command.env(key, value);
        }
        command.output().unwrap()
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

fn json(output: &Output) -> serde_json::Value {
    serde_json::from_str(&text(&output.stdout)).unwrap_or_else(|err| {
        panic!(
            "stdout is not JSON: {err}\nstdout:\n{}\nstderr:\n{}",
            text(&output.stdout),
            text(&output.stderr)
        )
    })
}

#[test]
fn prj_root_rejects_a_cwd_outside_it_and_ancestor_config_is_the_root() {
    let project = Project::new();
    project.write(
        "licencify.toml",
        &format!("{VERSIONED}[default]\nauthor = \"Inside\"\n"),
    );
    let outside = project.parent.join("outside");
    fs::create_dir_all(&outside).unwrap();
    let rejected = project.run_with(
        ".",
        &["config", "get", "author"],
        &[("PRJ_ROOT", outside.to_str().unwrap())],
    );
    assert!(!rejected.status.success(), "{}", text(&rejected.stdout));
    assert!(
        text(&rejected.stderr).contains("outside"),
        "{}",
        text(&rejected.stderr)
    );

    let bare = Project::without_git();
    bare.write(
        "licencify.toml",
        &format!("{VERSIONED}[default]\nauthor = \"Parent\"\n"),
    );
    fs::create_dir_all(bare.root.join("child")).unwrap();
    let output = bare.run("child", &["config", "get", "author"]);
    assert!(output.status.success(), "{}", text(&output.stderr));
    assert_eq!(text(&output.stdout).trim(), "Parent");
    let _ = project.git;
}

#[test]
fn version_headers_reject_newer_values_underscores_and_unknown_keys() {
    let project = Project::new();
    project.write(
        "licencify.toml",
        "version = 2\nlicencify-version = 1\n[default]\nauthor = \"Ada\"\n",
    );
    let newer = project.run(".", &["config", "get", "author"]);
    assert!(!newer.status.success());
    assert!(
        text(&newer.stderr).contains("unsupported version 2"),
        "{}",
        text(&newer.stderr)
    );

    project.write(
        "licencify.toml",
        "version = 1\nlicencify-version = 9\n[default]\nauthor = \"Ada\"\n",
    );
    let extension = project.run(".", &["config", "get", "author"]);
    assert!(!extension.status.success());
    assert!(
        text(&extension.stderr).contains("unsupported licencify-version 9"),
        "{}",
        text(&extension.stderr)
    );

    project.write(
        "licencify.toml",
        &format!("{VERSIONED}[default]\nupdate_readme = true\n"),
    );
    let underscore = project.run(".", &["config", "get", "author"]);
    assert!(!underscore.status.success());
    assert!(
        text(&underscore.stderr).contains("update_readme"),
        "{}",
        text(&underscore.stderr)
    );

    project.write(
        "licencify.toml",
        &format!("{VERSIONED}licence_file_name = \"X\"\n"),
    );
    let legacy_key = project.run(".", &["config", "get", "author"]);
    assert!(!legacy_key.status.success());
    assert!(
        text(&legacy_key.stderr).contains("licence_file_name"),
        "{}",
        text(&legacy_key.stderr)
    );

    project.write(
        "licencify.toml",
        &format!("{VERSIONED}[default]\nformat = \"nope\"\n"),
    );
    let invalid = project.run(".", &["config", "get", "format"]);
    assert!(!invalid.status.success());
    assert!(
        text(&invalid.stderr).contains("Invalid config value"),
        "{}",
        text(&invalid.stderr)
    );

    project.write(
        "licencify.toml",
        &format!("{VERSIONED}extra = 1\n[default]\nauthor = \"Ada\"\n"),
    );
    let warned = project.run(".", &["config", "get", "author"]);
    assert!(warned.status.success(), "{}", text(&warned.stderr));
    assert!(
        text(&warned.stderr).contains("unknown config key `extra`"),
        "{}",
        text(&warned.stderr)
    );
    let quiet = project.run(".", &["--quiet", "config", "get", "author"]);
    assert!(quiet.status.success(), "{}", text(&quiet.stderr));
    assert!(
        !text(&quiet.stderr).contains("unknown"),
        "{}",
        text(&quiet.stderr)
    );
    assert_eq!(text(&quiet.stdout).trim(), "Ada");
}

#[test]
fn local_files_reject_spdx_keys_and_global_files_reject_project_rules() {
    let project = Project::new();
    project.write(
        "licencify.toml",
        &format!("{VERSIONED}[default]\nauthor = \"Ada\"\n"),
    );
    project.write(
        "licencify.local.toml",
        &format!("{VERSIONED}[[annotations]]\npath = \"**\"\nSPDX-License-Identifier = \"MIT\"\n"),
    );
    let local = project.run(".", &["config", "get", "author"]);
    assert!(!local.status.success());
    assert!(
        text(&local.stderr).contains("SPDX"),
        "{}",
        text(&local.stderr)
    );

    fs::remove_file(project.root.join("licencify.local.toml")).unwrap();
    let global = project.parent.join("xdg/licencify/config.toml");
    fs::create_dir_all(global.parent().unwrap()).unwrap();
    fs::write(
        &global,
        format!("{VERSIONED}ignore-patterns = [\"vendor/**\"]\n"),
    )
    .unwrap();
    let ignored = project.run(".", &["config", "get", "author"]);
    assert!(!ignored.status.success());
    assert!(
        text(&ignored.stderr).contains("ignore-patterns"),
        "{}",
        text(&ignored.stderr)
    );
    fs::write(
        &global,
        format!("{VERSIONED}[[annotations]]\npath = \"**\"\n\n[annotations.licencify]\ncompany = \"Global\"\n"),
    )
    .unwrap();
    let annotations = project.run(".", &["config", "get", "author"]);
    assert!(!annotations.status.success());
    assert!(
        text(&annotations.stderr).contains("[[annotations]]"),
        "{}",
        text(&annotations.stderr)
    );
}

#[test]
fn annotation_precedence_layers_aggregate_lists_and_deeper_single_values() {
    let project = Project::new();
    fs::create_dir_all(project.parent.join("xdg/licencify")).unwrap();
    fs::write(
        project.parent.join("xdg/licencify/config.toml"),
        format!("{VERSIONED}[default]\ncompany = \"Global\"\n"),
    )
    .unwrap();
    project.write(
        "licencify.toml",
        &format!(
            "{VERSIONED}[default]\ncompany = \"Shared\"\n\n[[annotations]]\npath = \"**\"\nprecedence = \"aggregate\"\nSPDX-License-Identifier = \"MIT\"\nSPDX-FileCopyrightText = \"Root\"\n\n[annotations.licencify]\nyear = \"2020\"\n"
        ),
    );
    project.write(
        "src/licencify.toml",
        &format!(
            "{VERSIONED}[[annotations]]\npath = \"*.rs\"\nprecedence = \"aggregate\"\nSPDX-License-Identifier = \"Apache-2.0\"\nSPDX-FileCopyrightText = \"Nested\"\n\n[annotations.licencify]\nyear = \"2024\"\ncompany = \"Nested\"\n"
        ),
    );
    project.write(
        "licencify.local.toml",
        &format!("{VERSIONED}[default]\ncompany = \"Local\"\n"),
    );

    let company = project.run(".", &["--json", "config", "get", "company"]);
    assert!(company.status.success(), "{}", text(&company.stderr));
    assert_eq!(json(&company)["value"], "Local");

    let layered = project.run(".", &["--json", "config", "list", "--path", "src/main.rs"]);
    assert!(layered.status.success(), "{}", text(&layered.stderr));
    let body = json(&layered);
    assert_eq!(body["default"]["company"], "Local");
    assert_eq!(
        body["annotation"]["licences"],
        serde_json::json!(["MIT", "Apache-2.0"])
    );
    assert_eq!(
        body["annotation"]["copyrights"],
        serde_json::json!(["Root", "Nested"])
    );
    assert_eq!(body["annotation"]["licencify"]["year"], "2024");
    assert_eq!(body["annotation"]["licencify"]["company"], "Nested");

    let star = project.run(
        ".",
        &[
            "--json",
            "config",
            "get",
            "SPDX-License-Identifier",
            "--path",
            "README",
        ],
    );
    assert!(star.status.success(), "{}", text(&star.stderr));
    assert_eq!(json(&star)["value"], serde_json::json!(["MIT"]));

    project.write(
        "licencify.toml",
        &format!(
            "{VERSIONED}[[annotations]]\npath = \"**\"\nprecedence = \"aggregate\"\nSPDX-License-Identifier = \"MIT\"\nSPDX-FileCopyrightText = \"Ada\"\n\n[annotations.licencify]\nyear = \"2020\"\n\n[[annotations]]\npath = \"**\"\nprecedence = \"aggregate\"\nSPDX-License-Identifier = \"Apache-2.0\"\nSPDX-FileCopyrightText = \"Grace\"\n\n[annotations.licencify]\nyear = \"2024\"\n"
        ),
    );
    fs::remove_file(project.root.join("src/licencify.toml")).unwrap();
    fs::remove_file(project.root.join("licencify.local.toml")).unwrap();
    let same_file = project.run(".", &["--json", "config", "list", "--path", "src/main.rs"]);
    assert!(same_file.status.success(), "{}", text(&same_file.stderr));
    let body = json(&same_file);
    assert_eq!(
        body["annotation"]["licences"],
        serde_json::json!(["MIT", "Apache-2.0"])
    );
    assert_eq!(
        body["annotation"]["copyrights"],
        serde_json::json!(["Ada", "Grace"])
    );
    assert_eq!(body["annotation"]["licencify"]["year"], "2024");

    project.write(
        "licencify.toml",
        &format!(
            "{VERSIONED}[[annotations]]\npath = \"**\"\nprecedence = \"override\"\nSPDX-License-Identifier = \"MIT\"\n\n[annotations.licencify]\ncompany = \"Root\"\n"
        ),
    );
    project.write(
        "src/licencify.toml",
        &format!(
            "{VERSIONED}[[annotations]]\npath = \"**\"\nprecedence = \"closest\"\nSPDX-License-Identifier = \"Apache-2.0\"\n\n[annotations.licencify]\ncompany = \"Nested\"\n"
        ),
    );
    let root_override = project.run(
        ".",
        &[
            "--json",
            "config",
            "get",
            "company",
            "--path",
            "src/main.rs",
        ],
    );
    assert!(
        root_override.status.success(),
        "{}",
        text(&root_override.stderr)
    );
    assert_eq!(json(&root_override)["value"], "Root");

    project.write(
        "licencify.toml",
        &format!(
            "{VERSIONED}[[annotations]]\npath = \"**\"\nprecedence = \"closest\"\n\n[annotations.licencify]\ncompany = \"Root\"\n"
        ),
    );
    project.write(
        "src/licencify.toml",
        &format!(
            "{VERSIONED}[[annotations]]\npath = \"**\"\nprecedence = \"override\"\n\n[annotations.licencify]\ncompany = \"Nested\"\n"
        ),
    );
    let deep_override = project.run(
        ".",
        &[
            "--json",
            "config",
            "get",
            "company",
            "--path",
            "src/main.rs",
        ],
    );
    assert!(
        deep_override.status.success(),
        "{}",
        text(&deep_override.stderr)
    );
    assert_eq!(json(&deep_override)["value"], "Nested");

    project.write(
        "src/licencify.toml",
        &format!(
            "{VERSIONED}[[annotations]]\npath = \"**\"\nprecedence = \"override\"\n\n[annotations.licencify]\ncompany = \"Nested\"\n"
        ),
    );
    project.write(
        "licencify.toml",
        &format!(
            "{VERSIONED}[[annotations]]\npath = \"**\"\nprecedence = \"override\"\n\n[annotations.licencify]\ncompany = \"Root\"\n"
        ),
    );
    let two_overrides = project.run(
        ".",
        &[
            "--json",
            "config",
            "get",
            "company",
            "--path",
            "src/main.rs",
        ],
    );
    assert!(
        two_overrides.status.success(),
        "{}",
        text(&two_overrides.stderr)
    );
    assert_eq!(json(&two_overrides)["value"], "Root");
}

#[test]
fn migrate_converts_legacy_rules_and_config_set_writes_typed_values() {
    let project = Project::new();
    let legacy = "\
[default]
licence = \"proprietary\"
author = \"Ada\"
additional-licences = [\"MIT\"]

[[subdirs]]
path = \"docs/api\"
licence = \"Apache-2.0\"
author = \"Grace\"
company = \"Acme\"
additional-licences = [\"BSD-3-Clause\"]
";
    project.write(".config/licencify/config.toml", legacy);
    let preview = project.run(".", &["config", "migrate", "-n", "--json"]);
    assert!(preview.status.success(), "{}", text(&preview.stderr));
    let body = json(&preview);
    assert_eq!(body["dry_run"], true);
    assert!(
        body["files"][0]["unpreserved"]
            .to_string()
            .contains("additional-licences"),
        "{body}"
    );
    assert_eq!(
        fs::read_to_string(project.root.join(".config/licencify/config.toml")).unwrap(),
        legacy
    );

    let applied = project.run(".", &["config", "migrate", "-y"]);
    assert!(applied.status.success(), "{}", text(&applied.stderr));
    let migrated = fs::read_to_string(project.root.join(".config/licencify/config.toml")).unwrap();
    assert!(migrated.contains("version = 1"), "{migrated}");
    assert!(migrated.contains("licencify-version = 1"), "{migrated}");
    assert!(migrated.contains("LicenseRef-Proprietary"), "{migrated}");
    assert!(migrated.contains("docs/api/**"), "{migrated}");
    assert!(migrated.contains("Apache-2.0"), "{migrated}");
    assert!(migrated.contains("BSD-3-Clause"), "{migrated}");
    assert!(migrated.contains("Grace"), "{migrated}");
    assert!(migrated.contains("Acme"), "{migrated}");
    assert!(!migrated.contains("[[subdirs]]"), "{migrated}");
    assert!(
        text(&applied.stdout).contains("cannot preserve"),
        "{}",
        text(&applied.stdout)
    );

    let author = project.run(".", &["config", "get", "author"]);
    assert!(author.status.success(), "{}", text(&author.stderr));
    assert_eq!(text(&author.stdout).trim(), "Ada");

    let patterns = project.run(".", &["config", "set", "ignore-patterns=[\"vendor/**\"]"]);
    assert!(patterns.status.success(), "{}", text(&patterns.stderr));
    let templates = project.run(".", &["config", "set", "template.paths=[\"tpl\"]"]);
    assert!(templates.status.success(), "{}", text(&templates.stderr));
    let flag = project.run(".", &["config", "set", "update-manifest=false"]);
    assert!(flag.status.success(), "{}", text(&flag.stderr));
    let annotation = project.run(
        ".",
        &[
            "config",
            "set",
            "--annotation",
            "src/**",
            "company=\"Nested\"",
        ],
    );
    assert!(annotation.status.success(), "{}", text(&annotation.stderr));
    let shared = fs::read_to_string(project.root.join(".config/licencify/config.toml")).unwrap();
    assert!(shared.contains("ignore-patterns"), "{shared}");
    assert!(shared.contains("vendor/**"), "{shared}");
    assert!(shared.contains("tpl"), "{shared}");
    assert!(shared.contains("update-manifest = false"), "{shared}");
    assert!(shared.contains("src/**"), "{shared}");
    assert!(shared.contains("Nested"), "{shared}");

    project.write(
        ".config/licencify/config.local.toml",
        &format!("{VERSIONED}[default]\ncompany = \"Local\"\n"),
    );
    let before_local =
        fs::read_to_string(project.root.join(".config/licencify/config.local.toml")).unwrap();
    let masked = project.run(".", &["config", "set", "company=\"Shared write\""]);
    assert!(masked.status.success(), "{}", text(&masked.stderr));
    assert!(
        text(&masked.stderr).contains("masks"),
        "{}",
        text(&masked.stderr)
    );
    assert_eq!(
        fs::read_to_string(project.root.join(".config/licencify/config.local.toml")).unwrap(),
        before_local
    );
    let shared = fs::read_to_string(project.root.join(".config/licencify/config.toml")).unwrap();
    assert!(shared.contains("Shared write"), "{shared}");

    let unknown = project.run(".", &["config", "set", "unused=true"]);
    assert!(unknown.status.success(), "{}", text(&unknown.stderr));
    assert!(
        text(&unknown.stderr).contains("unknown config key `unused`"),
        "{}",
        text(&unknown.stderr)
    );
    let rejected = project.run(".", &["config", "set", "update_readme=true"]);
    assert!(!rejected.status.success());
    assert!(
        text(&rejected.stderr).contains("update_readme"),
        "{}",
        text(&rejected.stderr)
    );
}

#[test]
fn config_set_json_reports_the_updated_key() {
    let project = Project::new();
    project.write(
        ".config/licencify/config.toml",
        &format!("{VERSIONED}[default]\nauthor = \"Ada\"\n"),
    );

    let output = project.run(".", &["--json", "config", "set", "author=\"Grace\""]);

    assert!(output.status.success(), "{}", text(&output.stderr));
    let body = json(&output);
    assert_eq!(body["key"], "author");
    assert_eq!(body["updated"], true);
    assert!(
        fs::read_to_string(project.root.join(".config/licencify/config.toml"))
            .unwrap()
            .contains("Grace")
    );
}

#[test]
fn migrate_without_confirmation_does_not_write() {
    let project = Project::new();
    let legacy = "[default]\nlicence = \"MIT\"\nauthor = \"Ada\"\n";
    project.write("licencify.toml", legacy);

    let piped = project.run(".", &["config", "migrate"]);
    assert_eq!(piped.status.code(), Some(2), "{}", text(&piped.stderr));
    assert!(
        text(&piped.stderr).contains("--yes"),
        "{}",
        text(&piped.stderr)
    );
    assert_eq!(
        fs::read_to_string(project.root.join("licencify.toml")).unwrap(),
        legacy
    );

    let flagged = project.run(".", &["--no-input", "config", "migrate"]);
    assert_eq!(flagged.status.code(), Some(2), "{}", text(&flagged.stderr));
    assert_eq!(
        fs::read_to_string(project.root.join("licencify.toml")).unwrap(),
        legacy
    );

    let from_env = project.run_with(".", &["config", "migrate"], &[("LICENCIFY_NO_INPUT", "1")]);
    assert_eq!(
        from_env.status.code(),
        Some(2),
        "{}",
        text(&from_env.stderr)
    );
    assert_eq!(
        fs::read_to_string(project.root.join("licencify.toml")).unwrap(),
        legacy
    );

    let preview = project.run(".", &["--no-input", "config", "migrate", "--dry-run"]);
    assert!(preview.status.success(), "{}", text(&preview.stderr));
    assert!(
        text(&preview.stdout).contains("Would migrate"),
        "{}",
        text(&preview.stdout)
    );
    assert_eq!(
        fs::read_to_string(project.root.join("licencify.toml")).unwrap(),
        legacy
    );
}

#[test]
fn one_shared_file_per_directory_and_config_home_masks_the_standard_root() {
    let project = Project::new();
    project.write(
        "licencify.toml",
        &format!("{VERSIONED}[default]\nauthor = \"Root file\"\n"),
    );
    project.write(
        ".config/licencify/config.toml",
        &format!("{VERSIONED}[default]\nauthor = \"Dot config\"\n"),
    );
    let multiple = project.run(".", &["config", "get", "author"]);
    assert!(!multiple.status.success());
    assert!(
        text(&multiple.stderr).contains("multiple shared"),
        "{}",
        text(&multiple.stderr)
    );

    fs::remove_file(project.root.join(".config/licencify/config.toml")).unwrap();
    let home = project.parent.join("prj-config");
    fs::create_dir_all(home.join("licencify")).unwrap();
    fs::write(
        home.join("licencify/config.toml"),
        format!("{VERSIONED}[default]\nauthor = \"From home\"\n"),
    )
    .unwrap();
    let masked = project.run_with(
        ".",
        &["config", "get", "author"],
        &[("PRJ_CONFIG_HOME", home.to_str().unwrap())],
    );
    assert!(masked.status.success(), "{}", text(&masked.stderr));
    assert_eq!(text(&masked.stdout).trim(), "From home");
    assert!(
        text(&masked.stderr).contains("masks standard root config"),
        "{}",
        text(&masked.stderr)
    );
}
