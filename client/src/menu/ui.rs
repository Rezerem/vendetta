//! The widgets of the menus, in the look of the original's (Windows' of the time): drawn and
//! read in one call each frame, at coordinates in the menus' own pixels (see [`Ui::begin`]).
//!
//! Something over the rest (a window, an open list) is drawn at a higher `layer` and says which
//! part of the screen it takes ([`Ui::block`]): the widgets below no longer have the mouse
//! there. What a widget keeps from a frame to the next (scrolling, the text being typed) is
//! under its [`Id`].

use crate::text::TextRenderer;
use macroquad::prelude::*;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};

pub type Id = u64;

/// The identity of a widget: its name, and its number among several.
pub fn id(name: &str, n: usize) -> Id {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (name, n).hash(&mut h);
    h.finish() | 1
}

const fn rgb(v: u32) -> Color {
    Color::new((v >> 16 & 0xFF) as f32 / 255.0, (v >> 8 & 0xFF) as f32 / 255.0, (v & 0xFF) as f32 / 255.0, 1.0)
}

pub const FACE: Color = rgb(0xF0F0F0);
pub const DESK: Color = rgb(0x808080);
pub const INK: Color = rgb(0x000000);
pub const PAPER: Color = rgb(0xFFFFFF);
pub const NOTE: Color = rgb(0xFFFFE1);
pub const GREY: Color = rgb(0x808080);
pub const RED: Color = rgb(0xCC0000);
pub const BLUE: Color = rgb(0x0078D7);
const LIGHT: Color = rgb(0xFFFFFF);
const SHADE: Color = rgb(0x707070);
const DARK: Color = rgb(0x555555);
const LINE: Color = rgb(0xA0A0A0);
const PALE: Color = rgb(0xE0E0E0);
const HOVER: Color = rgb(0xCCE4F7);

/// A line of text, and one in a text box or a list.
pub const LINE_H: f32 = 13.0;
pub const TEXT_H: f32 = 14.85;
pub const ITEM_H: f32 = 15.0;
const BAR: f32 = 14.0;
/// The lines an open list shows at most.
const SHOWN: usize = 20;

#[derive(Clone, Copy, PartialEq)]
pub enum Font {
    Normal,
    Bold,
    /// The menu bar's and the titles'.
    Large,
    LargeBold,
    /// The in-game menu's.
    Huge,
    HugeBold,
    Title,
    /// The documents'.
    Document,
    DocumentBold,
}

/// Each font's size in pixels, and whether it is bold.
const FONTS: [(f32, bool); 9] = [(11.0, false), (11.0, true), (12.0, false), (12.0, true), (15.0, false), (15.0, true), (22.0, true), (14.0, false), (14.0, true)];
/// A line of a document.
pub const DOCUMENT_H: f32 = 16.0;

/// How a press on a line of a list selects it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Pick {
    One,
    /// With Ctrl: this one as well.
    More,
    /// With Shift: up to this one.
    Range,
}

pub struct Entry<'a> {
    pub text: &'a str,
    pub selected: bool,
    pub grey: bool,
}

/// The list of a drop-down field, open.
struct Popup {
    id: Id,
    field: Rect,
    items: Vec<(String, bool)>,
    chosen: usize,
    from: usize,
    font: Font,
    /// Not on the frame it opened, whose press would close it.
    fresh: bool,
}

/// The text being typed in a field.
struct Edit {
    id: Id,
    text: String,
    caret: usize,
    /// The other end of the selection.
    anchor: usize,
    shift: f32,
    since: f64,
}

pub struct Ui {
    fonts: Vec<TextRenderer>,
    /// Physical pixels per pixel of the menus, and where these start on the screen.
    pub scale: f32,
    origin: (f32, f32),
    pub size: (f32, f32),
    pub mouse: Vec2,
    pub pressed: bool,
    pub released: bool,
    pub down: bool,
    wheel: f32,
    pub ctrl: bool,
    pub shift: bool,
    chars: Vec<char>,
    keys: Vec<KeyCode>,
    repeat: Option<(KeyCode, f64)>,
    layer: u8,
    blocks: Vec<(u8, Rect)>,
    blocking: Vec<(u8, Rect)>,
    clips: Vec<Rect>,
    /// The widget the mouse holds (a slider, a scroll bar), and where from.
    held: Id,
    grip: f32,
    /// The widget the keyboard goes to.
    pub focus: Id,
    edit: Option<Edit>,
    scrolls: HashMap<Id, f32>,
    popup: Option<Popup>,
    picked: Option<(Id, usize)>,
    tip: Option<String>,
    wrapped: HashMap<(u64, u32, u8), Vec<String>>,
}

/// The files of one of Windows' own fonts, regular and bold, or none.
fn system_fonts(name: &str, bold: &str) -> Option<(Vec<u8>, Vec<u8>)> {
    let folder = std::path::PathBuf::from(std::env::var_os("SystemRoot")?).join("Fonts");
    Some((std::fs::read(folder.join(name)).ok()?, std::fs::read(folder.join(bold)).ok()?))
}

impl Ui {
    /// Without fonts: only to stand in the place of another's.
    pub fn empty() -> Ui {
        Ui::with(Vec::new())
    }

    /// `own`: the regular and bold fonts for a system without the original's.
    pub fn new(own: (Vec<u8>, Vec<u8>)) -> Ui {
        // (theirs are wider)
        let load = |name, bold| system_fonts(name, bold).map(|f| (f, 1.0));
        let own = (own, 0.88);
        let (menus, documents) = (load("tahoma.ttf", "tahomabd.ttf"), load("times.ttf", "timesbd.ttf"));
        let fonts = FONTS.iter().enumerate().map(|(i, &(px, bold))| {
            let (files, k) = if i >= Font::Document as usize { &documents } else { &menus }.as_ref().unwrap_or(&own);
            TextRenderer::new(if bold { &files.1 } else { &files.0 }, px * k)
        });
        Ui::with(fonts.collect())
    }

    fn with(fonts: Vec<TextRenderer>) -> Ui {
        Ui {
            fonts,
            scale: 1.0,
            origin: (0.0, 0.0),
            size: (0.0, 0.0),
            mouse: Vec2::ZERO,
            pressed: false,
            released: false,
            down: false,
            wheel: 0.0,
            ctrl: false,
            shift: false,
            chars: Vec::new(),
            keys: Vec::new(),
            repeat: None,
            layer: 0,
            blocks: Vec::new(),
            blocking: Vec::new(),
            clips: Vec::new(),
            held: 0,
            grip: 0.0,
            focus: 0,
            edit: None,
            scrolls: HashMap::new(),
            popup: None,
            picked: None,
            tip: None,
            wrapped: HashMap::new(),
        }
    }

