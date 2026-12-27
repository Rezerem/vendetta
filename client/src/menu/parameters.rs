//! The original's options window (spec/06-pregame.md §6), alone on its background: a tree of
//! pages on the left, the page on the right. Nothing holds before "OK": it changes a copy of
//! the profile.

use super::characters::MODS;
use super::profile::{Profile, Setup, Show};
use super::ui::{FACE, Font, GREY, Id, INK, PAPER, Ui, id};
use super::{Menus, bar::LANGUAGES};
use macroquad::prelude::*;
use std::collections::{HashMap, HashSet};

/// The pages: name, title, the one they are under.
const TREE: [(&str, &str, &str); 14] = [
    ("game", "Jeu", ""),
    ("rules", "Règles", "game"),
    ("mods", "Mods", "game"),
    ("display", "Affichage", "game"),
    ("interface", "Interface", "display"),
    ("messages", "Messages d'informations", "display"),
    ("characters", "Personnages", "display"),
    ("terrain", "Terrain", "display"),
    ("sounds", "Sons", "game"),
    ("maps", "Cartes", "game"),
    ("network", "Réseau", "game"),
    ("advanced", "Avancé", "game"),
    ("saves", "Sauvegardes", ""),
    ("statistics", "Statistiques", ""),
];

/// What can be hidden, in the order of `storage::Show`: its page, its caption, and the one it
/// depends on.
const DISPLAY: [(&str, &str, Option<usize>); 28] = [
    ("interface", "Afficher les infos bulles.", None),
    ("interface", "Afficher les infos bulles sur le terrain.", None),
    ("interface", "Afficher les frames par secondes.", None),
    ("interface", "Afficher les actions.", None),
    ("interface", "Afficher les barres de statut.", None),
    ("interface", "Afficher les boutons d'information.", None),
    ("interface", "Afficher les boutons de déplacement.", None),
    ("interface", "Glisser les boutons de déplacement.", Some(6)),
    ("interface", "Afficher les boutons de construction.", None),
    ("interface", "Glisser les boutons de construction.", Some(8)),
    ("interface", "Afficher l'époque.", None),
    ("interface", "Afficher les informations des fiefs.", None),
    ("interface", "Afficher les effets temporaires.", None),
    ("interface", "Afficher les raccourcis des objets.", None),
    ("messages", "Afficher les messages d'information.", None),
    ("messages", "Afficher un conseil en début de partie.", Some(14)),
    ("messages", "Afficher Vie/Mort.", Some(14)),
    ("messages", "Afficher combats gagnés.", Some(14)),
    ("messages", "Afficher gains/pertes argent.", Some(14)),
    ("messages", "Afficher gains/pertes ressources.", Some(14)),
    ("messages", "Afficher gains/pertes objets.", Some(14)),
    ("messages", "Afficher gains/pertes soldats.", Some(14)),
    ("messages", "Afficher niveaux supérieurs.", Some(14)),
    ("messages", "Afficher nouveau/mort empereur.", Some(14)),
    ("characters", "Afficher les dégâts des combats.", None),
    ("characters", "Afficher les commentaires.", None),
    ("characters", "Afficher votre fantôme.", None),
    ("characters", "Afficher les fantômes alliés. (1)", Some(26)),
];
const COMMENTS: usize = crate::storage::Show::Comments as usize;
const _: () = assert!(DISPLAY.len() == crate::storage::Show::AlliedGhosts as usize + 1);

/// The rules that can be the original's: the option, its value then, its caption, the port's
/// rule and the original's.
pub const RULES: [(&str, &str, &str, [&str; 2]); 8] = [
    ("roads", "ring", "Routes", ["vers les châteaux proches", "en anneau (l'original)"]),
    ("edges", "closed", "Bords de la carte", ["reliés (un tore)", "fermés (l'original)"]),
    ("land", "original", "Paysage", ["naturel", "en taches (l'original)"]),
    ("towns", "scattered", "Villes", ["groupées", "éparses (l'original)"]),
    ("monsters", "wait", "Monstres", ["rôdent vers l'ennemi", "guettent une proie (l'original)"]),
    ("paths", "greedy", "Chemins", ["les plus rapides", "droit devant (l'original)"]),
    ("chase", "direct", "Poursuite", ["au-devant de la cible", "droit sur la cible (l'original)"]),
    ("rebuild", "elsewhere", "Nouvelle maison", ["aussi à la place de l'ancienne", "ailleurs seulement (l'original)"]),
];

