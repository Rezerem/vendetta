//! Characters as files, to exchange them or change them in a text editor: always in French (the
//! names of the original's data, which stand for the same whatever the rules' order), with the
//! scores the game shows (20 to begin with), their decimals being the way to the next level.

use super::characters::{SKILL_LISTS, STAT_NAMES, mod_names, treasures_of};
use super::data::Data;
use super::picker::Purpose;
use super::profile::{Character, Key, MAX_PEOPLES};
use super::progress::{BASE, KILLS, OBJECTS, Progress, STATS, coef, level_with_part, xp_of};
use super::{About, Menus, plain};
use macroquad::prelude::rand;
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;

const MAX_LEVEL: f64 = 1000.0;
const NAME: usize = 24;
/// The lines left out that are told, at most.
const TOLD: usize = 30;

fn look_name(path: &str) -> &str {
    let name = path.rsplit('/').next().unwrap_or(path);
    name.rsplit_once('.').map_or(name, |n| n.0)
}

fn character_file(data: &Data, c: &Character, out: &mut Vec<String>) {
    let Some(r) = data.race(c.race) else { return };
    let raw = Progress::parse(&c.progress);
    let p = raw.clone().placed(&data.menu.skill_ids, &data.menu.race_ids);
    let french = |list: &str| data.names_of("FR", list);
    let score = |group: usize, i: usize| {
        let v = BASE as f64 + level_with_part(p.xp(group, i), coef(group, i));
        (v * 1e4).round() / 1e4
    };
    let treasures = treasures_of(data, "FR", c.race);
    let own: Vec<Key> = c.treasures.clone().unwrap_or_else(|| treasures.iter().filter(|t| t.price == 0).map(|t| t.key.clone()).collect());
    out.push("[Personnage]".into());
    out.push(format!("Nom = {}", c.name));
    out.push(format!("Race = {}", r.name.get("FR").and_then(|n| n.first()).map_or("", String::as_str)));
    if !r.mods.is_empty() {
        out.push(format!("Mod = {}", mod_names(&r.mods)));
    }
    out.push(format!("Sexe = {}", if c.female { "Féminin" } else { "Masculin" }));
    out.push(format!("Equipe = {}", c.team.max(1)));
    out.extend(c.look.iter().enumerate().map(|(i, path)| format!("Apparence {} = {}", i + 1, look_name(path))));
    out.extend([String::new(), "[Caractéristiques]".into()]);
    out.extend(STAT_NAMES.iter().enumerate().map(|(i, name)| format!("{name} = {}", score(STATS, i))));
    out.extend([String::new(), "[Compétences]".into()]);
    for (g, list) in SKILL_LISTS.iter().enumerate() {
        out.extend(french(list).iter().enumerate().map(|(i, name)| format!("{name} = {}", score(g + 1, i))));
    }
    out.extend([String::new(), "[Trésors]".into()]);
    out.extend(treasures.iter().map(|t| format!("{} = {}", t.name, if own.contains(&t.key) { "oui" } else { "non" })));
    out.extend([String::new(), "[Bestiaire]".into()]);
    out.extend(p.groups[KILLS].iter().zip(french("races")).filter(|(n, _)| **n > 0.0).map(|(n, name)| format!("{name} = {n}")));
    out.push(String::new());
    // what it has from the mods that are off, by id
    let mut others: Vec<String> = raw.objects.iter().filter(|(id, _)| !data.menu.skill_ids.contains(id)).map(|(id, xp)| format!("compétence {id} = {xp}")).collect();
    others.extend(raw.kills.iter().filter(|(id, _)| !data.menu.race_ids.contains(id)).map(|(id, n)| format!("monstre {id} = {n}")));
    others.extend(c.treasures.iter().flatten().filter(|k| matches!(k, Key::Id(_)) && !treasures.iter().any(|t| t.key == **k)).map(|k| format!("trésor {k} = oui")));
    if !others.is_empty() {
        out.push("[Mods désactivés]".into());
        out.extend(others);
        out.push(String::new());
    }
}

