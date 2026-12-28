//! The original's three player mods (`Mods/Vrac`), which the rules take in when asked.
//!
//! Needs the converted assets in `assets` (see `assetconv`); skipped otherwise.

use sim::files::Files;
use sim::params::{Kind, Params};
use sim::rules::{Rules, languages};
use sim::stats::Progress;
use sim::world::{CharacterSetup, FiefSetup, World, WorldSetup};
use std::path::Path;

fn load(mods: &[&str]) -> Option<(Files, Rules)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../assets");
    if !root.join("Mods").exists() {
        eprintln!("no mods in the assets, skipping");
        return None;
    }
    let mut files = Files::from_dir(&root).unwrap();
    files.set_mods(&mods.iter().map(|m| m.to_string()).collect::<Vec<_>>());
    let rules = Rules::load(&files, "Francais").unwrap();
    Some((files, rules))
}

const ALL: [&str; 3] = ["Magie effigique", "Magie shamanique", "SylPack"];

fn object(rules: &Rules, name: &str) -> usize {
    rules.objects.iter().position(|o| o.name == name).unwrap_or_else(|| panic!("{name}"))
}

/// Only what is chosen comes, after the game's own, which keeps its places.
#[test]
fn only_those_chosen() {
    let Some((files, plain)) = load(&[]) else { return };
    assert_eq!(files.available_mods(), ["magie effigique", "magie shamanique", "sylpack"]);
    let playable = |r: &Rules| r.races.iter().filter(|r| r.playable).map(|r| r.name[0].clone()).collect::<Vec<_>>();
    let (_, all) = load(&ALL).unwrap();
    let (_, syl) = load(&["sylpack"]).unwrap();
    let size = |r: &Rules| (r.races.len(), r.objects.len(), r.buildings.len(), r.item_skills.len(), r.peoples.len());
    let (n, a, s) = (size(&plain), size(&all), size(&syl));
    assert_eq!((a.0 - n.0, a.1 - n.1, a.2 - n.2, a.3 - n.3, a.4 - n.4), (11, 40, 2, 2, 1));
    assert_eq!((s.0 - n.0, s.1 - n.1, s.2 - n.2, s.3 - n.3, s.4 - n.4), (1, 25, 0, 0, 1));
    assert_eq!(playable(&plain).len(), 12);
    let more: Vec<String> = playable(&all).into_iter().filter(|r| !playable(&plain).contains(r)).collect();
    assert_eq!(more, ["Lutin", "Centaure"]);
    for (i, o) in plain.objects.iter().enumerate() {
        assert_eq!((&o.name, ""), (&all.objects[i].name, all.objects[i].mod_id.as_str()));
    }
    assert!(all.objects[n.1..].iter().all(|o| !o.mod_id.is_empty()) && all.races[n.0..].iter().all(|r| !r.mod_id.is_empty()));
}

/// What the mods refer to is what they mean.
#[test]
fn references() {
    let Some((_, r)) = load(&ALL) else { return };
    let summoned = |name: &str| r.races[r.objects[object(&r, name)].invocation as usize].name[0].as_str();
    for name in ["Petite effigie de vie", "Effigie de vie", "Grande effigie de vie", "Petite effigie de feu", "Effigie de feu", "Grande effigie de feu", "Petite effigie de mort", "Effigie de mort", "Grande effigie de mort", "Effigie supreme", "Géogolem"] {
        assert_eq!(summoned(name), name);
    }
    assert_eq!((summoned("Appeler ours"), summoned("Appeler tigre")), ("Ours", "Tigre"));
    let effigy = r.races.iter().find(|x| x.name[0] == "Effigie de vie").unwrap();
    assert_eq!(r.objects[effigy.objects[0]].name, "Projection revitalisante");
    let made = |name: &str| r.objects[r.objects[object(&r, name)].create_object[0] as usize].name.as_str();
    assert_eq!((made("Fourrure"), made("Capitalisme"), made("Expert en escrime")), ("Manteau de fourure", "Capitalisme", "Expert en escrime"));
    let has = |race: &str, name: &str| r.races.iter().find(|x| x.name[0] == race).unwrap().objects.contains(&object(&r, name));
    assert!(has("Elfe", "Transe de la flèche") && !has("Nain", "Transe de la flèche") && has("Nain", "Capitalisme") && has("Lutin", "Armure d'or"));
    let wolf = r.races.iter().find(|x| x.equipment.contains(&object(&r, "Fourrure")));
    assert!(wolf.is_some());
    let golems = r.peoples.last().unwrap();
    assert_eq!((golems.name.as_str(), r.races[golems.monsters[4].race].name[0].as_str()), ("Golems", "Géogolem"));
    let grove = r.buildings.iter().find(|b| b.name == "Bosquet").unwrap();
    assert_eq!(grove.objects.len(), 3);
    assert_eq!(r.buildings.iter().find(|b| b.name == "Atelier de sculpture").unwrap().objects.len(), 10);
}

