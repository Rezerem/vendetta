//! The tables of the original's menu "Documents" (`ModDocuments.bas`, spec/06-pregame.md §7),
//! from the rules, by language: `buildings`, `bestiary`, `objects`, `resources` and `peoples`,
//! each with its `heads`, how many of its last columns are not centred (`left`) and its `rows`.
//! A cell is a text, its lines separated by `\n`, or the key of an image (`{"image":…}`).
//! Then what "Résumé" counts (`summary`).

use super::{by_suffix, caption, list, quote};
use crate::files::Files;
use crate::ini::{Ini, vb_val};
use crate::params::{Kind, Params, Record};
use crate::rules::{Language, Rules};

struct Page<'a> {
    rules: &'a Rules,
    params: Params,
    globals: Ini,
    suffix: &'a str,
}

/// Every line, or "-" for none.
fn lines(all: &[String]) -> String {
    quote(&if all.is_empty() { "-".to_owned() } else { all.join("\n") })
}

fn or_dash(s: &str) -> String {
    quote(if s.is_empty() { "-" } else { s })
}

fn image(path: &str) -> String {
    let path = path.replace('\\', "/");
    let stem = path.strip_suffix(".bmp").or(path.strip_suffix(".png")).unwrap_or(&path);
    format!("{{\"image\":{}}}", quote(&format!("{stem}.png").to_lowercase()))
}

