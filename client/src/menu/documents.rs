//! The documents of the menus, over the whole window, as the pages the original wrote: tables
//! from the rules, reports of the games, a character's sheet, artworks, help. They may be saved
//! as such pages.

use super::data::{Cell, Documents};
use super::picker::Purpose;
use super::ui::{DOCUMENT_H, FACE, Font, GREY, INK, PAPER, Ui, id};
use super::{Menus, source};
use macroquad::prelude::*;
use std::fmt::Write;

/// Those of the menus: name, title, key.
pub const DOCUMENTS: [(&str, &str, &str, KeyCode); 9] = [
    ("buildings", "Bâtiments", "F1", KeyCode::F1),
    ("bestiary", "Bestiaire", "F2", KeyCode::F2),
    ("objects", "Objets", "F3", KeyCode::F3),
    ("resources", "Ressources", "F4", KeyCode::F4),
    ("peoples", "Peuples", "F7", KeyCode::F7),
    ("reports", "Statistiques", "F8", KeyCode::F8),
    ("artworks", "Artworks", "F9", KeyCode::F9),
    ("summary", "Résumé", "F11", KeyCode::F11),
    ("help", "Aide de Jeu", "F12", KeyCode::F12),
];
const TOP: f32 = 36.0;
/// The column of the help.
const COLUMN: f32 = 640.0;
const ART: Color = Color::new(0xA8 as f32 / 255.0, 0xB8 as f32 / 255.0, 0x92 as f32 / 255.0, 1.0);

/// A cell of a table, its lines separated by `\n`.
pub struct Item {
    text: String,
    bold: bool,
    /// The path of a picture and its size, instead.
    image: Option<(String, Vec2)>,
}

impl Item {
    pub fn text(text: String) -> Item {
        Item { text, bold: false, image: None }
    }

    pub fn bold(mut self) -> Item {
        self.bold = true;
        self
    }
}

pub enum Block {
    Text { text: String, bold: bool },
    Space,
    Rule,
    Image(String, Vec2),
    /// `left`: how many of the last columns are not centred.
    Table { left: usize, rows: Vec<Vec<Item>> },
}

impl Block {
    pub fn text(text: String, bold: bool) -> Block {
        Block::Text { text, bold }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Style {
    Plain,
    Art,
    Help,
}

/// Something at its place on the page.
enum Mark {
    Text(Vec2, String, bool),
    Box(Rect),
    Rule(Rect),
    Image(Rect, String),
}

pub struct Document {
    name: &'static str,
    title: String,
    style: Style,
    blocks: Vec<Block>,
    /// The page laid out: for which width and scale, its height, and what is where.
    laid: Option<((u32, u32), f32, Vec<Mark>)>,
}

/// The widths of the columns of a table `w` wide, from the narrowest and the widest each can
/// be of use (as browsers do).
fn columns(limits: &[(f32, f32)], w: f32) -> Vec<f32> {
    let (least, most) = limits.iter().fold((0.0, 0.0), |(a, b), l| (a + l.0, b + l.1));
    limits
        .iter()
        .map(|&(a, b)| if most <= w { b * w / most.max(1.0) } else if least >= w { a } else { a + (w - least) * (b - a) / (most - least) })
        .collect()
}

/// The size of a PNG, from its header.
fn png_size(bytes: &[u8]) -> Option<Vec2> {
    let number = |at: usize| Some(u32::from_be_bytes(bytes.get(at..at + 4)?.try_into().ok()?) as f32);
    Some(vec2(number(16)?, number(20)?))
}

fn base64(bytes: &[u8]) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len() * 4 / 3 + 4);
    for c in bytes.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for k in 0..4 {
            out.push(if k <= c.len() { LETTERS[(n >> (18 - 6 * k) & 63) as usize] as char } else { '=' });
        }
    }
    out
}

