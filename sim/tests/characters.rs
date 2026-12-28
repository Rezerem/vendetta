//! The characters human players make to play as (`WorldSetup::characters`).
//!
//! Needs the converted assets in `assets` (see `assetconv`); skipped otherwise.

use sim::files::Files;
use sim::perso::Look;
use sim::rules::Rules;
use sim::world::{CharacterSetup, World, WorldSetup};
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

/// A character of `race` and sex, with the last file of each of its lists.
fn character(rules: &Rules, race: usize, female: bool) -> CharacterSetup {
    let look = rules.races[race].look_files[female as usize].iter().filter(|l| !l.is_empty()).map(|l| l.last().unwrap().clone()).collect();
    CharacterSetup { race, female, look, progress: None, treasures: None, mod_treasures: Vec::new(), ai: None }
}

fn player(rules: &Rules, files: &Files, characters: Vec<Option<CharacterSetup>>) -> sim::perso::Perso {
    let setup = WorldSetup { seed: 3, names: vec!["Alix".into()], characters, ..Default::default() };
    let w = World::create(rules, files, &setup).unwrap();
    w.persos[w.player.unwrap()].clone()
}

/// The citizen taken over becomes the character: race, sex, look; with layers or a sheet.
#[test]
fn takes_the_character() {
    let Some((files, rules)) = load() else { return };
    let plain = player(&rules, &files, vec![]);
    for whole in [false, true] {
        let race = (0..rules.races.len())
            .find(|&r| rules.races[r].playable && rules.races[r].whole_sheet == whole && r != plain.race && !rules.races[r].no_female)
            .unwrap();
        let c = character(&rules, race, true);
        let p = player(&rules, &files, vec![Some(c.clone())]);
        assert_eq!((p.race, p.female, p.name.as_str()), (race, true, "Alix"));
        let want = if whole { Look::Sheet(c.look[0].clone()) } else { Look::Layers(c.look.clone()) };
        assert_eq!(p.look, want);
        assert_eq!((p.w, p.h), rules.races[race].size);
    }
}

/// A character the rules do not allow leaves the citizen as it is.
#[test]
fn keeps_the_citizen_otherwise() {
    let Some((files, rules)) = load() else { return };
    let plain = player(&rules, &files, vec![]);
    let human = (0..rules.races.len()).find(|&r| rules.races[r].playable && !rules.races[r].whole_sheet).unwrap();
    let not_playable = (0..rules.races.len()).find(|&r| !rules.races[r].playable).unwrap();
    let only_female = (0..rules.races.len()).find(|&r| rules.races[r].playable && rules.races[r].no_male).unwrap();
    let mut wrong_look = character(&rules, human, false);
    wrong_look.look[0] = "images/persos/nowhere.png".into();
    let mut short = character(&rules, human, false);
    short.look.pop();
    for c in [character(&rules, not_playable, false), character(&rules, only_female, false), wrong_look, short] {
        let p = player(&rules, &files, vec![Some(c.clone())]);
        assert_eq!((p.race, p.female, &p.look), (plain.race, plain.female, &plain.look), "{c:?}");
    }
}

/// What a character kept from its earlier games: the XP its bars and skills earned, with the
/// levels it earned with them, and its bestiary; its bars as full as a new one's.
#[test]
fn keeps_its_progress() {
    use sim::stats::{Progress, Trained};
    let Some((files, rules)) = load() else { return };
    let race = (0..rules.races.len()).find(|&r| rules.races[r].playable && rules.races[r].experience && !rules.races[r].whole_sheet).unwrap();
    let mut trained = player(&rules, &files, vec![Some(character(&rules, race, false))]);
    for (t, gain) in [(Trained::Bar(0), 500.0), (Trained::Bar(4), 3000.0), (Trained::Special(2), 70.0), (Trained::Resource(3), 55.5), (Trained::Service(1), 12.25), (Trained::Object(5), 99.0)] {
        trained.train(&rules, t, gain);
    }
    trained.bestiary[2] = 7;
    let progress = trained.progress(&rules);
    assert_eq!(Progress::parse(&progress.text()).map(|p| p.text()), Some(progress.text()));
    let mut c = character(&rules, race, false);
    c.progress = Some(progress.clone());
    let p = player(&rules, &files, vec![Some(c)]);
    assert_eq!(p.progress(&rules), progress);
    assert_eq!(p.max, trained.max);
    assert!(p.max[0] > player(&rules, &files, vec![Some(character(&rules, race, false))]).max[0]);
    let levels = |p: &sim::perso::Perso| (p.bar_xp.map(|x| x.level), [&p.special, &p.resource_skills, &p.services, &p.objects].map(|v| v.iter().map(|s| (s.carac, s.xp.level)).collect::<Vec<_>>()));
    assert_eq!(levels(&p), levels(&trained));
    assert_eq!(p.bars[0], p.bonus_max[0] as f64);
    assert_eq!(p.bestiary[2], 7);
}

