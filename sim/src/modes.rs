//! The original's other ways to start a game than a custom world ("Monde personnalisé"): the
//! battlefield ("Champ de bataille", `Commencer`, spec/06-pregame.md §3.2) and the scenario
//! files (`.snr`, `Charger_Scenario`, spec/02-world.md §6.1). A scenario's script (`.scr`, only
//! those of the campaigns have one) is not run.

use crate::building::Building;
use crate::fief::Fief;
use crate::files::Files;
use crate::ini::vb_val;
use crate::perso::Perso;
use crate::rules::Rules;
use crate::terrain::Terrain;
use crate::vb::clng;
use crate::world::{ResourceNode, World, WorldSetup};

/// How a world starts.
#[derive(Debug, Clone, Default, PartialEq)]
pub enum Mode {
    /// "Monde personnalisé": fiefs with their castles.
    #[default]
    World,
    /// "Champ de bataille": the two armies are the setup's fiefs, which have no castle; the
    /// objects every soldier of each gets.
    Battle { equipment: [Vec<usize>; 2] },
    /// "Charger scénario": the file, in the assets.
    Scenario(String),
}

/// Rows of an army (`Champ de bataille`).
const ARMY_ROWS: usize = 20;
/// Tries to place a building of a scenario, where the original tried for ever.
const SITE_ATTEMPTS: usize = 200;
/// The scenario's rows of characters are so many pixels apart.
const ROW: i64 = 24;

impl World {
    fn empty_castle(rules: &Rules, people: usize) -> Building {
        let p = &rules.peoples[people];
        Building { w: p.castle_size.0, h: p.castle_size.1, entrance: p.castle_entrance, max_life: p.castle_max_life, ..Building::new(rules) }
    }

    /// `Commencer`, "NouvelleBataille".
    pub(crate) fn create_battle(&mut self, rules: &Rules, setup: &WorldSetup, world_type: usize, equipment: &[Vec<usize>; 2]) {
        self.create_citizens(rules);
        // (no castles: they never have any life)
        self.castles = self.fiefs.iter().map(|f| Self::empty_castle(rules, f.people)).collect();
        self.resources = vec![ResourceNode { x: 0, y: 0, kind: 0 }; setup.resources + 1];
        self.generate_terrain(rules, world_type);
        self.place_resources(rules);
        self.houses = (0..self.persos.len()).map(|i| Building { owner: i, ..Building::new(rules) }).collect();
        self.place_armies(rules, equipment);
    }

    /// The soldiers of a battlefield, face to face. Every one but the player's gets an enemy to
    /// attack and the battle's AI (`Bataille.ia`).
    fn place_armies(&mut self, rules: &Rules, equipment: &[Vec<usize>; 2]) {
        let first = self.persos.iter().filter(|p| p.fief == 0).count();
        let n = self.persos.len();
        let (width, height) = self.size();
        for i in 0..n {
            let army = usize::from(i >= first);
            let k = i - army * first;
            let p = &mut self.persos[i];
            if i == 0 {
                p.change_race(rules, &mut self.rng, 0, false);
            }
            let (w, h) = (p.w as i64, p.h as i64);
            let x = (k / ARMY_ROWS) as i64 * w + if army == 0 { 640 } else { 1640 };
            let y = (k % ARMY_ROWS) as i64 * h + 640;
            (p.x, p.y) = (x.min(width - w), y.min(height - h));
            p.dest = (p.x, p.y);
            p.set_visible(true);
            p.choose_ai = true;
            p.ai_file = "Bataille.ia".to_owned();
            for &o in &equipment[army] {
                p.add_new_object(rules, o);
                if let Some(object) = rules.objects.get(o).filter(|o| o.ammo_quantity > 0.0)
                    && let Ok(r) = usize::try_from(object.ammo)
                {
                    p.update_bonus(rules);
                    p.set_resource(r, p.max_resource(r));
                }
            }
        }
        // the player in the middle of its army
        let middle = first / 2;
        if middle > 0 {
            let (a, b) = ((self.persos[0].x, self.persos[0].y), (self.persos[middle].x, self.persos[middle].y));
            for (i, at) in [(0, b), (middle, a)] {
                let p = &mut self.persos[i];
                (p.x, p.y) = at;
                p.dest = at;
            }
        }
    }

