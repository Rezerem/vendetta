//! The left side: a tab per way to play, and the options of the game they start.

use super::profile::{Character, Record, Tab};
use super::ui::{self, Entry, FACE, Font, GREY, INK, NOTE, PAPER, RED, id};
use super::{Menus, encoded, plain};
use crate::menu::profile::Army;
use macroquad::prelude::*;

pub const TABS: [(Tab, &str); 6] = [
    (Tab::Campaign, "Campagne"),
    (Tab::World, "Monde personnalisé"),
    (Tab::Battle, "Champ de bataille"),
    (Tab::Scenario, "Charger scénario"),
    (Tab::Saved, "Charger partie"),
    (Tab::Multi, "Multijoueur"),
];
/// What a step of a slider changes, for the map's sides.
const SIDES: (i64, i64) = (64, 1024);

/// A list's items, all of them there to pick.
fn items(names: &[String]) -> Vec<(String, bool)> {
    names.iter().map(|n| (n.clone(), false)).collect()
}

/// The window of what the player says of a world: a scenario by its path, or the saved game.
pub struct Note {
    path: String,
    title: String,
    text: String,
}

impl Menus {
    pub(super) fn left(&mut self) {
        self.ui.page(Rect::new(4.0, 51.0, 693.0, 648.0));
        let names: Vec<String> = TABS.iter().map(|(_, n)| self.t(n)).collect();
        let tab = self.p.setup.tab;
        let chosen = TABS.iter().position(|(t, _)| *t == tab).unwrap_or(1);
        if let Some(k) = self.tabs(4.0, 693.0, 26.0, &names, chosen) {
            self.open_tab(TABS[k].0);
        }
        match tab {
            Tab::Campaign => self.campaign_page(),
            Tab::World | Tab::Battle => self.world_page(tab == Tab::Battle),
            Tab::Scenario => self.scenario_page(),
            Tab::Saved => self.saved_page(),
            Tab::Multi => self.multi_page(),
        }
    }

    /// A row of tabs `w` wide, each as wide as its name asks; the one picked.
    pub(super) fn tabs(&mut self, x: f32, w: f32, y: f32, names: &[String], chosen: usize) -> Option<usize> {
        let widths: Vec<f32> = names.iter().map(|n| self.ui.width(n, Font::Normal) + 8.0).collect();
        let more = (w - widths.iter().sum::<f32>()) / names.len() as f32;
        let mut at = x;
        let mut picked = None;
        for (k, (name, own)) in names.iter().zip(&widths).enumerate() {
            let next = at + own + more;
            if self.ui.tab(Rect::new(at.round(), y, next.round() - at.round(), 26.0), name, k == chosen) {
                picked = Some(k);
            }
            at = next;
        }
        picked
    }

    pub(super) fn open_tab(&mut self, tab: Tab) {
        self.p.setup.tab = tab;
        if matches!(tab, Tab::World | Tab::Battle | Tab::Scenario | Tab::Saved) {
            self.p.setup.game = tab;
        }
        self.dirty = true;
    }

    // --- "Monde personnalisé" and "Champ de bataille"

    fn world_page(&mut self, battle: bool) {
        let lang = self.p.language.clone();
        let t = |m: &Menus, s: &str| m.t(s);
        let title = t(self, "Monde");
        self.ui.frame(Rect::new(12.0, 62.0, 677.0, 174.0), &title);
        self.ui.frame(Rect::new(21.0, 79.0, 404.0, 148.0), "");
        let (map, load, make) = (t(self, "Carte"), t(self, "Charger"), t(self, "Générer"));
        let u = &mut self.ui;
        let x1 = 37.0 + u.width(&map, Font::Normal);
        let x2 = x1 + 17.0 + u.width(&load, Font::Normal) + 13.0;
        u.fill(Rect::new(30.0, 84.0, x2 + 19.0 + u.width(&make, Font::Normal) - 30.0, 4.0), FACE);
        u.label(33.0, 79.0, &map);
        let loads = self.p.setup.load && !battle;
        if u.radio(x1, 79.0, loads, &load, !battle) {
            self.p.setup.load = true;
            self.dirty = true;
        }
        if u.radio(x2, 79.0, !loads, &make, true) && !battle {
            self.p.setup.load = false;
            self.dirty = true;
        }
        if loads {
            self.map_choice(&lang);
        } else {
            self.land_choice(&lang);
        }
        self.rules_choice(&lang, battle);
        if battle {
            self.armies(&lang);
        } else {
            self.peoples(&lang, loads);
        }
    }

