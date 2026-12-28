//! Testing options, from the URL's hash (`#god&size=512&seed=7&fiefs=8&villagers=100`) or the command line
//! (`client god size=512x256`): not in the original, which set worlds up in its menus.

use crate::storage;
use std::sync::atomic::{AtomicBool, Ordering};

static TEST: AtomicBool = AtomicBool::new(false);

/// `test`: a still, reproducible scene for the rendering tests (`web-tests/`): the world does
/// not advance, nothing is read from or written to storage, no FPS counter, no music.
pub fn test_mode() -> bool {
    TEST.load(Ordering::Relaxed)
}

#[derive(Default)]
pub struct Options {
    /// `god`: the player cannot die and never runs short (see `World::god`).
    pub god: bool,
    /// `size=N` or `size=WxH`: the map's size in cells (the original's default is 128).
    pub size: Option<(usize, usize)>,
    /// `seed=N`: a reproducible world.
    pub seed: Option<u32>,
    /// `fiefs=N`: number of fiefs, 2 to 200 (the original's setup screen allows 16).
    pub fiefs: Option<usize>,
    /// `villagers=N`: characters per fief, 1 to 2000 (the original allows 250).
    pub villagers: Option<usize>,
    /// `mode=battle`: two armies, the first two fiefs, instead of a world with its castles (see
    /// `sim::modes::Mode`).
    pub battle: bool,
    /// `scenario=…`: the scenario to play, a file of the assets, percent-encoded.
    pub scenario: Option<String>,
    /// `map=…`: the map to load instead of a random land, a folder of `Cartes`, percent-encoded.
    pub map: Option<String>,
    /// `nodes=N`: the number of resource nodes.
    pub nodes: Option<usize>,
    /// `citizens=50+20`: characters of each fief, in order (instead of `villagers`).
    pub citizens: Vec<usize>,
    /// `peoples=1+0+4`: each fief's people, from 1 (`Parametres_Peuples.ini`), 0 for a random one.
    pub peoples: Vec<usize>,
    /// `teams=1+2+1`: each fief's team, from 1.
    pub teams: Vec<i64>,
    /// `equipment=40.41+12`: the objects (by index) every soldier of each army of a battle has.
    pub equipment: [Vec<usize>; 2],
    /// `epoch=N`: the epoch everyone starts in, from 1.
    pub epoch: Option<usize>,
    /// `epochspeed=N`: how fast epochs change, from 1 (`VitesseEpoque_N`).
    pub epoch_speed: Option<usize>,
    /// `stock=N`: the starting resources, from 1 (`RessourcesDepart_N`).
    pub stock: Option<usize>,
    /// `resurrections=N`: how many times each character comes back to life, -1 for no limit.
    pub resurrections: Option<i64>,
    /// `resurrection=X`: the coefficient of the speed at which they do.
    pub resurrection_speed: Option<f64>,
    /// `xp=N`: the difficulty's experience of the characters nobody plays.
    pub bonus_xp: Option<f64>,
    /// `castles=X`: the difficulty's coefficient of the castles' life.
    pub castle_life: Option<f64>,
    /// `roads=ring`: the original's ring of roads in fief order, instead of joining each
    /// castle to its nearest ones.
    pub ring_roads: bool,
    /// `edges=closed`: the original's map, with edges, instead of one whose opposite edges
    /// join (a torus: going off one side comes back on the other).
    pub closed_edges: bool,
    /// `world=N`: the world type, `Monde_N` of `Terrain.ini` (`TerrainChoisi`); by default
    /// one by chance on the natural land, the original's ("Plaines") on its own.
    pub world: Option<usize>,
    /// `shape=continent`: the overall shape of the natural land (see `sim::landscape::Shape`),
    /// by default one by chance.
    pub shape: Option<sim::landscape::Shape>,
    /// `land=original`: the original's random land (blobs of terrain, castles on a grid),
    /// instead of hills, lakes, rivers and fairly placed castles (see `sim::landscape`).
    pub original_land: bool,
    /// `towns=scattered`: the AI builds anywhere around its castle as in the original, instead
    /// of next to its buildings, a cell apart.
    pub scattered_towns: bool,
    /// `monsters=wait`: monsters with nobody to attack in reach mostly stand about, as in the
    /// original, instead of roaming toward the nearest enemy castle.
    pub waiting_monsters: bool,
    /// `paths=greedy`: the original's way of walking, straight for the destination one cell at
    /// a time, instead of the fastest path.
    pub greedy_paths: bool,
    /// `chase=direct`: the original's way of chasing, straight for where the target is,
    /// instead of heading it off.
    pub direct_chase: bool,
    /// `rebuild=elsewhere`: as in the original, a new house may not stand over the player's own.
    pub rebuild_elsewhere: bool,
    /// `summons=N`: the original's "Invocations multiples", 0 to 200 % (50 by default).
    pub summons: Option<f64>,
    /// `recharge=off`: objects do not recharge (the original's "Délais de rechargement").
    pub no_recharge: bool,
    /// `mods=magie_effigique+sylpack`: the player mods, by their folder in `Mods` (its spaces
    /// as `_`), sorted.
    pub mods: Vec<String>,
    /// `perf`: show where the time goes (see `perf.rs`).
    pub perf: bool,
    /// `new`: a new world, not the saved one (the page then takes `new` out of the address).
    pub new: bool,
    /// `effects=148:3+112`: give the player these temporary effects (object index, then the
    /// seconds left if not the object's whole duration), to show their icons.
    pub effects: Vec<(usize, Option<i64>)>,
    /// `recharges=40:5+41:25`: give the player these objects, recharging for so many seconds,
    /// bound to the shortcut keys 1, 2…, to show their recharge clocks.
    pub recharges: Vec<(usize, i64)>,
    /// `hold=N`: the player holds object N on the cursor.
    pub hold: Option<usize>,
    /// `emperor`: the player rules its fief.
    pub emperor: bool,
    /// `advance=N`: the player's fief is N % into changing epoch.
    pub advance: Option<f64>,
    /// `players=1+1+3`: one human player per entry, in that fief (numbered from 1, as listed at
    /// the bottom right); several may share a fief. One in the first fief by default. Alone,
    /// those past the player (or the two, see `two_screens`) are its companions: the AI plays
    /// them until the player switches to them (the key ²).
    pub players: Vec<usize>,
    /// `screens=2`: the first two of `players` play on this computer, each on its half of the
    /// screen (the original's "Mode 2 joueurs"); `screens=joined`: which show a single picture
    /// while both characters are near each other. Not in network play.
    pub two_screens: bool,
    pub joined_screens: bool,
    /// `names=Alice+Bob`: the human players' names, in the order of `players`, each
    /// percent-encoded (`encodeURIComponent`).
    pub names: Vec<String>,
    /// `characters=…`: the human players' characters, in the order of `players`, each
    /// percent-encoded `race:f|m:file,file…` (the race from 0, in `Parametres_Races.ini`'s
    /// order; the look's files as `Files` lists them), then optionally `:` and what it kept
    /// from its earlier games (`sim::stats::Progress::text`), then `:` and the treasures it
    /// chose (`1,4`: ranks in its race's from 1, as the original's `Tresor1`, mods' left out,
    /// which go by their `mod_id`; `-` for none chosen), then `:` and its AI file, without
    /// `.ia`; an empty one for none.
    pub characters: Vec<Option<sim::world::CharacterSetup>>,
    /// `stats=saved`: in network play, the characters come with what they kept from their
    /// earlier games; otherwise they start like new ones (what they earn is still theirs, see
    /// `storage::progress`). Alone, they always do.
    pub saved_stats: bool,
    /// `me=k`: network play (see `net.rs`), as the k-th player of `players` (from 0).
    pub me: Option<usize>,
    /// `room=CODE`: the network game's room, whose world is saved apart from the solo one.
    pub room: String,
    /// `resume`: back in a network game in progress, from its save if there is one.
    pub resume: bool,
    /// `inventory=Hache+40:3`: objects in the player's bag, by name (`Parametres_Objets.ini`,
    /// any case) or index, with a count after `:`. Only for a new world, not a resumed one.
    pub inventory: Vec<(String, i64)>,
    /// `speed=N`: the game's speed in ticks per second (the original's `Vitesse`, 5 to 30, 10 by
    /// default); also a resumed solo game's.
    pub speed: Option<i64>,
    /// `lang=EN`: the language, by its `Langues.ini` suffix (the page's menu setting comes
    /// first; see `lang.rs`).
    pub lang: Option<String>,
    /// `layout=touch` or `layout=desktop`: the touch interface or the original one, whatever
    /// the screen (by default, the touch one on touch screens).
    pub touch: Option<bool>,
}