pub const SHAPES: [(&str, &str); 7] = [
    ("", "au hasard"),
    ("free", "libre"),
    ("continent", "un continent"),
    ("archipelago", "un archipel"),
    ("lakes", "des lacs"),
    ("highlands", "des hautes terres"),
    ("rivers", "des fleuves"),
];
pub const COAST: (&str, &str) = ("coast", "une côte");

impl Setup {
    /// The original's two rules, as start options: they also hold for a game gone on with.
    pub fn saved_rules(&self) -> Vec<String> {
        let mut out = Vec::new();
        if self.summons != 50 {
            out.push(format!("summons={}", self.summons));
        }
        if !self.recharge {
            out.push("recharge=off".into());
        }
        out
    }

    /// The options window's part of a new game's options.
    pub fn rules(&self) -> Vec<String> {
        let mut out = Vec::new();
        if !self.shape.is_empty() {
            out.push(format!("shape={}", self.shape));
        }
        out.extend(RULES.iter().filter(|r| self.original.iter().any(|o| o == r.0)).map(|r| format!("{}={}", r.0, r.1)));
        if self.speed != 10 {
            out.push(format!("speed={}", self.speed));
        }
        if !self.seed.is_empty() {
            out.push(format!("seed={}", self.seed));
        }
        out.extend(self.saved_rules());
        if !self.mods.is_empty() {
            out.push(format!("mods={}", self.mods.join("+")));
        }
        out.extend([("god", self.god), ("perf", self.perf)].into_iter().filter(|f| f.1).map(|f| f.0.to_owned()));
        out
    }
}

pub struct Parameters {
    draft: Profile,
    page: &'static str,
    folded: HashSet<&'static str>,
    /// The original's tips, once asked for.
    tips: Option<String>,
    /// How high each page was last drawn.
    heights: HashMap<&'static str, f32>,
}

/// Where the next line of a page goes.
struct Pen {
    x: f32,
    y: f32,
    w: f32,
}

impl Pen {
    fn check(&mut self, u: &mut Ui, on: &mut bool, s: &str, enabled: bool, under: bool) -> bool {
        let x = self.x + if under { 18.0 } else { 0.0 };
        let changed = u.checkbox(x, self.y, on, s, enabled);
        self.y += 21.0;
        changed
    }

    fn text(&mut self, u: &mut Ui, s: &str, indent: f32) {
        for l in u.wrap(s, self.w - indent, Font::Normal) {
            u.label(self.x + indent, self.y, &l);
            self.y += 15.4;
        }
        self.y += 8.0;
    }

    /// A caption, and where what it names goes.
    fn pair(&mut self, u: &Ui, s: &str) -> Rect {
        u.label(self.x, self.y + 4.0, s);
        let r = Rect::new(self.x + self.w - 190.0, self.y, 190.0, 21.0);
        self.y += 29.0;
        r
    }

    fn slider(&mut self, u: &mut Ui, id: Id, name: &str, value: &mut i64, range: (i64, i64, i64), enabled: bool, told: impl Fn(i64) -> String) {
        let x = if name.is_empty() {
            self.x
        } else {
            u.text(self.x, self.y + 4.0, name, if enabled { INK } else { GREY }, Font::Normal);
            self.x + u.width(name, Font::Normal) + 6.0
        };
        let end = self.x + self.w;
        u.slider(id, Rect::new(x, self.y + 1.5, end - 48.0 - x, 18.0), value, range, enabled);
        let r = Rect::new(end - 42.0, self.y, 42.0, 20.0);
        u.sunken(r, PAPER);
        let text = told(*value);
        u.text(r.right() - 4.0 - u.width(&text, Font::Normal), r.y + 3.0, &text, INK, Font::Normal);
        self.y += 28.0;
    }

    fn button(&mut self, u: &mut Ui, s: &str) -> bool {
        let r = Rect::new(self.x, self.y, u.width(s, Font::Normal) + 28.0, 28.0);
        self.y += 40.0;
        u.button(r, s, true)
    }
}

const W: f32 = 680.0;
const H: f32 = 510.0;