    /// A drop-down list of the original's, by the name of the list.
    fn choice(&mut self, name: &str, r: Rect, options: &[(String, bool)], mut value: usize, enabled: bool) -> Option<usize> {
        let changed = self.ui.select(id(name, 0), r, options, &mut value, enabled);
        self.dirty |= changed;
        changed.then_some(value)
    }

    fn land_choice(&mut self, lang: &str) {
        let labels = ["Taille :", "Relief :", "Ressources :", "Largeur :", "Hauteur :"].map(|s| self.t(s));
        // (each language's columns are as wide as its words)
        let (a, b) = (
            labels[..3].iter().map(|l| self.ui.width(l, Font::Normal)).fold(0.0, f32::max),
            labels[3..].iter().map(|l| self.ui.width(l, Font::Normal)).fold(0.0, f32::max),
        );
        let room = 386.0 - a - b - 40.0 - 24.0;
        let (list_w, slider_w) = ((room / 2.1).floor(), (room * 1.1 / 2.1).floor());
        let (x1, x2) = ((36.0 + a).round(), (36.0 + a + list_w + 6.0).round());
        let x3 = (x2 + b + 6.0).round();
        for (k, l) in labels.iter().enumerate() {
            let (x, row) = if k < 3 { (30.0, k) } else { (x2, k - 3) };
            self.ui.label(x, 100.0 + 30.0 * row as f32, l);
        }
        let list = |k: usize| Rect::new(x1, 96.0 + 30.0 * k as f32, list_w, 21.0);
        let sizes = items(self.data.names_of(lang, "sizes"));
        if let Some(v) = self.choice("preset", list(0), &sizes, self.p.setup.preset, true) {
            self.p.setup.preset = v;
            self.apply_preset(true);
        }
        let mut worlds = items(self.data.names_of(lang, "worlds"));
        worlds.push((self.t("Aléatoire"), false));
        if let Some(v) = self.choice("world", list(1), &worlds, self.p.setup.world, true) {
            self.p.setup.world = v;
        }
        let abundances = items(self.data.names_of(lang, "abundances"));
        if let Some(v) = self.choice("abundance", list(2), &abundances, self.p.setup.abundance, true) {
            self.p.setup.abundance = v;
            self.apply_preset(false);
        }
        let s = &mut self.p.setup;
        let ranges = [(SIDES, (16, 1024), 16), (SIDES, (16, 1024), 16), ((0, 4000), (0, 20000), 10)];
        for (k, (v, ((from, to), all, by))) in [&mut s.width, &mut s.height, &mut s.nodes].into_iter().zip(ranges).enumerate() {
            let y = 96.0 + 30.0 * k as f32;
            self.dirty |= self.ui.slider(id("land", k), Rect::new(x3, y + 1.5, slider_w, 18.0), v, (from, to, by), true);
            self.dirty |= self.ui.number(id("land-n", k), Rect::new(376.0, y, 40.0, 21.0), v, all, true);
        }
    }