/// The game speeds the original's slider allowed (`VitesseMin`, `VitesseMax`).
pub const SPEEDS: (i64, i64) = (5, 30);

/// Map sizes accepted, in cells per side (a 1024² save is about 3 MB in local storage, which
/// holds about 5).
const SIZES: std::ops::RangeInclusive<usize> = 16..=1024;

impl Options {
    pub fn load() -> Options {
        let mut o = Options::default();
        for item in storage::options_text().split(['&', ',', ' ']).filter(|s| !s.is_empty()) {
            let (key, value) = item.split_once('=').unwrap_or((item, ""));
            match key.to_ascii_lowercase().as_str() {
                "god" => o.god = true,
                "perf" => o.perf = true,
                "new" => o.new = true,
                "emperor" => o.emperor = true,
                "hold" => o.hold = value.parse().ok(),
                "advance" => o.advance = value.parse::<f64>().ok().map(|v| v.clamp(0.0, 100.0)),
                "test" => TEST.store(true, Ordering::Relaxed),
                "size" => {
                    let (w, h) = value.split_once(['x', 'X']).unwrap_or((value, value));
                    if let (Ok(w), Ok(h)) = (w.parse(), h.parse()) {
                        o.size = Some((clamp_size(w), clamp_size(h)));
                    }
                }
                "seed" => o.seed = value.parse().ok(),
                "speed" => o.speed = value.parse::<i64>().ok().map(|v| v.clamp(SPEEDS.0, SPEEDS.1)),
                "roads" => o.ring_roads = value.eq_ignore_ascii_case("ring"),
                "edges" => o.closed_edges = value.eq_ignore_ascii_case("closed"),
                "world" => o.world = value.parse::<usize>().ok().filter(|&n| n >= 1),
                "shape" => o.shape = sim::landscape::Shape::from_name(value),
                "land" => o.original_land = value.eq_ignore_ascii_case("original"),
                "towns" => o.scattered_towns = value.eq_ignore_ascii_case("scattered"),
                "monsters" => o.waiting_monsters = value.eq_ignore_ascii_case("wait"),
                "rebuild" => o.rebuild_elsewhere = value.eq_ignore_ascii_case("elsewhere"),
                "summons" => o.summons = positive(value).map(|v| v.min(200.0)),
                "recharge" => o.no_recharge = value.eq_ignore_ascii_case("off"),
                "mods" => {
                    o.mods = value.split('+').filter(|m| !m.is_empty()).map(|m| percent_decode(m).replace('_', " ").to_lowercase()).collect();
                    o.mods.sort();
                    o.mods.dedup();
                }
                "stats" => o.saved_stats = value.eq_ignore_ascii_case("saved"),
                "paths" => o.greedy_paths = value.eq_ignore_ascii_case("greedy"),
                "chase" => o.direct_chase = value.eq_ignore_ascii_case("direct"),
                "fiefs" => o.fiefs = value.parse::<usize>().ok().map(|n| n.clamp(2, 200)),
                "villagers" => o.villagers = value.parse::<usize>().ok().map(|n| n.clamp(1, 2000)),
                "mode" => o.battle = value.eq_ignore_ascii_case("battle"),
                "scenario" => o.scenario = Some(percent_decode(value)).filter(|s| !s.is_empty()),
                "map" => o.map = Some(percent_decode(value)).filter(|s| !s.is_empty()),
                "nodes" => o.nodes = value.parse::<usize>().ok().map(|n| n.min(20_000)),
                "citizens" => o.citizens = list(value).into_iter().map(|n: usize| n.clamp(1, 2000)).take(200).collect(),
                "peoples" => o.peoples = list(value),
                "teams" => o.teams = list(value),
                "equipment" => {
                    for (army, objects) in o.equipment.iter_mut().zip(value.split('+')) {
                        *army = objects.split('.').filter_map(|v| v.parse().ok()).collect();
                    }
                }
                "epoch" => o.epoch = value.parse::<usize>().ok().filter(|&n| n >= 1),
                "epochspeed" => o.epoch_speed = value.parse::<usize>().ok().filter(|&n| n >= 1),
                "stock" => o.stock = value.parse::<usize>().ok().filter(|&n| n >= 1),
                "resurrections" => o.resurrections = value.parse::<i64>().ok().map(|n| n.max(-1)),
                "resurrection" => o.resurrection_speed = positive(value),
                "xp" => o.bonus_xp = positive(value),
                "castles" => o.castle_life = positive(value),
                "effects" => {
                    for e in value.split('+') {
                        let (object, left) = e.split_once(':').unwrap_or((e, ""));
                        if let Ok(object) = object.parse() {
                            o.effects.push((object, left.parse().ok()));
                        }
                    }
                }
                "me" => o.me = value.parse().ok(),
                "screens" => {
                    o.joined_screens = value == "joined";
                    o.two_screens = o.joined_screens || value == "2";
                }
                "names" => o.names = value.split('+').map(percent_decode).collect(),
                "characters" => o.characters = value.split('+').map(|c| character(&percent_decode(c))).collect(),
                "room" => o.room = value.to_uppercase(),
                "resume" => o.resume = true,
                "lang" => o.lang = Some(value.to_uppercase()),
                "layout" => {
                    o.touch = match value.to_ascii_lowercase().as_str() {
                        "touch" => Some(true),
                        "desktop" => Some(false),
                        _ => None,
                    }
                }
                "players" => {
                    o.players = value.split('+').filter_map(|f| f.parse::<usize>().ok()).filter(|&f| f >= 1).map(|f| f - 1).collect();
                }
                "inventory" => {
                    for e in value.split('+').filter(|e| !e.is_empty()) {
                        let (object, count) = e.split_once(':').unwrap_or((e, "1"));
                        o.inventory.push((object.to_owned(), count.parse().unwrap_or(1)));
                    }
                }
                "recharges" => {
                    for e in value.split('+') {
                        if let Some((Ok(object), Ok(left))) = e.split_once(':').map(|(a, b)| (a.parse(), b.parse())) {
                            o.recharges.push((object, left));
                        }
                    }
                }
                _ => {}
            }
        }
        // In network play every copy of the world must be the same: no cheats.
        if o.me.is_some() {
            let me = o.me;
            o = Options { size: o.size, seed: o.seed, speed: o.speed, fiefs: o.fiefs, villagers: o.villagers, ring_roads: o.ring_roads, closed_edges: o.closed_edges, world: o.world, shape: o.shape, original_land: o.original_land, scattered_towns: o.scattered_towns, waiting_monsters: o.waiting_monsters, greedy_paths: o.greedy_paths, direct_chase: o.direct_chase, rebuild_elsewhere: o.rebuild_elsewhere, summons: o.summons, no_recharge: o.no_recharge, mods: o.mods, players: o.players, names: o.names, characters: o.characters, saved_stats: o.saved_stats, perf: o.perf, touch: o.touch, me, room: o.room, resume: o.resume, ..Default::default() };
            o.new = true;
        }
        o
    }

