use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const EXPECTED_SCHEMA_URL: &str =
    "https://raw.githubusercontent.com/MRDGH2821/Licencify/main/schema/config.json";

struct Project {
    parent: PathBuf,
    root: PathBuf,
    xdg: PathBuf,
    cache: PathBuf,
}

impl Project {
    fn new() -> Self {
        let parent = std::env::temp_dir().join(format!(
            "licencify-init-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let root = parent.join("project");
        let xdg = parent.join("xdg");
        let cache = parent.join("cache");
        fs::create_dir_all(&root).unwrap();
        fs::create_dir_all(&xdg).unwrap();
        fs::create_dir_all(&cache).unwrap();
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
            xdg,
            cache,
        }
    }

    fn init(&self) -> std::process::Output {
        self.init_in(&self.root)
    }

    fn init_in(&self, dir: &Path) -> std::process::Output {
        self.run_in(dir, &["init"])
    }

    fn run(&self, args: &[&str]) -> std::process::Output {
        self.run_in(&self.root, args)
    }

    fn run_in(&self, dir: &Path, args: &[&str]) -> std::process::Output {
        Command::new(env!("CARGO_BIN_EXE_licencify"))
            .args(args)
            .current_dir(dir)
            .env("XDG_CONFIG_HOME", &self.xdg)
            .env("XDG_CACHE_HOME", &self.cache)
            .env_remove("PRJ_ROOT")
            .env_remove("PRJ_CONFIG_HOME")
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .env_remove("LICENCIFY_NO_INPUT")
            .env_remove("LICENCIFY_SPDX_URL")
            .output()
            .unwrap()
    }

    fn write(&self, rel: &str, contents: &str) {
        let path = self.root.join(rel);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(path, contents).unwrap();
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

#[test]
fn init_creates_only_shared_project_config_with_schema_url() {
    let project = Project::new();
    let output = project.init();
    assert!(output.status.success());

    let stdout = text(&output.stdout);
    let shared_config_path = project.root.join(".config/licencify/config.toml");
    assert!(
        stdout.contains(&format!(
            "Created project config: {}",
            shared_config_path.display()
        )),
        "stdout should report created config: {stdout}"
    );

    // Criteria 1: creates only the shared project config
    assert!(
        shared_config_path.exists(),
        "Shared project config should exist"
    );

    // Criteria 4: does not create the global config or local override
    let local_config_path = project.root.join(".config/licencify/config.local.toml");
    assert!(
        !local_config_path.exists(),
        "Local override must not be created"
    );

    let global_config_path = project.xdg.join("licencify/config.toml");
    assert!(
        !global_config_path.exists(),
        "Global config must not be created"
    );

    // Criteria 2: new file starts with #:schema comment and raw GitHub schema URL
    let contents = fs::read_to_string(&shared_config_path).unwrap();
    let expected_schema_prefix = format!("#:schema {EXPECTED_SCHEMA_URL}");
    assert!(
        contents.starts_with(&expected_schema_prefix),
        "File should start with schema comment and URL: {contents}"
    );

    let first_line = contents.lines().next().unwrap();
    assert_eq!(
        first_line, expected_schema_prefix,
        "First line must match schema URL"
    );
    assert!(contents.contains("[default]"));
}

#[test]
fn second_init_does_not_overwrite_existing_project_config() {
    let project = Project::new();
    let first_output = project.init();
    assert!(first_output.status.success());

    let shared_config_path = project.root.join(".config/licencify/config.toml");
    assert!(shared_config_path.exists());

    let custom_content = format!(
        "#:schema {EXPECTED_SCHEMA_URL}\n\n[default]\nauthor = \"Custom Author\"\nlicence = \"MIT\"\n"
    );
    fs::write(&shared_config_path, &custom_content).unwrap();

    // Criteria 3: second init does not overwrite an existing project config
    let second_output = project.init();
    assert!(second_output.status.success());

    let stdout = text(&second_output.stdout);
    assert!(
        stdout.contains(&format!(
            "Project config already exists: {}",
            shared_config_path.display()
        )),
        "stdout should report existing config: {stdout}"
    );

    let current_content = fs::read_to_string(&shared_config_path).unwrap();
    assert_eq!(
        current_content, custom_content,
        "Existing project config must be left unchanged"
    );

    assert!(
        !project
            .root
            .join(".config/licencify/config.local.toml")
            .exists(),
        "Local override must not be created on second init"
    );
    assert!(
        !project.xdg.join("licencify/config.toml").exists(),
        "Global config must not be created on second init"
    );
}

#[test]
fn init_respects_prj_config_home() {
    let project = Project::new();
    let custom_config_home = project.parent.join("custom_config");

    let output = Command::new(env!("CARGO_BIN_EXE_licencify"))
        .arg("init")
        .current_dir(&project.root)
        .env("XDG_CONFIG_HOME", &project.xdg)
        .env("XDG_CACHE_HOME", &project.cache)
        .env("PRJ_CONFIG_HOME", &custom_config_home)
        .env_remove("PRJ_ROOT")
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .output()
        .unwrap();

    assert!(output.status.success());

    let target_file = custom_config_home.join("licencify/config.toml");
    assert!(
        target_file.exists(),
        "Target config at PRJ_CONFIG_HOME must exist"
    );

    let content = fs::read_to_string(&target_file).unwrap();
    assert!(
        content.starts_with(&format!("#:schema {EXPECTED_SCHEMA_URL}")),
        "Config at PRJ_CONFIG_HOME must start with schema URL"
    );

    assert!(
        !project.root.join(".config/licencify/config.toml").exists(),
        "Default project config path must not be created when PRJ_CONFIG_HOME is set"
    );
    assert!(!project.xdg.join("licencify/config.toml").exists());
}

#[test]
fn init_from_subdirectory_creates_config_at_project_root() {
    let project = Project::new();
    let sub = project.root.join("some/nested/sub");
    fs::create_dir_all(&sub).unwrap();

    let output = project.init_in(&sub);
    assert!(output.status.success());

    let shared_config_path = project.root.join(".config/licencify/config.toml");
    assert!(
        shared_config_path.exists(),
        "Project root config must be created"
    );
    assert!(
        !sub.join(".config/licencify/config.toml").exists(),
        "Child config must not be created"
    );
}

fn mit_config() -> String {
    format!(
        "#:schema {EXPECTED_SCHEMA_URL}\n\nversion = 1\nlicencify-version = 1\n\n[default]\nlicence = \"MIT\"\nauthor = \"Ada Lovelace\"\nyear = \"2026\"\nbasename = \"LICENCE\"\n"
    )
}

#[test]
fn init_writes_one_licence_file_and_root_notice_without_touching_manifest_or_readme() {
    let project = Project::new();
    project.write(".config/licencify/config.toml", &mit_config());
    project.write(
        "Cargo.toml",
        "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nlicense = \"Apache-2.0\"\n",
    );
    project.write("README.md", "# Hello\n\nHandwritten note.\n");
    let readme_before = fs::read_to_string(project.root.join("README.md")).unwrap();
    let cargo_before = fs::read_to_string(project.root.join("Cargo.toml")).unwrap();
    let config_before =
        fs::read_to_string(project.root.join(".config/licencify/config.toml")).unwrap();

    let output = project.init();

    assert!(output.status.success(), "{}", text(&output.stderr));
    assert_eq!(
        fs::read_to_string(project.root.join(".config/licencify/config.toml")).unwrap(),
        config_before
    );
    let licences = fs::read_to_string(project.root.join("LICENSES/MIT.txt")).unwrap();
    assert!(
        licences.contains("Permission is hereby granted"),
        "{licences}"
    );
    assert!(licences.contains("2026"), "{licences}");
    assert_eq!(
        fs::read_to_string(project.root.join("LICENCE")).unwrap(),
        licences
    );
    assert!(!project.root.join("LICENSE").exists());
    assert_eq!(
        fs::read_to_string(project.root.join("Cargo.toml")).unwrap(),
        cargo_before
    );
    assert_eq!(
        fs::read_to_string(project.root.join("README.md")).unwrap(),
        readme_before
    );
}

#[test]
fn init_dry_run_does_not_write_licence_files() {
    let project = Project::new();
    project.write(".config/licencify/config.toml", &mit_config());

    let output = project.run(&["init", "--dry-run"]);

    assert!(output.status.success(), "{}", text(&output.stderr));
    let stdout = text(&output.stdout);
    assert!(stdout.contains("Would write LICENSES/MIT.txt"), "{stdout}");
    assert!(stdout.contains("Would write LICENCE"), "{stdout}");
    assert!(!project.root.join("LICENSES/MIT.txt").exists());
    assert!(!project.root.join("LICENCE").exists());
}

#[test]
fn init_update_manifest_records_the_single_licence() {
    let project = Project::new();
    project.write(".config/licencify/config.toml", &mit_config());
    project.write(
        "Cargo.toml",
        "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nlicense = \"Apache-2.0\"\n",
    );
    project.write(
        "package.json",
        "{\n  \"name\": \"demo\",\n  \"license\": \"Apache-2.0\"\n}\n",
    );
    project.write(
        "pyproject.toml",
        "[project]\nname = \"demo\"\nversion = \"0.1.0\"\nlicense = { text = \"Apache-2.0\" }\n",
    );

    let output = project.run(&["init", "--update-manifest", "--yes"]);

    assert!(output.status.success(), "{}", text(&output.stderr));
    let cargo = fs::read_to_string(project.root.join("Cargo.toml")).unwrap();
    assert!(cargo.contains("license = \"MIT\""), "{cargo}");
    let package = fs::read_to_string(project.root.join("package.json")).unwrap();
    assert!(package.contains("\"license\": \"MIT\""), "{package}");
    let python = fs::read_to_string(project.root.join("pyproject.toml")).unwrap();
    assert!(python.contains("MIT"), "{python}");
}

#[test]
fn init_no_update_manifest_overrides_config() {
    let project = Project::new();
    let mut config = mit_config();
    config.push_str("update-manifest = true\n");
    project.write(".config/licencify/config.toml", &config);
    let original = "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nlicense = \"Apache-2.0\"\n";
    project.write("Cargo.toml", original);

    let output = project.run(&["init", "--no-update-manifest"]);

    assert!(output.status.success(), "{}", text(&output.stderr));
    assert_eq!(
        fs::read_to_string(project.root.join("Cargo.toml")).unwrap(),
        original
    );
}

#[test]
fn init_several_licences_skip_the_root_file_and_refuse_manifest_guesses() {
    let project = Project::new();
    project.write(
        ".config/licencify/config.toml",
        &format!(
            "#:schema {EXPECTED_SCHEMA_URL}\n\nversion = 1\nlicencify-version = 1\n\n[default]\nlicence = \"MIT AND Apache-2.0\"\nauthor = \"Ada Lovelace\"\nyear = \"2026\"\nbasename = \"LICENCE\"\n"
        ),
    );
    let original = "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nlicense = \"ISC\"\n";
    project.write("Cargo.toml", original);

    let output = project.run(&["init", "--update-manifest", "--yes"]);

    assert_eq!(output.status.code(), Some(1), "{}", text(&output.stderr));
    assert!(text(&output.stderr).contains("refusing to guess"));
    assert!(project.root.join("LICENSES/MIT.txt").exists());
    assert!(project.root.join("LICENSES/Apache-2.0.txt").exists());
    assert!(!project.root.join("LICENCE").exists());
    assert!(!project.root.join("LICENSE").exists());
    assert!(!project.root.join("COPYING").exists());
    assert_eq!(
        fs::read_to_string(project.root.join("Cargo.toml")).unwrap(),
        original
    );
}

#[test]
fn init_skips_conflicting_declarations_and_points_at_annotate() {
    let project = Project::new();
    project.write(".config/licencify/config.toml", &mit_config());
    let source = "// SPDX-License-Identifier: Apache-2.0\nfn demo() {}\n";
    project.write("src/lib.rs", source);
    project.write(
        "docs/guide.md",
        "Guide\n\nSPDX-License-Identifier: GPL-3.0-only\n",
    );

    let output = project.init();

    assert!(output.status.success(), "{}", text(&output.stderr));
    let stderr = text(&output.stderr);
    assert!(stderr.contains("src/lib.rs"), "{stderr}");
    assert!(stderr.contains("docs/guide.md"), "{stderr}");
    assert!(stderr.contains("annotate --augment"), "{stderr}");
    assert!(stderr.contains("--replace"), "{stderr}");
    assert_eq!(
        fs::read_to_string(project.root.join("src/lib.rs")).unwrap(),
        source
    );

    let scoped = project.run(&["init", "src/lib.rs"]);
    assert!(scoped.status.success(), "{}", text(&scoped.stderr));
    let scoped_err = text(&scoped.stderr);
    assert!(scoped_err.contains("src/lib.rs"), "{scoped_err}");
    assert!(!scoped_err.contains("docs/guide.md"), "{scoped_err}");
}

#[test]
fn init_moves_an_identified_root_notice_when_several_licences_apply() {
    let project = Project::new();
    project.write(
        ".config/licencify/config.toml",
        &format!(
            "#:schema {EXPECTED_SCHEMA_URL}\n\nversion = 1\nlicencify-version = 1\n\n[default]\nlicence = \"MIT AND Apache-2.0\"\nauthor = \"Ada Lovelace\"\nyear = \"2026\"\nbasename = \"LICENCE\"\n"
        ),
    );
    let notice = "Permission is hereby granted, free of charge\nROOT-NOTICE-MARKER\n";
    project.write("LICENCE", notice);

    let output = project.run(&["init", "--yes"]);

    assert!(output.status.success(), "{}", text(&output.stderr));
    let stdout = text(&output.stdout);
    assert!(
        stdout.contains("Would move LICENCE to LICENSES/MIT.txt"),
        "{stdout}"
    );
    assert!(!project.root.join("LICENCE").exists());
    assert_eq!(
        fs::read_to_string(project.root.join("LICENSES/MIT.txt")).unwrap(),
        notice
    );
    assert!(project.root.join("LICENSES/Apache-2.0.txt").exists());
    assert!(!project.root.join("LICENSE").exists());
}

#[test]
fn init_leaves_an_unidentified_root_notice_in_place() {
    let project = Project::new();
    project.write(
        ".config/licencify/config.toml",
        &format!(
            "#:schema {EXPECTED_SCHEMA_URL}\n\nversion = 1\nlicencify-version = 1\n\n[default]\nlicence = \"MIT AND Apache-2.0\"\nauthor = \"Ada Lovelace\"\nyear = \"2026\"\n"
        ),
    );
    project.write("COPYING", "custom terms nobody knows\n");

    let output = project.run(&["init", "--yes"]);

    assert!(output.status.success(), "{}", text(&output.stderr));
    assert!(text(&output.stderr).contains("could not identify licence terms"));
    assert_eq!(
        fs::read_to_string(project.root.join("COPYING")).unwrap(),
        "custom terms nobody knows\n"
    );
}

#[test]
fn init_json_dry_run_prints_a_plan() {
    let project = Project::new();

    let output = project.run(&["--json", "init", "--dry-run"]);

    assert!(output.status.success(), "{}", text(&output.stderr));
    let body: serde_json::Value = serde_json::from_str(text(&output.stdout).trim())
        .unwrap_or_else(|err| panic!("{err}\n{}", text(&output.stdout)));
    assert_eq!(body["dry_run"], true);
    assert!(
        body["messages"].to_string().contains("Would create"),
        "{body}"
    );
    assert!(!project.root.join(".config/licencify/config.toml").exists());
}

#[test]
fn init_no_input_refuses_to_move_a_root_notice() {
    let project = Project::new();
    project.write(
        ".config/licencify/config.toml",
        &format!(
            "#:schema {EXPECTED_SCHEMA_URL}\n\nversion = 1\nlicencify-version = 1\n\n[default]\nlicence = \"MIT AND Apache-2.0\"\nauthor = \"Ada Lovelace\"\nyear = \"2026\"\n"
        ),
    );
    project.write(
        "LICENCE",
        "Permission is hereby granted, free of charge\nROOT-NOTICE-MARKER\n",
    );

    let output = project.run(&["init", "--no-input"]);

    assert_eq!(output.status.code(), Some(2), "{}", text(&output.stderr));
    assert!(project.root.join("LICENCE").exists());
    assert!(!project.root.join("LICENSES/MIT.txt").exists());
}

#[test]
fn init_without_yes_does_not_move_a_root_notice_when_stdin_is_not_a_terminal() {
    let project = Project::new();
    project.write(
        ".config/licencify/config.toml",
        &format!(
            "#:schema {EXPECTED_SCHEMA_URL}\n\nversion = 1\nlicencify-version = 1\n\n[default]\nlicence = \"MIT AND Apache-2.0\"\nauthor = \"Ada Lovelace\"\nyear = \"2026\"\n"
        ),
    );
    project.write(
        "LICENCE",
        "Permission is hereby granted, free of charge\nROOT-NOTICE-MARKER\n",
    );

    let output = project.run(&["init"]);

    assert_eq!(output.status.code(), Some(2), "{}", text(&output.stderr));
    assert!(
        text(&output.stderr).contains("--yes"),
        "{}",
        text(&output.stderr)
    );
    assert!(project.root.join("LICENCE").exists());
    assert!(!project.root.join("LICENSES/MIT.txt").exists());
}

#[test]
fn init_dry_run_previews_a_root_move_without_writing() {
    let project = Project::new();
    project.write(
        ".config/licencify/config.toml",
        &format!(
            "#:schema {EXPECTED_SCHEMA_URL}\n\nversion = 1\nlicencify-version = 1\n\n[default]\nlicence = \"MIT AND Apache-2.0\"\nauthor = \"Ada Lovelace\"\nyear = \"2026\"\n"
        ),
    );
    project.write(
        "LICENSE",
        "Permission is hereby granted, free of charge\nROOT-NOTICE-MARKER\n",
    );

    let output = project.run(&["init", "--dry-run"]);

    assert!(output.status.success(), "{}", text(&output.stderr));
    assert!(
        text(&output.stdout).contains("Would move LICENSE to LICENSES/MIT.txt"),
        "{}",
        text(&output.stdout)
    );
    assert!(project.root.join("LICENSE").exists());
    assert!(!project.root.join("LICENSES").exists());
}

#[test]
fn init_previews_and_syncs_reuse_annotations() {
    let project = Project::new();
    project.write("src/lib.rs", "fn demo() {}\n");
    project.write(
        ".config/licencify/config.toml",
        "version = 1\nlicencify-version = 1\n\n[default]\nlicence = \"MIT\"\nauthor = \"Ada Lovelace\"\nyear = \"2026\"\nbasename = \"LICENCE\"\n\n[[annotations]]\npath = \"src/lib.rs\"\nSPDX-FileCopyrightText = \"2026 Ada Lovelace\"\nSPDX-License-Identifier = \"MIT\"\n",
    );

    let preview = project.run(&["init", "--dry-run"]);
    assert!(preview.status.success(), "{}", text(&preview.stderr));
    assert!(
        text(&preview.stdout).contains("REUSE.toml"),
        "{}",
        text(&preview.stdout)
    );
    assert!(!project.root.join("REUSE.toml").exists());

    let output = project.run(&["init", "--yes"]);
    assert!(output.status.success(), "{}", text(&output.stderr));
    let reuse = fs::read_to_string(project.root.join("REUSE.toml")).unwrap();
    assert!(reuse.contains("src/lib.rs"), "{reuse}");
    assert!(reuse.contains("MIT"), "{reuse}");
}

#[test]
fn init_ignores_legacy_subdir_scan_and_additional_licence_keys() {
    let project = Project::new();
    project.write(
        ".config/licencify/config.toml",
        "version = 1\nlicencify-version = 1\n\n[default]\nlicence = \"MIT\"\nadditional-licences = [\"Apache-2.0\"]\nauthor = \"Ada Lovelace\"\nyear = \"2026\"\n\n[[subdirs]]\npath = \"docs\"\nlicence = \"GPL-3.0-only\"\n\n[scan]\nexclude = [\"vendor\"]\n",
    );
    fs::create_dir_all(project.root.join("docs")).unwrap();

    let output = project.run_in(&project.root.join("docs"), &["init", "--yes"]);

    assert!(output.status.success(), "{}", text(&output.stderr));
    let licenses = project.root.join("docs/LICENSES");
    assert!(
        licenses.join("MIT.txt").exists(),
        "the active licence stays the versioned default"
    );
    assert!(
        !licenses.join("Apache-2.0.txt").exists(),
        "additional-licences is not an active field"
    );
    assert!(
        !licenses.join("GPL-3.0-only.txt").exists(),
        "[[subdirs]] is not an active field"
    );
}

#[test]
fn init_reads_defaults_and_annotations_from_a_root_config_name() {
    let project = Project::new();
    project.write("src/lib.rs", "fn demo() {}\n");
    project.write(
        "licencify.toml",
        "version = 1\nlicencify-version = 1\n\n[default]\nlicence = \"MIT\"\nauthor = \"Ada Lovelace\"\nyear = \"2026\"\n\n[[annotations]]\npath = \"src/lib.rs\"\nSPDX-FileCopyrightText = \"2026 Ada Lovelace\"\nSPDX-License-Identifier = \"Apache-2.0\"\n",
    );

    let output = project.run(&["init", "--yes"]);

    assert!(output.status.success(), "{}", text(&output.stderr));
    assert!(project.root.join("LICENSES/MIT.txt").exists());
    assert!(project.root.join("LICENSES/Apache-2.0.txt").exists());
    assert!(!project.root.join(".config/licencify/config.toml").exists());
    let mit = fs::read_to_string(project.root.join("LICENSES/MIT.txt")).unwrap();
    assert!(mit.contains("Ada Lovelace"), "{mit}");
}
