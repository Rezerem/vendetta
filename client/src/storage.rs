//! Small persistent blobs (the game in progress, settings): the browser's local storage
//! (through `index.html`), or files natively.

#[cfg(target_arch = "wasm32")]
#[link(wasm_import_module = "env")]
unsafe extern "C" {
    fn vendetta_store(key: *const u8, key_len: usize, data: *const u8, len: usize);
    /// Size of the stored value, 0 for none; the page keeps it decoded for `vendetta_read`.
    fn vendetta_stored_size(key: *const u8, key_len: usize) -> usize;
    fn vendetta_read(data: *mut u8);
    /// Size of the URL's hash (without '#'), kept for `vendetta_read`.
    fn vendetta_hash_size() -> usize;
    /// Whether a game was chosen in the page's menus (and so its options are known).
    fn vendetta_started() -> bool;
    /// Whether the main pointer is a finger (`pointer: coarse`).
    fn vendetta_touch_screen() -> bool;
    /// Whether the mouse is off the game's canvas (on the rest of the page, or out of it).
    fn vendetta_pointer_out() -> bool;
    /// The mouse cursor over the canvas: frame `kind` of the game's cursors (its 24×24 RGBA
    /// pixels at `pixels`), `size` CSS pixels wide.
    fn vendetta_cursor(kind: i32, size: i32, pixels: *const u8);
    /// The page's in-game menu: opens it; whether it is open; what it asks of the game (0:
    /// nothing, 1: quit, 2/3: zoom the map out/in, 4/5: the interface smaller/bigger, 100 + N:
    /// the speed N); the
    /// game has saved and can be left.
    fn vendetta_open_menu();
    fn vendetta_menu_open() -> bool;
    fn vendetta_menu_command() -> u32;
    fn vendetta_quit();
    fn vendetta_progress(text: *const u8, len: usize, new_game: bool, seat: u32, characters: u32, buildings: u32, castles: u32, deaths: u32);
    /// The volume the menu's sound settings give the music (0) or the sound effects (1),
    /// 0 to 1, 0 when turned off.
    fn vendetta_volume(kind: u32) -> f32;
    /// The interface the menu chose: 0 the screen's, 1 touch, 2 desktop.
    fn vendetta_layout() -> u32;
    /// What the options window has the interface show, a bit for each [`Show`].
    fn vendetta_display() -> u32;
    /// How long comments show, in hundredths of a second per character; 0: the data's.
    fn vendetta_comment_time() -> u32;
    /// The language the menu chose: its `Langues.ini` suffix, a letter a byte from the lowest,
    /// or 0 for none.
    fn vendetta_language() -> u32;
    /// The game's speed, for the menu to show (and, in network play, that it cannot change).
    fn vendetta_speed(speed: u32, network: bool);
}

/// What the browser's page keeps for the game, natively: how the menus started it, and the
/// menu open during it.
#[cfg(not(target_arch = "wasm32"))]
struct Session {
    /// The game's options; none from the menus: the program's arguments.
    options: Option<String>,
    menu: Menu,
    asked: std::collections::VecDeque<MenuCommand>,
    /// The game's speed, and whether it cannot change (network play).
    speed: (i64, bool),
    closing: bool,
}

#[cfg(not(target_arch = "wasm32"))]
#[derive(Clone, Copy, PartialEq)]
enum Menu {
    Closed,
    /// Not drawn yet.
    Opening,
    Open,
}

#[cfg(not(target_arch = "wasm32"))]
static SESSION: std::sync::Mutex<Session> =
    std::sync::Mutex::new(Session { options: None, menu: Menu::Closed, asked: std::collections::VecDeque::new(), speed: (10, false), closing: false });

#[cfg(not(target_arch = "wasm32"))]
fn session<T>(f: impl FnOnce(&mut Session) -> T) -> T {
    f(&mut SESSION.lock().unwrap())
}

/// The options of the next game, from the menus.
#[cfg(not(target_arch = "wasm32"))]
pub fn set_options(options: String) {
    session(|s| s.options = Some(options));
    crate::menu::reports::start();
}

/// Whether the menus started the game (else its options are the program's arguments).
#[cfg(not(target_arch = "wasm32"))]
fn from_menus() -> bool {
    session(|s| s.options.is_some())
}

/// What the profile keeps the game under, for a player on this computer: `solo`, `solo/2`, or
/// `net:` and the room.
#[cfg(not(target_arch = "wasm32"))]
pub fn game(seat: usize) -> String {
    let room = session(|s| s.options.as_ref().and_then(|o| o.split('&').find_map(|o| o.strip_prefix("room=")).map(str::to_owned)));
    match room {
        Some(room) => format!("net:{room}"),
        None if seat == 0 => "solo".to_owned(),
        None => format!("solo/{}", seat + 1),
    }
}

