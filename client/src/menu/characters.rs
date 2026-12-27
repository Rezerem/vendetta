//! The right side, "Charger personnage": the characters, and what the chosen one is.

use super::data::Data;
use super::profile::{Character, Key, Profile};
use super::progress::{BASE, KILLS, Progress, STATS};
use super::ui::{Entry, Font, INK, PAPER, Pick, TEXT_H, id};
use super::{About, Menus, plain};
use macroquad::prelude::*;

#[derive(Clone, Copy, PartialEq)]
pub enum SkillTab {
    Skills,
    Kills,
    Treasures,
}

pub const STAT_NAMES: [&str; 6] = ["Vie", "Energie", "Magie", "Moral", "Attaque", "Défense"];
/// The lists of the skills, in the order of the groups of `Progress`.
pub const SKILL_LISTS: [&str; 4] = ["special", "resources", "services", "objects"];

/// The player mods: folder as `mods=` writes it, name, what they add.
pub const MODS: [(&str, &str, &str); 3] = [
    ("sylpack", "SylPack", "Le centaure et le lutin, jouables, le peuple des golems, et 25 objets : armures légendaires, talents, pelle, pistolet mitrailleur…"),
    ("magie_effigique", "Magie effigique", "L'atelier de sculpture, où fabriquer dix effigies de vie, de feu et de mort."),
    ("magie_shamanique", "Magie shamanique", "Le bosquet, où appeler ours et tigres, et obtenir un ours de monte."),
];

/// The player mods as the menus call them, by their folder as `mods=` writes it.
pub fn mod_names(mods: &[String]) -> String {
    mods.iter().map(|m| MODS.iter().find(|k| k.0 == m).map_or(m.clone(), |k| k.1.to_owned())).collect::<Vec<_>>().join(", ")
}

impl Character {
    /// As in `characters=`, as it was made, without what it earned.
    pub fn as_new(&self) -> String {
        format!("{}:{}:{}", self.race, if self.female { "f" } else { "m" }, self.look.join(","))
    }

    /// As in `characters=`, with what it earned and the treasures it chose.
    pub fn as_option(&self) -> String {
        let mut text = self.as_new();
        if !self.progress.is_empty() || self.treasures.is_some() {
            text += &format!(":{}", self.progress);
        }
        if let Some(t) = &self.treasures {
            text += &format!(":{}", t.iter().map(Key::to_string).collect::<Vec<_>>().join(","));
        }
        text
    }
}

/// A treasure of a race: how the profile keeps it, its price, its name and description.
pub struct Treasure {
    pub key: Key,
    pub price: i64,
    pub name: String,
    description: String,
}

/// The treasures of a race: the game's own by their rank, a mod's by its id.
pub fn treasures_of(data: &Data, lang: &str, race: usize) -> Vec<Treasure> {
    let Some(r) = data.race(race) else { return Vec::new() };
    let mut rank = 0;
    r.treasures
        .iter()
        .map(|t| {
            let key = if t.id.is_empty() {
                rank += 1;
                Key::Rank(rank)
            } else {
                Key::Id(t.id.clone())
            };
            let text = super::data::of(&t.text, lang);
            let part = |k: usize| text.and_then(|t| t.get(k)).cloned().unwrap_or_default();
            Treasure { key, price: t.price, name: part(0), description: part(1) }
        })
        .collect()
}

impl Menus {
    pub(super) fn chosen(&self) -> Option<&Character> {
        self.p.characters.iter().find(|c| c.name == self.p.chosen)
    }

    /// Whether its race is there to play (else the mods it needs are off).
    pub(super) fn available(&self, c: &Character) -> bool {
        self.data.race(c.race).is_some()
    }

    pub(super) fn choose_character(&mut self, name: String) {
        self.p.chosen = name;
        self.marked.clear();
        self.ui.to_top(id("skills", 0));
        self.dirty = true;
    }

    pub(super) fn progress_of(&self, c: &Character) -> Progress {
        Progress::parse(&c.progress).placed(&self.data.menu.skill_ids, &self.data.menu.race_ids)
    }

    pub(super) fn right(&mut self) {
        self.ui.page(Rect::new(703.0, 51.0, 305.0, 605.0));
        let names = [self.t("Nouveau personnage"), self.t("Charger personnage")];
        if let Some(k) = self.tabs(703.0, 305.0, 26.0, &names, !self.making as usize) {
            self.making = k == 0;
        }
        if self.making {
            self.maker_page();
        } else {
            self.characters_page();
        }
        self.play_button();
    }