impl Page<'_> {
    fn label(&self, key: &str) -> String {
        caption(self.globals.str_or("Parametres_Globales", &format!("Etiquette{key}"), ""))
    }

    fn number(&self, v: f64) -> String {
        let s = format!("{v:.2}");
        let s = s.trim_end_matches('0').trim_end_matches('.');
        if ["FR", "ES"].contains(&self.suffix) { s.replace('.', ",") } else { s.to_owned() }
    }

    fn signed(&self, v: f64) -> String {
        format!("{} {}", if v < 0.0 { "-" } else { "+" }, self.number(v.abs()))
    }

    /// `name : value`, as the language writes it.
    fn told(&self, name: &str, value: &str) -> String {
        format!("{name}{} {value}", if self.suffix == "FR" { " :" } else { ":" })
    }

    fn name_of(&self, kind: Kind, i: i64, key: &str) -> Option<String> {
        let record = usize::try_from(i).ok().and_then(|i| self.params.list(kind).get(i))?;
        record.get(key).filter(|s| !s.is_empty()).map(str::to_owned)
    }

    /// The kind of an attack, but for the usual one.
    fn attack_kind(&self, i: i64) -> Option<String> {
        (i > 0).then(|| self.name_of(Kind::Resistances, i, "Attaque")).flatten().map(|s| format!("({s})"))
    }

    fn resources(&self, quantities: impl Iterator<Item = f64>) -> Vec<String> {
        quantities.zip(&self.rules.resources).filter(|(q, _)| *q > 0.0).map(|(q, r)| format!("{} {}", self.number(q), r.name)).collect()
    }

    /// `share(k)`: how much of the damage each resistance takes off.
    fn resistances(&self, shares: impl Iterator<Item = f64>) -> Vec<String> {
        let told = |(k, v): (usize, f64)| {
            let share = (v * 100.0).round();
            (share != 0.0).then(|| self.told(&self.name_of(Kind::Resistances, k as i64, "NomComplet").unwrap_or_default(), &format!("{share:+}%")))
        };
        shares.enumerate().filter_map(told).collect()
    }

    fn table(&self, heads: &[&str], left: usize, rows: Vec<Vec<String>>) -> String {
        let heads = list(heads, |k| quote(&self.label(k)));
        format!("{{\"heads\":{heads},\"left\":{left},\"rows\":{}}}", list(rows, |r| format!("[{}]", r.join(","))))
    }

    fn buildings(&self) -> String {
        let rules = self.rules;
        let mut epoch = i64::MIN;
        let rows = rules.building_order.iter().map(|&i| {
            let b = &rules.buildings[i];
            let named = usize::try_from(b.epoch - 1).ok().and_then(|e| rules.epochs.get(e)).map_or_else(|| self.label("Secret").to_uppercase(), |e| e.name.clone());
            let shown = if b.epoch == epoch { String::new() } else { named };
            epoch = b.epoch;
            let mut price = self.resources(b.price_resources.iter().map(|&q| q as f64));
            if b.price_money > 0 {
                price.push(format!("{} {}", b.price_money, self.label("Argent")));
            }
            let made = if b.factory && !b.objects.is_empty() {
                b.objects.iter().map(|&o| rules.objects[o].name.as_str()).collect::<Vec<_>>().join(", ")
            } else if let Some(r) = usize::try_from(b.product).ok().filter(|_| b.shop).and_then(|r| rules.resources.get(r)) {
                r.name.clone()
            } else if b.service > 0 {
                rules.services[b.service].name.clone()
            } else {
                b.description.clone()
            };
            vec![
                quote(&shown),
                quote(&b.name),
                lines(&price),
                quote(&format!("{} / {}", b.job[0], b.job[1])),
                quote(&format!("{}*{}", b.size.0, b.size.1)),
                quote(&b.max_life.to_string()),
                or_dash(&if b.max_stock > 0.0 { self.number(b.max_stock) } else { String::new() }),
                or_dash(&made),
            ]
        });
        let rows = rows.collect();
        let mut table = self.table(&["Epoque", "Nom", "Prix", "Metier", "Taille", "Vie", "Stock", "Fabrique"], 1, rows);
        let job = self.label("Metier");
        table = table.replacen(&quote(&job), &quote(&format!("{job} M / F")), 1);
        table
    }

    fn bestiary(&self) -> String {
        let rules = self.rules;
        // (without the projectiles)
        let mut order: Vec<usize> = (0..rules.races.len()).filter(|&i| !rules.races[i].untargetable).collect();
        order.sort_by(|&a, &b| rules.races[a].name[0].cmp(&rules.races[b].name[0]));
        let common = self.params.global(Kind::Races).get("NombreObjets").map_or(0, |v| vb_val(v) as usize);
        let rows = order.into_iter().map(|i| {
            let r = &rules.races[i];
            let record: &Record = &self.params.list(Kind::Races)[i];
            // (Singles, cut to integers)
            let value = |k: usize| quote(&self.number((r.base[k] as f64 * r.coef[k] as f32 as f64).floor()));
            let mut traits = Vec::new();
            let mut told = |is: bool, text: String| if is { traits.push(text) };
            told(r.flying, self.label("Volant"));
            told(r.range > 0.0, self.told(&self.label("PorteeAttaque"), &self.number(r.range)));
            told(r.armour != 0, self.told(&self.label("Armure"), &r.armour.to_string()));
            told(r.trample > 0, self.told(&self.label("Pietinement"), &r.trample.to_string()));
            told(record.flag("Infatigable"), self.label("Infatiguable"));
            for text in self.resources(r.resources.iter().copied()) {
                told(true, text);
            }
            // (without what every race has, nor the treasures a playable one buys)
            let own = &r.objects[..r.objects.len().saturating_sub(common)];
            for &o in r.equipment.iter().chain(own.iter().filter(|&&o| !r.playable || rules.objects[o].talent_price <= 0)) {
                told(true, rules.objects[o].name.clone());
            }
            told(r.regen[0] > 0.0, self.label("Regeneration"));
            told(r.speaks, self.label("Parole"));
            told(r.ai_equip != 0, self.label("SEquipe"));
            told(r.ai_eat, self.label("Mange"));
            told(r.ai_pacific, self.label("Pacifique"));
            told(r.ai_bold, self.label("Temeraire"));
            told(r.auto_resurrection, self.label("Ressuscite"));
            told(r.berserk == 1, self.label("Berserker"));
            told(r.kamikaze, self.label("Kamikaze"));
            told(!r.ai_file.is_empty(), format!("{}:\"{}\"", self.label("IA"), r.ai_file));
            traits.extend(self.resistances(r.resistances.iter().map(|v| 1.0 - v)));
            let mut effect: Vec<String> = (r.attack_effect > 0).then(|| self.name_of(Kind::Effets, r.attack_effect, "Nom")).flatten().into_iter().collect();
            effect.extend(self.attack_kind(r.attack_resistance));
            vec![
                quote(&r.name[0]),
                value(0),
                value(4),
                value(5),
                quote(&r.speed.to_string()),
                lines(&effect),
                quote(if r.experience { "X" } else { "-" }),
                or_dash(&traits.join(", ")),
            ]
        });
        self.table(&["Nom", "Vie", "Attaque", "Defense", "Vitesse", "EffetAttaque", "XP", "Particularite"], 1, rows.collect())
    }

    fn objects(&self) -> String {
        let rules = self.rules;
        let stats = ["Vie", "Energie", "Magie", "Moral", "Attaque", "Defense"].map(|k| self.label(k));
        let mut order: Vec<usize> = (0..rules.objects.len()).collect();
        order.sort_by_key(|&i| rules.objects[i].skill);
        let treasures: Vec<usize> = rules.races.iter().filter(|r| r.playable).flat_map(|r| r.objects.iter().copied()).collect();
        let mut skill = usize::MAX;
        let second = self.label("UniteDuree");
        let rows = order.into_iter().map(|i| {
            let o = &rules.objects[i];
            let shown = if o.skill == skill { "" } else { rules.item_skills.get(o.skill).map_or("", String::as_str) };
            skill = o.skill;
            let mut name = vec![o.name.clone()];
            name.extend((!o.effect_name[0].is_empty()).then(|| format!("({})", o.effect_name[0])));
            let epoch = usize::try_from(o.epoch - 1).ok().and_then(|e| rules.epochs.get(e)).map(|e| e.name.clone());
            let available = epoch.unwrap_or_else(|| if o.talent_price > 0 || treasures.contains(&i) { self.label("Tresor") } else { "-".to_owned() });

            let mut bonus = Vec::new();
            for (k, stat) in stats.iter().enumerate() {
                if o.bonus[k] != 0 {
                    bonus.push(format!("{} {stat}", self.signed(o.bonus[k] as f64)));
                }
                if k == 4 {
                    if o.attack_recharge > 0 {
                        bonus.push(self.told(&self.label("DureeRechargeAttaque"), &o.attack_recharge.to_string()));
                    }
                    bonus.extend(self.attack_kind(o.attack_resistance));
                    if let Some(caused) = usize::try_from(o.attack_cause_effect).ok().and_then(|c| rules.objects.get(c)) {
                        bonus.push(format!("({})", self.told(&caused.name, &format!("{}{second}", caused.duration))));
                    }
                }
            }
            let range = o.range_bonus.max(o.use_range as f64);
            if range > 0.0 {
                bonus.push(self.told(&self.label("Portee"), &format!("{} {}", self.number(range), self.label("UniteDistance"))));
            }

            let mut traits = Vec::new();
            if let Some(race) = usize::try_from(o.invocation).ok().and_then(|r| rules.races.get(r)) {
                let named = &(if o.quantity > 1.0 && !race.plural[0].is_empty() { &race.plural } else { &race.name })[0];
                traits.push(self.told(&self.label("Invoque"), &format!("{} {named}", self.number(o.quantity))));
                if o.quantity_max > 0.0 {
                    let many = o.quantity_max > 1.0;
                    let end = if many { "Pluriel" } else { "" };
                    let named = &(if many && !race.plural[0].is_empty() { &race.plural } else { &race.name })[0];
                    traits.push(format!("{} {} {} {}", self.label(&format!("InvoqueMax1{end}")), self.number(o.quantity_max), named.to_lowercase(), self.label(&format!("InvoqueMax2{end}"))));
                }
            }
            let mut told = |is: bool, text: String| if is { traits.push(text) };
            let lower = |key: &str| self.label(key).to_lowercase();
            told(o.mount, self.label("Monture"));
            told(o.bonus_armour != 0, format!("{} {}", self.signed(o.bonus_armour as f64), lower("Armure")));
            told(o.bonus_move != 0.0, format!("{} {}", self.signed(o.bonus_move), lower("Deplacement")));
            told(o.bonus_speed != 0.0, format!("{} {}", self.signed(o.bonus_speed), lower("Vitesse")));
            told(o.bonus_vitality != 0.0, format!("{}% {}", self.signed(o.bonus_vitality * 100.0), lower("Vitalite")));
            let skills = (o.bonus_special.iter().zip(rules.special_skills.iter().map(String::as_str)))
                .chain(o.bonus_resource.iter().zip(rules.resources.iter().map(|r| r.skill_name.as_str())))
                .chain(o.bonus_service.iter().zip(rules.services.iter().skip(1).map(|s| s.skill_name.as_str())))
                .chain(o.bonus_object.iter().zip(rules.item_skills.iter().map(String::as_str)));
            for (&v, name) in skills {
                told(v != 0, format!("{} {name}", self.signed(v as f64)));
            }
            told(o.area > 0, self.told(&self.label("SurfaceAttaque"), &o.area.to_string()));
            told(o.bonus_max_resources > 0, format!("{} {} {}", self.label("Tranport"), o.bonus_max_resources, self.label("RessourcesSupplementaires")));
            let per_use = |v: f64, what: &str| format!("- {} {what} {}", self.number(v), self.label("ParUtilisation"));
            for (&v, stat) in o.cost.iter().zip(&stats) {
                told(v > 0.0, per_use(v, stat));
            }
            told(o.cost_money > 0, per_use(o.cost_money as f64, &self.label("Argent")));
            if let Some(ammo) = usize::try_from(o.ammo).ok().and_then(|r| rules.resources.get(r)) {
                told(o.ammo_quantity > 0.0, per_use(o.ammo_quantity, &ammo.name));
            }
            told(o.gain_money > 0.0, format!("{} {} {}", self.label("Genere"), self.number(o.gain_money), self.label("Argent")));
            for text in self.resources(o.gain_resources.iter().copied()) {
                told(true, format!("{} {text}", self.label("Genere")));
            }
            for (&v, stat) in o.bonus_regen.iter().zip(&stats) {
                told(v > 0.0, format!("{} {}% {stat}", self.label("Regenere"), self.number(v * 1000.0)));
            }
            for (&v, stat) in o.gain.iter().zip(&stats) {
                told(v != 0.0, format!("{} {}", self.signed(v), stat.to_lowercase()));
            }
            told(o.resurrection > 0, format!("{} {} {}", self.label("Ressuscite"), o.resurrection, self.label(if o.resurrection > 1 { "Personnes" } else { "Personne" })));
            told(o.self_resurrection, self.label("RessusciteSoi"));
            told(o.berserk > 0, self.label("Berserk"));
            told(o.poison > 0.0, self.told(&self.label("Poison"), &self.number(o.poison)));
            told(o.extra_projectiles > 0.0, format!("{} {}", self.number(o.extra_projectiles + 1.0), self.label("ProjectilesSupplementaires")));
            told(o.single_use, self.label("UtilisationUnique"));
            told(o.use_when_dead, self.label("UtilisationMort"));
            told(o.indestructible, self.label("Indestructible"));
            for text in self.resistances(o.bonus_resistances.iter().copied()) {
                told(true, text);
            }
            told(o.duration > 0, self.told(&self.label("Duree"), &format!("{} {second}", o.duration)));
            told(o.recharge > 0, self.told(&self.label("DureeRecharge"), &format!("{} {second}", o.recharge)));
            vec![
                quote(shown),
                image(&o.image),
                quote(&name.join("\n")),
                quote(&available),
                lines(&self.resources(o.price_resources.iter().map(|&q| q as f64))),
                or_dash(&if o.price > 0 { o.price.to_string() } else { String::new() }),
                lines(&bonus),
                or_dash(&self.name_of(Kind::Effets, o.attack_effect, "Nom").unwrap_or_default()),
                lines(&traits),
            ]
        });
        self.table(&["Competence", "Image", "Nom", "Disponibilite", "Cout", "Prix", "Bonus", "Effet", "Particularite"], 1, rows.collect())
    }

    fn resource_table(&self) -> String {
        let rules = self.rules;
        let rows = rules.resources.iter().enumerate().map(|(k, r)| {
            let raw = usize::try_from(r.raw).ok().and_then(|k| rules.resources.get(k)).map_or_else(String::new, |raw| {
                let times = if r.raw_quantity == 1.0 { String::new() } else { format!("(*{})", self.number(r.raw_quantity)) };
                format!("{}{times}", raw.name)
            });
            let gains: Vec<String> = ["Vie", "Energie", "Magie", "Moral"].iter().zip(r.gain).filter(|(_, v)| *v > 0.0).map(|(s, v)| format!("{} {}", self.signed(v), self.label(s))).collect();
            let found = usize::try_from(r.terrain_resource).ok().map_or_else(String::new, |t| self.told(&self.label("RessourceOrigine"), &rules.terrain_resources[t].name));
            let tools: Vec<&str> = rules.objects.iter().filter(|o| o.bonus_resource[k] > 0).map(|o| o.name.as_str()).collect();
            vec![
                image(&format!("Images/Ressources/{}", r.image)),
                quote(&r.name),
                quote(&r.skill_name),
                or_dash(&raw),
                quote(&self.number(r.price)),
                quote(&format!("{} %", self.number(r.speed * 100.0))),
                lines(&gains),
                or_dash(&found),
                or_dash(&tools.join(", ")),
            ]
        });
        let heads = ["Image", "Nom", "Competence", "MatieresPremieres", "Valeur", "VitesseRecolte", "Regain", "Particularite", "RessourceObjets"];
        self.table(&heads, 2, rows.collect())
    }

    fn peoples(&self) -> String {
        let empty = || quote("");
        let rows = self.rules.peoples.iter().flat_map(|p| {
            let monsters = p.monsters.iter().map(|m| {
                let race = &self.rules.races[m.race];
                [quote(if race.plural[0].is_empty() { &race.name[0] } else { &race.plural[0] }), or_dash(if m.ai_file.is_empty() { &race.ai_file } else { &m.ai_file })]
            });
            let mut monsters: Vec<[String; 2]> = monsters.collect();
            if monsters.is_empty() {
                monsters.push([empty(), empty()]);
            }
            let first = [quote(&p.name), quote(&p.castle_name)];
            monsters.into_iter().enumerate().map(move |(i, m)| if i == 0 { first.iter().cloned().chain(m).collect() } else { [empty(), empty()].into_iter().chain(m).collect() })
        });
        self.table(&["Nom", "Forteresse", "Creatures", "IA"], 0, rows.collect())
    }
}