    /// The soldiers' first targets, once they are as strong as they will be.
    pub(crate) fn start_battle(&mut self, rules: &Rules) {
        let first = self.persos.iter().filter(|p| p.fief == 0).count();
        let second = self.persos.len() - first;
        for i in 0..self.persos.len() {
            let p = &mut self.persos[i];
            p.attack = p.bonus_max[4] as f64;
            p.defense = p.bonus_max[5] as f64;
            if p.player && !p.ai || first == 0 || second == 0 {
                continue;
            }
            let enemy = if i < first { first + i % second } else { (i - first) % first };
            self.attack_perso(rules, i, enemy);
        }
    }

    fn size(&self) -> (i64, i64) {
        (self.terrain.width as i64 * 16, self.terrain.height as i64 * 16)
    }

    /// `Charger_Scenario`: what the lines of the file `path` say, in order.
    pub(crate) fn load_scenario(&mut self, rules: &Rules, files: &Files, path: &str) -> Result<(), String> {
        let text = files.text(path).ok_or_else(|| format!("missing scenario {path}"))?.to_lowercase();
        // (no edges that join: scenarios place things by the edges)
        let mut s = Scenario { width: 0, height: 0, terrain: 0, rows: 1 };
        for line in text.trim_start_matches('\u{feff}').lines().map(str::trim) {
            if line.starts_with('#') || line.is_empty() {
                continue;
            }
            if line == "debut" {
                if s.width == 0 || s.height == 0 || self.persos.is_empty() || self.fiefs.is_empty() {
                    return Err(format!("incomplete scenario {path}"));
                }
                self.begin_scenario(rules, &s);
            } else if line == "fin" {
                self.terrain.reshape();
            } else if let Some((key, value)) = line.split_once('=') {
                self.scenario_line(rules, &mut s, key.trim(), value.trim())
                    .ok_or_else(|| format!("scenario {path}: {line}"))?;
            }
        }
        if self.castles.is_empty() {
            return Err(format!("empty scenario {path}"));
        }
        // `Actualiser_Infos_Fiefs`, the summons and the characteristics' limits
        for f in &mut self.fiefs {
            f.citizens = 0;
            f.dead = 0;
        }
        for i in 0..self.persos.len() {
            self.persos[i].update_bonus(rules);
            let p = &mut self.persos[i];
            for b in 0..4 {
                p.bars[b] = p.bars[b].min(p.bonus_max[b] as f64);
            }
            p.attack = p.attack.min(p.bonus_max[4] as f64);
            p.defense = p.defense.min(p.bonus_max[5] as f64);
            let (chef, fief, dead) = (p.chef, p.fief, !p.alive());
            if let Ok(c) = usize::try_from(chef) {
                p.choose_ai = false;
                self.persos[c].soldiers += 1;
            } else {
                self.fiefs[fief].citizens += 1;
                self.fiefs[fief].dead += i64::from(dead);
            }
        }
        self.spatial = Default::default();
        Ok(())
    }

    /// The line `DEBUT`: the land, castles at random, and everybody somewhere on it.
    fn begin_scenario(&mut self, rules: &Rules, s: &Scenario) {
        let builds = self.terrain.builds;
        self.terrain = Terrain::with_torus(s.width, s.height, false);
        self.terrain.builds = builds;
        self.generate_terrain(rules, s.terrain.min(rules.world_types.len() - 1));
        self.place_castles_randomly();
        self.init_castles(rules);
        self.place_resources(rules);
        let (w, h) = self.size();
        let (cw, ch) = (self.castles[0].w as i64, self.castles[0].h as i64);
        for i in 0..self.persos.len() {
            let x = clng(self.rng.next() * (w - cw) as f64);
            let y = clng(self.rng.next() * (h - ch) as f64);
            let p = &mut self.persos[i];
            (p.x, p.y) = (x, y);
            p.stop();
        }
    }

