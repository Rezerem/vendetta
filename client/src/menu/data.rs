//! What the menus show, from the rules (`sim::menu`), and their texts in each language.

use serde::Deserialize;
use sim::files::Files;
use std::collections::HashMap;
use std::sync::OnceLock;

/// Something in each language, by its `Langues.ini` suffix.
pub type ByLang<T> = HashMap<String, T>;

#[derive(Deserialize)]
pub struct Data {
    pub races: Vec<Race>,
    /// The random names, male and female.
    pub names: Vec<Vec<String>>,
    pub info: ByLang<Info>,
    pub menu: Setup,
}

#[derive(Deserialize)]
pub struct Race {
    /// In the rules.
    pub index: usize,
    /// The mods it needs.
    pub mods: Vec<String>,
    pub female: bool,
    pub male: bool,
    pub portrait: String,
    /// Male and female.
    pub name: ByLang<Vec<String>>,
    pub description: ByLang<String>,
    pub treasures: Vec<Treasure>,
    /// For each sex, the files of each part of its look.
    pub looks: Vec<Vec<Vec<String>>>,
}

#[derive(Deserialize)]
pub struct Treasure {
    pub id: String,
    pub price: i64,
    /// Its name and description.
    pub text: ByLang<Vec<String>>,
}

/// The window about the races.
#[derive(Deserialize)]
pub struct Info {
    pub captions: Captions,
    pub races: Vec<About>,
}

#[derive(Deserialize)]
pub struct Captions {
    pub title: String,
    pub preview: String,
    pub unavailable: String,
    pub progression: String,
    pub bonus: String,
    pub malus: String,
    pub traits: String,
    pub abilities: String,
    pub stats: Vec<String>,
}

#[derive(Deserialize)]
pub struct About {
    pub stats: Vec<i64>,
    pub bonus: Vec<String>,
    pub malus: Vec<String>,
    pub traits: Vec<String>,
    pub abilities: Vec<String>,
}

/// What the setup screen offers.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Setup {
    pub skill_ids: Vec<String>,
    pub race_ids: Vec<String>,
    pub fortune: ByLang<Vec<String>>,
    pub report: ByLang<Report>,
    pub lists: ByLang<HashMap<String, Vec<String>>>,
    /// Width, height, resources, peoples.
    pub sizes: Vec<[i64; 4]>,
    pub abundances: Vec<f64>,
    pub resurrections: Vec<i64>,
    pub speeds: Vec<f64>,
    /// The experience it gives, the life of the castles.
    pub difficulties: Vec<[f64; 2]>,
    pub objects: Vec<Object>,
    pub maps: Vec<Map>,
    pub scenarios: ByLang<Vec<Game>>,
    pub campaigns: ByLang<Vec<Campaign>>,
    pub captions: ByLang<HashMap<String, String>>,
}

#[derive(Deserialize)]
pub struct Object {
    pub index: usize,
    /// Its `mod_id`, empty for the game's own.
    pub id: String,
    pub name: ByLang<String>,
}

#[derive(Deserialize)]
pub struct Map {
    pub name: String,
    pub castles: i64,
    pub preview: String,
    pub description: ByLang<String>,
}

#[derive(Deserialize)]
pub struct Game {
    pub name: String,
    pub path: String,
    pub description: String,
}

#[derive(Deserialize)]
pub struct Campaign {
    pub name: String,
    pub description: String,
    pub missions: Vec<Game>,
}

/// The texts of the report of a game.
#[derive(Deserialize)]
pub struct Report {
    pub heads: Vec<String>,
    /// One and several characters, buildings, castles.
    pub frags: Vec<[String; 2]>,
    pub stats: Vec<String>,
}

/// The tables of the menu "Documents", and what "Résumé" counts.
#[derive(Deserialize)]
pub struct Documents {
    pub tables: ByLang<HashMap<String, Table>>,
    pub summary: Vec<i64>,
}

#[derive(Deserialize)]
pub struct Table {
    pub heads: Vec<String>,
    /// How many of the last columns are not centred.
    pub left: usize,
    pub rows: Vec<Vec<Cell>>,
}

#[derive(Deserialize)]
#[serde(untagged)]
pub enum Cell {
    Text(String),
    Image { image: String },
}

/// The files the data come from, to have them again with other mods.
pub struct Source {
    files: Files,
    texts: Option<sim::menu::Texts>,
    /// The races of each mod.
    made: Vec<(String, Vec<usize>)>,
}

impl Source {
    pub fn new(mut files: Files) -> Source {
        let made = sim::menu::races_of_mods(&mut files);
        Source { files, texts: None, made }
    }

    pub fn documents(&self) -> Result<Documents, String> {
        let texts = self.texts.as_ref().ok_or("?")?;
        serde_json::from_str(&sim::menu::documents(&self.files, texts)).map_err(|e| e.to_string())
    }
}

impl Data {
    /// With the mods `mods` (their folders, as `mods=` writes them).
    pub fn load(source: &mut Source, mods: &[String]) -> Result<Data, String> {
        let Source { files, texts: kept, made } = source;
        files.set_mods(&mods.iter().map(|m| m.replace('_', " ")).collect::<Vec<_>>());
        let texts = sim::menu::Texts::load(files);
        // (it leaves out the languages whose rules do not load: tell why)
        if texts.is_empty() {
            sim::rules::Rules::load(files, "Francais")?;
        }
        serde_json::from_str(&sim::menu::races(files, kept.insert(texts), made)).map_err(|e| e.to_string())
    }

    /// A list of names of the setup screen in the language.
    pub fn names_of(&self, lang: &str, list: &str) -> &[String] {
        let of = |lang: &str| self.menu.lists.get(lang).and_then(|l| l.get(list));
        of(lang).or_else(|| of("FR")).map_or(&[], Vec::as_slice)
    }

    pub fn race(&self, index: usize) -> Option<&Race> {
        self.races.iter().find(|r| r.index == index)
    }

    pub fn scenarios(&self, lang: &str) -> &[Game] {
        self.menu.scenarios.get(if lang == "FR" { "FR" } else { "EN" }).map_or(&[], Vec::as_slice)
    }

    pub fn campaigns(&self, lang: &str) -> &[Campaign] {
        self.menu.campaigns.get(if lang == "FR" { "FR" } else { "EN" }).map_or(&[], Vec::as_slice)
    }

    /// A text of the menus in the language, from its French: the port's, else the original's.
    pub fn tr<'a>(&'a self, lang: &str, french: &'a str) -> &'a str {
        text(lang, french).or_else(|| self.menu.captions.get(lang)?.get(french).map(String::as_str)).unwrap_or(french)
    }
}

/// Something in the language, else in French.
pub fn of<'a, T>(all: &'a ByLang<T>, lang: &str) -> Option<&'a T> {
    all.get(lang).or_else(|| all.get("FR"))
}

/// The port's own translation of a text of the menus.
pub fn text(lang: &str, french: &str) -> Option<&'static str> {
    static TEXTS: OnceLock<ByLang<HashMap<String, String>>> = OnceLock::new();
    let texts = TEXTS.get_or_init(|| serde_json::from_str(include_str!("texts.json")).expect("texts.json"));
    texts.get(lang)?.get(french).map(String::as_str)
}