pub fn documents(files: &Files, folders: &[Language], langs: &[(String, Rules)]) -> String {
    let tables = by_suffix(langs.iter().map(|l| (&l.0, l)), |(suffix, rules)| {
        let folder = folders.iter().find(|l| l.suffix == *suffix).map_or("Francais", |l| l.folder.as_str());
        let globals = Ini::parse(files.text(&format!("Donnees/{folder}/Parametres_Globales.ini")).unwrap_or(""));
        let page = Page { rules, params: Params::load(files, folder).expect("parameters"), globals, suffix };
        format!(
            "{{\"buildings\":{},\"bestiary\":{},\"objects\":{},\"resources\":{},\"peoples\":{}}}",
            page.buildings(),
            page.bestiary(),
            page.objects(),
            page.resource_table(),
            page.peoples()
        )
    });
    let r = &langs[0].1;
    let playable = r.playable_races();
    // (service 0 is "none")
    let skills = r.special_skills.len() + r.resources.len() + r.services.len().saturating_sub(1) + r.item_skills.len();
    let counts = [r.epochs.len(), playable, r.buildings.len(), skills, r.peoples.len(), r.races.len() - playable, r.resources.len(), r.objects.len()];
    format!("{{\"tables\":{tables},\"summary\":{}}}", list(counts, |n| n.to_string()))
}
