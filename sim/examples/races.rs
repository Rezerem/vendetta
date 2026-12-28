//! The playable races, for the page's character window: `cargo run --release -p sim --example
//! races [assets] [dist]` writes `races.json` there (build-web.sh), and `races-<n>.json` for each
//! choice of player mods, `n` having a bit for each of `Files::available_mods`. For each race: its index in the rules, the
//! sexes it allows, whether its look is a whole sheet, its portrait, and its look's files for
//! each sex (keys as `Files` lists them, one list per category); its name (male and female)
//! and description in each language of `Langues.ini`, by suffix; its treasures' prices, names
//! and descriptions (`treasures`, by the same languages; those of mods also have an `id`, their
//! `mod_id`); the mods without which it is not playable (`mods`). Also the random names, male
//! and female, what the setup screen's lists offer (`menu`, see [`menu`]), and what the window
//! about the races tells of each (`info`, see [`race_info`]). Beside
//! each, `documents.json` has the tables of the menu "Documents"; `ais.json` is for the editor of
//! AIs (see [`ais`]). Prints the names of the files.

#[path = "support/documents.rs"]
mod documents;

use sim::files::Files;
use sim::ini::Ini;
use sim::params::{Kind, Params};
use sim::rules::{Language, Rules, languages};
use std::fmt::Write;
use std::path::Path;