pub fn write(data: &Data, all: &[&Character]) -> String {
    let mut lines: Vec<String> = [
        "; Vendetta - personnages. Ce fichier peut être modifié, puis importé dans le jeu.",
        "; Caractéristiques et compétences : 20 au départ, les décimales mènent au niveau suivant.",
        "; Trésors : oui ou non. Bestiaire : le nombre de monstres tués.",
        "",
    ]
    .map(str::to_owned)
    .into();
    for c in all {
        character_file(data, c, &mut lines);
    }
    lines.join("\r\n")
}

/// (written by hand: whatever the capitals, the accents and the spaces)
fn bare(s: &str) -> String {
    plain(&s.replace('’', "'")).split_whitespace().collect::<Vec<_>>().join(" ")
}

fn index_in(all: &[String], name: &str) -> Option<usize> {
    let name = bare(name);
    all.iter().position(|n| bare(n) == name)
}

fn number(v: &str) -> Option<f64> {
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let v = v.replace(',', ".");
    let (whole, part) = v.split_once('.').unwrap_or((&v, "0"));
    (digits(whole) && digits(part)).then(|| v.parse().ok()).flatten()
}

/// A line of a file: what is before its `=`, what is after, and all of it.
type Line<'a> = (&'a str, &'a str, &'a str);

/// The characters of a text, and the lines that say nothing the game knows.
pub struct Read {
    pub made: Vec<Character>,
    pub ignored: Vec<String>,
    /// How many there were.
    pub found: usize,
}

pub fn read(data: &Data, lang: &str, text: &str) -> Read {
    const SECTIONS: [&str; 6] = ["personnage", "caracteristiques", "competences", "tresors", "bestiaire", "mods desactives"];
    let mut found: Vec<HashMap<&str, Vec<Line>>> = Vec::new();
    let mut ignored = Vec::new();
    let mut section = None;
    for line in text.split(['\n', '\r']).map(|l| l.trim_start_matches('\u{feff}').trim()).filter(|l| !l.is_empty() && !l.starts_with([';', '#'])) {
        if let Some(title) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            let name = SECTIONS.into_iter().find(|s| *s == bare(title));
            if name == Some("personnage") {
                found.push(HashMap::new());
            }
            section = name.filter(|_| !found.is_empty());
            match (section, found.last_mut()) {
                (Some(s), Some(c)) => drop(c.entry(s).or_default()),
                _ => ignored.push(line.to_owned()),
            }
            continue;
        }
        match (section, found.last_mut(), line.split_once('=')) {
            (Some(s), Some(c), Some((k, v))) => c.entry(s).or_default().push((k.trim(), v.trim(), line)),
            _ => ignored.push(line.to_owned()),
        }
    }
    let made = found.iter().filter_map(|s| character(data, lang, s, &mut ignored)).collect();
    Read { made, ignored, found: found.len() }
}