    /// Starts a frame: a window of `size` pixels, as big as fits on the screen, in its middle.
    pub fn begin(&mut self, size: (f32, f32), max_scale: f32) {
        let dpi = macroquad::miniquad::window::dpi_scale();
        let (w, h) = (screen_width() * dpi, screen_height() * dpi);
        self.scale = (w / size.0).min(h / size.1).clamp(0.5 * dpi, max_scale * dpi);
        self.size = size;
        let start = |all: f32, own: f32| ((all / self.scale - own) / 2.0).max(0.0).floor();
        self.origin = (start(w, size.0), start(h, size.1));
        let mut camera = crate::camera((w / self.scale, h / self.scale), None);
        camera.target -= vec2(self.origin.0, self.origin.1);
        set_camera(&camera);
        for f in &self.fonts {
            f.set_scale(self.scale);
        }
        let (x, y) = mouse_position();
        self.mouse = vec2(x * dpi / self.scale - self.origin.0, y * dpi / self.scale - self.origin.1);
        self.pressed = is_mouse_button_pressed(MouseButton::Left);
        self.released = is_mouse_button_released(MouseButton::Left);
        self.down = is_mouse_button_down(MouseButton::Left);
        self.wheel = mouse_wheel().1.signum() * (mouse_wheel().1 != 0.0) as i32 as f32;
        let either = |a, b| is_key_down(a) || is_key_down(b);
        // (AltGr is both, and types characters)
        self.ctrl = either(KeyCode::LeftControl, KeyCode::RightControl) && !either(KeyCode::LeftAlt, KeyCode::RightAlt);
        self.shift = either(KeyCode::LeftShift, KeyCode::RightShift);
        self.chars.clear();
        while let Some(c) = get_char_pressed() {
            self.chars.push(c);
        }
        // (macroquad does not repeat the keys held down)
        self.keys = get_keys_pressed().into_iter().collect();
        let now = get_time();
        if let Some(&k) = self.keys.last() {
            self.repeat = Some((k, now + 0.45));
        }
        if let Some((k, at)) = self.repeat {
            if !is_key_down(k) {
                self.repeat = None;
            } else if now >= at {
                self.keys.push(k);
                self.repeat = Some((k, now + 0.035));
            }
        }
        self.layer = 0;
        self.blocks = std::mem::take(&mut self.blocking);
        self.clips.clear();
        self.tip = None;
        if !self.down && !self.released {
            self.held = 0;
        }
        // An open list takes every press until it closes.
        if self.popup.is_some() {
            self.blocks.push((200, Rect::new(-1e5, -1e5, 2e5, 2e5)));
        }
        if self.pressed {
            self.focus = 0;
        }
    }

    /// Ends the frame: what goes over the rest, then the window's own view again.
    pub fn end(&mut self) {
        self.draw_popup();
        if let Some(tip) = self.tip.take() {
            let lines = self.wrap(&tip, 280.0, Font::Normal);
            let w = lines.iter().map(|l| self.width(l, Font::Normal)).fold(0.0, f32::max) + 8.0;
            let h = lines.len() as f32 * LINE_H + 5.0;
            let x = (self.mouse.x + 12.0).min(self.size.0 - w).max(0.0);
            let y = if self.mouse.y + 20.0 + h > self.size.1 { self.mouse.y - h - 4.0 } else { self.mouse.y + 20.0 };
            self.fill(Rect::new(x, y, w, h), NOTE);
            self.border(Rect::new(x, y, w, h), INK, INK);
            for (i, l) in lines.iter().enumerate() {
                self.text(x + 4.0, y + 2.0 + i as f32 * LINE_H, l, INK, Font::Normal);
            }
        }
        // (the field left without a word of it: its text is what was last valid)
        if self.edit.as_ref().is_some_and(|e| e.id != self.focus && !self.pressed) {
            self.edit = None;
        }
        set_default_camera();
    }

    /// Draws at `layer` from here on, above the lower ones.
    pub fn set_layer(&mut self, layer: u8) {
        self.layer = layer;
    }

    /// Keeps the mouse from the lower layers over `r`, from the next frame on.
    pub fn block(&mut self, r: Rect) {
        self.blocking.push((self.layer, r));
    }

    /// The whole screen, in the menus' pixels.
    pub fn screen(&self) -> Rect {
        let dpi = macroquad::miniquad::window::dpi_scale();
        Rect::new(-self.origin.0, -self.origin.1, screen_width() * dpi / self.scale + 1.0, screen_height() * dpi / self.scale + 1.0)
    }

    pub fn over(&self, r: Rect) -> bool {
        r.contains(self.mouse) && self.clips.last().is_none_or(|c| c.contains(self.mouse)) && !self.blocks.iter().any(|(l, b)| *l > self.layer && b.contains(self.mouse))
    }

    pub fn clicked(&self, r: Rect) -> bool {
        self.pressed && self.over(r)
    }

    /// Whether `key` was pressed for this layer: nothing is over it, and no text is typed.
    pub fn key(&self, key: KeyCode) -> bool {
        self.keys.contains(&key) && !self.covered()
    }

    /// Whether `key` was pressed, whatever is over this layer.
    pub fn pressed_key(&self, key: KeyCode) -> bool {
        self.keys.contains(&key)
    }

    /// The letter pressed with Ctrl, as the keyboard has it (the keys are known by their place).
    pub fn letter(&self) -> Option<char> {
        let c = *self.chars.iter().find(|_| self.ctrl)?;
        // (it comes as a control character, or as itself)
        if (1..=26).contains(&(c as u32)) { char::from_u32(c as u32 + 96) } else { c.is_ascii_alphabetic().then(|| c.to_ascii_lowercase()) }
    }

    /// Whether a drop-down list is open.
    pub fn listing(&self) -> bool {
        self.popup.is_some()
    }

    fn covered(&self) -> bool {
        let all = self.screen();
        self.blocks.iter().any(|(l, b)| *l > self.layer && b.w >= all.w - 2.0 && b.h >= all.h - 2.0)
    }

    pub fn typing(&self) -> bool {
        self.edit.is_some()
    }

    // --- drawing

    pub fn fill(&self, r: Rect, c: Color) {
        draw_rectangle(r.x, r.y, r.w, r.h, c);
    }