    fn characters_page(&mut self) {
        let mut names = vec![self.t("Un villageois")];
        names.extend(self.p.characters.iter().map(|c| c.name.clone()));
        let list: Vec<Entry> = names
            .iter()
            .enumerate()
            .map(|(k, text)| {
                let c = k.checked_sub(1).map(|k| &self.p.characters[k]);
                let own = c.map_or("", |c| &c.name);
                Entry { text, selected: own == self.p.chosen || self.marked.contains(own), grey: c.is_some_and(|c| !self.available(c)) }
            })
            .collect();
        if let Some((k, how)) = self.ui.list(id("characters", 0), Rect::new(711.0, 58.0, 112.0, 218.0), &list, 1) {
            self.pick(k, how);
        }
        self.details();
        self.look();
        let tabs = ["Compétences", "Bestiaire", "Trésors"].map(|s| self.t(s));
        let all = [SkillTab::Skills, SkillTab::Kills, SkillTab::Treasures];
        let at = all.iter().position(|t| *t == self.skill_tab).unwrap_or(0);
        if let Some(k) = self.tabs(829.0, 171.0, 289.0, &tabs, at) {
            self.skill_tab = all[k];
            self.ui.to_top(id("skills", 0));
        }
        let r = Rect::new(829.0, 314.0, 171.0, 334.0);
        let Some(c) = self.chosen().cloned() else { return self.ui.sunken(r, PAPER) };
        let p = self.progress_of(&c);
        match self.skill_tab {
            SkillTab::Treasures => self.treasures(r, &c, &p),
            SkillTab::Skills => {
                let text = self.skill_text(&p);
                self.ui.text_box(id("skills", 0), r, &text, PAPER);
            }
            SkillTab::Kills => {
                let text = self.kill_text(&p);
                self.ui.text_box(id("skills", 0), r, &text, PAPER);
            }
        }
    }

    /// A press on the `k`-th line of the list, the first being nobody.
    fn pick(&mut self, k: usize, how: Pick) {
        let Some(at) = k.checked_sub(1) else { return self.choose_character(String::new()) };
        let name = self.p.characters[at].name.clone();
        match how {
            Pick::One => self.choose_character(name),
            Pick::More => {
                if !self.marked.remove(&name) {
                    self.marked.insert(name);
                }
            }
            Pick::Range => {
                let from = self.p.characters.iter().position(|c| c.name == self.p.chosen).unwrap_or(0);
                self.marked.extend(self.p.characters[from.min(at)..=from.max(at)].iter().map(|c| c.name.clone()));
            }
        }
    }

    fn details(&mut self) {
        let r = Rect::new(829.0, 58.0, 171.0, 222.0);
        self.ui.frame(Rect::new(r.x, r.y - 6.0, r.w, r.h + 6.0), "");
        let Some(c) = self.chosen().cloned() else {
            let (name, text) = (self.t("Un villageois"), self.t("Vous dirigez un villageois tiré au sort."));
            self.ui.centred(Rect::new(836.0, 65.0, 157.0, 14.0), &name, INK, Font::LargeBold);
            for (k, l) in self.ui.wrap(&text, 157.0, Font::Normal).iter().enumerate() {
                self.ui.label(836.0, 84.0 + 14.0 * k as f32, l);
            }
            return;
        };
        self.ui.centred(Rect::new(836.0, 65.0, 157.0, 14.0), &c.name, INK, Font::LargeBold);
        let lines = self.described(&c);
        let names: Vec<String> = lines.iter().map(|(n, _)| self.t_colon(n)).collect();
        let x = 842.0 + names.iter().map(|n| self.ui.width(n, Font::Normal)).fold(0.0, f32::max).round();
        self.figure(Rect::new(945.0, 167.0, 48.0, 64.0), &c.look, 2);
        for (k, (name, (_, value))) in names.iter().zip(&lines).enumerate() {
            // (the list of teams takes more room)
            let y = [84.0, 102.0].get(k).copied().unwrap_or(120.0 + 14.0 * (k as f32 - 2.0));
            self.ui.label(836.0, y, name);
            self.ui.label(x, y, value);
        }
        let teams: Vec<(String, bool)> = (1..=16).map(|k| (k.to_string(), false)).collect();
        let mut team = (c.team.clamp(1, 16) - 1) as usize;
        if self.ui.select(id("own-team", 0), Rect::new(x, 98.0, 44.0, 21.0), &teams, &mut team, true)
            && let Some(own) = self.p.characters.iter_mut().find(|o| o.name == c.name)
        {
            own.team = team as i64 + 1;
            self.dirty = true;
        }
    }

