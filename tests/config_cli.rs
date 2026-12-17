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
            "licencify-config-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let root = parent.join("project");
        fs::create_dir_all(root.join(".config/licencify")).unwrap();
        fs::create_dir_all(parent.join("xdg")).unwrap();
        let status = Command::new("git")
            .arg("init")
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
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, contents).unwrap();
    }

    fn run(&self, dir: &str, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_licencify"))
            .args(args)
            .current_dir(self.root.join(dir))
            .env("XDG_CONFIG_HOME", self.parent.join("xdg"))
            .env_remove("PRJ_ROOT")
            .env_remove("PRJ_CONFIG_HOME")
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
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

#[test]
fn unversioned_config_stops_until_migrated() {
    let project = Project::new();
    let original = "[default]\nauthor = \"Ada\"\n";
    project.write(".config/licencify/config.toml", original);
    let output = project.run(".", &["--no-input", "config", "get", "author"]);
    assert!(!output.status.success(), "{}", text(&output.stdout));
    assert!(
        text(&output.stderr).contains("migrat"),
        "{}",
        text(&output.stderr)
    );
    assert_eq!(
        fs::read_to_string(project.root.join(".config/licencify/config.toml")).unwrap(),
        original
    );
}

#[test]
fn licencify_has_no_schema_command() {
    let project = Project::new();
    let help = project.run(".", &["--help"]);
    assert!(help.status.success(), "{}", text(&help.stderr));
    assert!(
        !text(&help.stdout).contains("schema"),
        "licencify --help should not offer schema command"
    );

    let schema = project.run(".", &["schema"]);
    assert!(
        !schema.status.success(),
        "licencify schema command should fail"
    );

    let config_schema = project.run(".", &["config", "schema"]);
    assert!(
        !config_schema.status.success(),
        "licencify config schema command should fail"
    );
}