    /// The choice of a size sets the map's, its resources and how many peoples; that of an
    /// abundance only the resources (`ComboTaille_Click`).
    fn apply_preset(&mut self, all: bool) {
        let (s, m) = (&mut self.p.setup, &self.data.menu);
        let Some(&[w, h, nodes, fiefs]) = m.sizes.get(s.preset) else { return };
        if all {
            (s.width, s.height, s.fiefs) = (w, h, fiefs);
        }
        s.nodes = (nodes as f64 * m.abundances.get(s.abundance).unwrap_or(&1.0)).round() as i64;
        self.dirty = true;
    }

    fn map_choice(&mut self, lang: &str) {
        let list: Vec<Entry> = self.data.menu.maps.iter().map(|m| Entry { text: &m.name, selected: m.name == self.p.setup.map, grey: false }).collect();
        let picked = self.ui.list(id("maps", 0), Rect::new(30.0, 96.0, 116.0, 118.0), &list, 1);
        if let Some((k, _)) = picked {
            self.p.setup.map = self.data.menu.maps[k].name.clone();
            self.ui.to_top(id("map-text", 0));
            self.dirty = true;
        }
        let Some(map) = self.data.menu.maps.iter().find(|m| m.name == self.p.setup.map) else { return };
        let (preview, text) = (map.preview.clone(), super::data::of(&map.description, lang).cloned().unwrap_or_default());
        let r = Rect::new(152.0, 96.0, 118.0, 118.0);
        self.ui.fill(r, INK);
        self.picture(r, &preview, true);
        self.ui.text_box(id("map-text", 0), Rect::new(276.0, 96.0, 140.0, 118.0), &text, NOTE);
    }

    fn rules_choice(&mut self, lang: &str, battle: bool) {
        let s = &self.p.setup;
        let rows = [
            ("Ressources de départ :", "stocks", s.stock),
            ("Epoque de départ :", "epochs", s.epoch),
            ("Changement d'époque :", "epochSpeeds", s.epoch_speed),
            ("Résurrections au château :", "resurrections", s.resurrections),
            ("Vitesse de résurrection :", "speeds", s.resurrection),
            ("Difficulté :", "difficulties", s.difficulty),
        ];
        for (k, (label, list, value)) in rows.into_iter().enumerate() {
            let y = 86.0 + 24.0 * k as f32;
            // (an army has no castle to keep them)
            let enabled = !(battle && k == 0);
            let label = self.t(label);
            self.ui.text(435.0, y + 4.0, &label, if enabled { INK } else { GREY }, Font::Normal);
            let options = items(self.data.names_of(lang, list));
            if let Some(v) = self.choice(list, Rect::new(572.0, y, 108.0, 21.0), &options, value, enabled) {
                let s = &mut self.p.setup;
                *[&mut s.stock, &mut s.epoch, &mut s.epoch_speed, &mut s.resurrections, &mut s.resurrection, &mut s.difficulty][k] = v;
            }
        }
    }

    /// The peoples to choose from: by chance is 0, and last.
    fn people_items(&self, lang: &str) -> Vec<(String, bool)> {
        let mut all = items(self.data.names_of(lang, "peoples"));
        all.push((self.t("Aléatoire"), false));
        all
    }

    /// How many peoples there are: a map has its castles.
    fn fiefs(&self) -> i64 {
        let s = &self.p.setup;
        let map = self.data.menu.maps.iter().find(|m| m.name == s.map).filter(|_| s.load && s.tab == Tab::World);
        map.map_or(s.fiefs, |m| m.castles).clamp(2, super::profile::MAX_PEOPLES as i64)
    }