    /// A border of a pixel inside `r`: the top and left sides, then the others.
    pub fn border(&self, r: Rect, a: Color, b: Color) {
        self.fill(Rect::new(r.x, r.y, r.w, 1.0), a);
        self.fill(Rect::new(r.x, r.y, 1.0, r.h), a);
        self.fill(Rect::new(r.x, r.bottom() - 1.0, r.w, 1.0), b);
        self.fill(Rect::new(r.right() - 1.0, r.y, 1.0, r.h), b);
    }

    pub fn sunken(&self, r: Rect, c: Color) {
        self.fill(r, c);
        self.border(r, SHADE, PALE);
    }

    fn dotted(&self, r: Rect) {
        for i in 0..(r.w / 2.0) as i32 {
            let x = r.x + i as f32 * 2.0;
            self.fill(Rect::new(x, r.y, 1.0, 1.0), INK);
            self.fill(Rect::new(x, r.bottom() - 1.0, 1.0, 1.0), INK);
        }
        for i in 0..(r.h / 2.0) as i32 {
            let y = r.y + i as f32 * 2.0;
            self.fill(Rect::new(r.x, y, 1.0, 1.0), INK);
            self.fill(Rect::new(r.right() - 1.0, y, 1.0, 1.0), INK);
        }
    }

    pub fn width(&self, s: &str, font: Font) -> f32 {
        self.fonts[font as usize].width(s) as f32
    }

    /// One line of text, its line (13 pixels high in the normal font) starting at `y`.
    pub fn text(&self, x: f32, y: f32, s: &str, c: Color, font: Font) {
        let ascent = (FONTS[font as usize].0).round();
        self.fonts[font as usize].draw(s, x.round() as i32, (y + ascent).round() as i32, c);
    }

    pub fn label(&self, x: f32, y: f32, s: &str) {
        self.text(x, y, s, INK, Font::Normal);
    }

    /// A line of text in the middle of `r`.
    pub fn centred(&self, r: Rect, s: &str, c: Color, font: Font) {
        let h = FONTS[font as usize].0 + 2.0;
        self.text(r.x + (r.w - self.width(s, font)) / 2.0, r.y + ((r.h - h) / 2.0).floor(), s, c, font);
    }

    /// `s` cut to `w` pixels, with an ellipsis if it is longer.
    fn cut(&self, s: &str, w: f32, font: Font) -> String {
        if self.width(s, font) <= w {
            return s.to_owned();
        }
        let mut short = s.to_owned();
        while !short.is_empty() && self.width(&short, font) + self.width("…", font) > w {
            short.pop();
        }
        short + "…"
    }

    /// The lines of `s` in a column of `w` pixels.
    pub fn wrap(&mut self, s: &str, w: f32, font: Font) -> Vec<String> {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        s.hash(&mut h);
        let key = (h.finish(), w.to_bits() ^ self.scale.to_bits(), font as u8);
        if let Some(lines) = self.wrapped.get(&key) {
            return lines.clone();
        }
        let mut lines = Vec::new();
        for paragraph in s.split('\n') {
            let mut line = String::new();
            let mut word = String::new();
            // (Chinese and Japanese may be cut anywhere)
            let mut words = Vec::new();
            for c in paragraph.chars() {
                word.push(c);
                if c == ' ' || c == '-' || c as u32 >= 0x2E80 {
                    words.push(std::mem::take(&mut word));
                }
            }
            words.push(word);
            for word in words {
                if !line.is_empty() && self.width((line.clone() + &word).trim_end(), font) > w {
                    lines.push(std::mem::take(&mut line));
                }
                line += &word;
                while self.width(line.trim_end(), font) > w && line.chars().count() > 1 {
                    let mut fits = line.clone();
                    while self.width(&fits, font) > w && fits.chars().count() > 1 {
                        fits.pop();
                    }
                    line = line[fits.len()..].to_owned();
                    lines.push(fits);
                }
            }
            lines.push(line);
        }
        if self.wrapped.len() > 300 {
            self.wrapped.clear();
        }
        self.wrapped.insert(key, lines.clone());
        lines
    }

    /// Draws only inside `r` until [`Ui::unclip`].
    pub fn clip(&mut self, r: Rect) {
        let r = match self.clips.last() {
            Some(c) => c.intersect(r).unwrap_or(Rect::new(r.x, r.y, 0.0, 0.0)),
            None => r,
        };
        self.clips.push(r);
        self.set_clip();
    }

    pub fn unclip(&mut self) {
        self.clips.pop();
        self.set_clip();
    }

    fn set_clip(&self) {
        let physical = self.clips.last().map(|r| {
            let at = |v: f32, o: f32| ((v + o) * self.scale).round() as i32;
            let (x, y) = (at(r.x, self.origin.0), at(r.y, self.origin.1));
            (x, y, at(r.right(), self.origin.0) - x, at(r.bottom(), self.origin.1) - y)
        });
        // SAFETY: only sets the clipping of what is drawn from here on.
        unsafe { get_internal_gl() }.quad_gl.scissor(physical);
    }

    // --- frames and texts

    /// A frame, with its title in its line.
    pub fn frame(&self, r: Rect, title: &str) {
        let r = Rect::new(r.x, r.y + 6.0, r.w, r.h - 6.0);
        self.border(Rect::new(r.x + 1.0, r.y + 1.0, r.w, r.h), LIGHT, LIGHT);
        self.border(r, LINE, LINE);
        if !title.is_empty() {
            self.fill(Rect::new(r.x + 9.0, r.y - 1.0, self.width(title, Font::Normal) + 6.0, 3.0), FACE);
            self.label(r.x + 12.0, r.y - 6.0, title);
        }
    }

    /// A box of text that scrolls.
    pub fn text_box(&mut self, id: Id, r: Rect, s: &str, paper: Color) {
        self.sunken(r, paper);
        let inner = Rect::new(r.x + 5.0, r.y + 5.0, r.w - 10.0, r.h - 10.0);
        let mut lines = self.wrap(s, inner.w, Font::Normal);
        let mut h = lines.len() as f32 * TEXT_H;
        if h > inner.h {
            lines = self.wrap(s, inner.w - BAR, Font::Normal);
            h = lines.len() as f32 * TEXT_H;
        }
        let from = self.scroll(id, Rect::new(r.x + 1.0, r.y + 1.0, r.w - 2.0, r.h - 2.0), h + 8.0);
        self.clip(Rect::new(r.x + 1.0, r.y + 1.0, r.w - 2.0, r.h - 2.0));
        for (i, l) in lines.iter().enumerate() {
            let y = inner.y + i as f32 * TEXT_H - from;
            if y > r.y - TEXT_H && y < r.bottom() {
                self.label(inner.x, y, l);
            }
        }
        self.unclip();
    }

