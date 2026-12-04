use std::env;
use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=../../packaging/windows/gtasa.ico");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let ico_path = manifest_dir
        .join("../../packaging/windows/gtasa.ico")
        .canonicalize()
        .expect("gtasa.ico missing");
    let pkg_version = env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "0.1.0".to_string());

    let mut res = winresource::WindowsResource::new();
    res.set_icon(ico_path.to_str().expect("valid utf-8 icon path"))
        .set("CompanyName", "akuanonymtau")
        .set("FileDescription", "GTA San Andreas GXT MCP Server for AI Agents")
        .set("InternalName", "gtasa-mcp.exe")
        .set("OriginalFilename", "gtasa-mcp.exe")
        .set("ProductName", "gtasa")
        .set("ProductVersion", &pkg_version);
    res.compile().expect("failed to compile Windows resources");
}