impl Menus {
    pub(super) fn open_parameters(&mut self) {
        let draft = self.p.clone();
        self.parameters = Some(Parameters { draft, page: "game", folded: HashSet::new(), tips: None, heights: HashMap::new() });
        self.ui.focus = id("options-tree", 0);
    }

    pub(super) fn show_parameters(&mut self) {
        let Some(mut w) = self.parameters.take() else { return };
        // (the texts are the menus')
        let mut u = std::mem::replace(&mut self.ui, Ui::empty());
        let t = |s: &str| self.data.tr(&self.p.language, s).to_owned();
        let all = u.screen();
        u.fill(all, Color::from_rgba(0xAB, 0xAB, 0xAB, 255));
        u.block(all);
        let r = Rect::new(((u.size.0 - W) / 2.0).floor(), ((u.size.1 - H) / 2.0).floor(), W, H);
        u.window(r, "", false);
        // its own title bar
        for i in 0..68 {
            let k = i as f32 / 68.0;
            let c = |a: f32, b: f32| (a + (b - a) * k) / 255.0;
            u.fill(Rect::new(r.x + 1.0 + i as f32 * (W - 2.0) / 68.0, r.y + 1.0, (W - 2.0) / 68.0 + 0.5, 24.0), Color::new(c(153.0, 185.0), c(180.0, 209.0), c(209.0, 234.0), 1.0));
        }
        u.text(r.x + 7.0, r.y + 6.0, &t("Options"), INK, Font::Large);
        let cross = Rect::new(r.right() - 24.0, r.y + 4.0, 20.0, 17.0);
        let mut cancel = u.plain_button(cross, true, FACE);
        u.strokes(Rect::new(cross.x + 6.0, cross.y + 5.0, 8.0, 7.0), &[[0.0, 0.0, 1.0, 1.0], [0.0, 1.0, 1.0, 0.0]], 1.5, INK);

        w.tree(&mut u, Rect::new(r.x + 12.0, r.y + 36.0, 226.0, 400.0), &t);
        let page = Rect::new(r.x + 248.0, r.y + 30.0, W - 260.0, 406.0);
        let title = TREE.iter().find(|p| p.0 == w.page).map_or("", |p| p.1);
        u.frame(page, &t(title));
        let inside = Rect::new(page.x + 2.0, page.y + 14.0, page.w - 4.0, page.h - 16.0);
        let h = w.heights.get(w.page).copied().unwrap_or(0.0);
        let scrolled = u.scroll(id(w.page, 90), inside, h);
        let bar = if h > inside.h { 14.0 } else { 0.0 };
        u.clip(Rect::new(inside.x, inside.y, inside.w - bar, inside.h));
        let top = inside.y + 10.0 - scrolled;
        let mut pen = Pen { x: page.x + 14.0, y: top, w: page.w - 28.0 - bar };
        let asked = w.contents(&mut u, &mut pen, &t);
        u.unclip();
        w.heights.insert(w.page, pen.y - top + 14.0);

        let note = match w.page {
            "rules" => "(1) S'applique aux parties lancées ensuite.",
            "characters" => "(1) Attention, cette option peut causer des ralentissments selon le nombre de fantômes affichés.",
            _ => "",
        };
        u.label(r.x + 12.0, r.y + 447.0, &if note.is_empty() { String::new() } else { t(note) });
        let ok = u.button(Rect::new(r.right() - 202.0, r.y + 471.0, 90.0, 27.0), "OK", true) || u.key(KeyCode::Enter) || u.key(KeyCode::KpEnter);
        cancel |= u.button(Rect::new(r.right() - 102.0, r.y + 471.0, 90.0, 27.0), &t("Annuler"), true) || u.key(KeyCode::Escape);
        self.ui = u;
        match asked {
            Asked::Tips => w.tips = if w.tips.is_some() { None } else { Some(self.tips()) },
            Asked::Reports => return self.open_document("reports"),
            Asked::Nothing => {}
        }
        if ok {
            self.accept(w.draft);
        } else if !cancel {
            self.parameters = Some(w);
        }
    }