/// The treasures a character takes along: the free ones unless it chose, and no more than its
/// fortune pays; whatever they are, the game goes on with them.
#[test]
fn takes_its_treasures() {
    use sim::stats::Progress;
    let Some((files, rules)) = load() else { return };
    let price = |o: usize| rules.objects[o].talent_price;
    let owned = |p: &sim::perso::Perso, o: usize| p.inventory.iter().chain(&p.equipped).flatten().any(|it| it.object == o);
    for race in (0..rules.races.len()).filter(|&r| rules.races[r].playable) {
        let objects = &rules.races[race].objects;
        let mut c = character(&rules, race, rules.races[race].no_male);
        // new: no fortune
        c.treasures = Some((0..objects.len()).collect());
        let p = player(&rules, &files, vec![Some(c.clone())]);
        assert_eq!(p.fortune(), 0);
        assert!(objects.iter().all(|&o| price(o) <= 0 || !owned(&p, o)), "race {race}");
        // each one alone, then all of them, with the fortune for it
        if !rules.races[race].experience {
            continue;
        }
        c.progress = Some(Progress { resources: vec![1e6; rules.resources.len()], ..Default::default() });
        for chosen in (0..objects.len()).map(|k| vec![k]).chain([(0..objects.len()).collect()]) {
            c.treasures = Some(chosen.clone());
            let setup = WorldSetup { seed: 3, characters: vec![Some(c.clone())], ..Default::default() };
            let mut w = World::create(&rules, &files, &setup).unwrap();
            let p = &w.persos[w.player.unwrap()];
            assert!(p.fortune() > 500);
            if let [k] = chosen[..] {
                // (those used at once are gone, or worn)
                let o = objects[k];
                assert!(owned(p, o) || rules.objects[o].auto_use, "race {race}: {}", rules.objects[o].name);
                assert!(objects.iter().all(|&other| other == o || !owned(p, other)), "race {race}");
            }
            for _ in 0..30 {
                w.step(&rules, &[]);
            }
        }
    }
}

/// The text of a progress: short, and only numbers.
#[test]
fn progress_text() {
    use sim::stats::Progress;
    let p = Progress { bars: vec![1.0, 0.5, 0.0, 0.0], special: vec![0.0; 4], resources: vec![], services: vec![0.126], objects: vec![], bestiary: vec![0, 3, 0], ..Default::default() };
    assert_eq!(p.text(), "b=1,0.5;v=0.13;k=0,3");
    assert_eq!(Progress::parse("b=1,0.5;v=0.13;k=0,3").map(|p| p.text()), Some(p.text()));
    for bad in ["b=x", "q=1", "b=-1", "k=1.5", "b"] {
        assert_eq!(Progress::parse(bad), None, "{bad}");
    }
    assert_eq!(Progress::parse(""), Some(Progress::default()));
}

/// The arrow keys walk the character a step at a time, as long as they are held, within the
/// map.
#[test]
fn arrow_keys() {
    use sim::orders::Order;
    let Some((files, rules)) = load() else { return };
    let setup = WorldSetup { seed: 3, ..Default::default() };
    let mut w = World::create(&rules, &files, &setup).unwrap();
    let perso = w.player.unwrap();
    let start = (w.persos[perso].x, w.persos[perso].y);
    for _ in 0..20 {
        w.step(&rules, &[Order::Step { perso, dx: 1, dy: -1 }]);
    }
    let (x, y) = (w.persos[perso].x, w.persos[perso].y);
    assert!(x > start.0 + 20 && y < start.1 - 20, "{start:?} → {:?}", (x, y));
    // released: it stops right away
    for _ in 0..10 {
        w.step(&rules, &[]);
    }
    let p = &w.persos[perso];
    assert!((p.x - x).abs() <= 2 * p.bonus_move + 2 && (p.y - y).abs() <= 2 * p.bonus_move + 2);
    // a bad direction is no order
    w.step(&rules, &[Order::Step { perso, dx: 2, dy: 0 }]);
}

