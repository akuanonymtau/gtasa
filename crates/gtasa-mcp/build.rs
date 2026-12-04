use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=../../packaging/windows/gtasa.ico");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let ico_path = manifest_dir
        .join("../../packaging/windows/gtasa.ico")
        .canonicalize()
        .expect("gtasa.ico missing");
    let ico_rc = ico_path.to_string_lossy().replace('\\', "/");

    let rc_content = format!(
        r#"1 ICON "{ico_rc}"
1 VERSIONINFO
FILEVERSION 0,1,0,0
PRODUCTVERSION 0,1,0,0
FILEFLAGSMASK 0x3fL
FILEFLAGS 0x0L
FILEOS 0x40004L
FILETYPE 0x1L
FILESUBTYPE 0x0L
BEGIN
    BLOCK "StringFileInfo"
    BEGIN
        BLOCK "040904B0"
        BEGIN
            VALUE "CompanyName", "akuanonymtau"
            VALUE "FileDescription", "GTA San Andreas GXT MCP Server for AI Agents"
            VALUE "FileVersion", "0.1.0.0"
            VALUE "InternalName", "gtasa-mcp.exe"
            VALUE "OriginalFilename", "gtasa-mcp.exe"
            VALUE "ProductName", "gtasa"
            VALUE "ProductVersion", "0.1.0"
        END
    END
    BLOCK "VarFileInfo"
    BEGIN
        VALUE "Translation", 0x0409, 1200
    END
END
"#
    );

    let rc_path = out_dir.join("mcp.rc");
    let obj_path = out_dir.join("mcp_res.o");
    fs::write(&rc_path, rc_content).expect("write mcp.rc");

    let windres = if Command::new("x86_64-w64-mingw32-windres")
        .arg("--version")
        .output()
        .is_ok()
    {
        "x86_64-w64-mingw32-windres"
    } else {
        "windres"
    };

    let status = Command::new(windres)
        .args(["-i"])
        .arg(&rc_path)
        .args(["-O", "coff", "-o"])
        .arg(&obj_path)
        .status()
        .expect("failed to invoke windres");
    assert!(status.success(), "windres failed with {status}");

    println!("cargo:rustc-link-arg-bins={}", obj_path.display());
}