fn character(data: &Data, lang: &str, s: &HashMap<&str, Vec<Line>>, ignored: &mut Vec<String>) -> Option<Character> {
    let lines = |name: &str| s.get(name).map_or(&[][..], Vec::as_slice);
    let mut own: HashMap<String, &str> = HashMap::new();
    for &(k, v, line) in lines("personnage") {
        let k = bare(k);
        if !["nom", "race", "mod", "sexe", "equipe"].contains(&k.as_str()) && k.strip_prefix("apparence ").is_none_or(|n| n.parse::<usize>().is_err()) {
            ignored.push(line.to_owned());
        }
        own.insert(k, v);
    }
    let of = |k: &str| own.get(k).copied().unwrap_or_default();
    let name: String = of("nom").replace(|c| "\\/:*?\"<>|.".contains(c) || (c as u32) < 32, " ").split_whitespace().collect::<Vec<_>>().join(" ");
    let name = name.chars().take(NAME).collect::<String>().trim().to_owned();
    let race = data.races.iter().find(|r| r.name.get("FR").is_some_and(|n| index_in(n, of("race")).is_some()));
    let Some(r) = race.filter(|_| !name.is_empty()) else {
        let why = |s: &str| data.tr(lang, s).to_owned();
        let what = if race.is_some() {
            why("Entrez un nom.")
        } else {
            format!("{} ({})", why(if own.contains_key("mod") { "race d'un mod désactivé" } else { "race inconnue" }), own.get("mod").unwrap_or(&of("race")))
        };
        ignored.push(format!("{} : {what}", if name.is_empty() { "?" } else { &name }));
        return None;
    };
    let female = r.female && (!r.male || bare(of("sexe")).starts_with('f'));
    // (a look this race has not: another one)
    let look = r.looks[female as usize].iter().filter(|l| !l.is_empty()).enumerate().map(|(i, all)| {
        let wanted = bare(look_name(of(&format!("apparence {}", i + 1))));
        all.iter().find(|path| bare(look_name(path)) == wanted).unwrap_or_else(|| &all[rand::gen_range(0, all.len())]).clone()
    });
    let look = look.collect();

    let mut p = Progress::default();
    // (what mods added goes by its id)
    let mut put = |group: usize, i: usize, v: f64| {
        let (ids, named) = match group {
            OBJECTS => (&data.menu.skill_ids, &mut p.objects),
            _ => (&data.menu.race_ids, &mut p.kills),
        };
        if let Some(id) = ids.get(i).filter(|id| !id.is_empty() && group >= OBJECTS) {
            named.insert(id.clone(), v);
            return;
        }
        let n = p.groups[group].len().max(i + 1);
        p.groups[group].resize(n, 0.0);
        p.groups[group][i] = v;
    };
    let stats = STAT_NAMES.map(str::to_owned);
    let skill = |k: &str| SKILL_LISTS.iter().enumerate().find_map(|(g, list)| Some((g + 1, index_in(data.names_of("FR", list), k)?)));
    let scores = lines("caracteristiques").iter().map(|l| (index_in(&stats, l.0).map(|i| (STATS, i)), l)).chain(lines("competences").iter().map(|l| (skill(l.0), l)));
    for (place, &(_, v, line)) in scores {
        match (place, number(v)) {
            (Some((group, i)), Some(n)) => put(group, i, xp_of((n - BASE as f64).clamp(0.0, MAX_LEVEL), coef(group, i))),
            _ => ignored.push(line.to_owned()),
        }
    }
    for &(k, v, line) in lines("bestiaire") {
        match (index_in(data.names_of("FR", "races"), k), v.parse::<u32>().ok().filter(|n| *n <= 999_999_999)) {
            (Some(i), Some(n)) => put(KILLS, i, n as f64),
            _ => ignored.push(line.to_owned()),
        }
    }
    let mut extra = Vec::new();
    for &(k, v, line) in lines("mods desactives") {
        let (kind, id) = k.split_once(' ').map_or((String::new(), ""), |(kind, id)| (bare(kind), id.trim()));
        let fine = !id.is_empty() && !id.contains([',', ';', ':', '~', '+', '&', '%']);
        match (kind.as_str(), number(v)) {
            ("competence", Some(n)) if fine => drop(p.objects.insert(id.to_owned(), n)),
            ("monstre", Some(n)) if fine => drop(p.kills.insert(id.to_owned(), n.floor())),
            ("tresor", _) if fine => extra.push(Key::Id(id.to_owned())),
            _ => ignored.push(line.to_owned()),
        }
    }
    let treasures = s.get("tresors").map(|lines| {
        let all = treasures_of(data, "FR", r.index);
        let names: Vec<String> = all.iter().map(|t| t.name.clone()).collect();
        let mut wanted = HashSet::new();
        for &(k, v, line) in lines {
            match (index_in(&names, k), bare(v).as_str()) {
                (Some(i), "oui" | "1") => drop(wanted.insert(i)),
                (Some(_), "non" | "0") => {}
                _ => ignored.push(line.to_owned()),
            }
        }
        // (those its fortune pays for)
        let mut fortune = p.clone().placed(&data.menu.skill_ids, &data.menu.race_ids).fortune();
        let mut own = Vec::new();
        for (_, t) in all.into_iter().enumerate().filter(|(i, _)| wanted.contains(i)) {
            if t.price > fortune {
                let lacking = super::data::of(&data.menu.fortune, lang).and_then(|w| w.get(2)).map_or("", String::as_str);
                ignored.push(format!("{name} : {} = oui ({lacking} {})", t.name, t.price));
            } else {
                fortune -= t.price;
                own.push(t.key);
            }
        }
        own.extend(extra);
        own
    });
    let team = number(of("equipe")).map_or(1, |n| n as i64).clamp(1, MAX_PEOPLES as i64);
    Some(Character { name, race: r.index, mods: r.mods.clone(), female, look, progress: p.text(), team, treasures })
}