    fn peoples(&mut self, lang: &str, loads: bool) {
        let title = self.t("Peuples");
        self.ui.frame(Rect::new(12.0, 246.0, 677.0, 445.0), &title);
        let count = self.t("Nombre de peuples :");
        self.ui.label(49.0, 273.0, &count);
        let x = (57.0 + self.ui.width(&count, Font::Normal)).round();
        let mut fiefs = self.fiefs();
        let moved = self.ui.slider(id("fiefs", 0), Rect::new(x, 270.5, 532.0 - x, 18.0), &mut fiefs, (2, 16, 1), !loads);
        if self.ui.number(id("fiefs", 1), Rect::new(540.0, 269.0, 40.0, 21.0), &mut fiefs, (2, 16), !loads) || moved {
            self.p.setup.fiefs = fiefs;
            self.dirty = true;
        }
        let heads = ["N°", "Nombre de villageois :", "Equilibrer les peuples", "Peuple :", "Equipe :"].map(|s| self.t(s));
        let u = &mut self.ui;
        u.label(25.0, 298.0, &heads[0]);
        u.label(47.0, 298.0, &heads[1]);
        self.dirty |= u.checkbox((61.0 + u.width(&heads[1], Font::Normal)).round(), 298.0, &mut self.p.setup.balance, &heads[2], true);
        u.label(521.0, 298.0, &heads[3]);
        u.label(632.0, 298.0, &heads[4]);
        let peoples = self.people_items(lang);
        let teams: Vec<(String, bool)> = (1..=16).map(|k| (k.to_string(), false)).collect();
        for k in 0..fiefs as usize {
            let y = 315.0 + 25.0 * k as f32 - if k > 14 { 0.5 } else { 0.0 };
            let u = &mut self.ui;
            let people = &mut self.p.setup.peoples[k];
            u.centred(Rect::new(21.0, y, 20.0, 21.0), &(k + 1).to_string(), INK, Font::Normal);
            let mut changed = u.slider(id("villagers", k), Rect::new(47.0, y + 1.5, 422.0, 18.0), &mut people.villagers, (1, 250, 1), true);
            changed |= u.number(id("villagers-n", k), Rect::new(475.0, y, 40.0, 21.0), &mut people.villagers, (1, 2000), true);
            let n = people.villagers;
            let last = peoples.len() - 1;
            let mut at = if people.people == 0 { last } else { people.people - 1 };
            if u.select(id("people", k), Rect::new(521.0, y, 105.0, 21.0), &peoples, &mut at, true) {
                people.people = if at == last { 0 } else { at + 1 };
                self.dirty = true;
            }
            // the first people is always the first team (as in the original)
            let mut team = if k == 0 { 0 } else { (people.team.clamp(1, 16) - 1) as usize };
            if u.select(id("team", k), Rect::new(632.0, y, 48.0, 21.0), &teams, &mut team, k > 0) {
                people.team = team as i64 + 1;
                self.dirty = true;
            }
            if changed {
                self.dirty = true;
                if self.p.setup.balance {
                    self.p.setup.peoples.iter_mut().for_each(|p| p.villagers = n);
                }
            }
        }
    }