    /// Goes back to the top of a list or a text.
    pub fn to_top(&mut self, id: Id) {
        self.scrolls.remove(&id);
    }

    /// The scroll bar on the right of `r`, for `h` pixels of content: returns how far down it is.
    pub fn scroll(&mut self, id: Id, r: Rect, h: f32) -> f32 {
        let most = (h - r.h).max(0.0);
        let mut at = self.scrolls.get(&id).copied().unwrap_or(0.0).clamp(0.0, most);
        if most > 0.0 {
            if self.over(r) {
                at -= self.wheel * ITEM_H * 3.0;
            }
            let bar = Rect::new(r.right() - BAR, r.y, BAR, r.h);
            self.fill(bar, rgb(0xFAFAFA));
            let track = Rect::new(bar.x, bar.y + BAR, BAR, bar.h - 2.0 * BAR);
            for (y, up) in [(bar.y, true), (bar.bottom() - BAR, false)] {
                let arrow = Rect::new(bar.x, y, BAR, BAR);
                self.triangle(arrow, if up { 0 } else { 1 }, 3.5, if self.over(arrow) { DARK } else { rgb(0x8B8B8B) });
                if self.clicked(arrow) {
                    at += if up { -ITEM_H } else { ITEM_H };
                }
            }
            let thumb_h = (track.h * r.h / h).max(18.0).min(track.h);
            let room = (track.h - thumb_h).max(1.0);
            let thumb = Rect::new(bar.x + 3.0, track.y + room * at / most, BAR - 6.0, thumb_h);
            if self.clicked(track) {
                self.held = id;
                self.grip = if self.over(Rect::new(track.x, thumb.y, BAR, thumb.h)) { self.mouse.y - thumb.y } else { thumb_h / 2.0 };
            }
            if self.held == id && self.down {
                at = (self.mouse.y - self.grip - track.y) / room * most;
            }
            at = at.clamp(0.0, most);
            let thumb = Rect::new(thumb.x, track.y + room * at / most, thumb.w, thumb.h);
            self.fill(thumb, if self.held == id || self.over(bar) { rgb(0x6B6B6B) } else { rgb(0x9A9A9A) });
        }
        self.scrolls.insert(id, at);
        at
    }

    /// An arrow in the middle of `r`: 0 up, 1 down, 2 left, 3 right.
    pub fn triangle(&self, r: Rect, way: u8, size: f32, c: Color) {
        let (x, y) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
        let (s, d) = (size, size * 0.6);
        let points = match way {
            0 => [(-s, d), (s, d), (0.0, -d)],
            1 => [(-s, -d), (s, -d), (0.0, d)],
            2 => [(d, -s), (d, s), (-d, 0.0)],
            _ => [(-d, -s), (-d, s), (d, 0.0)],
        };
        let [a, b, e] = points.map(|(dx, dy)| vec2(x + dx, y + dy));
        draw_triangle(a, b, e, c);
    }

    /// A mark in the middle of `r`, made of lines from its corners.
    pub fn strokes(&self, r: Rect, lines: &[[f32; 4]], thick: f32, c: Color) {
        for l in lines {
            draw_line(r.x + l[0] * r.w, r.y + l[1] * r.h, r.x + l[2] * r.w, r.y + l[3] * r.h, thick, c);
        }
    }

    /// An arrow going round, in the middle of `r`: another one by chance.
    pub fn turn_mark(&self, r: Rect, c: Color) {
        let (x, y) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
        let at = |k: i32| (k as f32 * 0.3).sin_cos();
        for k in 3..21 {
            let ((s, d), (s2, d2)) = (at(k), at(k + 1));
            draw_line(x + 4.0 * s, y - 4.0 * d, x + 4.0 * s2, y - 4.0 * d2, 1.2, c);
        }
        draw_triangle(vec2(x - 1.5, y - 7.0), vec2(x - 1.5, y - 1.0), vec2(x + 3.0, y - 4.0), c);
    }

    pub fn tooltip(&mut self, r: Rect, s: &str) {
        if !s.is_empty() && self.over(r) {
            self.tip = Some(s.to_owned());
        }
    }

    // --- widgets

    /// The face of a button; whether it was pressed.
    pub fn plain_button(&mut self, r: Rect, enabled: bool, face: Color) -> bool {
        let held = enabled && self.down && self.over(r);
        self.fill(r, face);
        if held {
            self.border(r, DARK, LIGHT);
        } else {
            self.fill(Rect::new(r.x + 1.0, r.bottom(), r.w, 1.0), INK);
            self.fill(Rect::new(r.right(), r.y + 1.0, 1.0, r.h), INK);
            self.border(r, LIGHT, DARK);
        }
        enabled && self.clicked(r)
    }

    pub fn button(&mut self, r: Rect, s: &str, enabled: bool) -> bool {
        self.button_in(r, s, enabled, Font::Normal)
    }

    pub fn button_in(&mut self, r: Rect, s: &str, enabled: bool, font: Font) -> bool {
        let pressed = self.plain_button(r, enabled, FACE);
        if !enabled {
            self.centred(Rect::new(r.x + 1.0, r.y + 1.0, r.w, r.h), s, LIGHT, font);
        }
        self.centred(r, s, if enabled { INK } else { GREY }, font);
        pressed
    }

    /// A tab over a page; whether it was picked.
    pub fn tab(&mut self, r: Rect, s: &str, selected: bool) -> bool {
        let r = if selected { r } else { Rect::new(r.x, r.y + 2.0, r.w, r.h - 3.0) };
        self.fill(r, FACE);
        self.fill(Rect::new(r.x, r.y, r.w, 1.0), LIGHT);
        self.fill(Rect::new(r.x, r.y, 1.0, r.h), LIGHT);
        self.fill(Rect::new(r.right() - 1.0, r.y, 1.0, r.h), SHADE);
        if selected {
            self.dotted(Rect::new(r.x + 3.0, r.y + 3.0, r.w - 7.0, r.h - 6.0));
        }
        self.centred(Rect::new(r.x, r.y, r.w, 23.0), s, INK, Font::Normal);
        self.clicked(r)
    }

