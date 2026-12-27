//! What the player keeps from a game to the next, in `profile.json` in their folder (see
//! `storage`): characters, settings, and what the menus were last left at. The game reads it
//! too (volumes, language), and adds to the characters what they earn.

use super::progress::Progress;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::Mutex;

/// The name of the file.
const FILE: &str = "profile.json";
/// The peoples of the setup screen, at most.
pub const MAX_PEOPLES: usize = 16;

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    pub language: String,
    pub characters: Vec<Character>,
    /// The name of the one who plays (none: a villager).
    pub chosen: String,
    pub setup: Setup,
    pub sound: Sound,
    pub fullscreen: bool,
    pub skills: Skills,
    /// What the player calls the saved game.
    pub save_name: String,
    /// The options of the game in progress.
    pub last: String,
    /// By game (`storage::game`), its character and what it had when last saved.
    pub records: BTreeMap<String, Record>,
    pub show: Show,
    /// The player's name in network play.
    pub player_name: String,
    pub duo: Duo,
    /// The address of the server, as last typed; the last room.
    pub address: String,
    pub room: Room,
    /// What the player says of the scenarios, by their path, and of the saved game.
    pub notes: BTreeMap<String, String>,
    pub save_note: String,
}

/// What the options window has the game show.
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Show {
    /// A bit for each `storage::Show`.
    pub mask: u32,
    /// How long comments show, in hundredths of a second per character.
    pub comment_time: i64,
    /// Reports of the games are kept, and shown at their end.
    pub record: bool,
    pub report: bool,
}

impl Default for Show {
    fn default() -> Show {
        Show { mask: crate::storage::USUAL_SHOW, comment_time: 16, record: true, report: true }
    }
}

impl Default for Profile {
    fn default() -> Profile {
        Profile {
            language: "FR".into(),
            characters: Vec::new(),
            chosen: String::new(),
            setup: Setup::default(),
            sound: Sound::default(),
            fullscreen: false,
            skills: Skills::default(),
            save_name: String::new(),
            last: String::new(),
            records: BTreeMap::new(),
            show: Show::default(),
            player_name: String::new(),
            duo: Duo::default(),
            address: String::new(),
            room: Room::default(),
            notes: BTreeMap::new(),
            save_note: String::new(),
        }
    }
}

/// Playing with others: the original's "Mode 2 joueurs", or online.
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Duo {
    pub online: bool,
    pub on: bool,
    /// Two pictures, even when the characters are near each other.
    pub apart: bool,
    /// The second player's character.
    pub second: String,
}

impl Default for Duo {
    fn default() -> Duo {
        Duo { online: false, on: false, apart: true, second: String::new() }
    }
}

/// The last network game, to take one's place back in it (see the `server` crate).
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Room {
    pub code: String,
    pub token: String,
    /// The server's address as typed; empty: this computer's own.
    pub address: String,
}

#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Character {
    pub name: String,
    /// In the rules.
    pub race: usize,
    /// The mods its race needs.
    pub mods: Vec<String>,
    pub female: bool,
    pub look: Vec<String>,
    /// As `sim::stats::Progress` writes it.
    pub progress: String,
    pub team: i64,
    /// The treasures it takes along (none chosen yet: the free ones).
    pub treasures: Option<Vec<Key>>,
}

/// A treasure: its rank among those of the game's own, from 1, or the id of a mod's.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Key {
    Rank(usize),
    Id(String),
}