    /// A line `key=value`; None when it asks for something the world does not have.
    fn scenario_line(&mut self, rules: &Rules, s: &mut Scenario, key: &str, value: &str) -> Option<()> {
        let (x, y) = value.split_once(',').unwrap_or((value, "0"));
        let (x, y) = (x.trim(), y.trim());
        let (nx, ny) = (vb_val(x), vb_val(y));
        let n = clng(nx);
        let count = n.max(0) as usize;
        match key {
            "nombre_fiefs" => {
                self.fiefs = (0..count).map(|_| Fief::new(rules, 0, 0, 0, 0)).collect();
                self.castles = (0..count).map(|_| Self::empty_castle(rules, 0)).collect();
                return Some(());
            }
            "nombre_ressources" => {
                self.resources = vec![ResourceNode { x: 0, y: 0, kind: 0 }; count];
                return Some(());
            }
            "nombre_persos" => {
                self.persos = (0..count)
                    .map(|i| {
                        let mut p = Perso::new(rules, &mut self.rng, 0, 0, false);
                        p.numero = i;
                        p.perso_target = i;
                        p.change_race(rules, &mut self.rng, 0, false);
                        p
                    })
                    .collect();
                self.houses = (0..count).map(|i| Building { owner: i, ..Building::new(rules) }).collect();
                self.ai_resize(count);
                self.ai.obstacle_distance = vec![0; self.fiefs.len()];
                return Some(());
            }
            "monde_largeur" => s.width = count,
            "monde_hauteur" => s.height = count,
            "type_terrain" => self.road = rules.world_types.get(count)?.road,
            "choix_terrain" => s.terrain = count,
            "epoque" => {
                for f in &mut self.fiefs {
                    f.epoch = (n - 1).clamp(0, rules.epochs.len() as i64 - 1) as usize;
                }
            }
            "rangees" => s.rows = n.max(1),
            _ => {
                // `Name(a-b)_property` or `Name(a)_property`
                let (name, rest) = key.split_once('(')?;
                let (range, property) = rest.split_once(')')?;
                let property = property.trim_start_matches('_');
                let total = if name.starts_with("fief") { self.fiefs.len() } else { self.persos.len() };
                let (min, max) = if range.trim() == "tous" {
                    (0, total as i64 - 1)
                } else {
                    let (a, b) = range.split_once('-').unwrap_or((range, range));
                    (clng(vb_val(a)) - 1, clng(vb_val(b)) - 1)
                };
                if name.starts_with("terrain_carre") {
                    self.scenario_rectangle(rules, s, name.ends_with("plein"), (min + 1, max + 1), (n, clng(ny)))?;
                    return Some(());
                }
                let to = min.max(0) as usize..(max + 1).max(0) as usize;
                if name.starts_with("decor") {
                    self.decor_create(rules, to.start.min(rules.decors.len() - 1), n as i32, clng(ny) as i32, None);
                } else if name.starts_with("fief") {
                    for f in to {
                        self.scenario_fief(rules, f, property, (nx, ny))?;
                    }
                } else if name.starts_with("perso") {
                    let mut at = (n, clng(ny));
                    for i in to.clone() {
                        self.scenario_perso(rules, s, i, i - to.start, property, x, (nx, ny), &mut at)?;
                    }
                } else if name.starts_with("maison") {
                    for h in to {
                        self.scenario_house(rules, h, property, (nx, ny))?;
                    }
                } else if name.starts_with("ressource") {
                    for r in to {
                        let node = self.resources.get_mut(r)?;
                        match property {
                            "type" => node.kind = (count.checked_sub(1)?).min(rules.terrain_resources.len() - 1),
                            "position" => (node.x, node.y) = (n as i32, clng(ny) as i32),
                            _ => {}
                        }
                    }
                }
            }
        }
        Some(())
    }

    /// `Terrain_CarreVide(a-b)=c,d` and `Terrain_CarrePlein`: the outline of the cells from
    /// (a, b) to (c, d), or all of them; the resources are then placed anew.
    fn scenario_rectangle(&mut self, rules: &Rules, s: &Scenario, full: bool, (a, b): (i64, i64), (c, d): (i64, i64)) -> Option<()> {
        let kind = u8::try_from(s.terrain).ok().filter(|&k| (k as usize) < rules.terrains.len())?;
        let (w, h) = (self.terrain.width as i64, self.terrain.height as i64);
        for y in b.max(0)..=d.min(h - 1) {
            for x in a.max(0)..=c.min(w - 1) {
                if full || x == a || x == c || y == b || y == d {
                    self.terrain.category_mut()[(y * w + x) as usize] = kind;
                }
            }
        }
        self.terrain.reshape();
        self.place_resources(rules);
        Some(())
    }

    fn scenario_fief(&mut self, rules: &Rules, f: usize, property: &str, (x, y): (f64, f64)) -> Option<()> {
        let n = clng(x);
        let fief = self.fiefs.get_mut(f)?;
        let castle = &mut self.castles[f];
        match property {
            "peuple" => {
                fief.people = usize::try_from(n - 1).ok().filter(|&p| p < rules.peoples.len())?;
                let p = &rules.peoples[fief.people];
                (castle.w, castle.h) = p.castle_size;
                castle.entrance = p.castle_entrance;
            }
            "equipe" => fief.team = n,
            "epoque" => fief.epoch = (n - 1).clamp(0, rules.epochs.len() as i64 - 1) as usize,
            "maxvie" => {
                castle.max_life = n;
                castle.set_life(x);
            }
            "vie" => {
                castle.set_life(x);
            }
            "ressources" => {
                for (r, res) in rules.resources.iter().enumerate() {
                    if res.epoch <= fief.epoch as i64 {
                        fief.set_resource(r, x);
                    }
                }
            }
            "position" => (castle.x, castle.y) = (n as i32, clng(y) as i32),
            // (`nom` never worked)
            _ => {}
        }
        Some(())
    }

