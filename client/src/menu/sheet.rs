//! "Personnaliser": the window changing a character, its name, race, sex and look.

use super::Menus;
use super::data::of;
use super::profile::Character;
use super::races::{race_name, random_look};
use super::ui::{FACE, Font, INK, RED, id};
use macroquad::prelude::*;

const SIZE: (f32, f32) = (420.0, 486.0);

pub struct Sheet {
    /// Its name as it opened.
    was: String,
    name: String,
    /// Which of the races, in their list.
    race: usize,
    female: bool,
    look: Vec<String>,
    error: &'static str,
    since: f64,
}

/// What a part of the look dresses, from its folder (`Images/Apparences/<what>/…`).
fn what(files: &[String]) -> &str {
    files.first().and_then(|f| f.split('/').nth(2)).unwrap_or_default()
}

fn part_name(files: &[String], all: &[Vec<String>]) -> &'static str {
    if all.len() == 1 {
        return "Apparence";
    }
    match what(files).to_lowercase().as_str() {
        "races" if all.iter().any(|l| what(l).eq_ignore_ascii_case("corps")) => "Traits",
        "races" | "corps" => "Corps",
        "cheveux" => "Cheveux",
        "habits" => "Habits",
        _ => "Apparence",
    }
}

impl Menus {
    pub(super) fn open_sheet(&mut self) {
        let Some(c) = self.chosen().filter(|c| self.available(c)).cloned() else { return };
        self.making = false;
        let race = self.data.races.iter().position(|r| r.index == c.race).unwrap_or(0);
        // its look as it is (a file the rules no longer list: their first one)
        let parts = &self.data.races[race].looks[c.female as usize];
        let look = parts.iter().filter(|l| !l.is_empty()).enumerate().map(|(k, l)| c.look.get(k).filter(|f| l.contains(f)).unwrap_or(&l[0]).clone()).collect();
        self.ui.focus_on(id("sheet-name", 0), &c.name);
        self.sheet = Some(Sheet { was: c.name.clone(), name: c.name, race, female: c.female, look, error: "", since: get_time() });
    }