    /// The original's tips: a line that does not start with a dash goes on with the one before.
    fn tips(&self) -> String {
        let text = self.data_text("Info_Conseils.txt").unwrap_or_default();
        let mut out = String::new();
        for l in text.split('\n').skip(1).map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
            if !out.is_empty() {
                out += if l.starts_with('-') { "\n\n" } else { " " };
            }
            out += l;
        }
        out
    }

    fn accept(&mut self, draft: Profile) {
        let was = std::mem::replace(&mut self.p, draft);
        self.dirty = true;
        if self.p.fullscreen != was.fullscreen {
            super::window::set(self.p.fullscreen);
        }
        if self.p.language != was.language {
            self.set_font();
        }
        if self.mods_wanted() != self.mods_shown {
            self.use_mods();
        }
        self.check();
    }
}

enum Asked {
    Nothing,
    Tips,
    Reports,
}

impl Parameters {
    fn visible(&self) -> Vec<(usize, usize)> {
        let parent = |name: &str| TREE.iter().find(|p| p.0 == name).map_or("", |p| p.2);
        let mut out = Vec::new();
        for (k, (_, _, up)) in TREE.iter().enumerate() {
            let depth = if up.is_empty() { 0 } else if parent(up).is_empty() { 1 } else { 2 };
            if !self.folded.contains(up) && !self.folded.contains(parent(up)) {
                out.push((k, depth));
            }
        }
        out
    }

    fn tree(&mut self, u: &mut Ui, r: Rect, t: &dyn Fn(&str) -> String) {
        const ROW: f32 = 18.0;
        u.sunken(r, PAPER);
        let nodes = self.visible();
        let own = id("options-tree", 0);
        if u.clicked(r) {
            u.focus = own;
        }
        if u.focus == own {
            let at = nodes.iter().position(|n| TREE[n.0].0 == self.page).unwrap_or(0);
            let by = u.key(KeyCode::Down) as isize - u.key(KeyCode::Up) as isize;
            if let Some(n) = at.checked_add_signed(by).and_then(|n| nodes.get(n)) {
                self.page = TREE[n.0].0;
            }
            if u.key(KeyCode::Left) {
                self.fold(self.page, true);
            } else if u.key(KeyCode::Right) {
                self.fold(self.page, false);
            }
        }
        let place = |n: usize, depth: usize| vec2(r.x + 5.0 + 33.0 * depth as f32, r.y + 5.0 + ROW * n as f32);
        let dot = |u: &Ui, x: f32, y: f32| u.fill(Rect::new(x, y, 1.0, 1.0), GREY);
        let mut folds = None;
        for (n, &(k, depth)) in nodes.iter().enumerate() {
            let (name, title, up) = TREE[k];
            let p = place(n, depth);
            let mid = p.y + 9.0;
            // the lines, from the one before under the same page, or from that page
            let before = nodes[..n].iter().rposition(|&(j, _)| TREE[j].2 == up).map(|j| place(j, depth).y + 9.0);
            let from = before.unwrap_or(if depth == 0 { mid } else { p.y });
            for i in 0..((mid - from) / 2.0) as i32 {
                dot(u, p.x + 4.0, from + 2.0 * i as f32);
            }
            for i in 0..5 {
                dot(u, p.x + 4.0 + 2.0 * i as f32, mid);
            }
            let title = t(title);
            let label = Rect::new(p.x + 16.0, p.y, u.width(&title, Font::Normal) + 6.0, ROW);
            let chosen = name == self.page;
            if chosen {
                u.fill(label, super::ui::BLUE);
            }
            u.text(label.x + 3.0, label.y + 3.0, &title, if chosen { PAPER } else { INK }, Font::Normal);
            if u.clicked(label) {
                self.page = name;
            }
        }
        for (n, &(k, depth)) in nodes.iter().enumerate() {
            let name = TREE[k].0;
            if !TREE.iter().any(|p| p.2 == name) {
                continue;
            }
            let p = place(n, depth);
            let b = Rect::new(p.x, p.y + 5.0, 9.0, 9.0);
            u.fill(b, PAPER);
            u.border(b, GREY, GREY);
            u.fill(Rect::new(b.x + 2.0, b.y + 4.0, 5.0, 1.0), INK);
            if self.folded.contains(name) {
                u.fill(Rect::new(b.x + 4.0, b.y + 2.0, 1.0, 5.0), INK);
            }
            if u.clicked(Rect::new(b.x - 2.0, b.y - 2.0, 13.0, 13.0)) {
                folds = Some(name);
            }
        }
        if let Some(name) = folds {
            self.fold(name, !self.folded.contains(name));
        }
    }