    /// The page under the tabs.
    pub fn page(&self, r: Rect) {
        self.border(r, LIGHT, SHADE);
    }

    pub fn checkbox(&mut self, x: f32, y: f32, on: &mut bool, s: &str, enabled: bool) -> bool {
        let r = Rect::new(x, y, 13.0, 13.0);
        let all = Rect::new(x, y - 1.0, 18.0 + self.width(s, Font::Normal), 15.0);
        self.check_mark(r, *on, enabled, enabled && self.over(all));
        self.text(x + 17.0, y, s, if enabled { INK } else { GREY }, Font::Normal);
        let changed = enabled && self.clicked(all);
        *on ^= changed;
        changed
    }

    pub fn check_mark(&self, r: Rect, on: bool, enabled: bool, hover: bool) {
        let c = if enabled { BLUE } else { rgb(0xB0B0B0) };
        if on {
            self.fill(r, c);
            self.strokes(r, &[[0.2, 0.52, 0.42, 0.74], [0.4, 0.74, 0.82, 0.26]], r.w * 0.13, PAPER);
        } else {
            self.fill(r, PAPER);
            let edge = if hover { INK } else if enabled { rgb(0x767676) } else { rgb(0xC0C0C0) };
            self.border(r, edge, edge);
        }
    }

    pub fn radio(&mut self, x: f32, y: f32, on: bool, s: &str, enabled: bool) -> bool {
        let all = Rect::new(x, y - 1.0, 18.0 + self.width(s, Font::Normal), 15.0);
        let c = if !enabled { rgb(0xC0C0C0) } else if on { BLUE } else if self.over(all) { INK } else { rgb(0x767676) };
        let (cx, cy) = (x + 6.5, y + 6.5);
        draw_circle(cx, cy, 6.5, c);
        draw_circle(cx, cy, 5.5, PAPER);
        if on {
            draw_circle(cx, cy, 3.5, c);
        }
        self.text(x + 17.0, y, s, if enabled { INK } else { GREY }, Font::Normal);
        enabled && self.clicked(all)
    }

    /// A slider over `min..=max`, by `step`; whether it moved.
    pub fn slider(&mut self, id: Id, r: Rect, value: &mut i64, (min, max, step): (i64, i64, i64), enabled: bool) -> bool {
        self.fill(Rect::new(r.x, r.y + 7.0, r.w, 1.0), SHADE);
        self.fill(Rect::new(r.x, r.y + 8.0, r.w, 2.0), LIGHT);
        let moved = self.slide(id, r, value, (min, max, step), 11.0, enabled);
        let part = (*value - min) as f32 / (max - min).max(1) as f32;
        let thumb = Rect::new(r.x + part.clamp(0.0, 1.0) * (r.w - 11.0), r.y + 1.0, 10.0, 16.0);
        self.fill(Rect::new(thumb.x + 1.0, thumb.y + 1.0, thumb.w, thumb.h), INK);
        self.fill(thumb, FACE);
        self.border(thumb, LIGHT, DARK);
        moved
    }

    /// What the mouse does of a slider whose thumb is `thumb` wide.
    pub fn slide(&mut self, id: Id, r: Rect, value: &mut i64, (min, max, step): (i64, i64, i64), thumb: f32, enabled: bool) -> bool {
        if enabled && self.clicked(r) {
            (self.held, self.focus) = (id, id);
        }
        let mut v = *value;
        if self.held == id && self.down {
            let part = ((self.mouse.x - r.x - thumb / 2.0) / (r.w - thumb)).clamp(0.0, 1.0);
            v = min + ((part * (max - min) as f32) / step as f32).round() as i64 * step;
        }
        if self.focus == id && enabled {
            v += step * (self.key(KeyCode::Right) as i64 - self.key(KeyCode::Left) as i64);
        }
        // (a number typed beyond the slider's range stays)
        let moved = v != *value;
        if moved {
            *value = v.clamp(min, max);
        }
        moved
    }

    /// A field for a whole number; whether it changed. Out of range, it is brought back once
    /// the field is left.
    pub fn number(&mut self, id: Id, r: Rect, value: &mut i64, (min, max): (i64, i64), enabled: bool) -> bool {
        let before = *value;
        let mut text = match &self.edit {
            Some(e) if e.id == id => e.text.clone(),
            _ => value.to_string(),
        };
        self.edit_field(id, r, &mut text, 9, enabled, true, &|c| c.is_ascii_digit());
        let left = self.edit.as_ref().is_some_and(|e| e.id == id) && (self.focus != id || self.key(KeyCode::Enter));
        if let Ok(v) = text.parse::<i64>()
            && (left || (min..=max).contains(&v))
        {
            *value = v.clamp(min, max);
        }
        if left {
            self.edit = None;
        }
        *value != before
    }

    /// A line of text to type; whether it changed.
    pub fn field(&mut self, id: Id, r: Rect, text: &mut String, most: usize) -> bool {
        self.edit_field(id, r, text, most, true, false, &|c| !c.is_control())
    }

    /// Puts the keyboard in a field, its text selected.
    pub fn focus_on(&mut self, id: Id, text: &str) {
        self.focus = id;
        self.edit = Some(Edit { id, text: text.to_owned(), caret: text.len(), anchor: 0, shift: 0.0, since: get_time() });
    }

