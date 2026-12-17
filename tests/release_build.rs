use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn copy_dir(source: &Path, destination: &Path) {
    fs::create_dir_all(destination).unwrap();
    for entry in fs::read_dir(source).unwrap() {
        let entry = entry.unwrap();
        let source_path = entry.path();
        let destination_path = destination.join(entry.file_name());
        let file_type = entry.file_type().unwrap();
        if file_type.is_dir() {
            copy_dir(&source_path, &destination_path);
        } else {
            fs::copy(source_path, destination_path).unwrap();
        }
    }
}

fn fixture(remove_schema: bool) -> PathBuf {
    let parent = std::env::temp_dir().join(format!(
        "licencify-release-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&parent).unwrap();
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    for name in [
        "Cargo.toml",
        "Cargo.lock",
        "build.rs",
        "src",
        "schema",
        "templates",
        "data",
    ] {
        let source = manifest_dir.join(name);
        if source.exists() {
            if source.is_dir() {
                copy_dir(&source, &parent.join(name));
            } else {
                fs::copy(source, parent.join(name)).unwrap();
            }
        }
    }
    if remove_schema {
        fs::remove_file(parent.join("schema/config.json")).unwrap();
    }
    parent
}

fn run_build_script(project: &Path, envs: &[(&str, &str)]) -> Output {
    let executable = project.join(if cfg!(windows) {
        "licencify-build.exe"
    } else {
        "licencify-build"
    });
    assert!(
        Command::new("rustc")
            .arg("build.rs")
            .arg("-o")
            .arg(&executable)
            .current_dir(project)
            .status()
            .unwrap()
            .success()
    );
    let mut command = Command::new(executable);
    command
        .current_dir(project)
        .env("CARGO_MANIFEST_DIR", project)
        .env("CARGO_PKG_VERSION", "0.2.0");
    for (name, value) in envs {
        command.env(name, value);
    }
    command.output().unwrap()
}

fn init_project(project: &Path, envs: &[(&str, &str)]) -> (Output, String) {
    let runtime_project = project.join("runtime-project");
    let xdg = project.join("xdg");
    fs::create_dir_all(&runtime_project).unwrap();
    fs::create_dir_all(&xdg).unwrap();
    assert!(
        Command::new("git")
            .arg("init")
            .current_dir(&runtime_project)
            .status()
            .unwrap()
            .success()
    );
    let mut command = Command::new("cargo");
    command
        .arg("run")
        .arg("--manifest-path")
        .arg(project.join("Cargo.toml"))
        .arg("--")
        .arg("init")
        .current_dir(&runtime_project)
        .env("XDG_CONFIG_HOME", &xdg)
        .env("CARGO_TARGET_DIR", project.join("target"))
        .env_remove("PRJ_ROOT")
        .env_remove("PRJ_CONFIG_HOME");
    for (name, value) in envs {
        command.env(name, value);
    }
    let output = command.output().unwrap();
    let config = runtime_project.join(".config/licencify/config.toml");
    let contents = if config.exists() {
        fs::read_to_string(config).unwrap()
    } else {
        String::new()
    };
    (output, contents)
}

#[test]
fn development_build_uses_main_schema_url() {
    let project = fixture(false);
    let (output, contents) = init_project(&project, &[]);
    assert!(
        output.status.success(),
        "stdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(contents.starts_with(
        "#:schema https://raw.githubusercontent.com/MRDGH2821/Licencify/main/schema/config.json"
    ));
    let _ = fs::remove_dir_all(project);
}

#[test]
fn release_build_uses_matching_tag_schema_url() {
    let project = fixture(false);
    let envs = [
        ("LICENCIFY_RELEASE_BUILD", "1"),
        ("LICENCIFY_RELEASE_TAG", "v0.2.0"),
    ];
    let (output, contents) = init_project(&project, &envs);
    assert!(output.status.success());
    assert!(contents.starts_with(
        "#:schema https://raw.githubusercontent.com/MRDGH2821/Licencify/v0.2.0/schema/config.json"
    ));
    let _ = fs::remove_dir_all(project);
}

#[test]
fn release_build_rejects_missing_tag() {
    let project = fixture(false);
    let output = run_build_script(&project, &[("LICENCIFY_RELEASE_BUILD", "1")]);
    assert!(!output.status.success());
    let _ = fs::remove_dir_all(project);
}

#[test]
fn release_build_rejects_mismatched_tag() {
    let project = fixture(false);
    let envs = [
        ("LICENCIFY_RELEASE_BUILD", "1"),
        ("LICENCIFY_RELEASE_TAG", "v9.9.9"),
    ];
    let output = run_build_script(&project, &envs);
    assert!(!output.status.success());
    let _ = fs::remove_dir_all(project);
}

#[test]
fn release_build_rejects_missing_schema() {
    let project = fixture(true);
    assert!(!project.join("schema/config.json").exists());
    assert!(project.join("build.rs").exists());
    let envs = [
        ("LICENCIFY_RELEASE_BUILD", "1"),
        ("LICENCIFY_RELEASE_TAG", "v0.2.0"),
    ];
    let output = run_build_script(&project, &envs);
    assert!(
        !output.status.success(),
        "stdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let _ = fs::remove_dir_all(project);
}

#[test]
fn release_configuration_forwards_environment_and_checks_schema() {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let cross = fs::read_to_string(manifest_dir.join("Cross.toml")).unwrap();
    assert!(cross.contains("passthrough"));
    assert!(cross.contains("LICENCIFY_RELEASE_BUILD"));
    assert!(cross.contains("LICENCIFY_RELEASE_TAG"));

    let workflow = fs::read_to_string(manifest_dir.join(".github/workflows/release.yml")).unwrap();
    assert!(workflow.contains("LICENCIFY_RELEASE_BUILD"));
    assert!(workflow.contains("LICENCIFY_RELEASE_TAG"));
    assert!(workflow.contains("cargo test --test config_schema"));
}
