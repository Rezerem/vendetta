//! The right side, "Nouveau personnage", and the original's window about the races.

use super::characters::SkillTab;
use super::data::{About, Race, of};
use super::profile::Character;
use super::ui::{BLUE, Entry, FACE, Font, GREY, INK, PAPER, RED, id};
use super::Menus;
use macroquad::prelude::*;

/// The original's limit on names, as the page's field has it.
const NAME: usize = 24;
/// The size of the window about the races, and where it opens.
const INFO: (f32, f32) = (454.0, 610.0);
const INFO_AT: Vec2 = vec2(232.0, 4.0);

#[derive(Default)]
pub struct Maker {
    name: String,
    /// Which of the races, in their list.
    race: usize,
    female: bool,
}

/// The window about the races, and where the mouse holds it.
pub struct InfoWindow {
    at: Vec2,
    held: Option<Vec2>,
}

pub fn race_name(r: &Race, lang: &str, female: bool) -> String {
    of(&r.name, lang).and_then(|n| n.get(female as usize)).cloned().unwrap_or_default()
}

/// A look by chance: one of the files of each part.
pub fn random_look(r: &Race, female: bool) -> Vec<String> {
    r.looks[female as usize].iter().filter(|l| !l.is_empty()).map(|l| l[rand::gen_range(0, l.len())].clone()).collect()
}

impl Maker {
    /// The first race again: the list changed.
    pub fn first(&mut self) {
        self.race = 0;
    }
}