    /// The rules of the options window, over the data's.
    pub fn set_rules(&self, rules: &mut sim::rules::Rules) {
        rules.set_options(self.summons, !self.no_recharge);
        // The player's own AIs, a JSON object of texts by name; in network play everyone has
        // the game's only.
        if self.me.is_none()
            && let Some(own) = crate::storage::load("ais").and_then(|b| serde_json::from_slice::<std::collections::BTreeMap<String, String>>(&b).ok())
        {
            let own: Vec<(String, String)> = own.into_iter().map(|(name, text)| (format!("{name}.ia"), text)).collect();
            for e in rules.add_ais(own.iter().map(|(n, t)| (n.as_str(), t.as_str()))) {
                macroquad::prelude::warn!("{e}");
            }
        }
    }

    /// The setup screen's choices (see the page's menu), over those the caller has set.
    pub fn set_up(&self, rules: &sim::rules::Rules, setup: &mut sim::world::WorldSetup) {
        use sim::modes::Mode;
        let within = |n: usize, len: usize| (n - 1).min(len.saturating_sub(1));
        setup.map = self.map.clone();
        setup.mode = match &self.scenario {
            Some(path) => Mode::Scenario(path.clone()),
            None if self.battle => Mode::Battle { equipment: self.equipment.clone() },
            None => Mode::World,
        };
        if setup.mode != Mode::World {
            setup.map = None;
        }
        // Lands made by hand, or as the original did, have edges that do not join.
        if setup.map.is_some() || setup.mode != Mode::World {
            setup.torus = false;
            setup.landscape = sim::landscape::Landscape::Original;
        }
        if let Some(n) = self.nodes {
            // (as many as asked: see `WorldSetup::resources`)
            setup.resources = n.saturating_sub(1);
        }
        if self.battle {
            setup.fiefs.truncate(2);
        } else if !self.citizens.is_empty() {
            let fief = setup.fiefs[0].clone();
            setup.fiefs.resize(self.citizens.len(), fief);
        }
        let mut rng = sim::vb::Rnd::new(setup.seed);
        for (i, f) in setup.fiefs.iter_mut().enumerate() {
            let random = rng.below(rules.peoples.len() as i64) as usize;
            f.team = self.teams.get(i).copied().filter(|&t| t >= 1).unwrap_or(i as i64 + 1);
            match self.peoples.get(i) {
                Some(&n) if n >= 1 => f.people = within(n, rules.peoples.len()),
                Some(_) => f.people = random,
                None => {}
            }
            if let Some(&n) = self.citizens.get(i) {
                f.citizens = n;
            }
            if let Some(n) = self.epoch {
                f.epoch = within(n, rules.epochs.len());
            }
        }
        if let Some(n) = self.epoch_speed {
            setup.epoch_speed = within(n, rules.epoch_speeds.len());
        }
        if let Some(n) = self.stock {
            setup.start_resources = within(n, rules.start_resources.len());
        }
        setup.resurrections = self.resurrections.unwrap_or(setup.resurrections);
        setup.resurrection_speed = self.resurrection_speed.unwrap_or(setup.resurrection_speed);
        setup.bonus_xp = self.bonus_xp.unwrap_or(setup.bonus_xp);
        setup.castle_life_coef = self.castle_life.unwrap_or(setup.castle_life_coef);
    }

