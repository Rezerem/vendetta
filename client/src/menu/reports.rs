//! The report of each game (the original's `Doc_Stastistiques.html`, which only kept the last
//! one): what the character got since the game started, or was taken up again. It is written
//! each time the game is saved, so that closing the window loses none; as numbers, to show in
//! any language, in `reports.json` in the player's folder.

use super::data::of;
use super::documents::{Block, Item};
use super::progress::{GROUP_COUNT, KILLS, OBJECTS, Progress, STATS};
use super::{Menus, plain, profile};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::Mutex;

const FILE: &str = "reports.json";
const MOST: usize = 50;
/// As the original, which kept nothing of a shorter game.
const SHORTEST_MS: u64 = 10_000;

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Report {
    /// When the game started, in milliseconds.
    id: u64,
    /// Year, month, day.
    date: [i32; 3],
    player: Row,
    /// The second one on this computer.
    second: Option<Row>,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Row {
    name: String,
    /// Characters, buildings and castles, then deaths.
    counts: [i64; 4],
    /// The levels gained, by group of `Progress`, then in the skills of mods.
    levels: [Vec<i64>; KILLS],
    skills: BTreeMap<String, i64>,
    kills: Vec<i64>,
    more_kills: BTreeMap<String, i64>,
}

struct Start {
    id: u64,
    progress: Progress,
    counts: [i64; 4],
}

/// How the game in progress started, by player on this computer; whether it has a report.
static GAME: Mutex<([Option<Start>; 2], bool)> = Mutex::new(([None, None], false));

/// A game starts.
pub fn start() {
    *GAME.lock().unwrap() = ([None, None], false);
}

/// Whether the last game has a report.
pub fn written() -> bool {
    GAME.lock().unwrap().1
}

fn all() -> Vec<Report> {
    crate::storage::load(FILE).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

/// What a player of the game has now; the first time, how it starts.
pub fn write(text: &str, counts: [i64; 4], seat: usize) {
    let mut game = GAME.lock().unwrap();
    let now = macroquad::miniquad::date::now() * 1000.0;
    let progress = Progress::parse(text);
    let Some(start) = game.0.get(seat).and_then(Option::as_ref) else {
        if let Some(s) = game.0.get_mut(seat) {
            *s = Some(Start { id: now as u64, progress, counts });
        }
        return;
    };
    let id = game.0[0].as_ref().map_or(start.id, |s| s.id);
    let key = if seat == 0 { "solo" } else { "solo/2" };
    let (record, name) = profile::get(|p| (p.show.record, p.records.get(key).map_or(String::new(), |r| r.character.clone())));
    if !record || (now as u64).saturating_sub(id) < SHORTEST_MS {
        return;
    }
    let row = row(name, start, &progress, counts);
    let mut reports = all();
    let mut report = reports.iter().position(|r| r.id == id).map(|k| reports.remove(k)).unwrap_or(Report { id, date: today(), ..Default::default() });
    if seat == 0 {
        report.player = row;
    } else {
        report.second = Some(row);
    }
    reports.insert(0, report);
    reports.truncate(MOST);
    if let Ok(bytes) = serde_json::to_vec(&reports) {
        crate::storage::store(FILE, &bytes);
        game.1 = true;
    }
}

fn row(name: String, start: &Start, now: &Progress, counts: [i64; 4]) -> Row {
    let gained = |now: i64, then: i64| (now - then).max(0);
    let named = |now: &BTreeMap<String, f64>, then: &BTreeMap<String, f64>, count: &dyn Fn(f64) -> i64| {
        let gains = now.iter().map(|(id, &v)| (id.clone(), count(v) - count(then.get(id).copied().unwrap_or(0.0))));
        gains.filter(|(_, n)| *n > 0).collect()
    };
    Row {
        name,
        counts: std::array::from_fn(|i| gained(counts[i], start.counts[i])),
        levels: std::array::from_fn(|g| (0..now.groups[g].len()).map(|i| gained(now.level(g, i), start.progress.level(g, i))).collect()),
        skills: named(&now.objects, &start.progress.objects, &super::progress::object_level),
        kills: (0..now.groups[KILLS].len()).map(|i| gained(now.xp(KILLS, i) as i64, start.progress.xp(KILLS, i) as i64)).collect(),
        more_kills: named(&now.kills, &start.progress.kills, &|n| n as i64),
    }
}

/// Today here: year, month, day.
fn today() -> [i32; 3] {
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetLocalTime(time: *mut [u16; 8]);
        }
        let mut t = [0u16; 8];
        // SAFETY: a SYSTEMTIME is eight 16-bit numbers: year, month, weekday, day…
        unsafe { GetLocalTime(&mut t) };
        [t[0] as i32, t[1] as i32, t[3] as i32]
    }
    #[cfg(not(windows))]
    {
        #[repr(C)]
        struct Tm {
            numbers: [i32; 9],
            // (the system's may be longer: its offset and zone)
            rest: [i64; 8],
        }
        unsafe extern "C" {
            fn localtime_r(time: *const i64, out: *mut Tm) -> *mut Tm;
        }
        let now = macroquad::miniquad::date::now() as i64;
        let mut t = Tm { numbers: [0; 9], rest: [0; 8] };
        // SAFETY: seconds since 1970, and more room than a `struct tm` takes.
        unsafe { localtime_r(&now, &mut t) };
        [t.numbers[5] + 1900, t.numbers[4] + 1, t.numbers[3]]
    }
}