/// Whether the in-game menu is to be drawn, and for the first time since it opened.
#[cfg(not(target_arch = "wasm32"))]
pub fn menu_frame() -> Option<bool> {
    session(|s| {
        let was = s.menu;
        if was == Menu::Opening {
            s.menu = Menu::Open;
        }
        (was != Menu::Closed).then_some(was == Menu::Opening)
    })
}

#[cfg(not(target_arch = "wasm32"))]
pub fn close_menu() {
    session(|s| s.menu = Menu::Closed);
    crate::controls::block(false);
    macroquad::input::show_mouse(false);
}

/// What the in-game menu asks of the game.
#[cfg(not(target_arch = "wasm32"))]
pub fn ask(command: MenuCommand) {
    session(|s| s.asked.push_back(command));
}

/// The game's speed, and whether it cannot change.
#[cfg(not(target_arch = "wasm32"))]
pub fn speed() -> (i64, bool) {
    session(|s| s.speed)
}

/// The player closes the window: the game saves and ends, and the program after it.
#[cfg(not(target_arch = "wasm32"))]
pub fn close() {
    session(|s| {
        s.closing = true;
        s.asked.push_back(MenuCommand::Quit);
    });
}

#[cfg(not(target_arch = "wasm32"))]
pub fn closing() -> bool {
    session(|s| s.closing)
}

/// Deletes what is kept under a key.
#[cfg(not(target_arch = "wasm32"))]
pub fn remove(key: &str) {
    if let Err(e) = std::fs::remove_file(file(key))
        && e.kind() != std::io::ErrorKind::NotFound
    {
        eprintln!("deleting {}: {e}", file(key).display());
    }
}

/// The player's own folder for the game: `%APPDATA%\Vendetta`, or `~/.local/share/vendetta`
/// (`VENDETTA_DATA` for another one).
#[cfg(not(target_arch = "wasm32"))]
fn folder() -> std::path::PathBuf {
    use std::path::PathBuf;
    let var = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from);
    let user = || match cfg!(windows) {
        true => var("APPDATA").map(|d| d.join("Vendetta")),
        false => var("XDG_DATA_HOME").or_else(|| var("HOME").map(|h| h.join(".local/share"))).map(|d| d.join("vendetta")),
    };
    var("VENDETTA_DATA").or_else(user).unwrap_or_default()
}

#[cfg(not(target_arch = "wasm32"))]
fn file(key: &str) -> std::path::PathBuf {
    // (a name with an extension is the file's)
    folder().join(if key.contains('.') { key.to_owned() } else { format!("{key}.dat") })
}

/// Writes a file whole or not at all: beside it first, then in its place.
#[cfg(not(target_arch = "wasm32"))]
fn write(path: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
    std::fs::create_dir_all(folder())?;
    let new = path.with_extension("tmp");
    std::fs::write(&new, bytes)?;
    std::fs::rename(&new, path)
}

pub fn store(key: &str, bytes: &[u8]) {
    if crate::options::test_mode() {
        return;
    }
    #[cfg(target_arch = "wasm32")]
    // SAFETY: the page copies the key and bytes out of wasm memory before returning.
    unsafe {
        vendetta_store(key.as_ptr(), key.len(), bytes.as_ptr(), bytes.len())
    };
    #[cfg(not(target_arch = "wasm32"))]
    if let Err(e) = write(&file(key), bytes) {
        eprintln!("saving {}: {e}", file(key).display());
    }
}

pub fn load(key: &str) -> Option<Vec<u8>> {
    if crate::options::test_mode() {
        return None;
    }
    #[cfg(target_arch = "wasm32")]
    {
        // SAFETY: the page writes exactly the announced length into the buffer.
        let len = unsafe { vendetta_stored_size(key.as_ptr(), key.len()) };
        if len == 0 {
            return None;
        }
        let mut bytes = vec![0; len];
        unsafe { vendetta_read(bytes.as_mut_ptr()) };
        Some(bytes)
    }
    #[cfg(not(target_arch = "wasm32"))]
    std::fs::read(file(key)).ok()
}

/// Whether a game was chosen in the page's menus; at once natively.
pub fn started() -> bool {
    #[cfg(target_arch = "wasm32")]
    // SAFETY: no arguments.
    return unsafe { vendetta_started() };
    #[cfg(not(target_arch = "wasm32"))]
    true
}

/// Whether the screen is mainly used by touch (a phone or a tablet); never natively.
pub fn touch_screen() -> bool {
    #[cfg(target_arch = "wasm32")]
    // SAFETY: no arguments.
    return unsafe { vendetta_touch_screen() };
    #[cfg(not(target_arch = "wasm32"))]
    false
}

