//! What a character has earned, as the menus show it: `sim::stats::Progress` written as a text,
//! `b=1,2;s=…;O=id~3`, the experience in each skill by group and the kills by race; those of
//! mods by their id, whether the mod is in use or not.

use std::collections::BTreeMap;

/// The groups of numbers: characteristics, special skills, resources, services, objects, kills.
pub const GROUP_COUNT: usize = 6;
const GROUPS: [&str; GROUP_COUNT] = ["b", "s", "r", "v", "o", "k"];
pub const STATS: usize = 0;
pub const OBJECTS: usize = 4;
pub const KILLS: usize = 5;
/// What each characteristic and skill starts with (`Parametres_Persos.ini`).
pub const BASE: i64 = 20;

#[derive(Default, Clone, Debug, PartialEq)]
pub struct Progress {
    pub groups: [Vec<f64>; 6],
    /// The skills of the objects of mods, then the kills of their races.
    pub objects: BTreeMap<String, f64>,
    pub kills: BTreeMap<String, f64>,
}

/// The levels in the skill of an object of a mod.
pub fn object_level(xp: f64) -> i64 {
    level(xp, coef(OBJECTS, 0))
}

/// The same, with the part of the way to the next one.
pub fn level_with_part(xp: f64, coef: f64) -> f64 {
    let whole = level(xp, coef) as f64;
    whole + ((xp / coef - whole * (whole + 1.0) / 2.0) / (whole + 1.0)).clamp(0.0, 0.9999)
}

/// The experience such a level takes.
pub fn xp_of(level: f64, coef: f64) -> f64 {
    let whole = level.floor();
    coef * (whole * (whole + 1.0) / 2.0 + level.fract() * (whole + 1.0))
}

/// The levels some experience is worth (`Gestion_Niveau`: the n-th takes n × `coef` more).
fn level(xp: f64, coef: f64) -> i64 {
    (((1.0 + 8.0 * xp / coef).sqrt() - 1.0) / 2.0 + 1e-9).floor() as i64
}

/// (the coefficients of sim/src/stats.rs)
pub fn coef(group: usize, i: usize) -> f64 {
    match (group, i) {
        (STATS, 4) => 400.0,
        (STATS, 5) => 250.0,
        (2, _) => 15.0,
        _ => 20.0,
    }
}

fn written(v: f64) -> String {
    ((v * 100.0).round() / 100.0).to_string()
}

impl Progress {
    pub fn parse(text: &str) -> Progress {
        let mut p = Progress::default();
        for (name, values) in text.split(';').filter_map(|g| g.split_once('=')) {
            let named = || values.split(',').filter_map(|v| v.split_once('~')).filter_map(|(id, n)| Some((id.to_owned(), n.parse().ok()?))).collect();
            match name {
                "O" => p.objects = named(),
                "K" => p.kills = named(),
                _ => {
                    if let Some(g) = GROUPS.iter().position(|g| *g == name) {
                        p.groups[g] = values.split(',').map(|v| v.parse().unwrap_or(0.0)).collect();
                    }
                }
            }
        }
        p
    }

    pub fn text(&self) -> String {
        let mut out = Vec::new();
        for (name, group) in GROUPS.iter().zip(&self.groups) {
            let mut values: Vec<String> = group.iter().map(|&v| written(v)).collect();
            while values.last().is_some_and(|v| v == "0") {
                values.pop();
            }
            if !values.is_empty() {
                out.push(format!("{name}={}", values.join(",")));
            }
        }
        for (name, group) in [("O", &self.objects), ("K", &self.kills)] {
            let values: Vec<String> = group.iter().map(|(id, &v)| (id, written(v))).filter(|(_, v)| v != "0").map(|(id, v)| format!("{id}~{v}")).collect();
            if !values.is_empty() {
                out.push(format!("{name}={}", values.join(",")));
            }
        }
        out.join(";")
    }

    /// Adds what is in `now` and was not in `last`.
    pub fn add_gains(&mut self, now: &Progress, last: &Progress) {
        for g in 0..GROUPS.len() {
            let n = self.groups[g].len().max(now.groups[g].len());
            self.groups[g].resize(n, 0.0);
            for (i, v) in now.groups[g].iter().enumerate() {
                self.groups[g][i] += (v - last.groups[g].get(i).unwrap_or(&0.0)).max(0.0);
            }
        }
        for (own, now, last) in [(&mut self.objects, &now.objects, &last.objects), (&mut self.kills, &now.kills, &last.kills)] {
            for (id, v) in now {
                *own.entry(id.clone()).or_default() += (v - last.get(id).unwrap_or(&0.0)).max(0.0);
            }
        }
    }

    /// With those of the mods in use at their places in the lists of names, whose `mod_id`s
    /// are `skills` and `races` (empty for the game's own); the others are left out.
    pub fn placed(mut self, skills: &[String], races: &[String]) -> Progress {
        for (group, named, ids) in [(OBJECTS, std::mem::take(&mut self.objects), skills), (KILLS, std::mem::take(&mut self.kills), races)] {
            for (id, v) in named {
                if let Some(i) = ids.iter().position(|x| *x == id) {
                    let n = self.groups[group].len().max(i + 1);
                    self.groups[group].resize(n, 0.0);
                    self.groups[group][i] = v;
                }
            }
        }
        self
    }

    pub fn xp(&self, group: usize, i: usize) -> f64 {
        self.groups[group].get(i).copied().unwrap_or(0.0)
    }

    pub fn level(&self, group: usize, i: usize) -> i64 {
        level(self.xp(group, i), coef(group, i))
    }

    fn total(&self, group: usize) -> i64 {
        (0..self.groups[group].len()).map(|i| self.level(group, i)).sum()
    }

    /// The levels in every skill.
    pub fn skill_levels(&self) -> i64 {
        (1..=OBJECTS).map(|g| self.total(g)).sum()
    }

    /// `Perso::level`.
    pub fn character_level(&self) -> i64 {
        (1.0 + 0.1 * self.total(STATS) as f64 + 0.01 * self.skill_levels() as f64 + 1e-9).floor() as i64
    }

    /// What it can spend on treasures (`Perso::fortune`).
    pub fn fortune(&self) -> i64 {
        self.skill_levels() / 12
    }

    pub fn all_kills(&self) -> i64 {
        self.groups[KILLS].iter().sum::<f64>() as i64
    }

    /// How good it is at something, for "Sélectionner": the level, the skills, the kills, then
    /// the first four characteristics.
    pub fn rank(&self, by: usize) -> f64 {
        match by {
            0 => 0.1 * self.total(STATS) as f64 + 0.01 * self.skill_levels() as f64,
            1 => self.skill_levels() as f64,
            2 => self.all_kills() as f64,
            n => self.level(STATS, n - 3) as f64,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn texts_and_levels() {
        let text = "b=20,0,60.5;r=15;k=0,2;O=sylpack/pelle~20";
        let p = Progress::parse(text);
        assert_eq!(p.text(), text);
        assert_eq!((p.level(STATS, 0), p.level(STATS, 2), p.level(2, 0)), (1, 2, 1));
        assert_eq!(p.skill_levels(), 1);
        // with the mod, its skill counts
        let ids = ["", "", "sylpack/pelle"].map(str::to_owned);
        let placed = p.placed(&ids, &[]);
        assert_eq!((placed.level(OBJECTS, 2), placed.skill_levels()), (1, 2));
    }
}
