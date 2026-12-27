//! What the page's menus show (see `sim::menu`): `cargo run --release -p sim --example races
//! [assets] [dist]` writes `races.json` and `documents.json` there (build-web.sh), and
//! `races-<n>.json` and `documents-<n>.json` for each choice of player mods, `n` having a bit
//! for each of `Files::available_mods`. Prints the names of the files.

use sim::files::Files;
use sim::menu::{Texts, documents, races, races_of_mods};
use std::path::Path;

fn main() {
    let root = std::env::args().nth(1).unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../assets").display().to_string());
    let out = std::env::args().nth(2).unwrap_or_else(|| "dist".to_owned());
    let mut files = Files::from_dir(Path::new(&root)).expect("converted assets");
    let made = races_of_mods(&mut files);
    for choice in 0..1usize << made.len() {
        let chosen: Vec<String> = made.iter().enumerate().filter(|(k, _)| choice >> k & 1 == 1).map(|(_, (m, _))| m.clone()).collect();
        files.set_mods(&chosen);
        let texts = Texts::load(&files);
        for (name, text) in [("races", races(&files, &texts, &made)), ("documents", documents(&files, &texts))] {
            let name = if choice == 0 { format!("{name}.json") } else { format!("{name}-{choice}.json") };
            std::fs::write(Path::new(&out).join(&name), text).expect("writing the data");
            println!("{name}");
        }
    }
}
