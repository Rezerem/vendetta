//! The menu during a game: resume, quit, sounds, display and speed. It pauses the game (see
//! `Hud::paused`), which has neither the mouse nor the keyboard meanwhile.

use super::profile::{self, Profile};
use super::ui::{FACE, Font, Ui, id};
use super::{MAX_SCALE, SIZE, UI, take_ui};
use crate::storage::{self, MenuCommand};
use macroquad::prelude::*;

const GROUND: Color = Color::new(52.0 / 255.0, 70.0 / 255.0, 34.0 / 255.0, 1.0);
const EDGE: Color = Color::new(120.0 / 255.0, 150.0 / 255.0, 70.0 / 255.0, 1.0);
const TEXT: Color = Color::new(232.0 / 255.0, 232.0 / 255.0, 208.0 / 255.0, 1.0);
/// The panel's place.
const PANEL: Rect = Rect { x: 346.0, y: 84.0, w: 320.0, h: 534.0 };
const LEFT: f32 = 377.0;
const WIDTH: f32 = 258.0;

/// A panel with round corners.
fn rounded(r: Rect, radius: f32, c: Color) {
    draw_rectangle(r.x + radius, r.y, r.w - 2.0 * radius, r.h, c);
    draw_rectangle(r.x, r.y + radius, r.w, r.h - 2.0 * radius, c);
    for (x, y) in [(r.x + radius, r.y + radius), (r.right() - radius, r.y + radius), (r.x + radius, r.bottom() - radius), (r.right() - radius, r.bottom() - radius)] {
        draw_circle(x, y, radius, c);
    }
}

fn section(u: &Ui, y: f32, title: &str) {
    let w = u.width(title, Font::Huge);
    u.text(LEFT, y, title, TEXT, Font::Huge);
    u.fill(Rect::new(LEFT + w + 6.0, y + 9.0, WIDTH - w - 6.0, 1.0), EDGE);
}

/// A flat slider, filled up to its thumb.
fn slider(u: &mut Ui, name: &str, r: Rect, value: &mut i64, range: (i64, i64, i64), enabled: bool) -> bool {
    let moved = u.slide(id(name, 0), r, value, range, 16.0, enabled);
    let part = (*value - range.0) as f32 / (range.1 - range.0) as f32;
    let x = r.x + 8.0 + part.clamp(0.0, 1.0) * (r.w - 16.0);
    let line = Rect::new(r.x, r.y + r.h / 2.0 - 3.0, r.w, 6.0);
    let c = if enabled { super::ui::BLUE } else { super::ui::GREY };
    u.fill(line, FACE);
    u.fill(Rect::new(line.x, line.y, x - line.x, line.h), c);
    draw_circle(x, r.y + r.h / 2.0, 8.0, c);
    moved
}