    fn scenario_house(&mut self, rules: &Rules, h: usize, property: &str, (x, y): (f64, f64)) -> Option<()> {
        if h >= self.houses.len() {
            return None;
        }
        match property {
            "type" => {
                let epoch = self.fiefs[self.persos[h].fief].epoch as i64;
                let kind = if x == 0.0 {
                    // (the last one is never drawn)
                    loop {
                        let k = self.rng.below(rules.buildings.len() as i64 - 1) as usize;
                        let b = &rules.buildings[k];
                        if b.epoch - 1 <= epoch && !b.emperor && b.owner_race < 0 {
                            break k;
                        }
                    }
                } else {
                    let id = clng(x).to_string();
                    rules.buildings.iter().position(|b| b.id == id)?
                };
                // (no room left: no house, where the original searched for ever)
                if let Some((px, py)) = (0..SITE_ATTEMPTS).find_map(|_| self.house_site(rules, h, kind)) {
                    self.create_house(rules, h, px, py, kind, h);
                    self.persos[h].stop();
                    self.set_house_life(rules, h, self.houses[h].max_life as f64);
                }
            }
            "position" => {
                (self.houses[h].x, self.houses[h].y) = (clng(x) as i32, clng(y) as i32);
                self.spatial = Default::default();
            }
            "enfeu" => {
                if self.houses[h].visible() {
                    let life = clng(self.rng.next() * self.houses[h].max_life as f64 * 0.45).max(1);
                    self.set_house_life(rules, h, life as f64);
                }
            }
            "stock" => {
                let m = &mut self.houses[h];
                if m.max_stock > 0.0 {
                    let stock = (self.rng.next() * m.max_stock * x / 100.0).floor();
                    if m.factory && m.object_slots() > 0 {
                        for _ in 0..stock as i64 {
                            let slot = self.rng.below(m.object_slots() as i64) as usize;
                            m.set_object_stock(slot, m.object_stock(slot) + 1.0);
                        }
                    } else {
                        m.set_stock(stock);
                    }
                }
            }
            _ => {}
        }
        Some(())
    }