/// Whether the mouse is off the game (natively, never: miniquad hears it everywhere).
pub fn pointer_out() -> bool {
    #[cfg(target_arch = "wasm32")]
    // SAFETY: no arguments.
    return unsafe { vendetta_pointer_out() };
    #[cfg(not(target_arch = "wasm32"))]
    false
}

/// Whether the browser draws the mouse cursor (see [`cursor`]): not natively, nor in the
/// rendering tests, whose screenshots do not show it (the game draws it then).
pub fn browser_cursor() -> bool {
    cfg!(target_arch = "wasm32") && !crate::options::test_mode()
}

/// Has the browser draw the mouse cursor as frame `kind` of the game's cursors, `rgba` its
/// 24×24 pixels, `size` CSS pixels wide: it then moves with the mouse at once, and off the
/// page as the mouse leaves it, which the game never hears of.
pub fn cursor(kind: i32, size: i32, rgba: &[u8]) {
    assert_eq!(rgba.len(), 24 * 24 * 4);
    #[cfg(target_arch = "wasm32")]
    // SAFETY: the page copies the pixels out of wasm memory before returning.
    unsafe {
        vendetta_cursor(kind, size, rgba.as_ptr())
    };
    #[cfg(not(target_arch = "wasm32"))]
    let _ = (kind, size);
}

/// What the in-game menu asks of the game.
#[derive(PartialEq)]
pub enum MenuCommand {
    None,
    /// Back to the pre-game menus, once the game is saved.
    Quit,
    /// The map's zoom a step in (true) or out.
    Zoom(bool),
    /// The interface's size a step bigger (true) or smaller.
    Interface(bool),
    /// The game's speed, in ticks per second.
    Speed(i64),
    /// The page's language changed (see `language`).
    Language,
}

/// Opens the in-game menu: the page's, or `menu::ingame`.
pub fn open_menu() {
    #[cfg(target_arch = "wasm32")]
    // SAFETY: no arguments.
    unsafe {
        vendetta_open_menu()
    };
    #[cfg(not(target_arch = "wasm32"))]
    {
        session(|s| s.menu = Menu::Opening);
        crate::controls::block(true);
        macroquad::input::show_mouse(true);
    }
}

/// Whether the page's in-game menu is open.
pub fn menu_open() -> bool {
    #[cfg(target_arch = "wasm32")]
    // SAFETY: no arguments.
    return unsafe { vendetta_menu_open() };
    #[cfg(not(target_arch = "wasm32"))]
    session(|s| s.menu != Menu::Closed)
}

/// The next thing the page's in-game menu asks of the game.
pub fn menu_command() -> MenuCommand {
    #[cfg(target_arch = "wasm32")]
    // SAFETY: no arguments.
    return match unsafe { vendetta_menu_command() } {
        1 => MenuCommand::Quit,
        2 => MenuCommand::Zoom(false),
        3 => MenuCommand::Zoom(true),
        4 => MenuCommand::Interface(false),
        5 => MenuCommand::Interface(true),
        6 => MenuCommand::Language,
        n @ 100.. => MenuCommand::Speed(n as i64 - 100),
        _ => MenuCommand::None,
    };
    #[cfg(not(target_arch = "wasm32"))]
    session(|s| s.asked.pop_front()).unwrap_or(MenuCommand::None)
}

/// Tells the page what the player's character has now (`sim::stats::Progress::text`), from
/// the start of a `new_game` on, then as it is saved: the page adds what came since the last
/// time to the character the player chose, so that it keeps what it earned (also from a game
/// where it started like a new one). Also its `frags` (characters, buildings, castles) and
/// `deaths`, for the report the page makes of each game. `seat`: 1 for the second player on
/// this computer, else 0.
pub fn progress(text: &str, new_game: bool, seat: usize, frags: [i64; 3], deaths: i64) {
    if crate::options::test_mode() {
        return;
    }
    #[cfg(target_arch = "wasm32")]
    // SAFETY: the page copies the text out of wasm memory before returning.
    unsafe {
        vendetta_progress(text.as_ptr(), text.len(), new_game, seat as u32, frags[0] as u32, frags[1] as u32, frags[2] as u32, deaths as u32)
    };
    #[cfg(not(target_arch = "wasm32"))]
    {
        // (a game started by the menus is one of their character's)
        if from_menus() {
            crate::menu::profile::earned(text, new_game, &game(seat));
            crate::menu::reports::write(text, [frags[0], frags[1], frags[2], deaths], seat);
        }
    }
}

/// The game is saved: back to the menus (natively, once `play` returns).
pub fn quit() {
    #[cfg(target_arch = "wasm32")]
    // SAFETY: no arguments.
    unsafe {
        vendetta_quit()
    };
    #[cfg(not(target_arch = "wasm32"))]
    close_menu();
}