/// Several characters selected for a game: the AI plays the companions until the player
/// switches to one, and then the one it left.
#[test]
fn switches_between_companions() {
    use sim::world::Order;
    let Some((files, rules)) = load() else { return };
    let races: Vec<usize> = (0..rules.races.len()).filter(|&r| rules.races[r].playable && !rules.races[r].no_female).take(3).collect();
    let characters = races.iter().map(|&r| Some(character(&rules, r, true))).collect();
    let names: Vec<String> = ["Alix", "Zoé", "Noa"].map(String::from).to_vec();
    let setup = WorldSetup { seed: 3, names: names.clone(), characters, players: vec![0, 0, 1], companions: 2, ..Default::default() };
    let mut w = World::create(&rules, &files, &setup).unwrap();
    let at: Vec<usize> = names.iter().map(|n| w.persos.iter().position(|p| p.player && p.name == *n).unwrap()).collect();
    assert_eq!(at.iter().map(|&i| (w.persos[i].race, w.persos[i].fief)).collect::<Vec<_>>(), [(races[0], 0), (races[1], 0), (races[2], 1)]);
    let ai = |w: &World| at.iter().map(|&i| w.persos[i].ai).collect::<Vec<_>>();
    assert_eq!((w.player, ai(&w)), (Some(at[0]), vec![false, true, true]));

    // left alone, the player's character stays there and its companions find something to do
    let start: Vec<_> = at.iter().map(|&i| (w.persos[i].x, w.persos[i].y)).collect();
    let mut moved = [false; 3];
    for _ in 0..600 {
        w.step(&rules, &[]);
        for k in 0..3 {
            moved[k] |= (w.persos[at[k]].x, w.persos[at[k]].y) != start[k];
        }
    }
    assert_eq!(moved, [false, true, true]);

    w.step(&rules, &[Order::Switch { perso: at[0], to: at[2] }]);
    assert_eq!((w.player, ai(&w)), (Some(at[2]), vec![true, true, false]));
    // who is played is saved with the game
    let mut w = World::load(&rules, &w.save()).unwrap();
    assert_eq!((w.player, ai(&w)), (Some(at[2]), vec![true, true, false]));
    // only to one of one's own
    let stranger = w.persos.iter().position(|p| !p.player).unwrap();
    w.step(&rules, &[Order::Switch { perso: at[2], to: stranger }, Order::Switch { perso: at[2], to: usize::MAX }]);
    assert_eq!((w.player, ai(&w)), (Some(at[2]), vec![true, true, false]));
}

/// The player's own AI files: a character follows the one it was given, whatever becomes of
/// the list of files between two sessions.
#[test]
fn follows_its_own_ai() {
    let Some((files, plain)) = load() else { return };
    let text = |last: &str| format!("#Mine\r\nEquiper_0\r\n\r\n{}#Fin\r\n", (1..=5).map(|a| format!("Age_{a}\r\n#\r\nRessource_1=5\r\n{last}\r\n\r\n")).collect::<String>());
    let (patrol, work) = (text("Patrouiller"), text("Travailler"));
    let mut rules = load().unwrap().1;
    let bad = text("Objet_99999=1");
    let errors = rules.add_ais([("Éclaireur.ia", patrol.as_str()), ("Mineur.ia", work.as_str()), ("Empereur.ia", work.as_str()), ("Faux.ia", bad.as_str())]);
    assert_eq!((errors.len(), rules.ais.len()), (2, plain.ais.len() + 1));
    let mine = rules.ais.len() - 1;
    let changed = sim::ia_file::find(&rules.ais, "Mineur.ia") as usize;
    assert!(rules.ais[changed].player && rules.ais[changed].comment == "Mine");

    let race = (0..rules.races.len()).find(|&r| rules.races[r].playable).unwrap();
    let mut c = character(&rules, race, false);
    c.ai = Some("Éclaireur.ia".into());
    let setup = WorldSetup { seed: 3, names: vec!["Alix".into(), "Zoé".into()], characters: vec![None, Some(c)], players: vec![0, 0], companions: 1, ..Default::default() };
    let mut w = World::create(&rules, &files, &setup).unwrap();
    let i = w.persos.iter().position(|p| p.name == "Zoé").unwrap();
    assert_eq!((w.persos[i].choose_ai, w.persos[i].ai, w.persos[i].ai_index), (true, true, mine as i64));
    for _ in 0..1500 {
        w.step(&rules, &[]);
    }
    let save = w.save();
    // the file at another place in the list, then gone: another one does
    let mut later = load().unwrap().1;
    later.add_ais([("Autre.ia", work.as_str()), ("Éclaireur.ia", patrol.as_str())]);
    let w = World::load(&later, &save).unwrap();
    assert_eq!(w.persos[i].ai_index, mine as i64 + 1);
    let mut w = World::load(&plain, &save).unwrap();
    assert!(plain.ais[w.persos[i].ai_index as usize].player);
    for _ in 0..200 {
        w.step(&plain, &[]);
    }
    // a name nobody has: drawn, as for the villagers (also in network play)
    let w = World::create(&plain, &files, &setup).unwrap();
    assert!(w.persos[i].choose_ai && w.persos[i].ai_index >= 0);
}
