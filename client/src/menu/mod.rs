//! The menus before a game, natively: the original's setup screen (spec/06-pregame.md §2), a
//! menu bar, a tab per way to play on the left and the characters on the right. (The browser's
//! are in `web/index.html`, whose layout and behaviour these follow.)
//!
//! They keep their state in the player's profile, and turn it into the options a game starts
//! with (see `options.rs`), as an address does in the browser.

mod bar;
mod characters;
mod data;
mod documents;
mod exchange;
pub mod ingame;
mod multi;
mod parameters;
mod picker;
pub mod profile;
mod progress;
mod races;
pub mod reports;
mod setup;
mod sheet;
mod ui;
pub mod window;

use crate::source;
use bar::Bar;
use data::{Data, Documents, Source};
use macroquad::audio::{PlaySoundParams, Sound, load_sound_from_bytes, play_sound, set_sound_volume, stop_sound};
use macroquad::prelude::*;
use profile::Profile;
use sim::files::{Files, key};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use ui::{FACE, Font, Ui, id};

/// The size of the menus (the original's window was made for 1024×768).
const SIZE: (f32, f32) = (1012.0, 702.0);
const MAX_SCALE: f32 = 3.0;
/// The height of the text of a window, at most.
const MOST_TEXT: f32 = 300.0;
/// `music::VOLUME`.
const MUSIC_VOLUME: f32 = 0.6;

/// The layers of what goes over the menus, from below (an open list is over them all).
const BAR_LAYER: u8 = 50;
const INFO_LAYER: u8 = 60;
const PARAMETERS_LAYER: u8 = 80;
const DOCUMENT_LAYER: u8 = 90;
const SHEET_LAYER: u8 = 100;
const DIALOG_LAYER: u8 = 120;

thread_local! {
    /// The widgets, made once: the menus' and, during a game, its own menu's.
    static UI: RefCell<Option<Ui>> = const { RefCell::new(None) };
}

fn take_ui() -> Ui {
    UI.take().unwrap_or_else(|| {
        // the names of the languages, each in its own characters
        let others: Vec<Vec<u8>> = ["Nihongo", "Zhongwen"].iter().filter_map(|f| source::native::read(&format!("Polices/{f}.otf")).ok()).collect();
        crate::text::set_others(&others);
        let font = |name: &str| source::native::read(&format!("Polices/{name}.ttf")).unwrap_or_else(|_| include_bytes!("../../fonts/LiberationSans-Bold.ttf").to_vec());
        Ui::new((font("Menu"), font("MenuGras")))
    })
}

/// What a question asked in a window is about.
#[derive(Clone, Copy, PartialEq)]
enum About {
    Nothing,
    DeleteSave,
    RenameSave,
    DeleteCharacters,
    /// What to do of a character whose name is taken.
    Import,
}

struct Dialog {
    title: String,
    text: String,
    /// The last one is for Escape.
    buttons: Vec<String>,
    input: Option<String>,
    about: About,
}

/// The tracks of the menus, one after the other in a random order.
struct Tracks {
    paths: Vec<String>,
    last: usize,
    playing: Option<(Sound, f64)>,
    volume: f32,
}

pub struct Menus {
    ui: Ui,
    p: Profile,
    /// The profile changed since it was last written.
    dirty: bool,
    data: Data,
    /// The mods they are with.
    mods_shown: Vec<String>,
    source: Source,
    /// What every player of a network game has the same: the code's and the files' digest.
    version: String,
    lobby: multi::Lobby,
    /// The tables of the documents, once one is asked for.
    tables: Option<Documents>,
    /// The path of each file, by its `key`.
    paths: HashMap<String, String>,
    textures: HashMap<String, Option<Texture2D>>,
    tracks: Tracks,
    bar: Bar,
    dialog: Option<Dialog>,
    /// The right side makes a new character, or shows those there are.
    making: bool,
    maker: races::Maker,
    info: Option<races::InfoWindow>,
    sheet: Option<sheet::Sheet>,
    parameters: Option<parameters::Parameters>,
    document: Option<documents::Document>,
    note: Option<setup::Note>,
    picker: Option<picker::Picker>,
    import: Option<exchange::Import>,
    /// Those selected with the chosen one.
    marked: HashSet<String>,
    skill_tab: characters::SkillTab,
    campaign: (usize, usize),
    has_save: bool,
    /// The options of the game to start.
    start: Option<String>,
}