    /// The options that shape a new world: a saved game made with others is not resumed.
    pub fn setup_key(&self) -> String {
        let (ring, closed) = (if self.ring_roads { " ring" } else { "" }, if self.closed_edges { " closed" } else { "" });
        let greedy = if self.greedy_paths { " greedy" } else { "" };
        let direct = if self.direct_chase { " direct" } else { "" };
        let land = if self.original_land { " original-land" } else { "" };
        let towns = if self.scattered_towns { " scattered" } else { "" };
        let monsters = if self.waiting_monsters { " waiting" } else { "" };
        let mut key = format!("{:?} {:?} {:?} {:?} {:?} {:?}{ring}{closed}{land}{towns}{monsters}{greedy}{direct} {:?}", self.size, self.world, self.shape, self.seed, self.fiefs, self.villagers, self.players);
        // (only when there are any: the games saved before these options are still resumed)
        let more = (
            (self.battle, &self.scenario, &self.map, self.nodes),
            (&self.citizens, &self.peoples, &self.teams, &self.equipment),
            (self.epoch, self.epoch_speed, self.stock),
            (self.resurrections, self.resurrection_speed, self.bonus_xp, self.castle_life),
        );
        let more = format!("{more:?}");
        if more != NO_MORE {
            key += &more;
        }
        if !self.mods.is_empty() {
            key += &format!(" mods {}", self.mods.join("+"));
        }
        key
    }
}

