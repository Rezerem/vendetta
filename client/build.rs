//! `VENDETTA_RULES`: a digest of what makes a world and its ticks. In network play every copy
//! of the world must be made and stepped by the same code (see `menu::multi`), be it built for
//! Windows or for Linux.

use std::path::{Path, PathBuf};

fn sources(folder: &Path, out: &mut Vec<PathBuf>) {
    let mut entries: Vec<PathBuf> = std::fs::read_dir(folder).unwrap().map(|e| e.unwrap().path()).collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            sources(&path, out);
        } else {
            out.push(path);
        }
    }
}

fn main() {
    let mut files = Vec::new();
    sources(Path::new("../sim/src"), &mut files);
    files.extend(["src/main.rs", "src/net.rs", "src/options.rs", "../server/src/lib.rs"].map(PathBuf::from));
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for path in &files {
        println!("cargo::rerun-if-changed={}", path.display());
        // (whatever the line ends the file was checked out with)
        for b in std::fs::read(path).unwrap().into_iter().filter(|b| *b != b'\r') {
            hash = (hash ^ b as u64).wrapping_mul(0x100_0000_01b3);
        }
    }
    println!("cargo::rerun-if-changed=../sim/src");
    println!("cargo::rustc-env=VENDETTA_RULES={hash:016x}");
}