/// Shows the menus, and plays the games they start, until the player quits.
pub async fn run() {
    window::open(profile::get(|p| p.fullscreen));
    prevent_quit();
    let mut loading = std::thread::spawn(load);
    let screen = crate::loading::LoadingScreen::new();
    while !loading.is_finished() {
        window::update();
        screen.draw();
        next_frame().await;
        if is_quit_requested() {
            return;
        }
    }
    let loaded = loop {
        match loading.join().unwrap_or_else(|_| Err("menus".to_owned())) {
            Ok(loaded) => break loaded,
            Err(e) => {
                while !is_key_pressed(KeyCode::Enter) {
                    if is_quit_requested() {
                        return;
                    }
                    screen.progress.message(&format!("&Erreur#{e}"));
                    screen.draw();
                    next_frame().await;
                }
                loading = std::thread::spawn(load);
            }
        }
    };
    let mut menus = Menus::new(loaded);
    loop {
        let options = menus.choose().await;
        let Some(options) = options else { return };
        crate::storage::set_options(options);
        show_mouse(false);
        crate::play().await;
        if crate::storage::closing() {
            return;
        }
        menus.back();
    }
}

/// The data of the menus, where they come from, the paths of the files, and `Menus::version`.
type Loaded = (Data, Source, HashMap<String, String>, String);

fn load() -> Result<Loaded, String> {
    let mut files = Files::new();
    let manifest = String::from_utf8(source::native::read("manifest.txt")?).map_err(|e| e.to_string())?;
    let mut paths = HashMap::new();
    let mut digest = 0xcbf2_9ce4_8422_2325u64;
    for path in manifest.lines().filter_map(|l| l.split('\t').next()).filter(|p| !p.is_empty()) {
        if crate::assets::Manifest::is_data(path) || path.ends_with(".txt") {
            let bytes = source::native::read(path)?;
            // (whoever edits the rules plays with those who did the same)
            for b in path.bytes().chain(bytes.iter().copied()) {
                digest = (digest ^ b as u64).wrapping_mul(0x100_0000_01b3);
            }
            files.insert(path, bytes);
        }
        files.add_listing(path);
        paths.insert(key(path), path.to_owned());
    }
    files.insert("manifest.txt", manifest.into_bytes());
    let mods = profile::get(|p| p.setup.mods.clone());
    let mut source = Source::new(files);
    let version = format!("{}-{digest:016x}", env!("VENDETTA_RULES"));
    Ok((Data::load(&mut source, &mods)?, source, paths, version))
}

/// How long an Ogg Vorbis file plays, in seconds, from its first and last pages.
fn duration(ogg: &[u8]) -> Option<f64> {
    let first = ogg.windows(7).position(|w| w == b"\x01vorbis")?;
    let rate = u32::from_le_bytes(ogg.get(first + 12..first + 16)?.try_into().ok()?);
    let last = ogg.windows(4).rposition(|w| w == b"OggS")?;
    let samples = u64::from_le_bytes(ogg.get(last + 6..last + 14)?.try_into().ok()?);
    (rate > 0).then(|| samples as f64 / rate as f64)
}