/// Every image and sound the mods name is there.
#[test]
fn files_are_there() {
    let Some((files, r)) = load(&ALL) else { return };
    let mut missing = Vec::new();
    let mut check = |path: String| {
        if !files.exists(&path) {
            missing.push(path);
        }
    };
    for o in r.objects.iter().filter(|o| !o.mod_id.is_empty()) {
        check(format!("{}.bmp", o.image));
        for a in o.appearance.iter().filter(|a| a.contains('\\')) {
            check(a.clone());
        }
    }
    for b in &r.buildings {
        check(format!("{}.bmp", b.image));
        check(format!("Images/Boutons/Construire/{}.bmp", b.button_image));
    }
    for p in &r.peoples {
        check(format!("{}.bmp", p.image));
    }
    let params = Params::load(&files, "Francais").unwrap();
    let effect = params.list(Kind::Effets).last().unwrap();
    check(format!("Images/Effets/{}.bmp", effect.get("Fichier").unwrap()));
    check(format!("Sons/{}", effect.get("Son").unwrap()));
    assert!(missing.is_empty(), "{missing:#?}");
    for race in r.races.iter().filter(|r| !r.mod_id.is_empty() || r.playable) {
        for (sex, no) in [(0, race.no_male), (1, race.no_female)] {
            assert!(no || race.look_files[sex].iter().any(|l| !l.is_empty()), "{} {sex}", race.name[0]);
        }
    }
    assert!(files.exists(&r.races.iter().find(|r| r.name[0] == "Lutin").unwrap().portrait));
}

/// The mods' texts are in every language.
#[test]
fn translated() {
    let Some((files, french)) = load(&ALL) else { return };
    for l in languages(&files) {
        let r = Rules::load(&files, &l.folder).unwrap();
        for (o, f) in r.objects.iter().zip(&french.objects).filter(|(o, _)| !o.mod_id.is_empty()) {
            assert!(!o.name.is_empty() && !o.plural.is_empty(), "{} {}", l.suffix, f.name);
            assert_eq!(o.mod_id, f.mod_id);
            assert!(l.suffix == "FR" || f.description.is_empty() || o.description != f.description, "{} {}", l.suffix, f.name);
        }
        assert!(r.races.iter().all(|r| !r.name[0].is_empty()) && r.buildings.iter().all(|b| !b.name.is_empty()) && r.item_skills.iter().all(|s| !s.is_empty()));
    }
}

/// A character keeps what the mods gave it, whichever others there are.
#[test]
fn progress_by_name() {
    let Some((files, r)) = load(&ALL) else { return };
    let text = "b=100;o=0,20;k=1,2;O=magieshamanique~60;K=sylpack/géogolem~3";
    let progress = Progress::parse(text).unwrap();
    assert_eq!(progress.text(), text);
    let lutin = r.races.iter().position(|r| r.name[0] == "Lutin").unwrap();
    let look = r.races[lutin].look_files[0].iter().map(|l| l[0].clone()).collect();
    let c = CharacterSetup { race: lutin, female: false, look, progress: Some(progress), treasures: Some(vec![]), mod_treasures: vec![], ai: None };
    let setup = WorldSetup { seed: 5, characters: vec![Some(c)], ..Default::default() };
    let w = World::create(&r, &files, &setup).unwrap();
    let p = &w.persos[w.player.unwrap()];
    assert_eq!(p.race, lutin);
    let shaman = r.item_skill_ids.iter().position(|i| i == "magieshamanique").unwrap();
    assert_eq!(p.objects[shaman].xp.exp, 60.0);
    assert_eq!(p.progress(&r).text(), text);
}

/// Worlds with the mods run, all peoples among them, and go on from a save.
#[test]
fn worlds_run() {
    let Some((files, r)) = load(&ALL) else { return };
    let golems = r.peoples.len() - 1;
    for seed in [1, 2] {
        let fiefs = (0..4).map(|i| FiefSetup { people: if i % 2 == 0 { golems } else { i }, team: i as i64 + 1, epoch: 4, citizens: 50 }).collect();
        let setup = WorldSetup { seed, fiefs, ..Default::default() };
        let mut w = World::create(&r, &files, &setup).unwrap();
        for _ in 0..4000 {
            w.step(&r, &[]);
        }
        let mut again = World::load(&r, &w.save()).unwrap();
        for _ in 0..200 {
            w.step(&r, &[]);
            again.step(&r, &[]);
        }
        assert_eq!(w.save(), again.save());
        let first = r.objects.iter().position(|o| !o.mod_id.is_empty()).unwrap();
        let seen = w.persos.iter().flat_map(|p| p.inventory.iter().chain(&p.equipped).flatten()).filter(|i| i.object >= first).count();
        eprintln!("seed {seed}: {seen} objects of mods, {} houses of mods", w.houses.iter().filter(|h| h.kind >= r.buildings.len() - 2).count());
    }
}
