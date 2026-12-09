//! Embeds Pult's own fixture library (`fixtures/` at the repo root) so every
//! build of the engine carries it, offline. Reads `fixtures/library.json` and
//! writes a table of `(path, include_bytes!(…))` for every file it names.

use std::path::PathBuf;

fn main() {
    let root = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("../../fixtures");
    let root = root
        .canonicalize()
        .expect("fixtures/ folder at the repo root");
    let manifest = root.join("library.json");
    println!("cargo:rerun-if-changed={}", root.display());
    println!("cargo:rerun-if-changed={}", manifest.display());
    let text = std::fs::read_to_string(&manifest).expect("fixtures/library.json");
    let v: serde_json::Value = serde_json::from_str(&text).expect("fixtures/library.json is JSON");
    let mut out = String::from("/// Files of Pult's own fixture library: (path in fixtures/, bytes).\npub static FILES: &[(&str, &[u8])] = &[\n");
    for f in v["fixtures"].as_array().expect("\"fixtures\" list") {
        let rel = f["file"].as_str().expect("every fixture has a \"file\"");
        assert!(
            !rel.contains(".."),
            "library file {rel:?} must stay inside fixtures/"
        );
        let p = root.join(rel);
        assert!(
            p.is_file(),
            "fixtures/library.json names {rel}, which does not exist"
        );
        println!("cargo:rerun-if-changed={}", p.display());
        out += &format!(
            "    ({rel:?}, include_bytes!({:?})),\n",
            p.display().to_string()
        );
    }
    out += "];\n";
    out += &format!(
        "pub static MANIFEST: &str = include_str!({:?});\n",
        manifest.display().to_string()
    );
    let dest = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("pult_files.rs");
    std::fs::write(dest, out).unwrap();
}