/// The first picture of a GIF.
fn gif_image(bytes: &[u8]) -> Option<Image> {
    let mut options = gif::DecodeOptions::new();
    options.set_color_output(gif::ColorOutput::RGBA);
    let mut decoder = options.read_info(bytes).ok()?;
    let (w, h) = (decoder.width(), decoder.height());
    let frame = decoder.read_next_frame().ok()??;
    let mut image = Image::gen_image_color(w, h, Color::new(0.0, 0.0, 0.0, 0.0));
    for (i, pixel) in frame.buffer.chunks_exact(4).enumerate() {
        let (x, y) = (i % frame.width as usize + frame.left as usize, i / frame.width as usize + frame.top as usize);
        if x < w as usize && y < h as usize {
            let at = (y * w as usize + x) * 4;
            image.bytes[at..at + 4].copy_from_slice(pixel);
        }
    }
    Some(image)
}

impl Menus {
    fn new((data, source, paths, version): Loaded) -> Menus {
        rand::srand((macroquad::miniquad::date::now() * 1000.0) as u64);
        let p = profile::get(Profile::clone);
        let mut tracks: Vec<String> = paths.values().filter(|p| p.starts_with("Musiques/Menu/") && p.ends_with(".ogg")).cloned().collect();
        tracks.sort();
        let mut menus = Menus {
            ui: take_ui(),
            making: p.characters.is_empty(),
            mods_shown: p.setup.mods.clone(),
            version,
            lobby: multi::Lobby::default(),
            p,
            dirty: false,
            data,
            source,
            tables: None,
            paths,
            textures: HashMap::new(),
            tracks: Tracks { paths: tracks, last: usize::MAX, playing: None, volume: 0.0 },
            bar: Bar::default(),
            dialog: None,
            maker: races::Maker::default(),
            info: None,
            sheet: None,
            parameters: None,
            document: None,
            note: None,
            picker: None,
            import: None,
            marked: HashSet::new(),
            skill_tab: characters::SkillTab::Skills,
            campaign: (0, 0),
            has_save: false,
            start: None,
        };
        menus.check();
        menus
    }

    /// Back from a game: what it wrote.
    fn back(&mut self) {
        self.ui = take_ui();
        self.p = profile::get(Profile::clone);
        self.after_online();
        self.check();
        self.set_font();
        if reports::written() && self.p.show.report {
            self.open_document("reports");
        }
    }

    /// The rules again, with the mods the player chose, or those of the room.
    fn use_mods(&mut self) {
        self.mods_shown = self.mods_wanted();
        match Data::load(&mut self.source, &self.mods_shown) {
            Ok(data) => {
                // (the arms of the mods before, which others now have the places of)
                let own: HashSet<usize> = self.data.menu.objects.iter().filter(|o| o.id.is_empty()).map(|o| o.index).collect();
                self.p.setup.armies.iter_mut().for_each(|a| a.objects.retain(|o| own.contains(o)));
                self.data = data;
                (self.tables, self.info) = (None, None);
                self.maker.first();
            }
            Err(e) => self.tell(e),
        }
    }

    /// Whatever the files or the rules became, what is chosen exists.
    fn check(&mut self) {
        self.has_save = crate::storage::load("save").is_some_and(|b| !b.is_empty());
        let s = &mut self.p.setup;
        let m = &self.data.menu;
        let within = |v: &mut usize, n: usize| *v = (*v).min(n.saturating_sub(1));
        within(&mut s.preset, m.sizes.len());
        within(&mut s.abundance, m.abundances.len());
        within(&mut s.resurrections, m.resurrections.len());
        within(&mut s.resurrection, m.speeds.len());
        within(&mut s.difficulty, m.difficulties.len());
        let n = |list: &str| self.data.names_of("FR", list).len();
        within(&mut s.world, n("worlds") + 1);
        within(&mut s.stock, n("stocks"));
        within(&mut s.epoch, n("epochs"));
        within(&mut s.epoch_speed, n("epochSpeeds"));
        for people in s.peoples.iter_mut().map(|r| &mut r.people).chain(s.armies.iter_mut().map(|a| &mut a.people)) {
            within(people, n("peoples") + 1);
        }
        if !m.maps.iter().any(|x| x.name == s.map) {
            s.map = m.maps.first().map_or(String::new(), |x| x.name.clone());
        }
        if !self.p.characters.iter().any(|c| c.name == self.p.chosen) {
            self.p.chosen.clear();
        }
        self.check_scenario();
    }