    fn fold(&mut self, name: &'static str, fold: bool) {
        if !fold {
            self.folded.remove(name);
        } else if TREE.iter().any(|p| p.2 == name) {
            self.folded.insert(name);
        }
    }

    fn contents(&mut self, u: &mut Ui, pen: &mut Pen, t: &dyn Fn(&str) -> String) -> Asked {
        let p = &mut self.draft;
        let percent = |v: i64| format!("{v} %");
        let list = |all: &[&str]| -> Vec<(String, bool)> { all.iter().map(|s| (t(s), false)).collect() };
        match self.page {
            "game" => {
                let names: Vec<(String, bool)> = LANGUAGES.iter().map(|l| (l.1.to_owned(), false)).collect();
                let mut at = LANGUAGES.iter().position(|l| l.0 == p.language).unwrap_or(0);
                let r = pen.pair(u, &t("Langue"));
                if u.select(id("options-language", 0), r, &names, &mut at, true) {
                    p.language = LANGUAGES[at].0.into();
                }
                let (min, max) = crate::options::SPEEDS;
                pen.slider(u, id("options-speed", 0), &t("Vitesse :"), &mut p.setup.speed, (min, max, 1), true, |v| v.to_string());
                if pen.button(u, &t("Rétablir les réglages d'origine")) {
                    p.setup = Setup { tab: p.setup.tab, game: p.setup.game, ..Setup::default() };
                    p.show = Show::default();
                }
                pen.text(u, &t("Rétablit aussi les réglages des onglets, une fois validé par OK."), 0.0);
            }
            "rules" => {
                let s = &mut p.setup;
                pen.text(u, &t("Invocations multiples. (Le nombre d'invocations dépend du niveau de la compétence)"), 0.0);
                pen.y -= 4.0;
                pen.slider(u, id("summons", 0), "", &mut s.summons, (0, 200, 10), true, percent);
                pen.check(u, &mut s.recharge, &t("Délais de rechargement pour les objets. (1)"), true, false);
                pen.y += 2.0;
                let title = t("Règles du portage (nouvelles parties)");
                u.frame(Rect::new(pen.x, pen.y, pen.w, 46.0 + 29.0 * RULES.len() as f32), &title);
                let mut pen2 = Pen { x: pen.x + 9.0, y: pen.y + 22.0, w: pen.w - 18.0 };
                let name = t("Tout comme l'original");
                u.label(pen2.x, pen2.y, &name);
                let has = |s: &Setup, k: &str| s.original.iter().any(|o| o == k);
                let mut every = RULES.iter().all(|r| has(s, r.0));
                if u.checkbox(pen2.x + pen2.w - 190.0, pen2.y, &mut every, "", true) {
                    s.original = if every { RULES.iter().map(|r| r.0.to_owned()).collect() } else { Vec::new() };
                }
                pen2.y += 20.0;
                for (k, (option, _, caption, choices)) in RULES.iter().enumerate() {
                    let r = pen2.pair(u, &t(caption));
                    let mut at = has(s, option) as usize;
                    if u.select(id("rule", k), r, &list(choices), &mut at, true) {
                        s.original.retain(|o| o != option);
                        if at == 1 {
                            s.original.push((*option).to_owned());
                        }
                    }
                }
                pen.y = pen2.y + 4.0;
            }
            "mods" => {
                pen.text(u, &t("Les mods ajoutent du contenu au jeu. Ils valent pour les nouvelles parties : une partie sauvegardée garde les siens."), 0.0);
                for (folder, name, about) in MODS {
                    let mut on = p.setup.mods.iter().any(|m| m == folder);
                    if pen.check(u, &mut on, name, true, false) {
                        p.setup.mods.retain(|m| m != folder);
                        if on {
                            p.setup.mods.push(folder.to_owned());
                        }
                        // (as `mods=` writes them)
                        p.setup.mods.sort();
                    }
                    pen.text(u, &t(about), 22.0);
                }
            }
            "display" => drop(pen.check(u, &mut p.fullscreen, &t("Plein écran"), true, false)),
            "terrain" => {
                for s in ["Eau animée. (1) (2)", "Afficher le temps de la journée."] {
                    pen.check(u, &mut false, &t(s), false, false);
                }
                pen.text(u, &t("Pas encore dans cette version."), 0.0);
            }
            "sounds" => {
                let s = &mut p.sound;
                for (name, on, volume) in [("Jouer les bruitages.", &mut s.effects, &mut s.effects_volume), ("Jouer les musiques.", &mut s.music, &mut s.music_volume)] {
                    pen.check(u, on, &t(name), true, false);
                    pen.slider(u, id(name, 0), "", volume, (0, 100, 1), *on, percent);
                }
            }
            "maps" => {
                let shapes: Vec<(&str, &str)> = SHAPES.into_iter().chain([COAST]).collect();
                let names: Vec<&str> = shapes.iter().map(|s| s.1).collect();
                let mut at = shapes.iter().position(|s| s.0 == p.setup.shape).unwrap_or(0);
                let r = pen.pair(u, &t("Forme du pays"));
                if u.select(id("shape", 0), r, &list(&names), &mut at, true) {
                    p.setup.shape = shapes[at].0.into();
                }
                let r = pen.pair(u, &t("Graine"));
                let seed = &mut p.setup.seed;
                if u.field(id("seed", 0), r, seed, 9) {
                    seed.retain(|c| c.is_ascii_digit());
                }
                if seed.is_empty() && u.focus != id("seed", 0) {
                    u.text(r.x + 4.0, r.y + 4.0, &t("au hasard"), GREY, Font::Normal);
                }
            }
            "network" => {
                let r = pen.pair(u, &t("Votre nom"));
                u.field(id("player-name", 0), r, &mut p.player_name, 24);
                pen.text(u, &t("Le serveur se lance et s'arrête dans l'onglet Multijoueur, « En ligne »."), 0.0);
                pen.text(u, &t("Pour jouer par Internet, celui qui crée la partie redirige le port 8766 (TCP) de sa box vers son ordinateur, et donne son adresse publique."), 0.0);
            }
            "advanced" => {
                pen.check(u, &mut p.setup.god, &t("Invincible"), true, false);
                pen.check(u, &mut p.setup.perf, &t("Performances"), true, false);
            }
            "saves" => {
                for s in ["Sauvegarder le personnage actif toutes les minutes.", "Sauvegarder la partie en quittant."] {
                    pen.check(u, &mut true, &t(s), false, false);
                }
                pen.text(u, &t("Cette version enregistre la partie et les personnages toutes les quelques secondes, et en quittant."), 0.0);
            }
            "statistics" => {
                pen.check(u, &mut p.show.record, &t("Enregistrer les statistiques."), true, false);
                let record = p.show.record;
                pen.check(u, &mut p.show.report, &t("Afficher en fin de partie."), record, true);
                if pen.button(u, &t("Consulter les statistiques.")) {
                    return Asked::Reports;
                }
            }
            page => {
                let show = &mut p.show;
                for (bit, (_, caption, needs)) in DISPLAY.iter().enumerate().filter(|(_, d)| d.0 == page) {
                    let mut on = show.mask >> bit & 1 != 0;
                    if pen.check(u, &mut on, &t(caption), needs.is_none_or(|n| show.mask >> n & 1 != 0), needs.is_some()) {
                        show.mask ^= 1 << bit;
                    }
                    if bit == COMMENTS {
                        let mut under = Pen { x: pen.x + 18.0, y: pen.y, w: pen.w - 18.0 };
                        under.slider(u, id("comments", 0), &t("Durée :"), &mut show.comment_time, (10, 20, 1), on, |v| format!("0.{v} s"));
                        pen.y = under.y;
                    }
                }
                if page == "messages" {
                    let asked = pen.button(u, &t("Consulter les conseils."));
                    if let Some(tips) = &self.tips {
                        u.text_box(id("tips", 0), Rect::new(pen.x, pen.y, pen.w, 130.0), tips, PAPER);
                        pen.y += 138.0;
                    }
                    if asked {
                        return Asked::Tips;
                    }
                }
            }
        }
        Asked::Nothing
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rules_as_options() {
        let mut s = Setup::default();
        assert!(s.rules().is_empty());
        s.original = vec!["edges".into(), "roads".into()];
        (s.shape, s.seed, s.speed, s.summons, s.recharge, s.god) = ("lakes".into(), "7".into(), 15, 0, false, true);
        s.mods = vec!["sylpack".into()];
        assert_eq!(s.rules().join("&"), "shape=lakes&roads=ring&edges=closed&speed=15&seed=7&summons=0&recharge=off&mods=sylpack&god");
    }
}
