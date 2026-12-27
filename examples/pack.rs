//! Build the two-file browser module and the self-contained offline page.
#![forbid(unsafe_code)]
use std::{fs, io, path::PathBuf};

fn main() -> io::Result<()> {
    let target =
        std::env::var_os("CARGO_TARGET_DIR").map_or_else(|| PathBuf::from("target"), PathBuf::from);
    let output = target.join("browser");
    fs::create_dir_all(&output)?;
    let wasm = fs::read(target.join("wasm32-unknown-unknown/release/reeltools_web.wasm"))?;
    let binding = include_str!("../web/reeltools.mjs");
    fs::write(output.join("reeltools.wasm"), &wasm)?;
    fs::write(output.join("reeltools.mjs"), binding)?;
    let script = format!(
        "{binding}\nconst binary = new Uint8Array({wasm:?});\n{}\n{}",
        include_str!("../web/process.mjs"),
        include_str!("../web/page.mjs")
    );
    let page = include_str!("../web/index.html")
        .replace("/* STYLES */", include_str!("../web/page.css"))
        .replace("/* MODULE */", &script);
    fs::write(output.join("reeltools.html"), page)
}