/// UTF-8, or else as older Windows' editors write.
fn decoded(bytes: &[u8]) -> String {
    const ABOVE: [char; 32] = [
        '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8D}', 'Ž', '\u{8F}', '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9D}', 'ž', 'Ÿ',
    ];
    std::str::from_utf8(bytes).map_or_else(|_| bytes.iter().map(|&b| if (0x80..0xA0).contains(&b) { ABOVE[b as usize - 0x80] } else { b as char }).collect(), str::to_owned)
}

/// An import going on: it may ask about some of the characters.
#[derive(Default)]
pub struct Import {
    left: VecDeque<Character>,
    added: Vec<String>,
    told: Vec<String>,
}

impl Menus {
    pub(super) fn export_characters(&mut self) {
        let names = self.selected();
        let all: Vec<&Character> = self.p.characters.iter().filter(|c| names.contains(&c.name) && self.available(c)).collect();
        let name = match &all[..] {
            [] => return,
            [one] => one.name.clone(),
            _ => format!("{} personnages", all.len()),
        };
        let text = write(&self.data, &all);
        self.pick_save(&format!("Vendetta - {name}.txt"), Purpose::Save(text.into_bytes()));
    }

    pub(super) fn import_files(&mut self, paths: &[PathBuf]) {
        if paths.is_empty() {
            return;
        }
        let mut import = Import::default();
        for path in paths {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            let bytes = match std::fs::read(path) {
                Ok(bytes) => bytes,
                Err(e) => {
                    import.told.push(format!("{name} : {e}"));
                    continue;
                }
            };
            let Read { made, ignored, found } = read(&self.data, &self.p.language, &decoded(&bytes));
            if found == 0 {
                import.told.push(format!("{} {name}", self.t("Ce fichier ne contient aucun personnage :")));
                continue;
            }
            if !ignored.is_empty() {
                import.told.push(self.t("Lignes ignorées :"));
                import.told.extend(ignored.iter().take(TOLD).map(|l| format!("  {l}")));
                if ignored.len() > TOLD {
                    import.told.push("  …".into());
                }
            }
            import.left.extend(made);
        }
        self.import = Some(import);
        self.go_on_import(None);
    }

    fn position_of(&self, name: &str) -> Option<usize> {
        let name = name.to_lowercase();
        self.p.characters.iter().position(|c| c.name.to_lowercase() == name)
    }

