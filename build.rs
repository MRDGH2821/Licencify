use std::env;
use std::path::Path;

fn schema_url(package_version: &str) -> Result<String, String> {
    const MAIN_URL: &str =
        "https://raw.githubusercontent.com/MRDGH2821/Licencify/main/schema/config.json";

    if env::var("LICENCIFY_RELEASE_BUILD").as_deref() != Ok("1") {
        return Ok(MAIN_URL.to_string());
    }

    let release_tag = env::var("LICENCIFY_RELEASE_TAG")
        .map_err(|_| "LICENCIFY_RELEASE_BUILD=1 requires LICENCIFY_RELEASE_TAG".to_string())?;
    let expected_tag = format!("v{package_version}");
    if release_tag != expected_tag {
        return Err(format!(
            "LICENCIFY_RELEASE_TAG={release_tag} does not match package tag {expected_tag}"
        ));
    }

    let manifest_dir = env::var("CARGO_MANIFEST_DIR")
        .map_err(|_| "CARGO_MANIFEST_DIR is unavailable".to_string())?;
    let schema_path = Path::new(&manifest_dir).join("schema/config.json");
    if !schema_path.is_file() {
        return Err(format!(
            "committed JSON Schema is missing: {}",
            schema_path.display()
        ));
    }

    Ok(format!(
        "https://raw.githubusercontent.com/MRDGH2821/Licencify/{release_tag}/schema/config.json"
    ))
}

fn main() {
    println!("cargo:rerun-if-env-changed=LICENCIFY_RELEASE_BUILD");
    println!("cargo:rerun-if-env-changed=LICENCIFY_RELEASE_TAG");

    let package_version = env::var("CARGO_PKG_VERSION").expect("CARGO_PKG_VERSION is unavailable");
    let schema_url = match schema_url(&package_version) {
        Ok(url) => url,
        Err(error) => panic!("{error}"),
    };
    println!("cargo:rustc-env=LICENCIFY_SCHEMA_URL={schema_url}");
}