/// 0 for Sunday.
fn weekday([y, m, d]: [i32; 3]) -> usize {
    let y = if m < 3 { y - 1 } else { y };
    let shift = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4][(m - 1).clamp(0, 11) as usize];
    (y + y / 4 - y / 100 + y / 400 + shift + d).rem_euclid(7) as usize
}

/// A date in full, as the language writes it.
fn long_date(date: [i32; 3], lang: &str) -> String {
    let [y, m, d] = date;
    let (day, month) = (weekday(date), (m - 1).clamp(0, 11) as usize);
    let nth = |names: &str, n: usize| names.split(' ').nth(n).unwrap_or_default().to_owned();
    match lang {
        "EN" => {
            let day = nth("Sunday Monday Tuesday Wednesday Thursday Friday Saturday", day);
            format!("{day}, {} {d}, {y}", nth("January February March April May June July August September October November December", month))
        }
        "ES" => {
            let day = nth("domingo lunes martes miércoles jueves viernes sábado", day);
            format!("{day}, {d} de {} de {y}", nth("enero febrero marzo abril mayo junio julio agosto septiembre octubre noviembre diciembre", month))
        }
        "JA" => format!("{y}年{m}月{d}日{}曜日", nth("日 月 火 水 木 金 土", day)),
        "ZH" => format!("{y}年{m}月{d}日星期{}", nth("日 一 二 三 四 五 六", day)),
        _ => {
            let day = nth("dimanche lundi mardi mercredi jeudi vendredi samedi", day);
            format!("{day} {d} {} {y}", nth("janvier février mars avril mai juin juillet août septembre octobre novembre décembre", month))
        }
    }
}

/// A name for what a mod added, whether it is in use or not.
fn mod_thing(id: &str, names: &[String], ids: &[String]) -> String {
    ids.iter().position(|x| x == id).and_then(|i| names.get(i)).cloned().unwrap_or_else(|| {
        let last = id.rsplit('/').next().unwrap_or(id);
        let mut chars = last.chars();
        chars.next().map_or(String::new(), |c| c.to_uppercase().chain(chars).collect())
    })
}

impl Menus {
    /// The page of the reports, the last game first, laid out as the original's.
    pub(super) fn reports_page(&self) -> Vec<Block> {
        let lang = &self.p.language;
        let all = all();
        let Some(texts) = of(&self.data.menu.report, lang).filter(|_| !all.is_empty()) else {
            return vec![Block::text(self.t("Aucune partie n'a encore été enregistrée."), false)];
        };
        let mut blocks = Vec::new();
        for r in &all {
            let mut rows = vec![texts.heads.iter().map(|h| Item::text(h.to_uppercase()).bold()).collect()];
            rows.extend([Some(&r.player), r.second.as_ref()].into_iter().flatten().map(|r| self.report_row(r, texts)));
            blocks.extend([Block::text(long_date(r.date, lang), true), Block::Space, Block::Table { left: 3, rows }, Block::Space]);
        }
        blocks
    }