    #[allow(clippy::too_many_arguments)]
    fn edit_field(&mut self, id: Id, r: Rect, text: &mut String, most: usize, enabled: bool, right: bool, takes: &dyn Fn(char) -> bool) -> bool {
        self.sunken(r, PAPER);
        let font = Font::Normal;
        let inner = Rect::new(r.x + 3.0, r.y + 1.0, r.w - 6.0, r.h - 2.0);
        let clicked = enabled && self.clicked(r);
        let mine = self.edit.as_ref().is_some_and(|e| e.id == id);
        if clicked {
            self.focus = id;
            if !mine {
                self.focus_on(id, text);
            }
        }
        let before = text.clone();
        let mut edit = match self.edit.take() {
            Some(e) if e.id == id && self.focus == id => e,
            other => {
                self.edit = other;
                self.clip(inner);
                let x = if right { inner.right() - self.width(text, font) } else { inner.x };
                self.text(x, r.y + ((r.h - LINE_H) / 2.0).floor(), text, if enabled { INK } else { GREY }, font);
                self.unclip();
                return false;
            }
        };
        if edit.text != *text {
            edit.text.clone_from(text);
            (edit.caret, edit.anchor) = (text.len(), text.len());
        }
        self.type_in(&mut edit, most, takes, None);
        let at = |t: &str, chars: usize| t.char_indices().nth(chars).map_or(t.len(), |(i, _)| i);
        let whole = self.width(&edit.text, font);
        let caret_x = self.width(&edit.text[..edit.caret], font);
        edit.shift = if whole <= inner.w - 2.0 {
            if right { whole - inner.w + 1.0 } else { 0.0 }
        } else {
            edit.shift.clamp(caret_x - inner.w + 2.0, caret_x)
        };
        let x = inner.x - edit.shift;
        if (clicked && mine) || (self.held == id && self.down) {
            let to = (0..=edit.text.chars().count()).min_by_key(|&n| ((x + self.width(&edit.text[..at(&edit.text, n)], font) - self.mouse.x).abs() * 10.0) as i32).unwrap_or(0);
            edit.caret = at(&edit.text, to);
            if clicked && !self.shift {
                edit.anchor = edit.caret;
            }
            edit.since = get_time();
        }
        if clicked && mine {
            self.held = id;
        }
        self.clip(inner);
        let y = r.y + ((r.h - LINE_H) / 2.0).floor();
        let (a, b) = (edit.caret.min(edit.anchor), edit.caret.max(edit.anchor));
        if a < b {
            let (xa, xb) = (self.width(&edit.text[..a], font), self.width(&edit.text[..b], font));
            self.fill(Rect::new(x + xa, y, xb - xa, LINE_H), BLUE);
        }
        self.text(x, y, &edit.text, INK, font);
        if a < b {
            let xa = self.width(&edit.text[..a], font);
            self.text(x + xa, y, &edit.text[a..b], PAPER, font);
        }
        if ((get_time() - edit.since) * 2.0) as i64 % 2 == 0 {
            let cx = self.width(&edit.text[..edit.caret], font);
            self.fill(Rect::new(x + cx, y, 1.0, LINE_H), INK);
        }
        self.unclip();
        text.clone_from(&edit.text);
        self.edit = Some(edit);
        *text != before
    }

    /// What the keyboard does to a text being typed; `line`: where the caret's line starts and
    /// ends, if there are several.
    fn type_in(&self, edit: &mut Edit, most: usize, takes: &dyn Fn(char) -> bool, line: Option<(usize, usize)>) {
        let covered = self.covered();
        let back = |t: &str, i: usize| t[..i].chars().next_back().map_or(0, |c| i - c.len_utf8());
        let next = |t: &str, i: usize| t[i..].chars().next().map_or(t.len(), |c| i + c.len_utf8());
        let typed: String = if covered { String::new() } else { self.chars.iter().filter(|&&c| takes(c) && !self.ctrl).collect() };
        let put = |e: &mut Edit, new: &str| {
            let (a, b) = (e.caret.min(e.anchor), e.caret.max(e.anchor));
            let room = most.saturating_sub(e.text.chars().count() - e.text[a..b].chars().count());
            let new: String = new.chars().filter(|&c| takes(c)).take(room).collect();
            e.text.replace_range(a..b, &new);
            e.caret = a + new.len();
            e.anchor = e.caret;
        };
        if !typed.is_empty() {
            put(edit, &typed);
        }
        for &k in if covered { &[][..] } else { &self.keys[..] } {
            edit.since = get_time();
            let selection = edit.caret != edit.anchor;
            let go = |e: &mut Edit, to: usize| {
                e.caret = to;
                if !self.shift {
                    e.anchor = to;
                }
            };
            match k {
                KeyCode::Left => {
                    let to = if selection && !self.shift { edit.caret.min(edit.anchor) } else { back(&edit.text, edit.caret) };
                    go(edit, to);
                }
                KeyCode::Right => {
                    let to = if selection && !self.shift { edit.caret.max(edit.anchor) } else { next(&edit.text, edit.caret) };
                    go(edit, to);
                }
                KeyCode::Home => {
                    let to = line.map_or(0, |l| l.0);
                    go(edit, to);
                }
                KeyCode::End => {
                    let to = line.map_or(edit.text.len(), |l| l.1);
                    go(edit, to);
                }
                KeyCode::Backspace | KeyCode::Delete => {
                    if !selection {
                        edit.anchor = if k == KeyCode::Backspace { back(&edit.text, edit.caret) } else { next(&edit.text, edit.caret) };
                    }
                    put(edit, "");
                }
                _ => {}
            }
        }
        if let Some(k) = self.letter().filter(|_| !covered) {
            edit.since = get_time();
            match k {
                'a' => (edit.anchor, edit.caret) = (0, edit.text.len()),
                'c' | 'x' => {
                    macroquad::miniquad::window::clipboard_set(&edit.text[edit.caret.min(edit.anchor)..edit.caret.max(edit.anchor)]);
                    if k == 'x' {
                        put(edit, "");
                    }
                }
                'v' => {
                    if let Some(s) = macroquad::miniquad::window::clipboard_get() {
                        put(edit, &s);
                    }
                }
                _ => {}
            }
        }
    }