/// What [`Options::setup_key`] leaves out: none of the options of the setup screen.
const NO_MORE: &str = "((false, None, None, None), ([], [], [], [[], []]), (None, None, None), (None, None, None, None))";

/// The numbers of a `+`-separated list; one that is not a number counts as 0.
fn list<T: std::str::FromStr + Default>(value: &str) -> Vec<T> {
    value.split('+').map(|v| v.parse().unwrap_or_default()).collect()
}

fn positive(value: &str) -> Option<f64> {
    value.parse::<f64>().ok().filter(|v| v.is_finite() && *v >= 0.0)
}

fn clamp_size(v: usize) -> usize {
    v.clamp(*SIZES.start(), *SIZES.end())
}

/// A character of `characters=`, None when it is not one.
fn character(s: &str) -> Option<sim::world::CharacterSetup> {
    let mut parts = s.splitn(6, ':');
    let race = parts.next()?.parse().ok()?;
    let female = match parts.next()? {
        "f" => true,
        "m" => false,
        _ => return None,
    };
    let look = parts.next()?.split(',').filter(|f| !f.is_empty()).map(str::to_owned).collect();
    let progress = parts.next().filter(|p| !p.is_empty()).and_then(sim::stats::Progress::parse);
    let treasures = parts.next().filter(|&t| t != "-");
    let ai = parts.next().filter(|a| !a.is_empty()).map(|a| format!("{a}.ia"));
    let mod_treasures = treasures.unwrap_or("").split(',').filter(|k| !k.is_empty() && k.parse::<usize>().is_err()).map(str::to_owned).collect();
    let treasures = treasures.map(|t| t.split(',').filter_map(|k| k.parse::<usize>().ok()?.checked_sub(1)).collect());
    Some(sim::world::CharacterSetup { race, female, look, progress, treasures, mod_treasures, ai })
}

