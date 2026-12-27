//! Where the game's files are read from: over HTTP in the browser; natively, from
//! `Vendetta.zip` next to the program, or else the `assets` folder (as in the repository).

/// The bytes of a file, by its URL (see `Manifest::url`).
#[cfg(target_arch = "wasm32")]
pub async fn read(url: &str) -> Result<Vec<u8>, String> {
    macroquad::file::load_file(url).await.map_err(|e| e.to_string())
}

#[cfg(not(target_arch = "wasm32"))]
pub async fn read(url: &str) -> Result<Vec<u8>, String> {
    native::read(url)
}

pub async fn read_text(url: &str) -> Result<String, String> {
    String::from_utf8(read(url).await?).map_err(|e| format!("{url}: {e}"))
}

#[cfg(not(target_arch = "wasm32"))]
pub mod native {
    use crate::assets::ROOT;
    use std::fs::File;
    use std::io::{BufReader, Read};
    use std::path::{Path, PathBuf};
    use std::sync::{Mutex, OnceLock};

    pub const ARCHIVE: &str = "Vendetta.zip";

    pub enum Source {
        Zip(Box<Mutex<zip::ZipArchive<BufReader<File>>>>),
        Folder(PathBuf),
    }

    impl Source {
        pub fn zip(path: &Path) -> Result<Source, String> {
            let file = File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
            let archive = zip::ZipArchive::new(BufReader::new(file)).map_err(|e| format!("{}: {e}", path.display()))?;
            Ok(Source::Zip(Box::new(Mutex::new(archive))))
        }

        /// A file by its path from the assets' root.
        pub fn read(&self, path: &str) -> Result<Vec<u8>, String> {
            match self {
                Source::Folder(root) => std::fs::read(root.join(path)).map_err(|e| format!("{path}: {e}")),
                Source::Zip(archive) => {
                    let mut archive = archive.lock().unwrap();
                    let mut file = archive.by_name(path).map_err(|e| format!("{path}: {e}"))?;
                    let mut bytes = Vec::with_capacity(file.size() as usize);
                    file.read_to_end(&mut bytes).map_err(|e| format!("{path}: {e}"))?;
                    Ok(bytes)
                }
            }
        }
    }

    fn find() -> Result<Source, String> {
        let beside = std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_owned)).unwrap_or_default();
        let archive = beside.join(ARCHIVE);
        if archive.exists() {
            return Source::zip(&archive);
        }
        [beside.join(ROOT), PathBuf::from(ROOT)]
            .into_iter()
            .find(|p| p.join("manifest.txt").exists())
            .map(Source::Folder)
            .ok_or_else(|| format!("{ARCHIVE} ?"))
    }

    pub fn read(url: &str) -> Result<Vec<u8>, String> {
        static SOURCE: OnceLock<Result<Source, String>> = OnceLock::new();
        let source = SOURCE.get_or_init(find).as_ref().map_err(Clone::clone)?;
        source.read(url.strip_prefix(ROOT).unwrap_or(url).trim_start_matches('/'))
    }

    #[cfg(test)]
    mod tests {
        use super::Source;
        use std::io::Write;

        #[test]
        fn reads_an_archive() {
            let path = std::env::temp_dir().join(format!("vendetta-source-{}.zip", std::process::id()));
            let mut zip = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
            let deflated = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
            zip.start_file("Donnees/Épée.ini", deflated).unwrap();
            zip.write_all("[Épée]\nPrix = 3\n".as_bytes()).unwrap();
            zip.finish().unwrap();
            let source = Source::zip(&path).unwrap();
            let (found, missing) = (source.read("Donnees/Épée.ini"), source.read("Donnees/Absent.ini"));
            drop(source);
            std::fs::remove_file(&path).unwrap();
            assert_eq!(found.unwrap(), "[Épée]\nPrix = 3\n".as_bytes());
            assert!(missing.is_err());
        }
    }
}