    /// A text of several lines to type; whether it changed.
    pub fn text_area(&mut self, id: Id, r: Rect, text: &mut String, most: usize) -> bool {
        self.sunken(r, PAPER);
        let font = Font::Normal;
        let inner = Rect::new(r.x + 4.0, r.y + 4.0, r.w - 8.0 - BAR, r.h - 8.0);
        let clicked = self.clicked(Rect::new(r.x, r.y, r.w - BAR, r.h));
        let mine = self.edit.as_ref().is_some_and(|e| e.id == id);
        if clicked {
            self.focus = id;
            self.held = id;
        }
        let mut edit = match self.edit.take() {
            Some(e) if mine => e,
            _ => Edit { id, text: text.clone(), caret: text.len(), anchor: text.len(), shift: 0.0, since: get_time() },
        };
        let before = (edit.text.clone(), edit.caret);
        let mut rows = self.rows(&edit.text, inner.w);
        // (at the end of a line cut in two, the caret is on the next one)
        let row_of = |rows: &[(usize, usize)], caret: usize| rows.iter().rposition(|l| l.0 <= caret).unwrap_or(0);
        if self.focus == id {
            let row = row_of(&rows, edit.caret);
            self.type_in(&mut edit, most, &|c| !c.is_control() || c == '\n', Some(rows[row]));
            rows = self.rows(&edit.text, inner.w);
            let row = row_of(&rows, edit.caret);
            let by = self.key(KeyCode::Down) as isize - self.key(KeyCode::Up) as isize;
            if self.key(KeyCode::Enter) || self.key(KeyCode::KpEnter) {
                let (a, b) = (edit.caret.min(edit.anchor), edit.caret.max(edit.anchor));
                edit.text.replace_range(a..b, "\n");
                (edit.caret, edit.anchor) = (a + 1, a + 1);
            } else if let Some(&to) = row.checked_add_signed(by).filter(|_| by != 0).and_then(|n| rows.get(n)) {
                let x = self.width(&edit.text[rows[row].0..edit.caret], font);
                edit.caret = self.nearest(&edit.text, to, x);
                if !self.shift {
                    edit.anchor = edit.caret;
                }
            }
        }
        if edit.text != before.0 {
            rows = self.rows(&edit.text, inner.w);
        }
        // (the caret stays in view)
        let bar = id ^ 2;
        if edit.caret != before.1 && self.held != id {
            let (top, from) = (row_of(&rows, edit.caret) as f32 * TEXT_H, self.scrolls.get(&bar).copied().unwrap_or(0.0));
            self.scrolls.insert(bar, from.clamp((top + TEXT_H - inner.h).max(0.0).min(top), top));
        }
        let area = Rect::new(r.x + 1.0, r.y + 1.0, r.w - 2.0, r.h - 2.0);
        let from = self.scroll(bar, area, rows.len() as f32 * TEXT_H + 6.0);
        if self.held == id && self.down {
            let row = (((self.mouse.y - inner.y + from) / TEXT_H).max(0.0) as usize).min(rows.len() - 1);
            edit.caret = self.nearest(&edit.text, rows[row], self.mouse.x - inner.x);
            if clicked && !self.shift {
                edit.anchor = edit.caret;
            }
            edit.since = get_time();
        }
        self.clip(area);
        let (a, b) = (edit.caret.min(edit.anchor), edit.caret.max(edit.anchor));
        let caret_row = row_of(&rows, edit.caret);
        for (k, &(start, end)) in rows.iter().enumerate() {
            let y = inner.y + k as f32 * TEXT_H - from;
            if y < r.y - TEXT_H || y > r.bottom() {
                continue;
            }
            let x_of = |at: usize| inner.x + self.width(&edit.text[start..at.clamp(start, end)], font);
            self.label(inner.x, y, &edit.text[start..end]);
            if a < b && a <= end && b >= start {
                let (xa, xb) = (x_of(a), x_of(b));
                self.fill(Rect::new(xa, y, xb - xa, TEXT_H), BLUE);
                self.text(xa, y, &edit.text[a.clamp(start, end)..b.clamp(start, end)], PAPER, font);
            }
            if k == caret_row && self.focus == id && ((get_time() - edit.since) * 2.0) as i64 % 2 == 0 {
                self.fill(Rect::new(x_of(edit.caret), y, 1.0, LINE_H), INK);
            }
        }
        self.unclip();
        text.clone_from(&edit.text);
        self.edit = Some(edit);
        *text != before.0
    }

    /// Where the lines of `s` start and end in a column of `w` pixels.
    fn rows(&mut self, s: &str, w: f32) -> Vec<(usize, usize)> {
        let mut rows = Vec::new();
        let mut at = 0;
        for paragraph in s.split('\n') {
            for line in self.wrap(paragraph, w, Font::Normal) {
                rows.push((at, at + line.len()));
                at += line.len();
            }
            at += 1;
        }
        rows
    }

    /// The place in a line of `s` the closest to `x`.
    fn nearest(&self, s: &str, (start, end): (usize, usize), x: f32) -> usize {
        let line = &s[start..end];
        let places = line.char_indices().map(|(i, _)| i).chain([line.len()]);
        start + places.min_by_key(|&i| ((self.width(&line[..i], Font::Normal) - x).abs() * 10.0) as i32).unwrap_or(0)
    }

    /// Moves a list or a text by `by` pixels.
    pub fn scroll_by(&mut self, id: Id, by: f32) {
        *self.scrolls.entry(id).or_default() += by;
    }

    /// A drop-down list of `items` (greyed ones cannot be picked); whether another was picked.
    pub fn select(&mut self, id: Id, r: Rect, items: &[(String, bool)], chosen: &mut usize, enabled: bool) -> bool {
        self.select_in(id, r, items, chosen, enabled, Font::Normal)
    }

    pub fn select_in(&mut self, id: Id, r: Rect, items: &[(String, bool)], chosen: &mut usize, enabled: bool, font: Font) -> bool {
        self.sunken(r, PAPER);
        let c = if enabled { INK } else { GREY };
        if let Some((s, _)) = items.get(*chosen) {
            self.clip(Rect::new(r.x + 2.0, r.y, r.w - 20.0, r.h));
            let h = FONTS[font as usize].0 + 2.0;
            self.text(r.x + 6.0, r.y + ((r.h - h) / 2.0).floor(), s, c, font);
            self.unclip();
        }
        let mark = Rect::new(r.right() - 15.0, r.y + r.h / 2.0 - 2.5, 9.0, 5.0);
        self.strokes(mark, &[[0.0, 0.0, 0.5, 0.95], [0.5, 0.95, 1.0, 0.0]], 1.6, c);
        if enabled && self.clicked(r) {
            self.focus = id;
            let from = (*chosen + 1).saturating_sub(SHOWN);
            self.popup = Some(Popup { id, field: r, items: items.to_vec(), chosen: *chosen, from, font, fresh: true });
        }
        let mut to = *chosen;
        if let Some((_, n)) = self.picked.take_if(|(i, _)| *i == id) {
            to = n;
        } else if self.focus == id && self.popup.is_none() && enabled {
            let by = self.key(KeyCode::Down) as isize - self.key(KeyCode::Up) as isize;
            if let Some(n) = to.checked_add_signed(by).filter(|&n| items.get(n).is_some_and(|i| !i.1)) {
                to = n;
            }
        }
        let changed = to != *chosen;
        *chosen = to;
        changed
    }