    fn armies(&mut self, lang: &str) {
        let title = self.t("Armées");
        self.ui.frame(Rect::new(12.0, 246.0, 677.0, 445.0), &title);
        let peoples = self.people_items(lang);
        let mut objects: Vec<(usize, String)> = self.data.menu.objects.iter().map(|o| (o.index, super::data::of(&o.name, lang).cloned().unwrap_or_default())).collect();
        objects.sort_by_cached_key(|(_, name)| plain(name));
        let labels = ["Peuple :", "Nombre de soldats :", "Equipement :"].map(|s| self.t(s));
        for (k, title) in ["Armée alliée", "Armée adverse"].into_iter().enumerate() {
            let x = 21.0 + 335.0 * k as f32;
            let title = self.t(title);
            let u = &mut self.ui;
            let Army { soldiers, people, armed, objects: own } = &mut self.p.setup.armies[k];
            u.frame(Rect::new(x, 263.0, 324.0, 419.0), &title);
            u.label(x + 9.0, 284.0, &labels[0]);
            let last = peoples.len() - 1;
            let mut at = if *people == 0 { last } else { *people - 1 };
            if u.select(id("army", k), Rect::new(x + 205.0, 280.0, 110.0, 21.0), &peoples, &mut at, true) {
                *people = if at == last { 0 } else { at + 1 };
                self.dirty = true;
            }
            u.label(x + 9.0, 307.0, &labels[1]);
            self.dirty |= u.slider(id("soldiers", k), Rect::new(x + 9.0, 326.0, 260.0, 18.0), soldiers, (1, 300, 1), true);
            self.dirty |= u.number(id("soldiers-n", k), Rect::new(x + 275.0, 326.0, 40.0, 21.0), soldiers, (1, 1000), true);
            self.dirty |= u.checkbox(x + 9.0, 353.0, armed, &labels[2], true);
            // the objects each soldier has
            let r = Rect::new(x + 9.0, 372.0, 306.0, 300.0);
            u.sunken(r, PAPER);
            let inner = Rect::new(r.x + 1.0, r.y + 1.0, r.w - 2.0, r.h - 2.0);
            let from = u.scroll(id("objects", k), inner, objects.len() as f32 * 15.0 + 4.0);
            u.clip(Rect::new(inner.x, inner.y, inner.w - 14.0, inner.h));
            for (n, (index, name)) in objects.iter().enumerate() {
                let y = inner.y + 2.0 + 15.0 * n as f32 - from;
                if y < inner.y - 15.0 || y > inner.bottom() {
                    continue;
                }
                let mut on = own.contains(index);
                if u.checkbox(x + 12.0, y, &mut on, name, *armed) {
                    own.retain(|o| o != index);
                    if on {
                        own.push(*index);
                    }
                    self.dirty = true;
                }
            }
            u.unclip();
        }
    }

    // --- the other tabs: a list, and what it says

    fn check_choice(&mut self, name: &str, y: f32, names: &[&str], chosen: usize, text: &str) -> Option<usize> {
        let list: Vec<Entry> = names.iter().enumerate().map(|(k, n)| Entry { text: n, selected: k == chosen, grey: false }).collect();
        let picked = self.ui.list(id(name, 0), Rect::new(21.0, y, 240.0, 170.0), &list, 1).map(|p| p.0);
        if picked.is_some_and(|k| k != chosen) {
            self.ui.to_top(id(name, 1));
        }
        self.ui.text_box(id(name, 1), Rect::new(269.0, y, 411.0, 170.0), text, NOTE);
        picked
    }

    fn campaign_page(&mut self) {
        let lang = self.p.language.clone();
        let all: Vec<(String, String, Vec<(String, String)>)> = self
            .data
            .campaigns(&lang)
            .iter()
            .map(|c| (c.name.clone(), c.description.clone(), c.missions.iter().map(|m| (m.name.clone(), m.description.clone())).collect()))
            .collect();
        let (mut c, mut m) = self.campaign;
        c = c.min(all.len().saturating_sub(1));
        let (first, second) = (self.t("Sélectionnez une campagne"), self.t("Sélectionnez un scénario"));
        self.ui.frame(Rect::new(12.0, 62.0, 677.0, 196.0), &first);
        self.ui.frame(Rect::new(12.0, 268.0, 677.0, 196.0), &second);
        let names: Vec<&str> = all.iter().map(|c| c.0.as_str()).collect();
        if let Some(k) = self.check_choice("campaigns", 79.0, &names, c, all.get(c).map_or("", |c| &c.1)) {
            (c, m) = (k, if k == c { m } else { 0 });
        }
        let missions = all.get(c).map_or(&[][..], |c| &c.2);
        let names: Vec<&str> = missions.iter().map(|m| m.0.as_str()).collect();
        if let Some(k) = self.check_choice("missions", 285.0, &names, m, missions.get(m).map_or("", |m| &m.1)) {
            m = k;
        }
        self.campaign = (c, m);
        let note = self.t("Les campagnes ne se jouent pas encore : leurs missions suivent un script que le jeu ne lit pas.");
        self.ui.text(12.0, 474.0, &note, RED, Font::Normal);
    }