/// Tells the page the game's speed, for its menu.
pub fn show_speed(speed: i64, network: bool) {
    #[cfg(target_arch = "wasm32")]
    // SAFETY: plain numbers.
    unsafe {
        vendetta_speed(speed as u32, network)
    };
    #[cfg(not(target_arch = "wasm32"))]
    session(|s| s.speed = (speed, network));
}

/// The interface the menu chose: touch (true), desktop (false), or none.
pub fn layout() -> Option<bool> {
    #[cfg(target_arch = "wasm32")]
    // SAFETY: no arguments.
    return match unsafe { vendetta_layout() } {
        1 => Some(true),
        2 => Some(false),
        _ => None,
    };
    #[cfg(not(target_arch = "wasm32"))]
    None
}

/// What the original's options window can hide (pages Interface, Messages d'informations and
/// Personnages); the page has them in this order (`DISPLAY`).
#[derive(Clone, Copy)]
pub enum Show {
    Tooltips,
    MapTooltips,
    Fps,
    Action,
    StatusBars,
    InfoButtons,
    MoveButtons,
    SlideMoveButtons,
    BuildButtons,
    SlideBuildButtons,
    Epoch,
    Fiefs,
    TemporaryEffects,
    ObjectShortcuts,
    Messages,
    Tip,
    Life,
    Fights,
    Money,
    Resources,
    Objects,
    Soldiers,
    Levels,
    Emperor,
    Damage,
    Comments,
    Ghost,
    AlliedGhosts,
}

/// What shows by default, a bit for each [`Show`]: all but the allies' ghosts.
pub const USUAL_SHOW: u32 = !(1 << Show::AlliedGhosts as u32);

/// Whether the player wants to see `what`.
pub fn shows(what: Show) -> bool {
    #[cfg(target_arch = "wasm32")]
    // SAFETY: no arguments.
    let mask = if crate::options::test_mode() { USUAL_SHOW } else { unsafe { vendetta_display() } };
    #[cfg(not(target_arch = "wasm32"))]
    let mask = if from_menus() { crate::menu::profile::get(|p| p.show.mask) } else { USUAL_SHOW };
    mask & (1 << what as u32) != 0
}

/// How long the player wants comments to show, in seconds per character, if not the data's.
pub fn comment_time() -> Option<f64> {
    #[cfg(target_arch = "wasm32")]
    // SAFETY: no arguments.
    return Some(unsafe { vendetta_comment_time() }).filter(|&t| t > 0 && !crate::options::test_mode()).map(|t| t as f64 / 100.0);
    #[cfg(not(target_arch = "wasm32"))]
    from_menus().then(|| crate::menu::profile::get(|p| p.show.comment_time as f64 / 100.0))
}

/// The language the menu chose, by its `Langues.ini` suffix.
pub fn language() -> Option<String> {
    #[cfg(target_arch = "wasm32")]
    {
        // SAFETY: no arguments.
        let letters = unsafe { vendetta_language() }.to_le_bytes();
        let suffix: String = letters.iter().take_while(|&&b| b != 0).map(|&b| b as char).collect();
        return (!suffix.is_empty()).then_some(suffix);
    }
    #[cfg(not(target_arch = "wasm32"))]
    from_menus().then(|| crate::menu::profile::get(|p| p.language.clone()))
}

/// What a volume setting is for.
pub enum Sounds {
    Music = 0,
    Effects = 1,
}

/// The volume the player chose for `kind`, 0 to 1 (0 when turned off).
pub fn volume(kind: Sounds) -> f32 {
    #[cfg(target_arch = "wasm32")]
    // SAFETY: a plain number.
    return unsafe { vendetta_volume(kind as u32) }.clamp(0.0, 1.0);
    #[cfg(not(target_arch = "wasm32"))]
    {
        let (on, volume) = crate::menu::profile::get(|p| match kind {
            Sounds::Music => (p.sound.music, p.sound.music_volume),
            Sounds::Effects => (p.sound.effects, p.sound.effects_volume),
        });
        if on { (volume as f32 / 100.0).clamp(0.0, 1.0) } else { 0.0 }
    }
}

/// The options given to the game: the URL's hash in the browser; natively the menus', or the
/// program's arguments.
pub fn options_text() -> String {
    #[cfg(target_arch = "wasm32")]
    {
        // SAFETY: the page writes exactly the announced length into the buffer.
        let len = unsafe { vendetta_hash_size() };
        let mut bytes = vec![0; len];
        if len > 0 {
            unsafe { vendetta_read(bytes.as_mut_ptr()) };
        }
        String::from_utf8_lossy(&bytes).into_owned()
    }
    #[cfg(not(target_arch = "wasm32"))]
    session(|s| s.options.clone()).unwrap_or_else(|| std::env::args().skip(1).collect::<Vec<_>>().join("&"))
}
