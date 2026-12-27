//! The menu bar, its menus, and their keys.

use super::ui::{FACE, Font, GREY, INK, PAPER, Ui};
use super::documents::DOCUMENTS;
use super::{About, Menus, setup::TABS};
use crate::menu::characters::SkillTab;
use crate::menu::profile::Tab;
use macroquad::prelude::{Color, KeyCode, Rect};

pub const LANGUAGES: [(&str, &str); 5] = [("FR", "Français"), ("EN", "English"), ("ES", "Español"), ("JA", "日本語"), ("ZH", "中文（简体）")];
const BEST: [&str; 7] = ["Meilleur niveau", "Meilleures compétences", "Meilleur tueur", "Meilleur guerrier (max vie)", "Meilleur archer (max energie)", "Meilleur magicien (max magie)", "Meilleur seigneur (max moral)"];

#[derive(Default)]
pub struct Bar {
    /// The menu open, and its own open one.
    open: Option<usize>,
    sub: Option<usize>,
    pub quit: bool,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Action {
    /// Not there yet, or a menu of its own.
    None,
    Open(Tab),
    Play,
    Quit,
    RenameSave,
    DeleteSave,
    NewCharacter,
    LoadCharacter,
    Customise,
    Delete,
    SelectAll,
    Best(usize),
    AllSkills,
    Sort(&'static str),
    Show(&'static str),
    Music,
    Language(&'static str),
    Note,
    Import,
    Export,
    Document(&'static str),
    Races,
    Parameters,
    About,
}

enum Item {
    Line,
    Do { text: String, keys: &'static str, action: Action, enabled: bool, on: bool },
    Menu(String, Vec<Item>),
}

fn item(text: String, keys: &'static str, action: Action) -> Item {
    Item::Do { text, keys, action, enabled: action != Action::None, on: false }
}

impl Item {
    fn enabled(mut self, yes: bool) -> Item {
        if let Item::Do { enabled, .. } = &mut self {
            *enabled &= yes;
        }
        self
    }

    fn on(mut self, yes: bool) -> Item {
        if let Item::Do { on, .. } = &mut self {
            *on = yes;
        }
        self
    }

    fn height(&self) -> f32 {
        if matches!(self, Item::Line) { 7.0 } else { 22.0 }
    }

    fn caption(&self) -> String {
        match self {
            Item::Line => String::new(),
            Item::Do { text, keys, .. } if keys.is_empty() => text.clone(),
            Item::Do { text, keys, .. } => format!("{text} ({keys})"),
            Item::Menu(text, _) => text.clone(),
        }
    }
}

/// The size of a menu.
fn size(u: &Ui, items: &[Item]) -> (f32, f32) {
    let widest = items.iter().map(|i| u.width(&i.caption(), Font::Large)).fold(0.0, f32::max);
    ((widest + 50.0).max(196.0), items.iter().map(Item::height).sum::<f32>() + 6.0)
}

impl Menus {
    fn bar_items(&self) -> Vec<(String, Vec<Item>)> {
        use Action::*;
        let t = |s: &str| self.t(s);
        let own = self.chosen().is_some();
        let playable = self.chosen().is_some_and(|c| self.available(c));
        let saved = self.p.setup.tab == Tab::Saved && self.has_save;
        let keys = |tab| match tab {
            Tab::Campaign => "",
            Tab::World => "Ctrl+P",
            Tab::Battle => "Ctrl+B",
            Tab::Scenario => "Ctrl+S",
            Tab::Saved => "Ctrl+G",
            Tab::Multi => "Ctrl+J",
        };
        let mut game: Vec<Item> = TABS.iter().map(|&(tab, name)| item(t(name), keys(tab), Open(tab)).on(tab == self.p.setup.tab)).collect();
        game.extend([Item::Line, item(t("Commencer"), "F5", Play).enabled(self.can_play()), item(t("Quitter"), "Ctrl+Q", Quit)]);
        let mut best = vec![item(t("Tous"), "Ctrl+A", SelectAll), Item::Line];
        best.extend(BEST.iter().enumerate().map(|(i, s)| item(t(s), if i == 0 { "Ctrl+I" } else { "" }, Best(i))));
        let s = &self.p.skills;
        let skills = vec![
            item(t("Afficher toutes"), "", AllSkills).on(s.all),
            Item::Line,
            item(t("Aucun tri"), "", Sort("none")).on(s.sort == "none"),
            item(t("Tri par nom"), "", Sort("name")).on(s.sort == "name"),
            item(t("Tri par score"), "", Sort("score")).on(s.sort == "score"),
            Item::Line,
            item(t("Score"), "", Show("score")).on(s.show == "score"),
            item(t("Niveau"), "", Show("level")).on(s.show == "level"),
            item(t("Expérience"), "", Show("xp")).on(s.show == "xp"),
        ];
        let document = |k: usize| item(t(DOCUMENTS[k].1), DOCUMENTS[k].2, Document(DOCUMENTS[k].0));
        let mut documents: Vec<Item> = (0..7).map(document).collect();
        documents.insert(4, item(t("Races"), "F6", Races));
        documents.insert(6, Item::Line);
        vec![
            (t("Partie"), game),
            (t("Mondes"), vec![
                item(t("Renommer"), "", RenameSave).enabled(saved),
                item(t("Commentaires"), "", Note).enabled(self.noted().is_some()),
                Item::Line,
                item(t("Supprimer"), "", DeleteSave).enabled(saved),
            ]),
            (t("Personnages"), vec![
                item(t("Nouveau"), "Ctrl+N", NewCharacter),
                item(t("Charger"), "", LoadCharacter),
                Item::Line,
                item(t("Importer"), "", Import),
                item(t("Exporter"), "", Export).enabled(playable || !self.marked.is_empty()),
                item(t("Fiche du personnage"), "", Document("character")).enabled(playable),
                Item::Line,
                item(t("Personnaliser"), "", Customise).enabled(playable),
                Item::Line,
                Item::Menu(t("Sélectionner"), best),
                Item::Menu(t("Compétences"), skills),
                Item::Line,
                item(t("Supprimer"), "Maj+Suppr", Delete).enabled(own || !self.marked.is_empty()),
            ]),
            (t("Documents"), documents),
            (t("Options"), vec![item(t("Paramètres"), "Ctrl+O", Parameters), item(t("Musique"), "Ctrl+M", Music).on(self.p.sound.music)]),
            (t("Langue"), LANGUAGES.iter().map(|&(l, name)| item(name.to_owned(), "", Language(l)).on(l == self.p.language)).collect()),
            ("?".to_owned(), vec![document(7), document(8), Item::Line, item(t("A propos"), "", About)]),
        ]
    }

    pub(super) fn menu_bar(&mut self) {
        let menus = self.bar_items();
        let mut action = Action::None;
        let u = &mut self.ui;
        u.fill(Rect::new(1.0, 0.0, 1010.0, 23.0), FACE);
        u.fill(Rect::new(1.0, 22.0, 1010.0, 1.0), Color::from_rgba(0xA0, 0xA0, 0xA0, 255));
        let mut x = 1.0;
        let was = self.bar.open;
        let mut inside = false;
        for (k, (name, items)) in menus.iter().enumerate() {
            let r = Rect::new(x, 0.0, (u.width(name, Font::Large) + 18.0).ceil(), 22.0);
            x += r.w;
            let over = u.over(r);
            inside |= over;
            if over && u.pressed {
                self.bar.open = if was == Some(k) { None } else { Some(k) };
                self.bar.sub = None;
            } else if over && was.is_some() && was != Some(k) {
                self.bar.open = Some(k);
                self.bar.sub = None;
            }
            if over || self.bar.open == Some(k) {
                u.fill(r, u.hover_colour());
            }
            u.text(r.x + 9.0, 4.0, name, INK, Font::Large);
            if self.bar.open == Some(k) {
                let (w, h) = size(u, items);
                let (over, picked) = drop(u, Rect::new(r.x, 22.0, w, h), items, &mut self.bar.sub, 0);
                inside |= over;
                action = picked;
            }
        }
        if action != Action::None || (u.pressed && !inside) || u.key(KeyCode::Escape) {
            self.bar.open = None;
            self.bar.sub = None;
        }
        self.act(action);
    }

    /// The keys of the menus.
    pub(super) fn shortcuts(&mut self) {
        let busy = self.sheet.is_some() || self.dialog.is_some() || self.note.is_some() || self.parameters.is_some() || self.picker.is_some() || self.room_rules_open();
        if busy || self.ui.listing() {
            return;
        }
        if self.document_keys() {
            self.bar.open = None;
            return;
        }
        if self.document.is_some() {
            return;
        }
        let typing = self.ui.typing();
        let action = match self.ui.letter() {
            Some('p') => Action::Open(Tab::World),
            Some('b') => Action::Open(Tab::Battle),
            Some('s') => Action::Open(Tab::Scenario),
            Some('g') => Action::Open(Tab::Saved),
            Some('j') => Action::Open(Tab::Multi),
            Some('n') => Action::NewCharacter,
            Some('a') if !typing => Action::SelectAll,
            Some('i') => Action::Best(0),
            Some('m') => Action::Music,
            Some('o') => Action::Parameters,
            Some('q') => Action::Quit,
            _ if self.ui.key(KeyCode::F5) && self.can_play() => Action::Play,
            _ if self.ui.shift && !typing && self.ui.key(KeyCode::Delete) => Action::Delete,
            _ => return,
        };
        self.bar.open = None;
        self.act(action);
    }

    fn act(&mut self, action: Action) {
        match action {
            Action::None => {}
            Action::Open(tab) => self.open_tab(tab),
            Action::Play => self.begin(),
            Action::Quit => self.bar.quit = true,
            Action::RenameSave => {
                let (title, text) = (self.t("Renommer"), self.t("Entrez le nouveau nom du monde :"));
                let (name, cancel) = (self.save_name(), self.t("Annuler"));
                self.ask(title, text, vec!["OK".into(), cancel], Some(name), About::RenameSave);
            }
            Action::DeleteSave => {
                let text = format!("{} {} ?", self.t("Etes-vous sûr de vouloir effacer"), self.save_name());
                self.confirm(text, About::DeleteSave);
            }
            Action::NewCharacter => self.making = true,
            Action::LoadCharacter => self.making = false,
            Action::Customise => self.open_sheet(),
            Action::Delete => self.ask_delete(),
            Action::SelectAll => {
                self.making = false;
                self.marked = self.p.characters.iter().map(|c| c.name.clone()).collect();
            }
            Action::Best(by) => self.choose_best(by),
            Action::AllSkills | Action::Sort(_) | Action::Show(_) => {
                let s = &mut self.p.skills;
                match action {
                    Action::Sort(v) => s.sort = v.into(),
                    Action::Show(v) => s.show = v.into(),
                    _ => s.all = !s.all,
                }
                self.making = false;
                self.skill_tab = SkillTab::Skills;
                self.dirty = true;
            }
            Action::Music => {
                self.p.sound.music = !self.p.sound.music;
                self.dirty = true;
            }
            Action::Language(l) => self.set_language(l),
            Action::Note => self.open_note(),
            Action::Import => self.pick_import(),
            Action::Export => self.export_characters(),
            Action::Document(name) => self.open_document(name),
            Action::Races => self.open_races(),
            Action::Parameters => self.open_parameters(),
            Action::About => {
                let text = "Vendetta : jeu de rôle, de construction et de combat du début des années 2000.\n\nJeu original : Sylvain Harlaut\nAdaptation en Rust : Quentin Santos (github.com/qsantos/vendetta)\nCette version : github.com/Rezerem/vendetta";
                self.tell(text.to_owned());
            }
        }
    }
}

/// An open menu: whether the mouse is over it, and what was picked.
fn drop(u: &mut Ui, r: Rect, items: &[Item], sub: &mut Option<usize>, depth: u8) -> (bool, Action) {
    u.fill(Rect::new(r.x + 3.0, r.y + 3.0, r.w, r.h), Color::new(0.0, 0.0, 0.0, 0.3));
    u.fill(r, FACE);
    let edge = Color::from_rgba(0xA0, 0xA0, 0xA0, 255);
    u.border(r, edge, edge);
    u.block(r);
    let mut inside = r.contains(u.mouse);
    let mut action = Action::None;
    let mut y = r.y + 3.0;
    let mut open = None;
    for (k, i) in items.iter().enumerate() {
        let line = Rect::new(r.x + 3.0, y, r.w - 6.0, i.height());
        y += line.h;
        let over = u.over(line);
        let (enabled, on) = match i {
            Item::Line => {
                u.fill(Rect::new(line.x, line.y + 3.0, line.w, 1.0), Color::from_rgba(0xC0, 0xC0, 0xC0, 255));
                continue;
            }
            Item::Do { enabled, on, .. } => (*enabled, *on),
            Item::Menu(..) => (true, false),
        };
        if depth == 0 && over {
            *sub = matches!(i, Item::Menu(..)).then_some(k);
        }
        let lit = enabled && (over || (depth == 0 && *sub == Some(k)));
        if lit {
            u.fill(line, super::ui::BLUE);
        }
        let c = if lit { PAPER } else if enabled { INK } else { GREY };
        u.text(line.x + 22.0, line.y + 4.0, &i.caption(), c, Font::Large);
        if on {
            macroquad::prelude::draw_circle(line.x + 12.0, line.y + 11.0, 2.5, c);
        }
        match i {
            Item::Menu(_, items) => {
                u.triangle(Rect::new(line.right() - 16.0, line.y, 10.0, line.h), 3, 3.5, c);
                if *sub == Some(k) {
                    open = Some((line, items));
                }
            }
            Item::Do { action: a, .. } if enabled && over && u.pressed => action = *a,
            _ => {}
        }
    }
    if let Some((line, items)) = open {
        let (w, h) = size(u, items);
        let (over, picked) = drop(u, Rect::new(line.right(), line.y - 3.0, w, h), items, &mut None, depth + 1);
        inside |= over;
        if picked != Action::None {
            action = picked;
        }
    }
    (inside, action)
}