    /// `answer`: what to do of the next one, whose name is taken: replace it, keep both, or
    /// leave it.
    pub(super) fn go_on_import(&mut self, mut answer: Option<usize>) {
        let Some(mut import) = self.import.take() else { return };
        while let Some(mut c) = import.left.pop_front() {
            if let Some(at) = self.position_of(&c.name) {
                match answer.take() {
                    None => {
                        let text = format!("{} {}\n\n{}", c.name, self.t("existe déjà."), self.t("Remplacer efface la progression actuelle de ce personnage."));
                        let buttons = ["Remplacer", "Garder les deux", "Ignorer"].map(|s| self.t(s)).into();
                        import.left.push_front(c);
                        self.import = Some(import);
                        let title = self.t("Importer des personnages");
                        return self.ask(title, text, buttons, None, About::Import);
                    }
                    Some(0) => {
                        c.name = self.p.characters[at].name.clone();
                        import.added.push(c.name.clone());
                        self.p.characters[at] = c;
                        self.dirty = true;
                        continue;
                    }
                    Some(1) => {
                        let stem = c.name.clone();
                        let mut n = 2;
                        while self.position_of(&c.name).is_some() {
                            let end = n.to_string();
                            c.name = format!("{} {n}", stem.chars().take(NAME - 1 - end.len()).collect::<String>());
                            n += 1;
                        }
                    }
                    Some(_) => continue,
                }
            }
            import.added.push(c.name.clone());
            self.p.characters.push(c);
            self.dirty = true;
        }
        let mut lines = vec![match import.added.last() {
            Some(_) => format!("{} {}", self.t("Personnages importés :"), import.added.join(", ")),
            None => self.t("Aucun personnage importé."),
        }];
        if !import.told.is_empty() {
            lines.push(String::new());
            lines.extend(import.told);
        }
        if let Some(last) = import.added.pop() {
            self.choose_character(last);
            self.making = false;
        }
        let title = self.t("Importer des personnages");
        self.ask(title, lines.join("\n"), vec!["OK".into()], None, About::Nothing);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_by_hand() {
        assert_eq!(["20", "21,5", "21.25", "", "-3", "1e3", "2.", "abc"].map(number), [Some(20.0), Some(21.5), Some(21.25), None, None, None, None, None]);
        assert_eq!(bare("  Défense  d’Épée "), "defense d'epee");
        assert_eq!(decoded(b"\xC9p\xE9e \x92"), "Épée ’");
    }

    /// With the converted assets, where they are.
    #[test]
    fn a_character_comes_back_as_it_was() {
        let Ok(files) = sim::files::Files::from_dir(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../assets")) else { return };
        let mut source = super::super::data::Source::new(files);
        let data = Data::load(&mut source, &["magie_effigique", "sylpack"].map(str::to_owned)).unwrap();
        let r = data.races.iter().find(|r| r.female && !r.mods.is_empty()).or_else(|| data.races.iter().find(|r| r.female)).unwrap();
        let mut c = Character {
            name: "Zoé d'Or".into(),
            race: r.index,
            mods: r.mods.clone(),
            female: true,
            look: r.looks[1].iter().filter(|l| !l.is_empty()).map(|l| l[l.len() - 1].clone()).collect(),
            progress: "b=130,20,0,0,400,250;r=90000,0,75;o=0,0,300;k=0,4;O=ailleurs/arc~42;K=ailleurs/ours~3".into(),
            team: 3,
            treasures: Some(treasures_of(&data, "FR", r.index).into_iter().filter(|t| t.price < 5).map(|t| t.key).chain([Key::Id("ailleurs/bague".into())]).collect()),
        };
        let id = data.menu.skill_ids.iter().find(|id| !id.is_empty()).expect("a skill of the mod").clone();
        c.progress = Progress { objects: [(id, 60.0), ("ailleurs/arc".to_owned(), 42.0)].into(), ..Progress::parse(&c.progress) }.text();
        let text = write(&data, &[&c, &c]);
        let back = read(&data, "FR", &text);
        assert_eq!((back.found, back.ignored.len()), (2, 0), "{:?}", back.ignored);
        let near = |a: &Progress, b: &Progress| a.groups.iter().zip(&b.groups).all(|(a, b)| (0..a.len().max(b.len())).all(|i| (a.get(i).unwrap_or(&0.0) - b.get(i).unwrap_or(&0.0)).abs() < 0.2));
        let (had, has) = (Progress::parse(&c.progress), Progress::parse(&back.made[0].progress));
        assert!(near(&had, &has), "{} -> {}", c.progress, back.made[0].progress);
        assert_eq!((had.kills, had.objects.len()), (has.kills, has.objects.len()));
        assert_eq!(Character { progress: String::new(), ..back.made[1].clone() }, Character { progress: String::new(), ..c });
        // what is not known is told
        let bad = read(&data, "FR", "bonjour\n[Personnage]\nNom = Bob\nRace = humain\nTaille = 3\n[Compétences]\nCuisine = 3\n[Personnage]\nNom = Al\nRace = Martien\n");
        assert_eq!((bad.found, bad.made.len(), bad.ignored), (2, 1, ["bonjour", "Taille = 3", "Cuisine = 3", "Al : race inconnue (Martien)"].map(str::to_owned).to_vec()));
    }
}
