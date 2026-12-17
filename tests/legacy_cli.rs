use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};

struct Project {
    parent: PathBuf,
}

impl Project {
    fn new() -> Self {
        let parent = std::env::temp_dir().join(format!(
            "licencify-legacy-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&parent).unwrap();
        Self { parent }
    }

    fn run(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_licencify"))
            .args(args)
            .current_dir(&self.parent)
            .env_remove("LICENCIFY_NO_INPUT")
            .env_remove("NO_COLOR")
            .env_remove("CLICOLOR_FORCE")
            .env_remove("FORCE_COLOR")
            .output()
            .expect("run licencify")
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
fn removed_legacy_commands_exit_2_and_name_the_replacement() {
    let project = Project::new();
    let cases = [
        (
            &["add", "MIT", "--yes"][..],
            "`add` was removed. Use `init`.",
        ),
        (&["apply", "--yes"][..], "`apply` was removed. Use `init`."),
        (
            &["update", "MIT", "--yes"][..],
            "`update` was removed. Use `annotate`.",
        ),
        (&["scan", "MIT"][..], "`scan` was removed. Use `check`."),
        (
            &["schema", "--output", "out.json"][..],
            "`schema` was removed. The JSON Schema is `schema/config.json`; there is no schema command.",
        ),
        (
            &["list", "--limit", "1"][..],
            "`list` was removed. Use `licence list`.",
        ),
        (
            &["search", "MIT"][..],
            "`search` was removed. Use `licence search`.",
        ),
        (
            &["detect", "LICENSE"][..],
            "`detect` was removed. Use `licence detect`.",
        ),
        (
            &["cache", "info"][..],
            "`cache info` was removed. Use `cache` to print the cache directory, file count, and size.",
        ),
        (
            &["cache", "fetch-all"][..],
            "`cache fetch-all` was removed. Use `cache fetch`.",
        ),
        (
            &["config", "init"][..],
            "`config init` was removed. Use `init`.",
        ),
        (
            &["--config-target", "shared", "check"][..],
            "`--config-target` was removed. Use `config set` with `--local`, `--global`, or `--annotation`.",
        ),
        (
            &["init", "-Y"][..],
            "`-Y` was removed. Use `-y` or `--yes`.",
        ),
    ];

    for (args, expected) in cases {
        let output = project.run(args);
        let stderr = text(&output.stderr);
        assert_eq!(code(&output), 2, "{args:?}\n{stderr}");
        assert!(
            stderr.contains(expected),
            "{args:?}\nexpected {expected}\n{stderr}"
        );
    }
}

#[test]
fn help_hides_removed_commands_and_keeps_replacements() {
    let project = Project::new();
    let help = project.run(&["--help"]);
    assert_eq!(code(&help), 0, "{}", text(&help.stderr));
    let stdout = text(&help.stdout);
    for removed in [
        "  add ",
        "  apply ",
        "  update ",
        "  scan ",
        "  schema ",
        "  list ",
        "  search ",
        "  detect ",
        "--config-target",
        "fetch-all",
    ] {
        assert!(
            !stdout.contains(removed),
            "{removed} still in help:\n{stdout}"
        );
    }
    assert!(stdout.contains("licence"), "{stdout}");
    assert!(stdout.contains("init"), "{stdout}");
    assert!(stdout.contains("check"), "{stdout}");

    let cache = text(&project.run(&["cache", "--help"]).stdout);
    assert!(cache.contains("fetch"), "{cache}");
    assert!(!cache.contains("fetch-all"), "{cache}");
    assert!(!cache.contains("info"), "{cache}");

    let config = text(&project.run(&["config", "--help"]).stdout);
    assert!(config.contains("migrate"), "{config}");
    assert!(!config.contains("init"), "{config}");

    let kept = project.run(&["licence", "list", "--limit", "1"]);
    assert_eq!(code(&kept), 0, "{}", text(&kept.stderr));
}