    /// What a character is: the names and the values, its characteristics from the fifth on.
    fn described(&self, c: &Character) -> Vec<(&'static str, String)> {
        let p = self.progress_of(c);
        let race = match self.data.race(c.race) {
            Some(r) => super::races::race_name(r, &self.p.language, c.female),
            None => format!("({})", mod_names(&c.mods)),
        };
        let mut lines = vec![
            ("Niveau", p.character_level().to_string()),
            ("Equipe", String::new()),
            ("Race", race),
            ("Sexe", self.t(if c.female { "Féminin" } else { "Masculin" })),
        ];
        for (i, name) in STAT_NAMES.into_iter().enumerate() {
            let level = p.level(STATS, i);
            let v = match self.p.skills.show.as_str() {
                "level" => level + 1,
                "xp" => (p.xp(STATS, i) / if i < 4 { 1.0 } else { 20.0 }) as i64,
                _ => BASE + level,
            };
            lines.push((name, v.to_string()));
        }
        lines
    }

    /// The same as lines, without its team, then its characteristics.
    pub(super) fn facts(&self, c: &Character) -> (Vec<String>, Vec<String>) {
        let told = |all: &[(&str, String)]| all.iter().filter(|l| l.0 != "Equipe").map(|(name, v)| format!("{} {v}", self.t_colon(name))).collect();
        let all = self.described(c);
        (told(&all[..4]), told(&all[4..]))
    }

    /// "Apparence", and the buttons.
    fn look(&mut self) {
        let names = ["Apparence", "Personnaliser", "Supprimer", "Exporter", "Importer"].map(|s| self.t(s));
        self.ui.page(Rect::new(711.0, 313.0, 112.0, 335.0));
        self.ui.tab(Rect::new(711.0, 289.0, 112.0, 25.0), &names[0], true);
        let chosen = self.chosen().cloned();
        if let Some(c) = &chosen {
            self.figure(Rect::new(731.0, 320.0, 72.0, 96.0), &c.look, 2);
        }
        let can = [chosen.as_ref().is_some_and(|c| self.available(c)), chosen.is_some() || !self.marked.is_empty(), chosen.as_ref().is_some_and(|c| self.available(c)) || !self.marked.is_empty(), true];
        let mut pressed = None;
        for (k, (name, can)) in names[1..].iter().zip(can).enumerate() {
            let r = Rect::new(715.0, 424.0 + 35.0 * k as f32, 104.0, 27.0);
            if self.ui.button(r, name, can) {
                pressed = Some(k);
            }
        }
        match pressed {
            Some(0) => self.open_sheet(),
            Some(1) => self.ask_delete(),
            Some(2) => self.export_characters(),
            Some(3) => self.pick_import(),
            _ => {}
        }
    }

    pub(super) fn skill_text(&self, p: &Progress) -> String {
        let s = &self.p.skills;
        let mut known = Vec::new();
        for (g, list) in SKILL_LISTS.into_iter().enumerate() {
            for (i, name) in self.data.names_of(&self.p.language, list).iter().enumerate() {
                let level = p.level(g + 1, i);
                if s.all || level > 0 {
                    known.push((name, match s.show.as_str() {
                        "xp" => p.xp(g + 1, i) as i64,
                        "level" => level,
                        _ => BASE + level,
                    }));
                }
            }
        }
        if known.is_empty() {
            return self.t("Aucune compétence acquise.");
        }
        if s.sort != "none" {
            known.sort_by_cached_key(|(name, v)| (if s.sort == "score" { -v } else { 0 }, plain(name)));
        }
        let values = || known.iter().map(|k| k.1);
        let mean = (values().sum::<i64>() as f64 / known.len() as f64).round();
        let mut text: String = known.iter().map(|(name, v)| format!("{name} : {v}\n")).collect();
        text += &format!("\nMINIMUM : {}\n{} : {mean}\nMAXIMUM : {}", values().min().unwrap_or(0), self.t("MOYENNE"), values().max().unwrap_or(0));
        text
    }

    pub(super) fn kill_text(&self, p: &Progress) -> String {
        let name = |i: usize, n: i64| self.data.names_of(&self.p.language, if n > 1 { "manyRaces" } else { "races" }).get(i).map_or("?", String::as_str);
        let mut kills: Vec<(&str, i64)> = p.groups[KILLS].iter().enumerate().filter(|(_, n)| **n > 0.0).map(|(i, &n)| (name(i, n as i64), n as i64)).collect();
        kills.sort_by_cached_key(|k| plain(k.0));
        let text: String = kills.iter().map(|(name, n)| format!("{name} : {n}\n")).collect();
        format!("{text}\nTOTAL : {}", p.all_kills())
    }