    fn report_row(&self, r: &Row, texts: &super::data::Report) -> Vec<Item> {
        let lang = &self.p.language;
        let names = |list: &str| self.data.names_of(lang, list);
        let many = |n: i64| if n > 1 { "manyRaces" } else { "races" };
        let gains = |group: usize, named: &[String]| -> Vec<String> {
            r.levels[group].iter().enumerate().filter(|(_, n)| **n > 0).map(|(i, n)| format!("+{n} {}", named.get(i).map_or("?", String::as_str))).collect()
        };
        let sum = |group: usize| r.levels[group].iter().sum::<i64>();
        let skills = (1..=OBJECTS).map(sum).sum::<i64>() + r.skills.values().sum::<i64>();
        // (`Perso::level`)
        let level = format!("{:.2}", 0.1 * sum(STATS) as f64 + 0.01 * skills as f64);
        let mut learnt: Vec<String> = ["special", "resources", "services", "objects"].iter().enumerate().flat_map(|(g, list)| gains(g + 1, names(list))).collect();
        learnt.extend(r.skills.iter().map(|(id, n)| format!("+{n} {}", mod_thing(id, names("objects"), &self.data.menu.skill_ids))));
        let mut kills: Vec<(i64, String)> = r.kills.iter().enumerate().filter(|(_, n)| **n > 0).map(|(i, &n)| (n, names(many(n)).get(i).cloned().unwrap_or("?".into()))).collect();
        kills.extend(r.more_kills.iter().map(|(id, &n)| (n, mod_thing(id, names(many(n)), &self.data.menu.race_ids))));
        kills.sort_by_cached_key(|k| plain(&k.1));
        let frags = texts.frags.iter().zip(r.counts).filter(|(_, n)| *n > 0).map(|(named, n)| format!("{n} {}", named[(n > 1) as usize])).collect();
        let cells = [
            vec![if r.name.is_empty() { self.t("Un villageois") } else { r.name.clone() }],
            frags,
            if r.counts[3] > 0 { vec![r.counts[3].to_string()] } else { vec![] },
            vec![if ["FR", "ES"].contains(&lang.as_str()) { level.replace('.', ",") } else { level }],
            gains(STATS, &texts.stats),
            learnt,
            kills.iter().map(|(n, name)| format!("{n} {name}")).collect(),
        ];
        cells.into_iter().map(|lines| Item::text(if lines.is_empty() { "-".to_owned() } else { lines.join("\n") })).collect()
    }
}

const _: () = assert!(GROUP_COUNT == KILLS + 1);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_in_full() {
        assert_eq!(long_date([2026, 12, 27], "FR"), "dimanche 27 décembre 2026");
        assert_eq!(long_date([2024, 2, 29], "EN"), "Thursday, February 29, 2024");
        assert_eq!(long_date([2026, 1, 1], "ES"), "jueves, 1 de enero de 2026");
        assert_eq!(long_date([2026, 12, 28], "ZH"), "2026年12月28日星期一");
    }

    #[test]
    fn a_report_has_what_was_gained() {
        let start = Start { id: 0, progress: Progress::parse("b=20;o=20;k=1;O=a/pelle~20"), counts: [2, 0, 0, 1] };
        let r = row("Bob".into(), &start, &Progress::parse("b=60,20;o=20;k=1,3;O=a/pelle~60,b/arc~20;K=c/ours~2"), [5, 1, 0, 1]);
        assert_eq!(r.counts, [3, 1, 0, 0]);
        assert_eq!((r.levels[STATS].clone(), r.levels[OBJECTS].clone(), r.kills.clone()), (vec![1, 1], vec![0], vec![0, 3]));
        assert_eq!(r.skills, BTreeMap::from([("a/pelle".to_owned(), 1), ("b/arc".to_owned(), 1)]));
        assert_eq!(r.more_kills, BTreeMap::from([("c/ours".to_owned(), 2)]));
        assert_eq!(mod_thing("sylpack/pelle", &[], &[]), "Pelle");
    }
}