/// `s` as a JSON string.
fn quote(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if (c as u32) < 0x20 => write!(out, "\\u{:04x}", c as u32).unwrap(),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn list<T>(items: impl IntoIterator<Item = T>, f: impl Fn(T) -> String) -> String {
    format!("[{}]", items.into_iter().map(f).collect::<Vec<_>>().join(","))
}

/// `{"FR":…,"EN":…}`: something in each language, already as JSON.
fn by_suffix<'a, T: 'a>(langs: impl IntoIterator<Item = (&'a String, T)>, f: impl Fn(T) -> String) -> String {
    format!("{{{}}}", langs.into_iter().map(|(suffix, v)| format!("{}:{}", quote(suffix), f(v))).collect::<Vec<_>>().join(","))
}

/// A caption without its quotes nor its accelerator (`&Jouer`).
fn caption(s: &str) -> String {
    s.trim().trim_matches('"').replace('&', "").trim().to_owned()
}

/// What the original's setup screen (spec/06-pregame.md §2) lists:
/// - `lists`: by language, the names of the peoples, world types, epochs, epoch speeds,
///   starting resources, sizes, resource abundances, numbers and speeds of resurrections,
///   difficulties, skills (special, resource, service, object) and races (one, several);
/// - `sizes`, `abundances`, `resurrections`, `speeds`, `difficulties`: what those stand for;
/// - `objects`: the index and the name in each language of those an army can have;
/// - `maps`: each folder of `Cartes/`, its number of castles, preview and description;
/// - `scenarios` and `campaigns`: by language folder, their files and descriptions;
/// - `captions`: by language, the original's captions from their French;
/// - `report`: by language, the texts of the report of a game (spec/02-world.md §6.5);
/// - `skillIds` and `raceIds`: the `mod_id` of each object skill and race, empty for the game's own;
/// - `fortune`: by language, the texts about the treasures (total, left, lacking).
fn menu(files: &Files, folders: &[Language], langs: &[(String, Rules)]) -> String {
    let ini = |path: &str| files.text(path).map(Ini::parse);
    let setup = ini("Donnees/Partie.ini").expect("Partie.ini");
    let count = |section: &str, key: &str| setup.int_or(section, key, 0);
    let value = |section: &str, key: String| setup.str_or(section, &key, "0").trim().to_owned();
    let rules = |f: &dyn Fn(&Rules) -> String| by_suffix(langs.iter().map(|(s, r)| (s, r)), f);
    let folder_of = |suffix: &str| folders.iter().find(|l| l.suffix == suffix).map_or("Francais", |l| l.folder.as_str());

    let lists = by_suffix(langs.iter().map(|(s, r)| (s, (s, r))), |(suffix, r)| {
        let own = ini(&format!("Donnees/{}/Partie.ini", folder_of(suffix)));
        let french = ini("Donnees/Francais/Partie.ini");
        let named = |section: &str, prefix: &str, n: i64| {
            list(1..=n, |i| {
                let key = format!("{prefix}{i}Nom");
                let text = |f: &Option<Ini>| f.as_ref().and_then(|f| f.get(section, &key)).map(caption);
                quote(&text(&own).or_else(|| text(&french)).unwrap_or_default())
            })
        };
        let groups = [
            ("peoples", list(&r.peoples, |p| quote(&p.name))),
            ("worlds", list(&r.world_types, |w| quote(&w.name))),
            ("epochs", list(&r.epochs, |e| quote(&e.name))),
            ("epochSpeeds", list(&r.epoch_speeds, |e| quote(&e.name))),
            ("stocks", list(&r.start_resources, |e| quote(&e.name))),
            ("sizes", named("Monde", "Taille", count("Monde", "NombreTailles"))),
            ("abundances", named("Monde", "Ressources", count("Monde", "NombreRessources"))),
            ("resurrections", named("Resurrections_Nombre", "Resurrection", count("Resurrections_Nombre", "NombreResurrections"))),
            ("speeds", named("Resurrections_Vitesse", "Resurrection", count("Resurrections_Vitesse", "NombreResurrections"))),
            ("difficulties", named("Monde", "Difficulte", count("Monde", "NombreDifficultes"))),
            ("special", list(&r.special_skills, |n| quote(n))),
            ("resources", list(&r.resources, |x| quote(&x.skill_name))),
            // (service and object 0 are "none")
            ("services", list(r.services.iter().skip(1), |x| quote(&x.name))),
            ("objects", list(&r.item_skills, |n| quote(n))),
            ("races", list(&r.races, |x| quote(&x.name[0]))),
            ("manyRaces", list(&r.races, |x| quote(if x.plural[0].is_empty() { &x.name[0] } else { &x.plural[0] }))),
        ];
        format!("{{{}}}", groups.map(|(k, v)| format!("\"{k}\":{v}")).join(","))
    });

    let sizes = list(1..=count("Monde", "NombreTailles"), |i| {
        let dimensions = value("Monde", format!("Taille{i}Dimensions"));
        let (w, h) = dimensions.split_once('*').unwrap_or((&dimensions, &dimensions));
        format!("[{},{},{},{}]", w.trim(), h.trim(), value("Monde", format!("Taille{i}Ressources")), value("Monde", format!("Taille{i}Fiefs")))
    });
    let numbers = |section: &str, prefix: &str, suffix: &str, n: i64| list(1..=n, |i| value(section, format!("{prefix}{i}{suffix}")));
    let abundances = numbers("Monde", "Ressources", "Multiplicateur", count("Monde", "NombreRessources"));
    let resurrections = numbers("Resurrections_Nombre", "Resurrection", "Valeur", count("Resurrections_Nombre", "NombreResurrections"));
    let speeds = numbers("Resurrections_Vitesse", "Resurrection", "Valeur", count("Resurrections_Vitesse", "NombreResurrections"));
    let difficulties = list(1..=count("Monde", "NombreDifficultes"), |i| {
        format!("[{},{}]", value("Monde", format!("Difficulte{i}BonusXP")), value("Monde", format!("Difficulte{i}CoefVieChateaux")))
    });

    let first = &langs[0].1;
    let arms = (0..first.objects.len()).filter(|&i| !first.objects[i].unique && first.objects[i].price > 0);
    let objects = list(arms, |i| format!("{{\"index\":{i},\"id\":{},\"name\":{}}}", quote(&first.objects[i].mod_id), rules(&|r| quote(&r.objects[i].name))));

    // the files as they are written (`Files` lists them in lower case)
    let manifest = files.text("manifest.txt").unwrap_or_default();
    let paths: Vec<&str> = manifest.lines().filter_map(|l| l.split('\t').next()).collect();
    let text = |path: &str| files.text(path).map(|t| t.replace("\r\n", "\n").trim().to_owned());
    let maps = list(paths.iter().filter_map(|p| p.strip_prefix("Cartes/")?.strip_suffix("/Terrain.png")), |name| {
        let dir = format!("Cartes/{name}");
        let castles = ini(&format!("{dir}/Informations.ini")).map_or(0, |f| f.int_or("Chateaux", "NombreChateaux", 0));
        let preview = [format!("{dir}/Apercu.png"), format!("{dir}/Terrain.png")].into_iter().find(|p| files.exists(p)).unwrap();
        let description = by_suffix(langs.iter().map(|(s, _)| (s, s)), |s| {
            // (only French and English ones exist)
            let own = text(&format!("{dir}/Description{s}.txt"));
            let other = || text(&format!("{dir}/Description{}.txt", if s == "FR" { "FR" } else { "EN" }));
            quote(&own.or_else(other).or_else(|| text(&format!("{dir}/Description.txt"))).unwrap_or_default())
        });
        format!("{{\"name\":{},\"castles\":{castles},\"preview\":{},\"description\":{description}}}", quote(name), quote(&preview))
    });

    // a file and its description, next to it
    let described = |path: &str| {
        let stem = path.strip_suffix(".snr").unwrap_or(path);
        let name = stem.rsplit('/').next().unwrap_or(stem);
        format!("{{\"name\":{},\"path\":{},\"description\":{}}}", quote(name), quote(path), quote(&text(&format!("{stem}.txt")).unwrap_or_default()))
    };
    let with_games = || folders.iter().filter(|l| ["FR", "EN"].contains(&l.suffix.as_str())).map(|l| (&l.suffix, l.folder.as_str()));
    let scenarios = by_suffix(with_games(), |folder| {
        let dir = format!("Sauvegardes/Scenarios/{folder}/");
        list(paths.iter().filter(|p| p.starts_with(&dir) && p.ends_with(".snr")), |p| described(p))
    });
    let campaigns = by_suffix(with_games(), |folder| {
        let dir = format!("Sauvegardes/Campagnes/{folder}/");
        let missions: Vec<(&str, &str)> = paths.iter().filter(|p| p.ends_with(".snr")).filter_map(|p| Some((p.strip_prefix(&dir)?.split_once('/')?.0, *p))).collect();
        let mut names: Vec<&str> = missions.iter().map(|m| m.0).collect();
        names.dedup();
        list(names, |name| {
            let description = text(&format!("{dir}{name}/{name}.txt")).unwrap_or_default();
            let missions = list(missions.iter().filter(|m| m.0 == name), |m| described(m.1));
            format!("{{\"name\":{},\"description\":{},\"missions\":{missions}}}", quote(name), quote(&description))
        })
    });

    let captions = by_suffix(langs.iter().filter(|(s, _)| s != "FR").map(|(s, _)| (s, s)), |suffix| {
        let mut out = Vec::new();
        for (file, section) in [("Fenetre_Partie.ini", "Fenetre_Partie"), ("Fenetre_MDIFrmMain.ini", "Fenetre_MDIFrmMain")] {
            let (Some(french), Some(own)) = (files.text(&format!("Donnees/Francais/{file}")), ini(&format!("Donnees/{}/{file}", folder_of(suffix)))) else { continue };
            for (key, text) in french.lines().filter(|l| !l.starts_with([';', '#'])).filter_map(|l| l.split_once('=')) {
                if let Some(translated) = own.get(section, key.trim()) {
                    out.push((caption(text), caption(translated)));
                }
            }
        }
        // (those of the options window where the others have none; it pads its lines with spaces)
        let one_line = |s: &str| caption(s).split_whitespace().collect::<Vec<_>>().join(" ");
        if let (Some(french), Some(own)) = (files.text("Donnees/Francais/Fenetre_Options.ini"), ini(&format!("Donnees/{}/Fenetre_Options.ini", folder_of(suffix)))) {
            for (key, text) in french.lines().filter_map(|l| l.split_once('=')) {
                let text = one_line(text);
                if let Some(translated) = own.get("Fenetre_Options", key.trim()).filter(|_| !out.iter().any(|(t, _)| *t == text)) {
                    out.push((text, one_line(translated)));
                }
            }
        }
        out.sort();
        out.dedup_by(|a, b| a.0 == b.0);
        format!("{{{}}}", out.iter().map(|(a, b)| format!("{}:{}", quote(a), quote(b))).collect::<Vec<_>>().join(","))
    });

    let report = by_suffix(langs.iter().map(|(s, _)| (s, s)), |suffix| {
        let globals = ini(&format!("Donnees/{}/Parametres_Globales.ini", folder_of(suffix)));
        let label = |key: &str| quote(&globals.as_ref().and_then(|f| f.get("Parametres_Globales", &format!("Etiquette{key}"))).map(caption).unwrap_or_default());
        let labels = |keys: &[&str]| list(keys, |k| label(k));
        format!(
            "{{\"heads\":{},\"frags\":[{},{},{}],\"stats\":{}}}",
            labels(&["Personnages", "Frags", "Morts", "NivPlus", "GainCaracs", "GainCompetences", "Bestiaire"]),
            labels(&["Personnage", "Personnages"]),
            labels(&["Batiment", "Batiments"]),
            labels(&["Chateau", "Chateaux"]),
            labels(&["Vie", "Energie", "Magie", "Moral", "Attaque", "Defense"]),
        )
    });

    let fortune = by_suffix(langs.iter().map(|(s, _)| (s, s)), |suffix| {
        let globals = ini(&format!("Donnees/{}/Parametres_Globales.ini", folder_of(suffix)));
        list(["EtiquetteFortuneTotale", "EtiquetteFortuneRestante", "MessageFortuneManquante"], |key| quote(&globals.as_ref().and_then(|f| f.get("Parametres_Globales", key)).map(caption).unwrap_or_default()))
    });

    let skill_ids = list(&first.item_skill_ids, |s| quote(s));
    let race_ids = list(&first.races, |r| quote(&r.mod_id));
    format!(
        "{{\"skillIds\":{skill_ids},\"raceIds\":{race_ids},\"report\":{report},\"fortune\":{fortune},\"lists\":{lists},\"sizes\":{sizes},\"abundances\":{abundances},\"resurrections\":{resurrections},\"speeds\":{speeds},\
         \"difficulties\":{difficulties},\"objects\":{objects},\"maps\":{maps},\"scenarios\":{scenarios},\"campaigns\":{campaigns},\"captions\":{captions}}}"
    )
}

/// The original's window about the races (spec/06-pregame.md §5.2), in French and English only:
/// `captions`, its own texts and the names of the six characteristics (`stats`), then `races`,
/// for each playable race its coefficients in percent (`stats`) and the lines of its lists
/// (`bonus`, `malus`, `traits`, `abilities`).
fn race_info(files: &Files, folders: &[Language], langs: &[(String, Rules)]) -> String {
    let with_window = langs.iter().filter(|(s, _)| ["FR", "EN"].contains(&s.as_str()));
    by_suffix(with_window.map(|l| (&l.0, l)), |(suffix, rules)| {
        let folder = folders.iter().find(|l| l.suffix == *suffix).map_or("Francais", |l| l.folder.as_str());
        let ini = |file: &str| Ini::parse(files.text(&format!("Donnees/{folder}/{file}")).unwrap_or(""));
        let (window, globals) = (ini("Fenetre_InfoRaces.ini"), ini("Parametres_Globales.ini"));
        let params = Params::load(files, folder).expect("parameters");
        let own = |key: &str| caption(window.str_or("Fenetre_InfoRaces", key, ""));
        let label = |key: &str| caption(globals.str_or("Parametres_Globales", key, ""));
        let resistance = |k: usize, key: &str| params.list(Kind::Resistances).get(k).and_then(|r| r.get(key)).unwrap_or("").to_owned();
        // `(j)` of the original's coefficients is the skill of that rank, "none" left out
        let signed = |v: f64, name: &str| format!("{}{}% {name}", if v > 0.0 { "+" } else { "-" }, (v.abs() * 100.0).round());
        let colon = if suffix == "FR" { " :" } else { ":" };

        let races = list((0..rules.races.len()).filter(|&i| rules.races[i].playable), |i| {
            let (r, record) = (&rules.races[i], &params.list(Kind::Races)[i]);
            let flag = |key: &str| record.get(key).is_some_and(|v| sim::ini::vb_val(v) != 0.0);
            let skills: Vec<(f64, &str)> = (r.coef_special.iter().zip(rules.special_skills.iter().map(String::as_str)))
                .chain(r.coef_resource.iter().zip(rules.resources.iter().map(|x| x.skill_name.as_str())))
                .chain(r.coef_service.iter().zip(rules.services.iter().skip(1).map(|x| x.name.as_str())))
                .chain(r.coef_object.iter().zip(rules.item_skills.iter().map(String::as_str)))
                .map(|(&c, name)| (c - 1.0, name))
                .collect();
            let skilled = |keep: &dyn Fn(f64) -> bool| list(skills.iter().filter(|s| keep(s.0)), |s| quote(&signed(s.0, s.1)));

            let mut traits = Vec::new();
            if !r.mount {
                traits.push(label("EtiquetteUtilisationMontureImpossible"));
            }
            if r.attack_resistance > 0 {
                traits.push(resistance(r.attack_resistance as usize, "Attaque"));
            }
            for (v, name) in r.regen.iter().zip(["Vie", "Energie", "Magie", "Moral"]) {
                if *v > 0.0 {
                    let share = format!("{:.2}", v * 1000.0);
                    let share = if suffix == "FR" { share.replace('.', ",") } else { share };
                    traits.push(format!("{}{colon} {share}%", label(&format!("EtiquetteRegeneration{name}"))));
                }
            }
            let mut told = |is: bool, key: &str| if is { traits.push(label(key)) };
            told(r.flying, "EtiquetteVolant");
            told(!r.speaks, "EtiquetteMuet");
            told(!r.experience, "EtiquettePasdExperience");
            told(r.special_comments > -1, "EtiquetteCommentairesSpecifique");
            if r.bonus_max_resources > 0 {
                traits.push(format!("{} {} {}", label("EtiquetteTranport"), r.bonus_max_resources, label("EtiquetteRessourcesSupplementaires")));
            }
            if r.range > 0.0 {
                traits.push(format!("{}{colon} {} {}", label("EtiquettePorteeAttaque"), r.range, label("EtiquetteUniteDistance")));
            }
            if r.attack_effect > 0 {
                let name = params.list(Kind::Effets).get(r.attack_effect as usize).and_then(|e| e.get("Nom")).unwrap_or("");
                traits.push(format!("{}{colon} {name}", label("EtiquetteEffetAttaque")));
            }
            if r.armour != 0 {
                traits.push(format!("{:+} {}", r.armour, label("EtiquetteArmure")));
            }
            // (4: the speed of a race that sets none)
            if r.speed != 4 {
                traits.push(format!("{:+} {}", r.speed - 4, label("EtiquetteVitesse")));
            }
            let mut told = |is: bool, key: &str| if is { traits.push(label(key)) };
            told(flag("Infatigable"), "EtiquetteInfatiguable");
            told(r.full_restore, "EtiquetteRestaurationComplete");
            told(r.kamikaze, "EtiquetteKamikaze");
            for (k, &v) in r.resistances.iter().enumerate().filter(|(_, v)| **v != 1.0) {
                // a multiplier of the damage: the lower, the better
                let name = resistance(k, "NomComplet");
                traits.push(if v <= rules.resistance_min {
                    format!("MAX {name}")
                } else if v >= rules.resistance_max {
                    format!("MIN {name}")
                } else {
                    signed(1.0 - v, &name)
                });
            }
            if !r.equipment.is_empty() {
                let names: Vec<&str> = r.equipment.iter().map(|&o| rules.objects[o].name.as_str()).collect();
                traits.push(format!("{}{colon} {}", label("EtiquetteEquipement"), names.join(", ")));
            }

            // its own objects, without those every race has, which come last
            let abilities = &r.objects[..r.objects.len().saturating_sub(rules.common_objects)];
            format!(
                "{{\"stats\":{},\"bonus\":{},\"malus\":{},\"traits\":{},\"abilities\":{}}}",
                list(&r.coef, |c| (c * 100.0).round().to_string()),
                skilled(&|v| v > 0.0),
                skilled(&|v| v < 0.0),
                list(&traits, |s| quote(s)),
                list(abilities, |&o| quote(&rules.objects[o].name)),
            )
        });
        let captions = [
            ("title", own("EtiquetteNomFenetre")),
            ("preview", own("CadreApercu")),
            ("unavailable", own("EtiquetteApercuIndisponible")),
            ("progression", own("CadreCaracs")),
            ("bonus", own("EtiquetteBonus")),
            ("malus", own("EtiquetteMalus")),
            ("traits", own("EtiquetteParticularites")),
            ("abilities", own("EtiquetteCapacitesSpeciales")),
        ];
        let captions: Vec<String> = captions.iter().map(|(k, v)| format!("\"{k}\":{}", quote(v))).collect();
        let stats = list(["Vie", "Energie", "Magie", "Moral", "Attaque", "Defense"], |s| quote(&label(&format!("Etiquette{s}"))));
        format!("{{\"captions\":{{{},\"stats\":{stats}}},\"races\":{races}}}", captions.join(","))
    })
}

/// What the original's `FrmEditeurIA` works on, without mods (their objects' numbers depend on
/// which are on):
/// - `files`: the AIs of the root folder of `IAs/`, those villagers and the player follow, and
///   `reserved`, the names of the others (without `.ia`);
/// - `resources`, `buildings` and `objects`: what the lines of a file call them (`id`), their
///   epoch, their name in each language, and an image;
/// - `texts` and `manual`: by language, its captions and its help.
fn ais(files: &Files) -> String {
    let folders = languages(files);
    let langs: Vec<(String, Rules)> = folders.iter().filter_map(|l| Rules::load(files, &l.folder).ok().map(|r| (l.suffix.clone(), r))).collect();
    let first = &langs[0].1;
    let named = |f: &dyn Fn(&Rules) -> String| by_suffix(langs.iter().map(|(s, r)| (s, r)), |r| quote(&f(r)));
    let manifest = files.text("manifest.txt").unwrap_or_default();
    let all: Vec<&str> = manifest.lines().filter_map(|l| l.split('\t').next()?.strip_prefix("IAs/")?.strip_suffix(".ia")).collect();
    let own = list(all.iter().filter(|p| !p.contains('/')), |p| {
        format!("{{\"name\":{},\"text\":{}}}", quote(p), quote(files.text(&format!("IAs/{p}.ia")).unwrap_or_default()))
    });
    let reserved = list(all.iter().filter_map(|p| p.rsplit_once('/')), |(_, name)| quote(name));
    let line = |id: &str, epoch: i64, name: String, image: String| format!("{{\"id\":{},\"epoch\":{epoch},\"name\":{name},{}", quote(id), &image[1..]);
    let resources = list(0..first.resources.len(), |i| {
        let r = &first.resources[i];
        line(&(i + 1).to_string(), r.epoch, named(&|l| l.resources[i].name.clone()), documents::image(&format!("Images/Ressources/{}", r.image)))
    });
    // (somewhere to work, or already asked for)
    let steps = || first.ais.iter().flat_map(|a| &a.epochs).flat_map(|e| &e.steps);
    let useful = |b: &sim::rules::BuildingType| b.factory || b.service > 0 || b.product >= 0 || steps().any(|s| matches!(s, sim::ia_file::Step::Building(k) if first.buildings[*k].id == b.id));
    let buildings = list((0..first.buildings.len()).filter(|&i| useful(&first.buildings[i])), |i| {
        let b = &first.buildings[i];
        line(&b.id, b.epoch, named(&|l| l.buildings[i].name.clone()), "{\"image\":null}".to_owned())
    });
    // (made somewhere, or already asked for)
    let asked: Vec<i64> = steps()
        .filter_map(|s| if let sim::ia_file::Step::Object { object, .. } = s { Some(*object) } else { None })
        .collect();
    let made = |i: usize| first.buildings.iter().any(|b| b.factory && b.objects.contains(&i)) || asked.contains(&(i as i64));
    let objects = list((0..first.objects.len()).filter(|&i| made(i)), |i| {
        let o = &first.objects[i];
        line(&(i + 1).to_string(), 0, named(&|l| l.objects[i].name.clone()), documents::image(&o.image))
    });
    let folder = |suffix: &str| folders.iter().find(|l| l.suffix == suffix).map_or("Francais", |l| l.folder.as_str());
    let texts = by_suffix(langs.iter().map(|(s, _)| (s, s)), |suffix| {
        let text = files.text(&format!("Donnees/{}/Fenetre_EditeurIA.ini", folder(suffix))).unwrap_or_default();
        let pairs = text.lines().filter(|l| !l.starts_with([';', '#'])).filter_map(|l| l.split_once('='));
        format!("{{{}}}", pairs.map(|(k, v)| format!("{}:{}", quote(k.trim()), quote(&caption(v)))).collect::<Vec<_>>().join(","))
    });
    let manual = by_suffix(langs.iter().map(|(s, _)| (s, s)), |suffix| {
        quote(&files.text(&format!("Donnees/{}/Info_EditeurIA.txt", folder(suffix))).unwrap_or_default().replace("\r\n", "\n"))
    });
    format!("{{\"files\":{own},\"reserved\":{reserved},\"resources\":{resources},\"buildings\":{buildings},\"objects\":{objects},\"texts\":{texts},\"manual\":{manual}}}")
}

fn main() {
    let root = std::env::args().nth(1).unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../assets").display().to_string());
    let out = std::env::args().nth(2).unwrap_or_else(|| "dist".to_owned());
    let mut files = Files::from_dir(Path::new(&root)).expect("converted assets");
    let mods = files.available_mods();
    std::fs::write(Path::new(&out).join("ais.json"), ais(&files)).expect("writing the data");
    let playable = |files: &Files| -> Vec<bool> { Rules::load(files, "Francais").expect("rules").races.iter().map(|r| r.playable).collect() };
    let plain = playable(&files);
    // the races each mod makes playable
    let made: Vec<Vec<bool>> = mods
        .iter()
        .map(|m| {
            files.set_mods(std::slice::from_ref(m));
            playable(&files).iter().enumerate().map(|(i, &p)| p && !plain.get(i).is_some_and(|&p| p)).collect()
        })
        .collect();
    for choice in 0..1usize << mods.len() {
        let chosen: Vec<String> = mods.iter().enumerate().filter(|(k, _)| choice >> k & 1 == 1).map(|(_, m)| m.clone()).collect();
        files.set_mods(&chosen);
        let needs = |i: usize| -> Vec<&String> { mods.iter().zip(&made).filter(|(m, made)| chosen.contains(m) && made.get(i).is_some_and(|&p| p)).map(|(m, _)| m).collect() };
        let (races, documents) = data(&files, &needs);
        for (name, text) in [("races", races), ("documents", documents)] {
            let name = if choice == 0 { format!("{name}.json") } else { format!("{name}-{choice}.json") };
            std::fs::write(Path::new(&out).join(&name), text).expect("writing the data");
            println!("{name}");
        }
    }
    println!("ais.json");
}

/// `races.json` and `documents.json` with the mods `files` has chosen; `needs`: the mods that
/// make a race playable.
fn data<'a>(files: &Files, needs: &dyn Fn(usize) -> Vec<&'a String>) -> (String, String) {
    let langs: Vec<(String, Rules)> = languages(files)
        .into_iter()
        .filter_map(|l| Rules::load(files, &l.folder).ok().map(|r| (l.suffix, r)))
        .collect();
    let documents = documents::documents(files, &languages(files), &langs);
    let (_, rules) = &langs[0];
    let races = (0..rules.races.len()).filter(|&i| rules.races[i].playable).map(|i| {
        let r = &rules.races[i];
        let by_lang = |f: &dyn Fn(&Rules) -> String| list(&langs, |(suffix, rules)| format!("{}:{}", quote(suffix), f(rules)));
        let names = by_lang(&|rules| list(&rules.races[i].name, |n| quote(n))).replacen('[', "{", 1);
        let descriptions = by_lang(&|rules| quote(&rules.races[i].description)).replacen('[', "{", 1);
        let treasures = list(&r.objects, |&o| {
            let named = by_suffix(langs.iter().map(|(s, rules)| (s, &rules.objects[o])), |o| list([&o.name, &o.description], |s| quote(s)));
            format!("{{\"id\":{},\"price\":{},\"text\":{named}}}", quote(&rules.objects[o].mod_id), rules.objects[o].talent_price.max(0))
        });
        let looks = list(&r.look_files, |lists| list(lists.iter().filter(|l| !l.is_empty()), |l| list(l, |f| quote(f))));
        format!(
            "{{\"index\":{i},\"mods\":{},\"female\":{},\"male\":{},\"sheet\":{},\"portrait\":{},\"name\":{}}},\"description\":{}}},\"treasures\":{treasures},\"looks\":{looks}}}",
            list(needs(i), |m| quote(&m.replace(' ', "_"))),
            !r.no_female,
            !r.no_male,
            r.whole_sheet,
            quote(&r.portrait.replace('\\', "/")),
            &names[..names.len() - 1],
            &descriptions[..descriptions.len() - 1],
        )
    });
    let names = list(&rules.names, |names| list(names, |n| quote(n)));
    let info = race_info(files, &languages(files), &langs);
    let menu = menu(files, &languages(files), &langs);
    let races = format!("{{\"races\":[{}],\"names\":{names},\"info\":{info},\"menu\":{menu}}}", races.collect::<Vec<_>>().join(","));
    (races, documents)
}