fn escaped(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

impl Document {
    fn lay_out(&mut self, u: &mut Ui, w: f32) {
        let key = (w.to_bits(), u.scale.to_bits());
        if self.laid.as_ref().is_some_and(|l| l.0 == key) {
            return;
        }
        let font = |bold: bool| if bold { Font::DocumentBold } else { Font::Document };
        let (x0, w) = match self.style {
            Style::Help => (((w - COLUMN) / 2.0).max(8.0).floor(), COLUMN.min(w - 16.0)),
            _ => (8.0, w - 16.0),
        };
        let line_h = if self.style == Style::Help { 20.0 } else { DOCUMENT_H };
        let mut marks = Vec::new();
        let mut y = 8.0;
        for b in &self.blocks {
            match b {
                Block::Space => y += line_h,
                Block::Rule => {
                    marks.push(Mark::Rule(Rect::new(x0, y + 7.0, w, 1.0)));
                    y += 15.0;
                }
                Block::Text { text, bold } => {
                    for l in u.wrap(text, w, font(*bold)) {
                        let x = if self.style == Style::Art { x0 + (w - u.width(&l, font(*bold))) / 2.0 } else { x0 };
                        marks.push(Mark::Text(vec2(x, y), l, *bold));
                        y += line_h;
                    }
                }
                Block::Image(path, size) => {
                    let k = (w / size.x).min(1.0);
                    marks.push(Mark::Image(Rect::new(x0 + (w - size.x * k) / 2.0, y, size.x * k, size.y * k), path.clone()));
                    y += size.y * k + 6.0;
                }
                Block::Table { left, rows } => {
                    let n = rows.first().map_or(0, Vec::len);
                    let mut limits = vec![(0.0f32, 0.0f32); n];
                    for r in rows {
                        for (c, l) in r.iter().zip(&mut limits) {
                            if let Some((_, size)) = &c.image {
                                *l = (l.0.max(size.x + 4.0), l.1.max(size.x + 4.0));
                            }
                            // (Chinese and Japanese may be cut anywhere)
                            let word = |s: &str| if s.contains(|c| c as u32 >= 0x2E80) { DOCUMENT_H } else { u.width(s, font(c.bold)) };
                            let word = c.text.split(['\n', ' ']).map(word).fold(0.0, f32::max);
                            let line = c.text.split('\n').map(|s| u.width(s, font(c.bold))).fold(0.0, f32::max);
                            *l = (l.0.max(word + 6.0), l.1.max(line + 6.0));
                        }
                    }
                    let widths: Vec<f32> = columns(&limits, w);
                    for r in rows {
                        let cells: Vec<Vec<String>> = r.iter().zip(&widths).map(|(c, w)| if c.text.is_empty() { Vec::new() } else { u.wrap(&c.text, w - 5.0, font(c.bold)) }).collect();
                        let tall = |(c, lines): (&Item, &Vec<String>)| c.image.as_ref().map_or(lines.len() as f32 * DOCUMENT_H, |i| i.1.y);
                        let h = r.iter().zip(&cells).map(tall).fold(DOCUMENT_H, f32::max) + 4.0;
                        let mut x = x0;
                        for (k, ((c, lines), w)) in r.iter().zip(&cells).zip(&widths).enumerate() {
                            marks.push(Mark::Box(Rect::new(x.round(), y, (x + w).round() - x.round(), h)));
                            let centred = k + left < n;
                            let place = |own: f32| if centred { x + (w - own) / 2.0 } else { x + 3.0 };
                            if let Some((path, size)) = &c.image {
                                marks.push(Mark::Image(Rect::new(place(size.x).round(), y + (h - size.y) / 2.0, size.x, size.y), path.clone()));
                            }
                            let top = y + ((h - lines.len() as f32 * DOCUMENT_H) / 2.0).floor();
                            for (i, l) in lines.iter().enumerate() {
                                marks.push(Mark::Text(vec2(place(u.width(l.trim_end(), font(c.bold))), top + i as f32 * DOCUMENT_H), l.clone(), c.bold));
                            }
                            x += w;
                        }
                        y += h;
                    }
                }
            }
        }
        self.laid = Some((key, y + 8.0, marks));
    }

    /// The page, with its pictures inside.
    pub fn html(&self, lang: &str) -> String {
        let style = match self.style {
            Style::Plain => "",
            Style::Art => "background:#000;color:#a8b892;text-align:center",
            Style::Help => "white-space:pre-wrap",
        };
        let picture = |path: &str, size: &str| match source::native::read(path) {
            Ok(bytes) => format!("<img{size} alt=\"\" src=\"data:image/png;base64,{}\">", base64(&bytes)),
            Err(_) => String::new(),
        };
        let lines = |text: &str, bold: bool| {
            let text = escaped(text).replace('\n', "<br>");
            if bold { format!("<b>{text}</b>") } else { text }
        };
        let mut out = format!("<!DOCTYPE html>\n<html lang=\"{}\"><head><meta charset=\"utf-8\"><title>Vendetta</title></head><body style=\"{style}\">\n", lang.to_lowercase());
        for b in &self.blocks {
            match b {
                Block::Space => out += if self.style == Style::Help { "\n" } else { "<br>\n" },
                Block::Rule => out += "<hr>",
                Block::Text { text, bold } => out += &(lines(text, *bold) + if self.style == Style::Help { "\n" } else { "<br>\n" }),
                Block::Image(path, _) => out += &(picture(path, "") + "<br>\n"),
                Block::Table { left, rows } => {
                    out += "<table border=\"1\" width=\"100%\" cellspacing=\"0\">\n";
                    for r in rows {
                        out += "<tr>";
                        for (k, c) in r.iter().enumerate() {
                            let align = if k + left < r.len() { " align=\"center\"" } else { "" };
                            let inside = c.image.as_ref().map_or_else(|| lines(&c.text, c.bold), |(path, size)| picture(path, &format!(" width=\"{}\"", size.x)));
                            write!(out, "<td{align}>{inside}</td>").unwrap();
                        }
                        out += "</tr>\n";
                    }
                    out += "</table>\n";
                }
            }
        }
        out + "\n</body></html>\n"
    }
}

impl Menus {
    /// Opens one of `DOCUMENTS`, or the chosen character's sheet (`character`).
    pub(super) fn open_document(&mut self, name: &'static str) {
        let title = match name {
            "character" => self.p.chosen.clone(),
            _ => DOCUMENTS.iter().find(|d| d.0 == name).map_or(String::new(), |d| self.t(d.1)),
        };
        let (style, blocks) = match name {
            "reports" => (Style::Plain, Ok(self.reports_page())),
            "character" => (Style::Plain, Ok(self.character_page())),
            "artworks" => (Style::Art, Ok(self.artworks_page())),
            "help" => (Style::Help, self.help_page()),
            "summary" => (Style::Plain, self.summary_page()),
            _ => (Style::Plain, self.table_page(name)),
        };
        let blocks = blocks.unwrap_or_else(|e| vec![Block::text(e, false)]);
        self.ui.to_top(id("document", 0));
        self.document = Some(Document { name, title, style, blocks, laid: None });
    }

    fn tables(&mut self) -> Result<&Documents, String> {
        if self.tables.is_none() {
            self.tables = Some(self.source.documents()?);
        }
        self.tables.as_ref().ok_or_else(String::new)
    }

    fn table_page(&mut self, name: &str) -> Result<Vec<Block>, String> {
        let lang = self.p.language.clone();
        self.tables()?;
        let table = self.tables.as_ref().and_then(|t| super::data::of(&t.tables, &lang)?.get(name)).ok_or("?")?;
        let mut rows = vec![table.heads.iter().map(|h| Item::text(h.to_uppercase()).bold()).collect()];
        for r in &table.rows {
            let cell = |c: &Cell| match c {
                Cell::Text(s) => Item::text(s.clone()),
                Cell::Image { image } => {
                    let path = self.paths.get(&sim::files::key(image)).cloned().unwrap_or_default();
                    // (32 pixels wide)
                    let size = source::native::read(&path).ok().and_then(|b| png_size(&b)).filter(|s| s.x > 0.0);
                    Item { image: size.map(|s| (path, vec2(32.0, (s.y * 32.0 / s.x).round()))), ..Item::text(String::new()) }
                }
            };
            rows.push(r.iter().map(cell).collect());
        }
        Ok(vec![Block::Table { left: table.left, rows }])
    }

    fn summary_page(&mut self) -> Result<Vec<Block>, String> {
        let counts = self.tables()?.summary.clone();
        let mut out = vec![Block::text("Imperator 3.0".into(), true)];
        for (i, name) in ["Epoques", "Races jouables", "Bâtiments", "Compétences", "Peuples", "Monstres", "Ressources", "Objets"].into_iter().enumerate() {
            if [0, 3, 4, 6].contains(&i) {
                out.push(Block::Space);
            }
            out.push(Block::text(format!("{} {}", counts.get(i).unwrap_or(&0), self.t(name)), false));
        }
        Ok(out)
    }

    fn artworks_page(&self) -> Vec<Block> {
        let mut paths: Vec<&String> = self.paths.values().filter(|p| p.strip_prefix("Images/Chargement/").is_some_and(|n| !n.contains('/') && n.ends_with(".png"))).collect();
        paths.sort();
        let mut out = Vec::new();
        for path in paths {
            let Some(size) = source::native::read(path).ok().and_then(|b| png_size(&b)) else { continue };
            let name = path.rsplit('/').next().unwrap_or(path).to_owned();
            out.extend([Block::Image(path.clone(), size), Block::text(name, true), Block::Space]);
        }
        out
    }

    /// A text of the data in the language, by the name of its file.
    pub(super) fn data_text(&self, name: &str) -> Result<String, String> {
        let folder = match self.p.language.as_str() {
            "EN" => "English",
            "ES" => "Espanol",
            "JA" => "Nihongo",
            "ZH" => "Zhongwen",
            _ => "Francais",
        };
        let path = format!("Donnees/{folder}/{name}");
        let bytes = source::native::read(self.paths.get(&sim::files::key(&path)).unwrap_or(&path))?;
        Ok(String::from_utf8_lossy(&bytes).trim_start_matches('\u{feff}').replace("\r\n", "\n"))
    }

    fn help_page(&self) -> Result<Vec<Block>, String> {
        let block = |line: &str| {
            let bare = line.trim();
            if bare.len() >= 20 && bare.bytes().all(|b| b == b'#' || b == b'-') {
                Block::Rule
            } else if bare.is_empty() {
                Block::Space
            } else {
                Block::text(line.trim_end().replace('\t', "        "), false)
            }
        };
        Ok(self.data_text("Info_FAQ.txt")?.split('\n').map(block).collect())
    }

    /// The chosen character's sheet (`Document_Perso`).
    fn character_page(&self) -> Vec<Block> {
        let Some(c) = self.chosen() else { return Vec::new() };
        let line = |text: String| if text.is_empty() { Block::Space } else { Block::text(text, false) };
        let mut out = vec![Block::text(c.name.clone(), true)];
        let (facts, stats) = self.facts(c);
        out.extend(facts.into_iter().map(line));
        let p = self.progress_of(c);
        for (title, text) in [("Caractéristiques", stats.join("\n")), ("Compétences", self.skill_text(&p)), ("Bestiaire", self.kill_text(&p))] {
            out.extend([Block::Space, Block::text(self.t(title).to_uppercase(), true)]);
            out.extend(text.split('\n').map(|l| line(l.to_owned())));
        }
        out
    }

    pub(super) fn show_document(&mut self) {
        let Some(mut d) = self.document.take() else { return };
        let (save, close) = (self.t("Enregistrer en HTML"), self.t("Fermer la page"));
        let s = self.ui.screen();
        let (paper, ink) = if d.style == Style::Art { (INK, ART) } else { (PAPER, INK) };
        let body = Rect::new(s.x, TOP + s.y, s.w, s.h - TOP);
        let u = &mut self.ui;
        u.block(s);
        u.fill(s, paper);
        d.lay_out(u, body.w - 14.0);
        let bar = id("document", 0);
        let (_, h, marks) = d.laid.as_ref().unwrap();
        let page = body.h - 30.0;
        for (key, by) in [(KeyCode::Down, 40.0), (KeyCode::Up, -40.0), (KeyCode::PageDown, page), (KeyCode::Space, page), (KeyCode::PageUp, -page), (KeyCode::Home, -1e7), (KeyCode::End, 1e7)] {
            if u.key(key) {
                u.scroll_by(bar, by);
            }
        }
        let from = u.scroll(bar, body, *h).round();
        u.clip(Rect::new(body.x, body.y, body.w - 14.0, body.h));
        let seen = |y: f32, h: f32| y + h > from && y < from + body.h;
        let at = vec2(body.x, body.y - from);
        let mut pictures = Vec::new();
        for m in marks {
            match m {
                Mark::Text(p, s, bold) if seen(p.y, 20.0) => u.text(p.x + at.x, p.y + at.y, s, ink, if *bold { Font::DocumentBold } else { Font::Document }),
                Mark::Box(r) if seen(r.y, r.h) => u.border(Rect::new(r.x + at.x, r.y + at.y, r.w, r.h), GREY, GREY),
                Mark::Rule(r) if seen(r.y, r.h) => u.fill(Rect::new(r.x + at.x, r.y + at.y, r.w, r.h), GREY),
                Mark::Image(r, path) if seen(r.y, r.h) => pictures.push((Rect::new(r.x + at.x, r.y + at.y, r.w, r.h), path)),
                _ => {}
            }
        }
        for (r, path) in pictures {
            if let Some(t) = self.texture(path, None) {
                t.set_filter(if d.style == Style::Art { FilterMode::Linear } else { FilterMode::Nearest });
                draw_texture_ex(&t, r.x, r.y, WHITE, DrawTextureParams { dest_size: Some(vec2(r.w, r.h)), ..Default::default() });
            }
        }
        let u = &mut self.ui;
        u.unclip();
        u.fill(Rect::new(s.x, s.y, s.w, TOP), FACE);
        u.fill(Rect::new(s.x, s.y + TOP - 1.0, s.w, 1.0), Color::from_rgba(0xA0, 0xA0, 0xA0, 255));
        u.text(s.x + 12.0, s.y + 11.0, &d.title, INK, Font::LargeBold);
        let widths = [&save, &close].map(|b| u.width(b, Font::Normal) + 28.0);
        let x = s.right() - 11.0 - widths[1];
        let closes = u.button(Rect::new(x, s.y + 5.0, widths[1], 25.0), &close, true) || u.key(KeyCode::Escape);
        if u.button(Rect::new(x - 8.0 - widths[0], s.y + 5.0, widths[0], 25.0), &save, true) {
            let page = d.html(&self.p.language);
            self.pick_save(&format!("Vendetta - {}.html", d.title), Purpose::Save(page.into_bytes()));
        }
        if closes {
            // (big pictures)
            self.textures.clear();
        } else {
            self.document = Some(d);
        }
    }

    /// The keys that open the documents, one giving way to another; whether one was pressed.
    pub(super) fn document_keys(&mut self) -> bool {
        if self.ui.ctrl || self.ui.shift {
            return false;
        }
        if self.ui.pressed_key(KeyCode::F6) {
            self.document = None;
            self.open_races();
            return true;
        }
        let Some(d) = DOCUMENTS.iter().find(|d| self.ui.pressed_key(d.3)) else { return false };
        if self.document.as_ref().is_none_or(|open| open.name != d.0) {
            self.open_document(d.0);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn columns_share_the_width() {
        assert_eq!(columns(&[(10.0, 50.0), (10.0, 50.0)], 200.0), [100.0, 100.0]);
        assert_eq!(columns(&[(10.0, 50.0), (20.0, 100.0)], 90.0), [30.0, 60.0]);
        assert_eq!(columns(&[(60.0, 80.0), (60.0, 60.0)], 100.0), [60.0, 60.0]);
    }

    #[test]
    fn base64_as_browsers_read_it() {
        assert_eq!(["", "f", "fo", "foo", "foob"].map(|s| base64(s.as_bytes())), ["", "Zg==", "Zm8=", "Zm9v", "Zm9vYg=="]);
    }
}