    /// The scenario chosen: another language has its own files.
    pub(super) fn check_scenario(&mut self) {
        let all = self.data.scenarios(&self.p.language);
        if !all.iter().any(|s| s.path == self.p.setup.scenario) {
            self.p.setup.scenario = all.first().map_or(String::new(), |s| s.path.clone());
        }
    }

    fn scenario_page(&mut self) {
        self.check_scenario();
        let title = self.t("Sélectionner une partie");
        self.ui.frame(Rect::new(12.0, 62.0, 677.0, 629.0), &title);
        let all: Vec<(String, String, String)> = self.data.scenarios(&self.p.language).iter().map(|s| (s.name.clone(), s.path.clone(), s.description.clone())).collect();
        let chosen = all.iter().position(|s| s.1 == self.p.setup.scenario).unwrap_or(0);
        let text = match all.get(chosen) {
            Some(s) if !self.p.notes.get(&s.1).unwrap_or(&s.2).is_empty() => self.p.notes.get(&s.1).unwrap_or(&s.2).clone(),
            Some(_) => self.t("Aucune description."),
            None => self.t("Aucun scénario : leurs fichiers .snr manquent."),
        };
        let names: Vec<&str> = all.iter().map(|s| s.0.as_str()).collect();
        if let Some(k) = self.check_choice("scenarios", 79.0, &names, chosen, &text) {
            self.p.setup.scenario = all[k].1.clone();
            self.dirty = true;
        }
    }

    pub(super) fn save_name(&self) -> String {
        if self.p.save_name.is_empty() { self.t("Partie en cours") } else { self.p.save_name.clone() }
    }

    fn saved_page(&mut self) {
        let title = self.t("Sélectionner une partie");
        self.ui.frame(Rect::new(12.0, 62.0, 677.0, 629.0), &title);
        let text = if self.has_save { self.saved_text() } else { self.t("Aucune partie sauvegardée.") };
        let name = self.save_name();
        self.check_choice("saves", 79.0, if self.has_save { std::slice::from_ref(&name) } else { &[] }.iter().map(String::as_str).collect::<Vec<_>>().as_slice(), 0, &text);
    }

    /// What the saved game is, from its options.
    fn saved_text(&self) -> String {
        let last = &self.p.last;
        let of = |k: &str| last.split('&').find_map(|o| o.strip_prefix(k)?.strip_prefix('=')).map(crate::options::percent_decode).filter(|v| !v.is_empty());
        let (scenario, map) = (of("scenario"), of("map"));
        let mode = if scenario.is_some() { "Charger scénario" } else if of("mode").is_some() { "Champ de bataille" } else { "Monde personnalisé" };
        let mut lines = vec![self.t(mode)];
        if let Some(s) = scenario {
            lines.push(s.rsplit('/').next().unwrap_or_default().trim_end_matches(".snr").to_owned());
        } else {
            lines.extend(map);
        }
        if let Some(r) = self.p.records.get("solo").filter(|r| !r.character.is_empty()) {
            let second = self.p.records.get("solo/2").map_or(String::new(), |r| format!(", {}", r.character));
            lines.push(format!("{} : {}{second}", self.t("Personnage"), r.character));
        }
        if !self.p.save_note.is_empty() {
            lines.extend([String::new(), self.p.save_note.clone()]);
        }
        lines.join("\n")
    }

    /// What "Commentaires" is about: the saved game, or the scenario (its path).
    pub(super) fn noted(&self) -> Option<String> {
        match self.p.setup.tab {
            Tab::Saved if self.has_save => Some(String::new()),
            Tab::Scenario => Some(self.p.setup.scenario.clone()).filter(|s| !s.is_empty()),
            _ => None,
        }
    }

