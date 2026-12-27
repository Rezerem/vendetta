//! The system's windows to choose files. They run beside the menus, which wait behind a veil:
//! the game's own window goes on being drawn.

use super::Menus;
use std::path::PathBuf;
use std::thread::JoinHandle;

/// What the files chosen are for.
pub enum Purpose {
    /// Characters to read.
    Import,
    /// A file to write.
    Save(Vec<u8>),
}

pub struct Picker {
    window: JoinHandle<Result<Vec<PathBuf>, String>>,
    purpose: Purpose,
}

impl Menus {
    pub(super) fn pick_import(&mut self) {
        let title = self.t("Importer des personnages");
        self.open_picker(title, None, Purpose::Import);
    }

    /// Asks where to write a file.
    pub(super) fn pick_save(&mut self, name: &str, purpose: Purpose) {
        let name = name.replace(['\\', '/', ':', '*', '?', '"', '<', '>', '|'], " ");
        self.open_picker(String::new(), Some(name), purpose);
    }

    fn open_picker(&mut self, title: String, save: Option<String>, purpose: Purpose) {
        if self.picker.is_none() {
            let owner = system::owner();
            self.picker = Some(Picker { window: std::thread::spawn(move || system::ask(owner, &title, save.as_deref())), purpose });
        }
    }

    /// Whether the window is open; does what it was for once it closes.
    pub(super) fn picking(&mut self) -> bool {
        if self.picker.as_ref().is_none_or(|p| !p.window.is_finished()) {
            return self.picker.is_some();
        }
        let Some(p) = self.picker.take() else { return false };
        match (p.window.join().unwrap_or_else(|_| Err("?".to_owned())), p.purpose) {
            (Ok(paths), Purpose::Import) => self.import_files(&paths),
            (Ok(paths), Purpose::Save(bytes)) => {
                if let Some(Err(e)) = paths.first().map(|path| std::fs::write(path, &bytes)) {
                    self.tell(format!("{}\n{e}", paths[0].display()));
                }
            }
            (Err(e), _) => self.tell(e),
        }
        false
    }
}

#[cfg(windows)]
mod system {
    use std::ffi::c_void;
    use std::path::PathBuf;
    use std::ptr::null_mut;

    #[repr(C)]
    struct OpenFileName {
        size: u32,
        owner: *mut c_void,
        instance: *mut c_void,
        filter: *const u16,
        custom_filter: *mut u16,
        custom_filter_len: u32,
        filter_index: u32,
        file: *mut u16,
        file_len: u32,
        file_title: *mut u16,
        file_title_len: u32,
        folder: *const u16,
        title: *const u16,
        flags: u32,
        file_offset: u16,
        file_extension: u16,
        extension: *const u16,
        data: isize,
        hook: *mut c_void,
        template: *const u16,
        reserved: *mut c_void,
        reserved2: u32,
        flags_ex: u32,
    }

