use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=assets/app.rc");
    println!("cargo:rerun-if-changed=assets/desk_panel.ico");

    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let obj_path = out_dir.join("app_res.o");

    let status = Command::new("windres")
        .args([
            "assets/app.rc",
            "-O",
            "coff",
            "-o",
            obj_path.to_str().unwrap(),
        ])
        .status();

    if let Ok(st) = status {
        if st.success() {
            println!("cargo:rustc-link-arg-bins={}", obj_path.display());
        }
    }
}