/// Undoes `encodeURIComponent` (`%XX` bytes, UTF-8).
fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match (b[i], b.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(std::str::from_utf8(h).ok()?, 16).ok())) {
            (b'%', Some(v)) => {
                out.push(v);
                i += 3;
            }
            (c, _) => {
                out.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn characters_with_treasures() {
        let c = character("6:f:a.png,b.png:r=1,2:1,4").unwrap();
        assert_eq!((c.race, c.female, c.look.len()), (6, true, 2));
        assert_eq!(c.progress.map(|p| p.resources), Some(vec![1.0, 2.0]));
        assert_eq!(c.treasures, Some(vec![0, 3]));
        let none = character("6:m:a.png::").unwrap();
        assert_eq!((none.progress, none.treasures), (None, Some(vec![])));
        let more = character("6:m:a.png:O=magie~2.5:2,sylpack/pelle").unwrap();
        assert_eq!(more.progress.map(|p| p.mod_objects), Some(vec![("magie".to_owned(), 2.5)]));
        assert_eq!((more.treasures, more.mod_treasures), (Some(vec![1]), vec!["sylpack/pelle".to_owned()]));
        assert_eq!(character("6:m:a.png:r=1").unwrap().treasures, None);
        let led = character("6:m:a.png::-:Fondeur d'or").unwrap();
        assert_eq!((led.treasures, led.ai.as_deref()), (None, Some("Fondeur d'or.ia")));
    }

    #[test]
    fn older_games_keep_their_key() {
        assert!(!Options::default().setup_key().contains("[["));
        let battle = Options { battle: true, ..Default::default() };
        assert_ne!(battle.setup_key(), Options::default().setup_key());
    }
}