    /// The font for the characters the menus' own lacks.
    fn set_font(&self) {
        let folder = match self.p.language.as_str() {
            "JA" => "Nihongo",
            "ZH" => "Zhongwen",
            _ => return crate::text::set_fallback(None),
        };
        crate::text::set_fallback(source::native::read(&format!("Polices/{folder}.otf")).ok().as_deref());
    }

    /// The menus, until a game starts (its options) or the player quits (none).
    async fn choose(&mut self) -> Option<String> {
        self.set_font();
        show_mouse(true);
        loop {
            window::update();
            self.hear();
            clear_background(ui::DESK);
            self.ui.begin(SIZE, MAX_SCALE);
            self.draw();
            self.ui.end();
            self.play_music();
            let quit = is_quit_requested() || self.bar.quit;
            if self.dirty && (!self.ui.down || quit || self.start.is_some()) {
                self.dirty = false;
                let p = self.p.clone();
                profile::change(|q| *q = p);
            }
            if quit {
                return None;
            }
            if let Some(options) = self.start.take() {
                self.stop_music();
                self.textures.clear();
                next_frame().await;
                // (the game's own menu has the widgets meanwhile)
                UI.set(Some(std::mem::replace(&mut self.ui, Ui::empty())));
                return Some(options);
            }
            next_frame().await;
        }
    }

    fn draw(&mut self) {
        self.ui.fill(Rect::new(1.0, 0.0, 1010.0, SIZE.1), FACE);
        self.left();
        self.right();
        self.ui.set_layer(BAR_LAYER);
        self.menu_bar();
        self.ui.set_layer(INFO_LAYER);
        self.race_info();
        self.ui.set_layer(PARAMETERS_LAYER);
        self.show_room_rules();
        self.show_parameters();
        self.ui.set_layer(DOCUMENT_LAYER);
        self.show_document();
        self.ui.set_layer(SHEET_LAYER);
        self.character_sheet();
        self.show_note();
        self.ui.set_layer(DIALOG_LAYER);
        self.show_dialog();
        if self.picking() {
            self.ui.veil(0.45);
        }
        self.ui.set_layer(0);
        self.shortcuts();
    }

    /// A text of the menus in the language, from its French.
    fn t(&self, french: &str) -> String {
        self.data.tr(&self.p.language, french).to_owned()
    }

    /// The same before a value: `Taille :`.
    fn t_colon(&self, french: &str) -> String {
        format!("{} :", self.t(french))
    }

    fn set_language(&mut self, language: &str) {
        self.p.language = language.to_owned();
        self.dirty = true;
        self.set_font();
    }

    /// An image by its path in any case; none if it is not there.
    fn image(&self, path: &str) -> Option<Image> {
        let bytes = source::native::read(self.paths.get(&key(path))?).ok()?;
        if bytes.starts_with(b"GIF") { gif_image(&bytes) } else { Image::from_file_with_format(&bytes, Some(ImageFormat::Png)).ok() }
    }

    /// The same drawn: all of it, or a character standing, facing one of four ways (the middle
    /// column of its 3×4 pictures).
    fn texture(&mut self, path: &str, facing: Option<usize>) -> Option<Texture2D> {
        let k = format!("{}#{facing:?}", key(path));
        if let Some(t) = self.textures.get(&k) {
            return t.clone();
        }
        let texture = self.image(path).map(|i| {
            let i = match facing {
                Some(f) => {
                    let (w, h) = (i.width as f32 / 3.0, i.height as f32 / 4.0);
                    i.sub_image(Rect::new(w.floor(), (h * f as f32).floor(), w.floor(), h.floor()))
                }
                None => i,
            };
            let t = Texture2D::from_image(&i);
            // (the pictures of characters keep their big pixels)
            t.set_filter(if facing.is_some() { FilterMode::Nearest } else { FilterMode::Linear });
            t
        });
        self.textures.insert(k, texture.clone());
        texture
    }

