use std::env;
use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=../../packaging/assets/windows/gtasa.ico");
    println!("cargo:rerun-if-changed=../../packaging/assets/windows/app.manifest");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let ico_path = manifest_dir
        .join("../../packaging/assets/windows/gtasa.ico")
        .canonicalize()
        .expect("gtasa.ico missing");
    let manifest_path = manifest_dir
        .join("../../packaging/assets/windows/app.manifest")
        .canonicalize()
        .expect("app.manifest missing");
    let pkg_version = env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "0.1.0".to_string());

    let mut res = winresource::WindowsResource::new();
    res.set_icon(ico_path.to_str().expect("valid utf-8 icon path"))
        .set_manifest_file(manifest_path.to_str().expect("valid utf-8 manifest path"))
        .set("CompanyName", "akuanonymtau")
        .set("FileDescription", "GTA San Andreas GXT MCP Server for AI Agents")
        .set("InternalName", "gtasa-mcp.exe")
        .set("OriginalFilename", "gtasa-mcp.exe")
        .set("ProductName", "gtasa")
        .set("ProductVersion", &pkg_version);
    res.compile().expect("failed to compile Windows resources");
}