    pub(super) fn character_sheet(&mut self) {
        let Some(mut s) = self.sheet.take() else { return };
        let lang = self.p.language.clone();
        let t = |m: &Menus, s: &str| if s.is_empty() { String::new() } else { m.t(s) };
        let title = t(self, "Modifier le personnage");
        let labels = ["Nom", "Race", "Sexe", "Apparence", "Apparence aléatoire", "Annuler", "Enregistrer", "Masculin", "Féminin"].map(|l| self.t(l));
        let error = t(self, s.error);
        let races: Vec<(String, bool)> = self.data.races.iter().map(|r| (race_name(r, &lang, s.female), false)).collect();
        let r = &self.data.races[s.race];
        let (male, female, portrait) = (r.male, r.female, r.portrait.clone());
        let description = of(&r.description, &lang).cloned().unwrap_or_default();
        let parts: Vec<Vec<String>> = r.looks[s.female as usize].iter().filter(|l| !l.is_empty()).cloned().collect();
        let named: Vec<String> = parts.iter().map(|l| self.t(part_name(l, &parts))).collect();

        let u = &mut self.ui;
        u.veil(0.45);
        let w = Rect::new(296.0, 108.0, SIZE.0, SIZE.1);
        u.window(w, &title, false);
        u.label(311.0, 145.0, &labels[0]);
        u.field(id("sheet-name", 0), Rect::new(501.0, 141.0, 171.0, 21.0), &mut s.name, 24);
        let again = Rect::new(676.0, 141.0, 24.0, 20.0);
        let draw = u.plain_button(again, true, FACE);
        u.turn_mark(again, INK);
        u.label(311.0, 171.0, &labels[1]);
        let mut fresh = u.select(id("sheet-race", 0), Rect::new(501.0, 167.0, 200.0, 21.0), &races, &mut s.race, true);
        for (k, l) in u.wrap(&description, 314.0, Font::Normal).iter().take(6).enumerate() {
            u.label(387.0, 196.0 + 14.85 * k as f32, l);
        }
        u.label(311.0, 306.0, &labels[2]);
        let mut sex = s.female as usize;
        fresh |= u.select(id("sheet-sex", 0), Rect::new(501.0, 302.0, 200.0, 21.0), &[(labels[7].clone(), !male), (labels[8].clone(), !female)], &mut sex, true);
        s.female = sex == 1;
        u.frame(Rect::new(311.0, 331.0, 390.0, 199.0), &labels[3]);
        // from the head down: the hair first, the rest in the order they are drawn
        let mut rows: Vec<usize> = (0..parts.len().min(s.look.len())).collect();
        rows.sort_by_key(|&k| !what(&parts[k]).eq_ignore_ascii_case("cheveux"));
        let top = 420.0 - (27.0 * rows.len() as f32 - 6.0) / 2.0;
        for (row, k) in rows.into_iter().enumerate() {
            let y = (top + 27.0 * row as f32).round();
            u.label(432.0, y + 4.0, &named[k]);
            let files = &parts[k];
            let at = files.iter().position(|f| *f == s.look[k]).unwrap_or(0);
            for (x, way, by) in [(585.0, 2, files.len() - 1), (666.0, 3, 1)] {
                let b = Rect::new(x, y, 25.0, 20.0);
                if u.plain_button(b, true, FACE) {
                    s.look[k] = files[(at + by) % files.len()].clone();
                }
                u.triangle(b, way, 4.5, INK);
            }
            u.centred(Rect::new(614.0, y, 48.0, 21.0), &format!("{} / {}", at + 1, files.len()), INK, Font::Normal);
        }
        let by_chance = (u.width(&labels[4], Font::Normal) + 30.0).round();
        if u.button(Rect::new((506.0 - by_chance / 2.0).round(), 494.0, by_chance, 27.0), &labels[4], true) {
            s.look = random_look(&self.data.races[s.race], s.female);
        }
        u.centred(Rect::new(311.0, 533.0, 390.0, 14.0), &error, RED, Font::Normal);
        let widths = [5, 6].map(|k| (u.width(&labels[k], Font::Normal) + 30.0).round());
        let x = (506.0 - (widths[0] + widths[1] + 12.0) / 2.0).round();
        let cancel = u.button(Rect::new(x, 554.0, widths[0], 27.0), &labels[5], true) || (u.key(KeyCode::Escape) && !u.listing());
        let done = u.button(Rect::new(x + widths[0] + 12.0, 554.0, widths[1], 27.0), &labels[6], true) || (u.key(KeyCode::Enter) && !u.listing());
        u.fill(Rect::new(320.0, 356.0, 96.0, 128.0), Color::from_rgba(0xC8, 0xC8, 0xC8, 255));
        self.picture(Rect::new(311.0, 196.0, 64.0, 98.0), &portrait, false);
        // (facing each way in turn)
        self.figure(Rect::new(320.0, 356.0, 96.0, 128.0), &s.look, (get_time() - s.since) as usize % 4);

        if draw {
            s.name = self.draw_name(s.female);
        }
        if fresh {
            let r = &self.data.races[s.race];
            s.female = (s.female && r.female) || !r.male;
            s.look = random_look(r, s.female);
        }
        if cancel {
            return;
        }
        if !done {
            self.sheet = Some(s);
            return;
        }
        let name = s.name.trim().to_owned();
        let taken = self.p.characters.iter().any(|c| c.name != s.was && c.name.to_lowercase() == name.to_lowercase());
        s.error = if name.is_empty() { "Entrez un nom." } else if taken { "Un autre personnage possède déjà ce nom." } else { "" };
        if !s.error.is_empty() {
            self.sheet = Some(s);
            return;
        }
        let r = &self.data.races[s.race];
        if let Some(c) = self.p.characters.iter_mut().find(|c| c.name == s.was) {
            let treasures = c.treasures.take().filter(|_| c.race == r.index);
            *c = Character { name: name.clone(), race: r.index, mods: r.mods.clone(), female: s.female, look: s.look, treasures, progress: std::mem::take(&mut c.progress), team: c.team };
        }
        // (the saved game goes on being its own)
        for record in self.p.records.values_mut().filter(|r| r.character == s.was) {
            record.character.clone_from(&name);
        }
        self.choose_character(name);
    }
}