impl std::fmt::Display for Key {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Key::Rank(n) => write!(f, "{n}"),
            Key::Id(id) => write!(f, "{id}"),
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Sound {
    pub music: bool,
    pub music_volume: i64,
    pub effects: bool,
    pub effects_volume: i64,
}

impl Default for Sound {
    fn default() -> Sound {
        Sound { music: true, music_volume: 100, effects: true, effects_volume: 100 }
    }
}

/// How the skills of a character are listed.
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Skills {
    pub all: bool,
    /// `none`, `name` or `score`.
    pub sort: String,
    /// `score`, `level` or `xp`.
    pub show: String,
}

impl Default for Skills {
    fn default() -> Skills {
        Skills { all: false, sort: "score".into(), show: "score".into() }
    }
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Record {
    pub character: String,
    /// None until the game says how it starts.
    pub last: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Tab {
    Campaign,
    World,
    Battle,
    Scenario,
    Saved,
    Multi,
}

/// The setup screen as it was left. The lists are numbered as `data::Setup` has them; a people
/// is 0 for one by chance, else from 1.
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Setup {
    pub tab: Tab,
    /// The last way to play by oneself, which two on this computer play too.
    pub game: Tab,
    /// A map made by hand, not a land by chance.
    pub load: bool,
    pub map: String,
    pub scenario: String,
    pub preset: usize,
    /// (one past the last: by chance)
    pub world: usize,
    pub abundance: usize,
    pub width: i64,
    pub height: i64,
    pub nodes: i64,
    pub fiefs: i64,
    pub balance: bool,
    pub peoples: Vec<People>,
    pub armies: Vec<Army>,
    pub stock: usize,
    pub epoch: usize,
    pub epoch_speed: usize,
    pub resurrections: usize,
    pub resurrection: usize,
    pub difficulty: usize,
    /// The mods, as `mods=` writes them.
    pub mods: Vec<String>,
    /// The rules that are the original's, by their option (`parameters::RULES`).
    pub original: Vec<String>,
    /// The shape of the land and the seed, as their options; empty: by chance.
    pub shape: String,
    pub seed: String,
    pub speed: i64,
    pub summons: i64,
    pub recharge: bool,
    pub god: bool,
    pub perf: bool,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct People {
    pub villagers: i64,
    pub people: usize,
    pub team: i64,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Army {
    pub soldiers: i64,
    pub people: usize,
    pub armed: bool,
    /// The objects each soldier has, by their index.
    pub objects: Vec<usize>,
}

impl Default for Setup {
    fn default() -> Setup {
        let first = |i: usize| (i == 0) as usize;
        Setup {
            tab: Tab::World,
            game: Tab::World,
            load: false,
            map: String::new(),
            scenario: String::new(),
            preset: 2,
            world: 1,
            abundance: 1,
            width: 256,
            height: 256,
            nodes: 200,
            fiefs: 4,
            balance: true,
            peoples: (0..MAX_PEOPLES).map(|i| People { villagers: 50, people: first(i), team: i as i64 + 1 }).collect(),
            armies: (0..2).map(|i| Army { soldiers: 100, people: first(i), armed: false, objects: Vec::new() }).collect(),
            stock: 0,
            epoch: 0,
            epoch_speed: 2,
            resurrections: 6,
            resurrection: 2,
            difficulty: 0,
            mods: Vec::new(),
            original: Vec::new(),
            shape: String::new(),
            seed: String::new(),
            speed: 10,
            summons: 50,
            recharge: true,
            god: false,
            perf: false,
        }
    }
}

static PROFILE: Mutex<Option<Profile>> = Mutex::new(None);

fn load() -> Profile {
    let Some(bytes) = crate::storage::load(FILE) else { return Profile::default() };
    match serde_json::from_slice::<Profile>(&bytes) {
        Ok(mut p) => {
            let usual = Setup::default();
            // (as many as the screen shows, whatever the file has)
            p.setup.peoples.truncate(MAX_PEOPLES);
            let n = p.setup.peoples.len();
            p.setup.peoples.extend_from_slice(&usual.peoples[n..]);
            p.setup.armies.truncate(2);
            let n = p.setup.armies.len();
            p.setup.armies.extend_from_slice(&usual.armies[n..]);
            p
        }
        Err(e) => {
            // not written over: the characters may be saved from it by hand
            eprintln!("{FILE}: {e}");
            crate::storage::store(&format!("profile-{}.json", macroquad::miniquad::date::now() as u64), &bytes);
            Profile::default()
        }
    }
}

/// Reads something of the profile.
pub fn get<T>(f: impl FnOnce(&Profile) -> T) -> T {
    f(PROFILE.lock().unwrap().get_or_insert_with(load))
}

/// Changes the profile, and writes it.
pub fn change<T>(f: impl FnOnce(&mut Profile) -> T) -> T {
    let mut profile = PROFILE.lock().unwrap();
    let profile = profile.get_or_insert_with(load);
    let result = f(profile);
    match serde_json::to_vec_pretty(profile) {
        Ok(bytes) => crate::storage::store(FILE, &bytes),
        Err(e) => eprintln!("{FILE}: {e}"),
    }
    result
}

/// What a game tells of its character (see `storage::progress`): the character gets what came
/// since the last time.
pub fn earned(text: &str, new_game: bool, game: &str) {
    change(|p| add_earned(p, game, text, new_game));
}

fn add_earned(p: &mut Profile, game: &str, text: &str, new_game: bool) {
    let record = p.records.entry(game.to_owned()).or_default();
    if new_game {
        record.last = None;
    }
    if let (Some(last), Some(c)) = (&record.last, p.characters.iter_mut().find(|c| c.name == record.character)) {
        let mut has = Progress::parse(&c.progress);
        has.add_gains(&Progress::parse(text), &Progress::parse(last));
        c.progress = has.text();
    }
    record.last = Some(text.to_owned());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_character_keeps_what_it_earns() {
        let mut p = Profile { characters: vec![Character { name: "Bob".into(), progress: "b=10;O=a/b~3".into(), ..Default::default() }], ..Default::default() };
        p.records.insert("solo".into(), Record { character: "Bob".into(), last: Some("b=99".into()) });
        // the first word of a new game is how it starts
        add_earned(&mut p, "solo", "b=10;O=a/b~3", true);
        assert_eq!(p.characters[0].progress, "b=10;O=a/b~3");
        add_earned(&mut p, "solo", "b=15,2;k=0,1;O=a/b~4;K=c~1", false);
        add_earned(&mut p, "solo", "b=15,2;k=0,2;O=a/b~4;K=c~1", false);
        assert_eq!(Progress::parse(&p.characters[0].progress), Progress::parse("b=15,2;k=0,2;O=a/b~4;K=c~1"));
        // a game of another character changes nothing of this one
        p.records.get_mut("solo").unwrap().character = "Zoe".into();
        add_earned(&mut p, "solo", "b=50", false);
        assert!(p.characters[0].progress.starts_with("b=15,2"));
    }

    #[test]
    fn an_older_file_gets_the_usual_for_the_rest() {
        let p: Profile = serde_json::from_str(r#"{"chosen":"Bob","setup":{"fiefs":3},"characters":[{"name":"Bob","treasures":[1,"a/b"]}]}"#).unwrap();
        assert_eq!((p.setup.fiefs, p.setup.width, p.setup.peoples.len()), (3, 256, MAX_PEOPLES));
        assert_eq!(p.characters[0].treasures, Some(vec![Key::Rank(1), Key::Id("a/b".into())]));
    }
}