    /// An image fitted in `r`, in its middle; whether there is one.
    fn picture(&mut self, r: Rect, path: &str, enlarge: bool) -> bool {
        let Some(t) = self.texture(path, None) else { return false };
        let k = (r.w / t.width()).min(r.h / t.height());
        let k = if enlarge { k } else { k.min(1.0) };
        let (w, h) = (t.width() * k, t.height() * k);
        draw_texture_ex(&t, r.x + (r.w - w) / 2.0, r.y + (r.h - h) / 2.0, WHITE, DrawTextureParams { dest_size: Some(vec2(w, h)), ..Default::default() });
        true
    }

    /// A character standing, from the files of its look, facing one of four ways.
    fn figure(&mut self, r: Rect, look: &[String], facing: usize) {
        for path in look {
            let Some(t) = self.texture(path, Some(facing)) else { continue };
            let k = (r.w / t.width()).min(r.h / t.height());
            let (w, h) = (t.width() * k, t.height() * k);
            draw_texture_ex(&t, r.x + (r.w - w) / 2.0, r.bottom() - h, WHITE, DrawTextureParams { dest_size: Some(vec2(w, h)), ..Default::default() });
        }
    }

    // --- windows

    fn tell(&mut self, text: String) {
        self.ask("Vendetta".into(), text, vec!["OK".into()], None, About::Nothing);
    }

    fn ask(&mut self, title: String, text: String, buttons: Vec<String>, input: Option<String>, about: About) {
        if let Some(s) = &input {
            self.ui.focus_on(id("dialog", 0), s);
        }
        self.ui.to_top(id("dialog", 1));
        self.dialog = Some(Dialog { title, text, buttons, input, about });
    }

    fn confirm(&mut self, text: String, about: About) {
        let buttons = vec!["OK".into(), self.t("Annuler")];
        self.ask("Vendetta".into(), text, buttons, None, about);
    }

    fn show_dialog(&mut self) {
        let Some(mut d) = self.dialog.take() else { return };
        let u = &mut self.ui;
        u.veil(0.45);
        const W: f32 = 420.0;
        let lines = u.wrap(&d.text, W - 30.0, Font::Normal);
        let field = if d.input.is_some() { 28.0 } else { 0.0 };
        // (a long one scrolls)
        let text_h = lines.len() as f32 * ui::TEXT_H;
        let boxed = text_h > MOST_TEXT;
        let text_h = text_h.min(MOST_TEXT);
        let h = 23.0 + 12.0 + text_h + field + 12.0 + 27.0 + 13.0;
        let r = Rect::new(((SIZE.0 - W) / 2.0).floor(), ((SIZE.1 - h) / 2.0).floor(), W, h);
        u.window(r, &d.title, false);
        let mut y = r.y + 35.0;
        if boxed {
            u.text_box(id("dialog", 1), Rect::new(r.x + 14.0, y, W - 28.0, text_h), &d.text, ui::PAPER);
        } else {
            for (k, l) in lines.iter().enumerate() {
                u.label(r.x + 15.0, y + k as f32 * ui::TEXT_H, l);
            }
        }
        y += text_h;
        if let Some(s) = &mut d.input {
            if u.focus == 0 && !u.pressed {
                u.focus_on(id("dialog", 0), s);
            }
            u.field(id("dialog", 0), Rect::new(r.x + 15.0, y + 6.0, W - 30.0, 21.0), s, 60);
        }
        let widths: Vec<f32> = d.buttons.iter().map(|b| u.width(b, Font::Normal).max(50.0) + 28.0).collect();
        let mut x = r.x + (W - widths.iter().sum::<f32>() - 12.0 * (widths.len() - 1) as f32) / 2.0;
        let mut answer = None;
        for (k, (b, w)) in d.buttons.iter().zip(&widths).enumerate() {
            if u.button(Rect::new(x.floor(), r.bottom() - 40.0, *w, 27.0), b, true) {
                answer = Some(k);
            }
            x += w + 12.0;
        }
        if u.key(KeyCode::Enter) || u.key(KeyCode::KpEnter) {
            answer = Some(0);
        } else if u.key(KeyCode::Escape) {
            answer = Some(d.buttons.len() - 1);
        }
        let Some(answer) = answer else {
            self.dialog = Some(d);
            return;
        };
        if d.about == About::Import {
            return self.go_on_import(Some(answer));
        }
        if answer > 0 {
            return;
        }
        match d.about {
            About::Nothing | About::Import => {}
            About::DeleteCharacters => self.delete_characters(),
            About::RenameSave => {
                let name = d.input.unwrap_or_default().trim().to_owned();
                if !name.is_empty() {
                    self.p.save_name = name;
                    self.dirty = true;
                }
            }
            About::DeleteSave => {
                crate::storage::remove("save");
                crate::storage::remove("setup");
                self.has_save = false;
                self.p.save_name.clear();
                self.p.save_note.clear();
                self.p.last.clear();
                self.p.records.clear();
                self.dirty = true;
            }
        }
    }

