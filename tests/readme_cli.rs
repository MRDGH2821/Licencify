use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};

struct Project {
    parent: PathBuf,
    root: PathBuf,
}

impl Project {
    fn new() -> Self {
        let parent = std::env::temp_dir().join(format!(
            "licencify-readme-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let root = parent.join("project");
        fs::create_dir_all(&root).unwrap();
        fs::create_dir_all(parent.join("xdg")).unwrap();
        fs::create_dir_all(parent.join("cache")).unwrap();
        let status = Command::new("git")
            .args(["init", "-q"])
            .current_dir(&root)
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .status()
            .unwrap();
        assert!(status.success());
        Self { parent, root }
    }

    fn write(&self, rel: &str, contents: &str) {
        let path = self.root.join(rel);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(path, contents).unwrap();
    }

    fn run(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_licencify"))
            .args(args)
            .current_dir(&self.root)
            .env("XDG_CONFIG_HOME", self.parent.join("xdg"))
            .env("XDG_CACHE_HOME", self.parent.join("cache"))
            .env_remove("PRJ_ROOT")
            .env_remove("PRJ_CONFIG_HOME")
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .env_remove("LICENCIFY_NO_INPUT")
            .output()
            .unwrap()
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

fn single_project() -> Project {
    let project = Project::new();
    project.write(
        ".config/licencify/config.toml",
        "version = 1\nlicencify-version = 1\n\n[default]\nlicence = \"MIT\"\nauthor = \"Ada Lovelace\"\nyear = \"2026\"\nbasename = \"LICENCE\"\n",
    );
    project.write("LICENCE", "Permission is hereby granted, free of charge\n");
    project.write("README.md", "Hello project\n\nHandwritten note.\n");
    project
}

#[test]
fn readme_check_reports_drift_without_creating_a_missing_readme() {
    let project = Project::new();
    let output = project.run(&["readme", "check"]);
    assert!(output.status.success(), "{}", text(&output.stderr));
    assert!(text(&output.stdout).contains("No Markdown README found."));
    assert!(!project.root.join("README.md").exists());

    let project = single_project();
    let before = fs::read_to_string(project.root.join("README.md")).unwrap();
    let output = project.run(&["readme", "check"]);
    assert_eq!(output.status.code(), Some(1), "{}", text(&output.stderr));
    assert!(
        !text(&output.stderr).contains("Error:"),
        "{}",
        text(&output.stderr)
    );
    assert!(text(&output.stdout).contains("out of date"));
    assert_eq!(
        fs::read_to_string(project.root.join("README.md")).unwrap(),
        before
    );

    let json = project.run(&["readme", "check", "--json"]);
    assert_eq!(json.status.code(), Some(1));
    let stdout = text(&json.stdout);
    assert!(stdout.contains("\"drift\":true"), "{stdout}");
    assert!(stdout.contains("\"path\":\"README.md\""), "{stdout}");
    assert!(!stdout.contains("out of date"), "{stdout}");
}

#[test]
fn readme_check_fails_when_the_explicit_path_is_missing() {
    let project = single_project();
    let output = project.run(&["readme", "check", "docs/MISSING.md"]);
    assert_eq!(output.status.code(), Some(1), "{}", text(&output.stderr));
    assert!(text(&output.stderr).contains("docs/MISSING.md"));
    assert!(!project.root.join("docs/MISSING.md").exists());
}

#[test]
fn readme_check_ignores_a_non_markdown_readme() {
    let project = Project::new();
    project.write("README.rst", "Hello\n");
    let output = project.run(&["readme", "check"]);
    assert!(output.status.success(), "{}", text(&output.stderr));
    assert!(text(&output.stdout).contains("No Markdown README found."));
    assert!(!project.root.join("README.md").exists());
}

#[test]
fn readme_update_preserves_handwritten_text_and_links_the_root_file() {
    let project = single_project();
    project.write(
        "README.md",
        "Hello project\n\nHandwritten note. See [old](COPYING).\n",
    );
    let original = fs::read_to_string(project.root.join("README.md")).unwrap();

    let dry = project.run(&["readme", "update", "--dry-run"]);
    assert!(dry.status.success(), "{}", text(&dry.stderr));
    assert!(text(&dry.stdout).contains("Would update README.md"));
    assert_eq!(
        fs::read_to_string(project.root.join("README.md")).unwrap(),
        original
    );

    let output = project.run(&["readme", "update", "--yes"]);
    assert!(output.status.success(), "{}", text(&output.stderr));
    assert!(
        text(&output.stderr).contains("COPYING"),
        "{}",
        text(&output.stderr)
    );
    let readme = fs::read_to_string(project.root.join("README.md")).unwrap();
    assert!(readme.contains("Hello project"), "{readme}");
    assert!(readme.contains("Handwritten note."), "{readme}");
    assert!(readme.contains("](LICENCE)"), "{readme}");
    assert!(!readme.contains("](./LICENCE)"), "{readme}");
    assert!(!readme.contains("](LICENSE)"), "{readme}");

    let again = project.run(&["readme", "check"]);
    assert!(again.status.success(), "{}", text(&again.stderr));
    assert!(text(&again.stdout).contains("up to date"));
}

#[test]
fn readme_update_links_licenses_for_several_licences_without_a_dead_root_link() {
    let project = Project::new();
    project.write(
        ".config/licencify/config.toml",
        "version = 1\nlicencify-version = 1\n\n[default]\nlicence = \"MIT\"\nadditional-licences = [\"Apache-2.0\"]\nauthor = \"Ada Lovelace\"\nyear = \"2026\"\n",
    );
    project.write("LICENSES/MIT.txt", "MIT\n");
    project.write("LICENSES/Apache-2.0.txt", "Apache\n");
    project.write("README.md", "Hello project\n");

    let output = project.run(&["readme", "update", "--yes", "--json"]);
    assert!(output.status.success(), "{}", text(&output.stderr));
    let stdout = text(&output.stdout);
    assert!(stdout.contains("\"changed\":true"), "{stdout}");
    assert!(stdout.contains("\"dry_run\":false"), "{stdout}");
    let readme = fs::read_to_string(project.root.join("README.md")).unwrap();
    assert!(readme.contains("Hello project"), "{readme}");
    assert!(readme.contains("](LICENSES/)"), "{readme}");
    assert!(readme.contains("](LICENSES/MIT.txt)"), "{readme}");
    assert!(readme.contains("](LICENSES/Apache-2.0.txt)"), "{readme}");
    assert!(!readme.contains("](LICENCE)"), "{readme}");
    assert!(!readme.contains("](./LICENCE)"), "{readme}");
    assert!(!readme.contains("](LICENSE)"), "{readme}");
}

#[test]
fn readme_update_does_not_invent_a_root_link_when_no_notice_exists() {
    let project = Project::new();
    project.write(
        ".config/licencify/config.toml",
        "version = 1\nlicencify-version = 1\n\n[default]\nlicence = \"MIT\"\nauthor = \"Ada Lovelace\"\nbasename = \"LICENCE\"\n",
    );
    project.write("README.md", "Hello project\n");

    let output = project.run(&["readme", "update", "--yes"]);
    assert!(output.status.success(), "{}", text(&output.stderr));
    let readme = fs::read_to_string(project.root.join("README.md")).unwrap();
    assert!(readme.contains("Hello project"), "{readme}");
    assert!(readme.contains("MIT"), "{readme}");
    assert!(!readme.contains("](LICENCE)"), "{readme}");
    assert!(!readme.contains("](./LICENCE)"), "{readme}");
    assert!(!project.root.join("LICENCE").exists());
}

#[test]
fn init_update_readme_is_opt_in_and_links_the_root_notice() {
    let project = single_project();
    fs::remove_file(project.root.join("LICENCE")).unwrap();
    let original = fs::read_to_string(project.root.join("README.md")).unwrap();

    let skipped = project.run(&["init", "--yes"]);
    assert!(skipped.status.success(), "{}", text(&skipped.stderr));
    assert_eq!(
        fs::read_to_string(project.root.join("README.md")).unwrap(),
        original
    );

    let output = project.run(&["init", "--update-readme", "--yes"]);
    assert!(output.status.success(), "{}", text(&output.stderr));
    let readme = fs::read_to_string(project.root.join("README.md")).unwrap();
    assert!(readme.contains("Hello project"), "{readme}");
    assert!(readme.contains("Handwritten note."), "{readme}");
    assert!(readme.contains("](LICENCE)"), "{readme}");
    assert!(project.root.join("LICENCE").exists());
}