    /// The race's treasures, those the character takes along ticked, as its fortune allows
    /// (`Perso::fortune`, `World::load_talents`).
    fn treasures(&mut self, r: Rect, c: &Character, p: &Progress) {
        let all = treasures_of(&self.data, &self.p.language, c.race);
        let mut own: Vec<Key> = c.treasures.clone().unwrap_or_else(|| all.iter().filter(|t| t.price == 0).map(|t| t.key.clone()).collect());
        let words = super::data::of(&self.data.menu.fortune, &self.p.language).cloned().unwrap_or_default();
        let word = |k: usize| words.get(k).map_or("", String::as_str);
        let rest = p.fortune() - all.iter().filter(|t| own.contains(&t.key)).map(|t| t.price).sum::<i64>();
        let colon = if self.p.language == "FR" { " :" } else { ":" };
        self.ui.sunken(r, PAPER);
        let inner = Rect::new(r.x + 1.0, r.y + 1.0, r.w - 2.0, r.h - 2.0);
        // (a name may take two lines)
        let mut lines = Vec::new();
        for t in &all {
            let name = if t.price > 0 { format!("{} ({})", t.name, t.price) } else { t.name.clone() };
            lines.push(self.ui.wrap(&name, 128.0, Font::Normal));
        }
        let h = 9.0 + TEXT_H * (3 + lines.iter().map(Vec::len).sum::<usize>()) as f32;
        let from = self.ui.scroll(id("skills", 0), inner, h);
        self.ui.clip(inner);
        let mut y = r.y + 5.0 - from;
        self.ui.label(834.0, y, &format!("{}{colon} {}", word(0), p.fortune()));
        self.ui.label(834.0, y + TEXT_H, &format!("{}{colon} {rest}", word(1)));
        y += 3.0 * TEXT_H;
        let mut pressed = None;
        for (t, lines) in all.iter().zip(&lines) {
            let line = Rect::new(834.0, y, 146.0, TEXT_H * lines.len() as f32);
            let over = self.ui.over(line);
            self.ui.check_mark(Rect::new(834.0, (y + (line.h - 13.0) / 2.0).round(), 13.0, 13.0), own.contains(&t.key), true, over);
            for l in lines {
                self.ui.label(856.0, y, l);
                y += TEXT_H;
            }
            self.ui.tooltip(line, &t.description);
            if self.ui.clicked(line) {
                pressed = Some(t);
            }
        }
        self.ui.unclip();
        let Some(t) = pressed else { return };
        if own.contains(&t.key) {
            own.retain(|k| *k != t.key);
        } else if t.price > rest {
            let text = format!("{} {}", word(2), t.name);
            return self.tell(text);
        } else {
            own.push(t.key.clone());
        }
        if let Some(c) = self.p.characters.iter_mut().find(|o| o.name == c.name) {
            c.treasures = Some(own);
            self.dirty = true;
        }
    }

    // --- what the menu "Personnages" does

    pub(super) fn selected(&self) -> Vec<String> {
        self.p.characters.iter().map(|c| c.name.clone()).filter(|n| *n == self.p.chosen || self.marked.contains(n)).collect()
    }

    pub(super) fn ask_delete(&mut self) {
        let gone = self.selected();
        let text = match &gone[..] {
            [] => return,
            [one] => format!("{}\n{one}", self.t("Supprimer ce personnage ?")),
            _ => format!("{} ({})", self.t("Supprimer les personnages sélectionnés ?"), gone.len()),
        };
        self.confirm(text, About::DeleteCharacters);
    }

    pub(super) fn delete_characters(&mut self) {
        let gone = self.selected();
        let Profile { characters, .. } = &mut self.p;
        let at = characters.iter().position(|c| gone.contains(&c.name)).unwrap_or(0);
        characters.retain(|c| !gone.contains(&c.name));
        let next = characters.get(at.min(characters.len().saturating_sub(1))).map_or(String::new(), |c| c.name.clone());
        self.choose_character(next);
    }

    /// "Sélectionner": the best one at something.
    pub(super) fn choose_best(&mut self, by: usize) {
        let mut best: Option<(f64, String)> = None;
        for c in &self.p.characters {
            let rank = self.progress_of(c).rank(by);
            if best.as_ref().is_none_or(|b| rank > b.0) {
                best = Some((rank, c.name.clone()));
            }
        }
        if let Some((_, name)) = best {
            self.making = false;
            self.choose_character(name);
        }
    }
}