impl Menus {
    /// What is wrong with the name of a new character; empty if nothing is.
    fn name_error(&self, name: &str) -> &'static str {
        if name.is_empty() {
            "Entrez un nom."
        } else if name.contains(['\\', '/', ':', '*', '?', '"', '<', '>', '|', '.']) {
            "Ce nom comporte un caractère incorrect."
        } else if self.p.characters.iter().any(|c| c.name.to_lowercase() == name.to_lowercase()) {
            "Un autre personnage possède déjà ce nom."
        } else {
            ""
        }
    }

    /// A name by chance that nobody has yet.
    pub(super) fn draw_name(&self, female: bool) -> String {
        let all = self.data.names.get(female as usize).map_or(&[][..], Vec::as_slice);
        if all.is_empty() {
            return String::new();
        }
        (0..1000).map(|_| &all[rand::gen_range(0, all.len())]).find(|n| self.name_error(n).is_empty()).cloned().unwrap_or_default()
    }

    fn add_character(&mut self, name: &str, race: usize, female: bool) -> String {
        let r = &self.data.races[race];
        let mut letters = name.chars();
        let name: String = letters.next().into_iter().flat_map(char::to_uppercase).chain(letters).collect();
        let c = Character { name: name.clone(), race: r.index, mods: r.mods.clone(), female, look: random_look(r, female), team: 1, ..Default::default() };
        self.p.characters.push(c);
        self.dirty = true;
        name
    }

    pub(super) fn maker_page(&mut self) {
        let lang = self.p.language.clone();
        self.maker.race = self.maker.race.min(self.data.races.len().saturating_sub(1));
        let Some(r) = self.data.races.get(self.maker.race) else { return };
        let (male, female) = (r.male, r.female);
        self.maker.female = (self.maker.female && female) || !male;
        let description = of(&r.description, &lang).cloned().unwrap_or_default();
        let names: Vec<String> = self.data.races.iter().map(|r| race_name(r, &lang, self.maker.female)).collect();
        let error = self.name_error(self.maker.name.trim());
        let titles = ["Nom :", "Race :", "Sexe :", "Validation :", "Génération automatiquement de personnages :"].map(|s| self.t(s));
        let texts = [error, "Masculin", "Féminin", "Ce choix est imposé par votre race.", "Un nom au hasard"].map(|s| if s.is_empty() { String::new() } else { self.t(s) });
        let u = &mut self.ui;
        for (title, (y, h)) in titles.iter().zip([(58.0, 61.0), (128.0, 202.0), (339.0, 53.0), (402.0, 64.0), (475.0, 173.0)]) {
            u.frame(Rect::new(711.0, y, 289.0, h), title);
        }
        // the name
        u.text(720.0, 75.0, &texts[0], RED, Font::Normal);
        u.field(id("new-name", 0), Rect::new(720.0, 89.0, 244.0, 21.0), &mut self.maker.name, NAME);
        let enter = u.focus == id("new-name", 0) && (u.key(KeyCode::Enter) || u.key(KeyCode::KpEnter));
        let again = Rect::new(968.0, 89.0, 22.0, 20.0);
        let draw = u.plain_button(again, true, FACE);
        u.turn_mark(again, INK);
        u.tooltip(again, &texts[4]);
        // the race
        let list: Vec<Entry> = names.iter().enumerate().map(|(k, n)| Entry { text: n, selected: k == self.maker.race, grey: false }).collect();
        let picked = u.list(id("new-race", 0), Rect::new(720.0, 145.0, 271.0, 82.0), &list, 3);
        u.text_box(id("new-text", 0), Rect::new(720.0, 233.0, 271.0, 88.0), &description, PAPER);
        // the sex
        if u.radio(759.0, 356.0, !self.maker.female, &texts[1], male) {
            self.maker.female = false;
        }
        if u.radio(897.0, 356.0, self.maker.female, &texts[2], female) {
            self.maker.female = true;
        }
        if !(male && female) {
            u.centred(Rect::new(720.0, 372.0, 271.0, 14.0), &texts[3], RED, Font::Normal);
        }
        // "Validation": it blinks once all is well
        let ready = error.is_empty();
        let make = Rect::new(769.0, 421.0, 172.0, 33.0);
        let face = if ready && get_time() % 1.0 >= 0.5 { Color::from_rgba(0x8F, 0xE0, 0x8F, 255) } else { FACE };
        let create = u.plain_button(make, ready, face) || (ready && enter);
        u.strokes(Rect::new(make.x + 78.0, make.y + 9.0, 15.0, 14.0), &[[0.0, 0.6, 0.35, 1.0], [0.35, 1.0, 1.0, 0.0]], 1.8, if ready { INK } else { GREY });
        let several = ["Générer 1 personnage", "Générer 10 personnage", "Générer 50 personnages"].map(|s| self.t(s));
        let widest = several.iter().map(|s| self.ui.width(s, Font::Normal)).fold(0.0, f32::max) + 30.0;
        let mut count = 0;
        for (k, (text, n)) in several.iter().zip([1, 10, 50]).enumerate() {
            let b = Rect::new((855.5 - widest / 2.0).round(), 492.0 + 37.0 * k as f32, widest.round(), 27.0);
            if self.ui.button(b, text, true) {
                count = n;
            }
        }
        if draw {
            self.maker.name = self.draw_name(self.maker.female);
        }
        if let Some((k, _)) = picked {
            self.pick_race(k);
        }
        if create {
            let name = std::mem::take(&mut self.maker.name);
            let name = self.add_character(name.trim(), self.maker.race, self.maker.female);
            // (as the original, on the treasures)
            self.skill_tab = SkillTab::Treasures;
            self.making = false;
            self.info = None;
            self.choose_character(name);
        } else if count > 0 {
            let mut last = String::new();
            for _ in 0..count {
                let race = rand::gen_range(0, self.data.races.len());
                let r = &self.data.races[race];
                let female = r.female && (!r.male || rand::gen_range(0, 2) == 0);
                let name = self.draw_name(female);
                if !name.is_empty() {
                    last = self.add_character(&name, race, female);
                }
            }
            self.making = false;
            self.info = None;
            if !last.is_empty() {
                self.choose_character(last);
            }
        }
    }

    /// Picking a race opens the original's window about them.
    /// The races, from the menu "Documents".
    pub(super) fn open_races(&mut self) {
        self.making = true;
        self.pick_race(self.maker.race);
    }

    fn pick_race(&mut self, k: usize) {
        if k != self.maker.race {
            for n in 0..6 {
                self.ui.to_top(id("info", n));
            }
            self.ui.to_top(id("new-text", 0));
        }
        self.maker.race = k;
        self.info.get_or_insert(InfoWindow { at: INFO_AT, held: None });
    }

    /// The window about the races, in French and English: the others show the English one.
    pub(super) fn race_info(&mut self) {
        let Some(mut w) = self.info.take() else { return };
        if !self.making {
            return;
        }
        let lang = if self.data.info.contains_key(&self.p.language) { self.p.language.clone() } else { "EN".to_owned() };
        let (Some(info), Some(race)) = (self.data.info.get(&lang), self.data.races.get(self.maker.race)) else { return };
        let Some(About { stats, bonus, malus, traits, abilities }) = info.races.get(self.maker.race) else { return };
        let own = &info.captions;
        let u = &mut self.ui;
        let bar = Rect::new(w.at.x, w.at.y, INFO.0 - 26.0, 23.0);
        if u.clicked(bar) {
            w.held = Some(u.mouse - w.at);
        }
        if let Some(from) = w.held {
            // (the title stays within reach)
            let to = u.mouse - from;
            w.at = vec2(to.x.clamp(60.0 - INFO.0, 950.0).round(), to.y.clamp(0.0, 676.0).round());
            if !u.down {
                w.held = None;
            }
        }
        let r = Rect::new(w.at.x, w.at.y, INFO.0, INFO.1);
        u.block(r);
        let close = u.window(r, &own.title, true) || (u.key(KeyCode::Escape) && !u.listing());
        let (x, y) = (r.x + 9.0, r.y + 31.0);
        let names: Vec<String> = self.data.races.iter().map(|r| race_name(r, &lang, false)).collect();
        let list: Vec<Entry> = names.iter().enumerate().map(|(k, n)| Entry { text: n, selected: k == self.maker.race, grey: false }).collect();
        let picked = u.list(id("info-races", 0), Rect::new(x, y, 214.0, 82.0), &list, 3);
        u.frame(Rect::new(x, y + 90.0, 214.0, 310.0), &own.preview);
        u.frame(Rect::new(x, y + 408.0, 214.0, 162.0), &own.progression);
        // bars up to 200 %, in blocks
        for (i, v) in stats.iter().enumerate() {
            let y = y + 430.0 + 22.0 * i as f32 + if i > 3 { 7.0 } else { 0.0 };
            u.label(x + 9.0, y + 2.0, &format!("{}{}", own.stats.get(i).map_or("", String::as_str), if lang == "FR" { " :" } else { ":" }));
            let bar = Rect::new(x + 73.0, y, 88.0, 17.0);
            u.sunken(bar, FACE);
            let blocks = ((*v as f32 / 200.0 * 10.4).round() as i32).clamp(0, 10);
            for b in 0..blocks {
                u.fill(Rect::new(bar.x + 2.0 + 8.4 * b as f32, bar.y + 2.0, 6.8, 13.0), BLUE);
            }
            let value = Rect::new(x + 167.0, y + 1.0, 40.0, 15.0);
            u.sunken(value, PAPER);
            u.centred(value, &format!("{v}%"), INK, Font::Normal);
        }
        let x2 = x + 222.0;
        let text = of(&race.description, &lang).cloned().unwrap_or_default();
        u.text_box(id("info", 0), Rect::new(x2, y, 214.0, 86.0), &text, PAPER);
        for (n, (title, lines, at, h)) in [(&own.bonus, bonus, 92.0, 118.0), (&own.malus, malus, 231.0, 118.0), (&own.traits, traits, 370.0, 82.0), (&own.abilities, abilities, 473.0, 82.0)].into_iter().enumerate() {
            u.label(x2, y + at, title);
            u.text_box(id("info", n + 1), Rect::new(x2, y + at + 15.0, 214.0, h), &lines.join("\n"), PAPER);
        }
        let (portrait, none) = (race.portrait.clone(), own.unavailable.clone());
        let place = Rect::new(x + 9.0, y + 107.0, 196.0, 284.0);
        if !self.picture(place, &portrait, false) {
            self.ui.centred(place, &none, GREY, Font::Normal);
        }
        if !close {
            self.info = Some(w);
        }
        if let Some((k, _)) = picked {
            self.pick_race(k);
        }
    }
}