    fn draw_popup(&mut self) {
        let Some(mut p) = self.popup.take() else { return };
        self.layer = 201;
        let h = FONTS[p.font as usize].0 + 5.0;
        let n = p.items.len().min(SHOWN);
        let widest = p.items.iter().map(|(s, _)| self.width(s, p.font)).fold(0.0, f32::max);
        let w = (widest + 12.0 + if p.items.len() > n { 8.0 } else { 0.0 }).max(p.field.w);
        let height = n as f32 * h + 2.0;
        let below = p.field.bottom() + height <= self.screen().bottom();
        let r = Rect::new(p.field.x, if below { p.field.bottom() } else { p.field.y - height }, w, height);
        self.fill(Rect::new(r.x + 2.0, r.y + 2.0, r.w, r.h), Color::new(0.0, 0.0, 0.0, 0.3));
        self.fill(r, PAPER);
        self.border(r, SHADE, SHADE);
        let over = r.contains(self.mouse);
        if over {
            p.from = (p.from as f32 - self.wheel * 3.0).clamp(0.0, (p.items.len() - n) as f32) as usize;
        }
        let mut done = false;
        for (i, (s, grey)) in p.items.iter().enumerate().skip(p.from).take(n) {
            let line = Rect::new(r.x + 1.0, r.y + 1.0 + (i - p.from) as f32 * h, r.w - 2.0, h);
            let hover = line.contains(self.mouse) && !grey;
            let lit = if over { hover } else { i == p.chosen };
            if lit {
                self.fill(line, BLUE);
            }
            self.text(line.x + 5.0, line.y + 1.0, s, if lit { PAPER } else if *grey { GREY } else { INK }, p.font);
            if hover && self.released && !p.fresh {
                self.picked = Some((p.id, i));
                done = true;
            }
        }
        if p.items.len() > n {
            let bar = Rect::new(r.right() - 6.0, r.y + 1.0, 5.0, r.h - 2.0);
            let (part, at) = (n as f32 / p.items.len() as f32, p.from as f32 / p.items.len() as f32);
            self.fill(Rect::new(bar.x, bar.y + at * bar.h, bar.w, part * bar.h), rgb(0x9A9A9A));
        }
        let by = self.keys.contains(&KeyCode::Down) as isize - self.keys.contains(&KeyCode::Up) as isize;
        if by != 0
            && let Some(n) = p.chosen.checked_add_signed(by).filter(|&n| n < p.items.len())
        {
            p.chosen = n;
            p.from = p.from.clamp((n + 1).saturating_sub(SHOWN), n);
        }
        if self.keys.contains(&KeyCode::Enter) && !p.items[p.chosen].1 {
            self.picked = Some((p.id, p.chosen));
            done = true;
        }
        let outside = self.pressed && !over && !p.fresh;
        if !done && !outside && !self.keys.contains(&KeyCode::Escape) {
            p.fresh = p.fresh && self.down;
            self.popup = Some(p);
        }
    }

    /// A list, in `columns`; the line picked, and how.
    pub fn list(&mut self, id: Id, r: Rect, items: &[Entry], columns: usize) -> Option<(usize, Pick)> {
        self.sunken(r, PAPER);
        let inner = Rect::new(r.x + 1.0, r.y + 1.0, r.w - 2.0, r.h - 2.0);
        let rows = if columns > 1 { ((r.h - 4.0) / ITEM_H) as usize } else { items.len() }.max(1);
        let h = if columns > 1 { 0.0 } else { rows as f32 * ITEM_H + 2.0 };
        let bar = if h > inner.h { BAR } else { 0.0 };
        let w = (inner.w - 2.0 - bar) / columns as f32;
        let mut picked = None;
        if self.clicked(Rect::new(inner.x, inner.y, inner.w - bar, inner.h)) {
            self.focus = id;
        }
        if self.focus == id {
            let at = items.iter().position(|i| i.selected);
            let by = self.key(KeyCode::Down) as isize - self.key(KeyCode::Up) as isize;
            let to = at.unwrap_or(0).saturating_add_signed(by).min(items.len().saturating_sub(1));
            if by != 0 && Some(to) != at && !items.is_empty() {
                picked = Some((to, Pick::One));
                // (in view)
                let (top, from) = (to as f32 * ITEM_H, self.scrolls.get(&id).copied().unwrap_or(0.0));
                self.scrolls.insert(id, from.clamp((top + ITEM_H + 2.0 - inner.h).min(top), top));
            }
        }
        let from = self.scroll(id, inner, h);
        self.clip(Rect::new(inner.x, inner.y, inner.w - bar, inner.h));
        for (i, item) in items.iter().enumerate() {
            let line = Rect::new(inner.x + 1.0 + (i / rows) as f32 * w, inner.y + 1.0 + (i % rows) as f32 * ITEM_H - from, w, ITEM_H);
            if line.bottom() < inner.y || line.y > inner.bottom() {
                continue;
            }
            if item.selected {
                self.fill(line, BLUE);
            }
            let s = self.cut(item.text, w - 6.0, Font::Normal);
            self.text(line.x + 3.0, line.y + 1.0, &s, if item.selected { PAPER } else if item.grey { rgb(0x909090) } else { INK }, Font::Normal);
            if s != item.text {
                self.tooltip(line, item.text);
            }
            if self.clicked(line) {
                picked = Some((i, if self.shift { Pick::Range } else if self.ctrl { Pick::More } else { Pick::One }));
            }
        }
        self.unclip();
        picked
    }

    /// The title bar of a window, with a cross to close it if `closes`: whether that was pressed.
    pub fn window(&mut self, r: Rect, title: &str, closes: bool) -> bool {
        self.fill(Rect::new(r.x + 3.0, r.y + 3.0, r.w, r.h), Color::new(0.0, 0.0, 0.0, 0.35));
        self.fill(r, FACE);
        self.border(r, LIGHT, DARK);
        self.fill(Rect::new(r.x + 1.0, r.y + 1.0, r.w - 2.0, 22.0), rgb(0x0A246A));
        self.text(r.x + 9.0, r.y + 5.0, title, PAPER, Font::LargeBold);
        if !closes {
            return false;
        }
        let cross = Rect::new(r.right() - 24.0, r.y + 3.0, 20.0, 17.0);
        let pressed = self.plain_button(cross, true, FACE);
        self.strokes(Rect::new(cross.x + 6.0, cross.y + 5.0, 8.0, 7.0), &[[0.0, 0.0, 1.0, 1.0], [0.0, 1.0, 1.0, 0.0]], 1.5, INK);
        pressed
    }

    /// Darkens what is under a window, and keeps the mouse from it.
    pub fn veil(&mut self, dark: f32) {
        let all = self.screen();
        self.fill(all, Color::new(0.0, 0.0, 0.0, dark));
        self.block(all);
    }

    pub fn hover_colour(&self) -> Color {
        HOVER
    }
}
