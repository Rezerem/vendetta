//! The battlefield and the scenarios. Needs the converted assets in `assets` (see
//! `assetconv`); skipped otherwise.

use sim::files::Files;
use sim::modes::Mode;
use sim::rules::Rules;
use sim::world::{CharacterSetup, FiefSetup, World, WorldSetup};
use std::path::Path;

fn load() -> Option<(Files, Rules)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../assets");
    if !root.exists() {
        eprintln!("no assets, skipping");
        return None;
    }
    let files = Files::from_dir(&root).unwrap();
    let rules = Rules::load(&files, "Francais").unwrap();
    Some((files, rules))
}

fn battle(soldiers: [usize; 2], equipment: [Vec<usize>; 2]) -> WorldSetup {
    WorldSetup {
        seed: 7,
        width: 192,
        height: 192,
        mode: Mode::Battle { equipment },
        fiefs: soldiers.iter().enumerate().map(|(i, &citizens)| FiefSetup { people: 0, team: i as i64 + 1, epoch: 0, citizens }).collect(),
        ..Default::default()
    }
}

#[test]
fn armies_fight() {
    let Some((files, rules)) = load() else { return };
    let axe = rules.objects.iter().position(|o| o.name == "Hache").unwrap();
    let mut w = World::create(&rules, &files, &battle([30, 25], [vec![axe], vec![]])).unwrap();
    assert_eq!(w.persos.iter().filter(|p| p.fief == 0).count(), 30);
    assert_eq!(w.persos.iter().filter(|p| p.fief == 1).count(), 25);
    assert!(w.castles.iter().all(|c| !c.visible()));
    let has = |p: &sim::perso::Perso| p.inventory.iter().chain(&p.equipped).flatten().any(|o| o.object == axe);
    assert!(w.persos[..30].iter().all(has), "everyone in the first army has an axe");
    assert!(!w.persos[30..].iter().any(has));
    assert_eq!(w.player, Some(0));
    assert!(!w.victorious(1) && !w.defeated(0));
    for _ in 0..3000 {
        w.step(&rules, &[]);
    }
    let dead = w.persos.iter().filter(|p| !p.alive()).count();
    eprintln!("dead after 3000 ticks: {dead}");
    assert!(dead > 5);
    // and it is saved and resumed
    let saved = w.save();
    assert_eq!(World::load(&rules, &saved).unwrap().digest(), w.digest());
}

#[test]
fn a_battle_is_won() {
    let Some((files, rules)) = load() else { return };
    let mut w = World::create(&rules, &files, &battle([60, 3], Default::default())).unwrap();
    for _ in 0..20_000 {
        w.step(&rules, &[]);
        if w.victorious(1) {
            return;
        }
    }
    panic!("no victory");
}

#[test]
fn equipment_is_kept_by_the_players_character() {
    let Some((files, rules)) = load() else { return };
    let axe = rules.objects.iter().position(|o| o.name == "Hache").unwrap();
    let race = 1;
    let look = rules.races[race].look_files[0].iter().filter(|l| !l.is_empty()).map(|l| l[0].clone()).collect();
    let characters = vec![Some(CharacterSetup { race, female: false, look, progress: None, treasures: None, mod_treasures: Vec::new(), ai: None })];
    let setup = WorldSetup { characters, names: vec!["Alix".into()], ..battle([10, 10], [vec![axe], vec![]]) };
    let w = World::create(&rules, &files, &setup).unwrap();
    let p = &w.persos[0];
    assert_eq!((p.race, p.name.as_str()), (race, "Alix"));
    assert!(p.inventory.iter().chain(&p.equipped).flatten().any(|o| o.object == axe));
}

#[test]
fn difficulty_and_resurrections() {
    let Some((files, rules)) = load() else { return };
    let easy = World::create(&rules, &files, &WorldSetup { seed: 3, ..Default::default() }).unwrap();
    // "Champion (Niv 20)"
    let setup = WorldSetup { seed: 3, bonus_xp: 4200.0, castle_life_coef: 2.0, resurrections: 3, resurrection_speed: 2.0, ..Default::default() };
    let hard = World::create(&rules, &files, &setup).unwrap();
    assert_eq!(hard.castles[0].max_life, easy.castles[0].max_life * 2);
    for (a, b) in easy.persos.iter().zip(&hard.persos) {
        assert_eq!(b.resurrections, 3);
        assert_eq!(b.resurrection_speed, a.resurrection_speed * 2.0);
        // (nor do some races learn: mechanical ones, animals…)
        if b.player || !b.gain_experience {
            assert_eq!(a.max, b.max);
        } else {
            // (defense takes less experience than attack for a level)
            assert_eq!(a.max.map(|m| m + 20)[..5], b.max[..5], "twenty levels more");
            assert!(b.max[5] >= a.max[5] + 20);
        }
    }
}

#[test]
fn all_scenarios_load() {
    let Some((files, rules)) = load() else { return };
    let mut scenarios: Vec<String> = files.list("Sauvegardes").iter().filter(|p| p.ends_with(".snr")).map(|p| p.to_string()).collect();
    scenarios.sort();
    for path in scenarios {
        let setup = WorldSetup { seed: 5, torus: true, mode: Mode::Scenario(path.clone()), ..Default::default() };
        let start = std::time::Instant::now();
        let mut w = World::create(&rules, &files, &setup).unwrap_or_else(|e| panic!("{path}: {e}"));
        let made = start.elapsed();
        assert!(!w.terrain.torus);
        assert_eq!(w.digest(), World::create(&rules, &files, &setup).unwrap().digest(), "{path}: deterministic");
        let player = w.player.unwrap_or_else(|| panic!("{path}: no player"));
        let houses = w.houses.iter().filter(|h| h.visible()).count();
        for _ in 0..200 {
            w.step(&rules, &[]);
        }
        let alive = w.persos.iter().filter(|p| p.alive()).count();
        eprintln!(
            "{path}: {}x{}, {} fiefs, {} persos ({alive} alive), {houses} houses, player {player} ({}), {made:?}, victory {}, defeat {}",
            w.terrain.width, w.terrain.height, w.fiefs.len(), w.persos.len(), w.persos[player].name, w.victorious(w.persos[player].team), w.defeated(player)
        );
    }
}

#[test]
fn a_bad_scenario_is_an_error() {
    let Some((mut files, rules)) = load() else { return };
    for text in ["", "nombre_fiefs=2\ndebut\nfin", "perso(3)_vie=2", "nombre_persos=1\nnombre_fiefs=1\nperso(1)_race=9999"] {
        files.insert("Sauvegardes/Scenarios/x.snr", text.as_bytes().to_vec());
        let mode = Mode::Scenario("Sauvegardes/Scenarios/x.snr".into());
        assert!(World::create(&rules, &files, &WorldSetup { mode, ..Default::default() }).is_err(), "{text:?}");
    }
}