    pub(super) fn open_note(&mut self) {
        let Some(path) = self.noted() else { return };
        let (title, text) = if path.is_empty() {
            (self.save_name(), self.p.save_note.clone())
        } else {
            let Some(s) = self.data.scenarios(&self.p.language).iter().find(|s| s.path == path) else { return };
            (s.name.clone(), self.p.notes.get(&path).unwrap_or(&s.description).clone())
        };
        self.ui.focus = id("note", 0);
        self.note = Some(Note { path, title, text });
    }

    pub(super) fn show_note(&mut self) {
        let Some(mut n) = self.note.take() else { return };
        let cancel = self.t("Annuler");
        let u = &mut self.ui;
        u.veil(0.45);
        let r = Rect::new(((u.size.0 - 420.0) / 2.0).floor(), ((u.size.1 - 310.0) / 2.0).floor(), 420.0, 310.0);
        u.window(r, &n.title, false);
        u.text_area(id("note", 0), Rect::new(r.x + 15.0, r.y + 33.0, 390.0, 224.0), &mut n.text, 5000);
        let w = u.width(&cancel, Font::Normal) + 28.0;
        let x = (r.x + (420.0 - 48.0 - 12.0 - w) / 2.0).floor();
        let ok = u.button(Rect::new(x, r.bottom() - 40.0, 48.0, 27.0), "OK", true);
        let cancel = u.button(Rect::new(x + 60.0, r.bottom() - 40.0, w, 27.0), &cancel, true) || u.key(KeyCode::Escape);
        if ok {
            let text = n.text.trim().to_owned();
            if n.path.is_empty() {
                self.p.save_note = text;
            } else {
                self.p.notes.insert(n.path, text);
            }
            self.dirty = true;
        } else if !cancel {
            self.note = Some(n);
        }
    }

    // --- playing

    pub(super) fn can_play(&self) -> bool {
        match self.game_tab() {
            Tab::World | Tab::Battle => true,
            Tab::Scenario => !self.p.setup.scenario.is_empty(),
            Tab::Saved => self.has_save,
            Tab::Campaign | Tab::Multi => false,
        }
    }

    /// "Jouer".
    pub(super) fn begin(&mut self) {
        if !self.can_play() {
            return;
        }
        // (as the original, which goes to the last way to play)
        self.open_tab(self.game_tab());
        self.leave_room();
        self.hear();
        if self.p.setup.tab == Tab::Saved {
            // (two rules hold for a saved game too)
            let kept = self.p.last.split('&').filter(|o| !o.starts_with("summons=") && !o.starts_with("recharge=")).map(str::to_owned);
            self.start = Some(kept.chain(self.p.setup.saved_rules()).collect::<Vec<_>>().join("&"));
            return;
        }
        let chosen = self.chosen().cloned();
        if let Some(c) = &chosen
            && !self.available(c)
        {
            let text = format!("{} {}", self.t("Ce personnage vient d'un mod désactivé (Options > Mods) :"), super::characters::mod_names(&c.mods));
            return self.tell(text);
        }
        let second = self.second();
        let mut options = self.options();
        if let Some(c) = &chosen {
            // each plays in the first people of its team
            let s = &self.p.setup;
            let place = |c: &Character| {
                let place = match s.tab {
                    Tab::World => s.peoples[..self.fiefs() as usize].iter().enumerate().position(|(k, p)| (if k == 0 { 1 } else { p.team }) == c.team.max(1)),
                    Tab::Battle => (c.team == 2).then_some(1),
                    _ => None,
                };
                place.unwrap_or(0) + 1
            };
            let all: Vec<&Character> = [c].into_iter().chain(&second).collect();
            let each = |f: &dyn Fn(&Character) -> String| all.iter().map(|c| f(c)).collect::<Vec<_>>().join("+");
            if second.is_some() || place(c) > 1 {
                options.push(format!("players={}", each(&|c| place(c).to_string())));
            }
            if second.is_some() {
                options.push(format!("screens={}", if self.p.duo.apart { "2" } else { "joined" }));
            }
            options.push(format!("names={}", each(&|c| encoded(&c.name))));
            options.push(format!("characters={}", each(&|c| encoded(&c.as_option()))));
        }
        self.p.last = options.join("&");
        self.p.save_name.clear();
        self.p.save_note.clear();
        self.p.records.insert("solo".into(), Record { character: chosen.map_or(String::new(), |c| c.name), last: None });
        self.p.records.remove("solo/2");
        if let Some(c) = second {
            self.p.records.insert("solo/2".into(), Record { character: c.name, last: None });
        }
        self.dirty = true;
        self.start = Some(format!("{}&new", self.p.last));
    }

