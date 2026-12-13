use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=app.manifest");
    println!("cargo:rerun-if-changed=app.ico");

    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let manifest = PathBuf::from("app.manifest");
    let icon = PathBuf::from("app.ico");
    let rc_path = out_dir.join("app.rc");
    let res_path = out_dir.join("app.res");

    let manifest_abs = fs::canonicalize(&manifest).unwrap_or(manifest);
    let manifest_str = manifest_abs
        .to_string_lossy()
        .trim_start_matches(r"\\?\")
        .replace('\\', "\\\\");

    let mut rc_content = format!("1 24 \"{}\"\n", manifest_str);
    if icon.exists() {
        let icon_abs = fs::canonicalize(&icon).unwrap_or(icon);
        let icon_str = icon_abs
            .to_string_lossy()
            .trim_start_matches(r"\\?\")
            .replace('\\', "\\\\");
        rc_content.push_str(&format!("1 ICON \"{}\"\n", icon_str));
    }
    fs::write(&rc_path, rc_content).unwrap();

    let status = Command::new("windres")
        .args([
            rc_path.to_str().unwrap(),
            "-O",
            "coff",
            "-o",
            res_path.to_str().unwrap(),
        ])
        .status();

    if let Ok(s) = status {
        if s.success() {
            println!("cargo:rustc-link-arg={}", res_path.display());
        }
    }
}
