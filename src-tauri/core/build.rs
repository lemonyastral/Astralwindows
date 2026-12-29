//! Puts every file in the repository's `regfiler` folder into the app. `src/regfiles.rs` turns them into tweaks.
use std::{env, fs, path::Path};

fn main() {
    let dir = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("../../regfiler");
    println!("cargo:rerun-if-changed={}", dir.display());
    println!("cargo:rerun-if-changed=build.rs");
    let mut files: Vec<_> = fs::read_dir(&dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_file()).collect();
    files.sort();
    let mut out = String::from("pub const FILES: &[(&str, &[u8])] = &[\n");
    for p in files {
        let name = p.file_name().unwrap().to_string_lossy().to_string();
        // The guide itself, and files that systems hide.
        if name.starts_with('.') || name.to_lowercase().ends_with(".md") {
            continue;
        }
        println!("cargo:rerun-if-changed={}", p.display());
        out += &format!("    ({name:?}, include_bytes!({:?})),\n", p.display().to_string());
    }
    out += "];\n";
    fs::write(Path::new(&env::var("OUT_DIR").unwrap()).join("regfiler.rs"), out).unwrap();
}