    /// A property of perso `i`, the `k`-th of the line's; `at`: where the next one stands.
    #[allow(clippy::too_many_arguments)]
    fn scenario_perso(&mut self, rules: &Rules, s: &Scenario, i: usize, k: usize, property: &str, text: &str, (x, y): (f64, f64), at: &mut (i64, i64)) -> Option<()> {
        let n = clng(x);
        if i >= self.persos.len() {
            return None;
        }
        let target = |last: usize| usize::try_from(n - 1).ok().filter(|&t| t < last);
        let bar = |name: &str| ["vie", "energie", "magie", "moral", "attaque", "defense"].iter().position(|&b| b == name);
        let (npersos, ncastles) = (self.persos.len(), self.castles.len());
        let p = &mut self.persos[i];
        match property {
            "ia" => p.ai = n != 0,
            "ia_equiper" => p.ai_equip = n,
            "ia_manger" => p.ai_eat = n != 0,
            "ia_pacifique" => p.ai_pacific = n != 0,
            "ia_temeraire" => p.ai_bold = n != 0,
            "fichier_ia" => {
                p.ai_file = text.to_owned();
                p.choose_ai = true;
            }
            "position" => {
                (p.x, p.y) = *at;
                p.set_visible(true);
                p.stop();
                at.1 += ROW;
                if (k as i64 + 1) % s.rows == 0 {
                    at.1 -= ROW * s.rows;
                    at.0 += ROW;
                }
            }
            "direction" => {
                let (tx, ty) = (p.x + n, p.y + clng(y));
                p.go_to(&self.terrain, tx, ty);
            }
            "allerchateau" => self.go_to_castle(rules, i, target(ncastles)?),
            "allermaison" => self.go_to_house(rules, i, target(npersos)?, false),
            "attaquerperso" => self.attack_perso(rules, i, target(npersos)?),
            "attaquerpersos" => {
                // (past the last one, the last one)
                let j = (target(npersos)? + k).min(npersos - 1);
                self.attack_perso(rules, i, j);
            }
            "attaquermaison" => self.attack_house(rules, i, target(npersos)?),
            "attaquerchateau" => self.attack_castle(rules, i, target(ncastles)?),
            "nom" => {
                let mut c = text.chars();
                p.name = c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default();
            }
            "chef" => {
                let c = target(npersos)?;
                if c != i {
                    let from = (self.persos[c].x, self.persos[c].y);
                    let p = &mut self.persos[i];
                    p.chef = c as i64;
                    p.chef_offset = (p.x - from.0, p.y - from.1);
                }
            }
            "vitesse" => p.speed = n,
            "effetattaque" => p.attack_effect = n - 1,
            "parole" => p.speaks = n != 0,
            "grade" => {
                let monsters = &rules.peoples[self.fiefs[p.fief].people].monsters;
                if let Some(m) = usize::try_from(n - 1).ok().and_then(|g| monsters.get(g)) {
                    p.change_race(rules, &mut self.rng, m.race, false);
                    if !m.ai_file.is_empty() {
                        p.ai_file.clone_from(&m.ai_file);
                        p.choose_ai = true;
                    }
                }
            }
            "race" => p.change_race(rules, &mut self.rng, target(rules.races.len())?, false),
            "sexe" => p.female = n != 0,
            "fief" => {
                let f = target(ncastles)?;
                let team = self.fiefs[f].team;
                let (race, ai_file) = self.draw_race(rules, self.fiefs[f].people);
                let p = &mut self.persos[i];
                (p.fief, p.team, p.castle_target) = (f, team, f);
                p.change_race(rules, &mut self.rng, race, false);
                if !ai_file.is_empty() {
                    p.ai_file = ai_file;
                    p.choose_ai = true;
                }
                p.attack = p.bonus_max[4] as f64;
                p.defense = p.bonus_max[5] as f64;
            }
            "dansunchateau" => {
                let c = target(ncastles)?;
                (p.x, p.y) = self.castles[c].entrance_for(p.w, p.h);
                p.set_visible(true);
                p.stop();
                p.in_own_castle = p.fief == c;
                p.in_castle = p.fief != c;
                p.castle_target = c;
            }
            "argent" => {
                let r = self.rng.next();
                p.set_money(if y == 0.0 { x } else { x - x * y / 100.0 + r * (x * y / 100.0) });
            }
            "ressource" if n == 0 => {
                let epoch = self.fiefs[p.fief].epoch as i64;
                let m = &self.houses[i];
                let product = if m.visible() { usize::try_from(rules.buildings[m.kind].product).ok() } else { None };
                let raw = product.and_then(|r| rules.resources.get(r)).map_or(-1, |r| r.raw);
                for (r, res) in rules.resources.iter().enumerate() {
                    let edible = res.edible;
                    if (edible || res.building_material || raw == r as i64) && res.epoch <= epoch {
                        p.set_resource(r, p.resource(r) + self.rng.next() * y);
                    }
                }
            }
            "ressource" => p.set_resource(target(rules.resources.len())?, y),
            "objet" => {
                let o = target(rules.objects.len())?;
                for _ in 0..clng(y).max(1) {
                    p.add_new_object(rules, o);
                }
            }
            "equipement" => {
                for _ in 0..=n {
                    if self.rng.next() < y / 100.0 {
                        // (the last one is never drawn)
                        let o = loop {
                            let o = self.rng.below(rules.objects.len() as i64 - 1) as usize;
                            if !rules.objects[o].secret {
                                break o;
                            }
                        };
                        p.add_new_object(rules, o);
                    }
                }
            }
            _ => {
                let max = property.strip_prefix("max");
                if let Some(b) = bar(max.unwrap_or(property)) {
                    if max.is_some() {
                        p.max[b] = n;
                        p.update_bonus(rules);
                    }
                    let v = if max.is_some() { p.bonus_max[b] as f64 } else { x };
                    match b {
                        4 => p.attack = v,
                        5 => p.defense = v,
                        _ => p.bars[b] = v,
                    }
                }
            }
        }
        Some(())
    }
}

/// What the lines read so far say of the ones to come.
struct Scenario {
    width: usize,
    height: usize,
    /// `Choix_terrain`: the world type of `DEBUT`, then the terrain that rectangles paint.
    terrain: usize,
    /// `Rangees`
    rows: i64,
}