/// Draws the menu if it is open, once the game has drawn its frame.
pub fn frame() {
    let Some(first) = storage::menu_frame() else { return };
    let mut u = take_ui();
    let mut p = profile::get(Profile::clone);
    let lang = p.language.clone();
    let t = |s: &str| super::data::text(&lang, s).unwrap_or(s).to_owned();
    let mut changed = false;
    u.begin(SIZE, MAX_SCALE);
    let all = u.screen();
    u.fill(all, Color::new(0.0, 0.0, 0.0, 0.45));
    rounded(PANEL, 12.0, EDGE);
    rounded(Rect::new(PANEL.x + 3.0, PANEL.y + 3.0, PANEL.w - 6.0, PANEL.h - 6.0), 9.0, GROUND);
    u.centred(Rect::new(LEFT, 96.0, WIDTH, 26.0), "Menu", TEXT, Font::Title);
    let (mut speed, network) = storage::speed();
    if network {
        u.centred(Rect::new(LEFT - 20.0, 121.0, WIDTH + 40.0, 14.0), &t("La partie continue : votre personnage attend."), TEXT, Font::Normal);
    }
    let resume = u.button_in(Rect::new(LEFT, 140.0, WIDTH, 40.0), &t("Reprendre"), true, Font::HugeBold);
    if u.button_in(Rect::new(LEFT, 193.0, WIDTH, 40.0), &t("Quitter vers le menu"), true, Font::HugeBold) {
        storage::ask(MenuCommand::Quit);
    }

    section(&u, 250.0, &t("Sons"));
    let s = &mut p.sound;
    for (y, name, on, volume) in [(281.0, "Musiques", &mut s.music, &mut s.music_volume), (309.0, "Bruitages", &mut s.effects, &mut s.effects_volume)] {
        let r = Rect::new(LEFT, y, 20.0, 20.0);
        let line = Rect::new(LEFT, y, 130.0, 20.0);
        if u.clicked(line) {
            *on = !*on;
            changed = true;
        }
        let over = u.over(line);
        u.check_mark(r, *on, true, over);
        u.text(LEFT + 28.0, y + 1.0, &t(name), TEXT, Font::Huge);
        changed |= slider(&mut u, name, Rect::new(519.0, y + 2.0, 116.0, 16.0), volume, (0, 100, 5), true);
    }

    section(&u, 341.0, &t("Affichage"));
    for (y, name, make) in [(372.0, "Zoom de la carte", MenuCommand::Zoom as fn(bool) -> MenuCommand), (409.0, "Taille de l'interface", MenuCommand::Interface)] {
        let name = t(name);
        // (some languages say it longer)
        let long = u.width(&name, Font::Huge) > 166.0;
        u.text(LEFT, y + if long { 8.0 } else { 6.0 }, &name, TEXT, if long { Font::Large } else { Font::Huge });
        for (x, up, sign) in [(549.0, false, "−"), (595.0, true, "+")] {
            if u.button_in(Rect::new(x, y, 39.0, 28.0), sign, true, Font::HugeBold) {
                storage::ask(make(up));
            }
        }
    }
    u.text(LEFT, 449.0, &t("Langue"), TEXT, Font::Huge);
    let names: Vec<(String, bool)> = super::bar::LANGUAGES.iter().map(|l| (l.1.to_owned(), false)).collect();
    let mut at = super::bar::LANGUAGES.iter().position(|l| l.0 == p.language).unwrap_or(0);
    if u.select_in(id("ingame-language", 0), Rect::new(505.0, 446.0, 130.0, 23.0), &names, &mut at, true, Font::Huge) {
        p.language = super::bar::LANGUAGES[at].0.to_owned();
        changed = true;
        storage::ask(MenuCommand::Language);
    }
    u.text(LEFT, 478.0, &t("Plein écran"), TEXT, Font::Huge);
    let full = Rect::new(615.0, 477.0, 20.0, 20.0);
    let line = Rect::new(LEFT, 477.0, WIDTH, 20.0);
    if u.clicked(line) {
        p.fullscreen = !p.fullscreen;
        changed = true;
        super::window::set(p.fullscreen);
    }
    let over = u.over(line);
    u.check_mark(full, p.fullscreen, true, over);

    section(&u, 510.0, &t("Jeu"));
    let whose = if network { t(" (celle de la partie)") } else { String::new() };
    u.text(LEFT, 541.0, &format!("{} : {speed}{whose}", t("Vitesse")), TEXT, Font::Huge);
    let (min, max) = crate::options::SPEEDS;
    if slider(&mut u, "speed", Rect::new(LEFT, 567.0, WIDTH, 16.0), &mut speed, (min, max, 1), !network) {
        storage::ask(MenuCommand::Speed(speed));
    }

    // (not the press of Escape that opened it)
    let close = resume || (!first && !u.listing() && (u.key(KeyCode::Escape) || u.key(KeyCode::F10)));
    u.end();
    UI.set(Some(u));
    if changed {
        profile::change(|q| *q = p);
    }
    if close {
        storage::close_menu();
    }
}