    /// The options of the game set up in the tab (see `options.rs`).
    fn options(&self) -> Vec<String> {
        let (s, m) = (&self.p.setup, &self.data.menu);
        let mut out = Vec::new();
        if s.tab == Tab::Scenario {
            out.push(format!("scenario={}", encoded(&s.scenario)));
            out.extend(s.rules());
            return out;
        }
        let battle = s.tab == Tab::Battle;
        let joined = |v: Vec<String>| v.join("+");
        if battle {
            out.push("mode=battle".into());
        }
        if s.load && !battle {
            out.push(format!("map={}", encoded(&s.map)));
        } else {
            let size = if s.width == s.height { s.width.to_string() } else { format!("{}x{}", s.width, s.height) };
            out.extend([format!("size={size}"), format!("nodes={}", s.nodes)]);
            if s.world < self.data.names_of("FR", "worlds").len() {
                out.push(format!("world={}", s.world + 1));
            }
        }
        if battle {
            out.push(format!("citizens={}", joined(s.armies.iter().map(|a| a.soldiers.to_string()).collect())));
            out.push(format!("peoples={}", joined(s.armies.iter().map(|a| a.people.to_string()).collect())));
            let equipment: Vec<String> = s.armies.iter().map(|a| if a.armed { a.objects.iter().map(usize::to_string).collect::<Vec<_>>().join(".") } else { String::new() }).collect();
            if equipment.iter().any(|e| !e.is_empty()) {
                out.push(format!("equipment={}", joined(equipment)));
            }
        } else {
            let sides = &s.peoples[..self.fiefs() as usize];
            out.push(format!("citizens={}", joined(sides.iter().map(|p| p.villagers.to_string()).collect())));
            out.push(format!("peoples={}", joined(sides.iter().map(|p| p.people.to_string()).collect())));
            out.push(format!("teams={}", joined(sides.iter().enumerate().map(|(k, p)| if k == 0 { 1 } else { p.team }.to_string()).collect())));
        }
        // (those that are not the usual ones)
        let mut put = |k: &str, v: f64, usual: f64| {
            if v != usual {
                out.push(format!("{k}={v}"));
            }
        };
        if !battle {
            put("stock", s.stock as f64 + 1.0, 1.0);
        }
        put("epoch", s.epoch as f64 + 1.0, 1.0);
        put("epochspeed", s.epoch_speed as f64 + 1.0, 3.0);
        put("resurrections", m.resurrections.get(s.resurrections).map_or(-1.0, |&n| n as f64), -1.0);
        put("resurrection", m.speeds.get(s.resurrection).copied().unwrap_or(1.0), 1.0);
        let [xp, castles] = m.difficulties.get(s.difficulty).copied().unwrap_or([0.0, 1.0]);
        put("xp", xp, 0.0);
        put("castles", castles, 1.0);
        out.extend(s.rules());
        out
    }

    /// "Partager" is the browser's: only "Jouer" is under the right side.
    pub(super) fn play_button(&mut self) {
        let text = self.t("Jouer");
        let enabled = self.can_play();
        if self.ui.button_in(Rect::new(914.0, 664.0, 92.0, 31.0), &text, enabled, ui::Font::Bold) {
            self.begin();
        }
    }
}