    // --- music

    fn play_music(&mut self) {
        let sound = &self.p.sound;
        let volume = if sound.music { sound.music_volume as f32 / 100.0 * MUSIC_VOLUME } else { 0.0 };
        if volume == 0.0 || self.tracks.paths.is_empty() {
            return self.stop_music();
        }
        let t = &mut self.tracks;
        if t.playing.as_ref().is_some_and(|(_, end)| get_time() < *end) {
            if volume != t.volume
                && let Some((s, _)) = &t.playing
            {
                set_sound_volume(s, volume);
            }
            t.volume = volume;
            return;
        }
        self.stop_music();
        let t = &mut self.tracks;
        // (not the same one twice in a row)
        let mut n = rand::gen_range(0, t.paths.len());
        if n == t.last {
            n = (n + 1) % t.paths.len();
        }
        t.last = n;
        let Ok(bytes) = source::native::read(&t.paths[n]) else { return };
        let long = duration(&bytes).unwrap_or(120.0);
        if let Some(Ok(sound)) = now(load_sound_from_bytes(&bytes)) {
            play_sound(&sound, PlaySoundParams { looped: false, volume });
            t.volume = volume;
            t.playing = Some((sound, get_time() + long + 0.5));
        }
    }

    fn stop_music(&mut self) {
        if let Some((s, _)) = self.tracks.playing.take() {
            stop_sound(&s);
        }
    }
}

/// The result of something that, natively, is done at once.
fn now<T>(f: impl Future<Output = T>) -> Option<T> {
    let mut f = std::pin::pin!(f);
    match f.as_mut().poll(&mut std::task::Context::from_waker(std::task::Waker::noop())) {
        std::task::Poll::Ready(v) => Some(v),
        std::task::Poll::Pending => None,
    }
}

/// A name as it is compared and sorted: without its capitals and accents.
fn plain(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .map(|c| match c {
            'à' | 'â' | 'ä' | 'á' | 'ã' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' | 'í' => 'i',
            'ô' | 'ö' | 'ó' => 'o',
            'û' | 'ù' | 'ü' | 'ú' => 'u',
            'ç' => 'c',
            'ñ' => 'n',
            c => c,
        })
        .collect()
}

/// `text` as a value of an option (`encodeURIComponent`).
fn encoded(text: &str) -> String {
    text.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn options_are_encoded() {
        assert_eq!(encoded("Épée d'or+1"), "%C3%89p%C3%A9e%20d'or%2B1");
    }

    #[test]
    fn an_ogg_has_a_duration() {
        let mut ogg = b"OggS........\x01vorbis\0\0\0\0\x02".to_vec();
        ogg.extend(44100u32.to_le_bytes());
        ogg.extend(b"OggS\0\x04");
        ogg.extend(88200u64.to_le_bytes());
        assert_eq!(duration(&ogg), Some(2.0));
    }
}