    #[link(name = "comdlg32")]
    unsafe extern "system" {
        fn GetOpenFileNameW(o: *mut OpenFileName) -> i32;
        fn GetSaveFileNameW(o: *mut OpenFileName) -> i32;
        fn CommDlgExtendedError() -> u32;
    }
    #[link(name = "ole32")]
    unsafe extern "system" {
        fn CoInitializeEx(reserved: *mut c_void, kind: u32) -> i32;
        fn CoUninitialize();
    }
    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetActiveWindow() -> *mut c_void;
    }

    const OVERWRITE_PROMPT: u32 = 0x2;
    const HIDE_READ_ONLY: u32 = 0x4;
    /// (the program may read its files from the current folder)
    const NO_CHANGE_DIR: u32 = 0x8;
    const MULTI_SELECT: u32 = 0x200;
    const PATH_MUST_EXIST: u32 = 0x800;
    const FILE_MUST_EXIST: u32 = 0x1000;
    const EXPLORER: u32 = 0x80000;

    /// The game's window, for the other to stay over it.
    pub fn owner() -> usize {
        // SAFETY: no arguments.
        unsafe { GetActiveWindow() as usize }
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain([0]).collect()
    }

    /// The files chosen, none if the player gives up; `save`: the name proposed for a new one.
    pub fn ask(owner: usize, title: &str, save: Option<&str>) -> Result<Vec<PathBuf>, String> {
        let extension = save.and_then(|s| s.rsplit_once('.')).map_or("txt", |s| s.1);
        let filter = wide(&format!("*.{extension}\0*.{extension}\0*.*\0*.*\0"));
        let (title_w, extension) = (wide(title), wide(extension));
        let mut file = vec![0u16; 32768];
        for (to, c) in file.iter_mut().take(250).zip(save.unwrap_or_default().encode_utf16()) {
            *to = c;
        }
        let kind = if save.is_some() { OVERWRITE_PROMPT } else { MULTI_SELECT | FILE_MUST_EXIST };
        let mut o = OpenFileName {
            size: size_of::<OpenFileName>() as u32,
            owner: owner as *mut c_void,
            instance: null_mut(),
            filter: filter.as_ptr(),
            custom_filter: null_mut(),
            custom_filter_len: 0,
            filter_index: 1,
            file: file.as_mut_ptr(),
            file_len: file.len() as u32,
            file_title: null_mut(),
            file_title_len: 0,
            folder: null_mut(),
            title: if title.is_empty() { null_mut() } else { title_w.as_ptr() },
            flags: kind | HIDE_READ_ONLY | NO_CHANGE_DIR | PATH_MUST_EXIST | EXPLORER,
            file_offset: 0,
            file_extension: 0,
            extension: extension.as_ptr(),
            data: 0,
            hook: null_mut(),
            template: null_mut(),
            reserved: null_mut(),
            reserved2: 0,
            flags_ex: 0,
        };
        // SAFETY: every text above outlives the call and ends with a zero, and the lengths are
        // the buffers'. The thread is the dialog's own.
        let (chosen, error) = unsafe {
            let com = CoInitializeEx(null_mut(), 2) >= 0;
            let chosen = if save.is_some() { GetSaveFileNameW(&mut o) } else { GetOpenFileNameW(&mut o) } != 0;
            let error = if chosen { 0 } else { CommDlgExtendedError() };
            if com {
                CoUninitialize();
            }
            (chosen, error)
        };
        match (chosen, error) {
            (true, _) => Ok(paths(&file)),
            (false, 0) => Ok(Vec::new()),
            (false, e) => Err(format!("Windows : {e:#x}")),
        }
    }

    /// One path, or a folder then the names of the files in it.
    pub(super) fn paths(file: &[u16]) -> Vec<PathBuf> {
        let mut parts = file.split(|&c| c == 0).take_while(|p| !p.is_empty()).map(String::from_utf16_lossy);
        let Some(first) = parts.next().map(PathBuf::from) else { return Vec::new() };
        let names: Vec<PathBuf> = parts.map(|n| first.join(n)).collect();
        if names.is_empty() { vec![first] } else { names }
    }
}

#[cfg(not(windows))]
mod system {
    use std::path::PathBuf;
    use std::process::Command;

    pub fn owner() -> usize {
        0
    }

    /// With the desktop's own program for it, GNOME's or KDE's.
    pub fn ask(_: usize, title: &str, save: Option<&str>) -> Result<Vec<PathBuf>, String> {
        let mut zenity = Command::new("zenity");
        zenity.args(["--file-selection", &format!("--title={}", if title.is_empty() { "Vendetta" } else { title })]);
        let mut kdialog = Command::new("kdialog");
        match save {
            Some(name) => {
                zenity.args(["--save", "--confirm-overwrite", &format!("--filename={name}")]);
                kdialog.args(["--getsavefilename", name]);
            }
            None => {
                zenity.args(["--multiple", "--separator=\n"]);
                kdialog.args(["--multiple", "--separate-output", "--getopenfilename", "."]);
            }
        }
        for program in [&mut zenity, &mut kdialog] {
            if let Ok(out) = program.output() {
                return Ok(String::from_utf8_lossy(&out.stdout).lines().filter(|l| !l.is_empty()).map(PathBuf::from).collect());
            }
        }
        Err("zenity / kdialog ?".to_owned())
    }
}

#[cfg(all(test, windows))]
mod tests {
    #[test]
    fn several_files_of_a_folder() {
        let text = |s: &str| super::system::paths(&s.encode_utf16().collect::<Vec<_>>());
        assert_eq!(text("C:\\a\\b.txt\0\0"), [std::path::PathBuf::from("C:\\a\\b.txt")]);
        assert_eq!(text("C:\\a\0b.txt\0c.txt\0\0"), ["C:\\a\\b.txt", "C:\\a\\c.txt"].map(std::path::PathBuf::from));
        assert!(text("\0\0").is_empty());
    }
}
