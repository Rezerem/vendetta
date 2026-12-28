mod assets;
mod atlas;
mod controls;
mod hud;
mod lang;
mod layout;
mod effects;
mod speech;
mod loading;
mod music;
mod net;
mod options;
mod perf;
mod render;
mod sharp;
mod storage;
mod text;
mod touch;

use controls::{Device, is_key_down, is_key_pressed, is_mouse_button_down, is_mouse_button_pressed, mouse_wheel};
use macroquad::prelude::*;
use layout::{MIN_H, MIN_W};
use macroquad::miniquad::window::dpi_scale as screen_dpi_scale;
use macroquad::experimental::coroutines::{Coroutine, start_coroutine};
use sim::files::Files;
use sim::rules::Rules;
use sim::world::{Order, World, WorldSetup};

fn window_conf() -> Conf {
    Conf {
        window_title: "Vendetta".to_owned(),
        window_width: 1024,
        window_height: 768,
        // Draw at the screen's physical resolution; the scales include the pixel ratio.
        high_dpi: true,
        ..Default::default()
    }
}

/// Map zooms and interface scales the mouse wheel steps through.
/// Zooming out stops once the whole map is in view.
const ZOOMS: [f32; 14] = [1.0 / 64.0, 1.0 / 32.0, 1.0 / 16.0, 0.125, 0.1875, 0.25, 0.375, 0.5, 0.75, 1.0, 1.5, 2.0, 3.0, 4.0];
const UI_SCALES: [f32; 8] = [0.75, 1.0, 1.25, 1.5, 1.75, 2.0, 2.5, 3.0];

/// The next value of `steps` after `v`, upward or downward.
fn step(steps: &[f32], v: f32, up: bool) -> f32 {
    if up {
        steps.iter().copied().find(|&s| s > v + 1e-3).unwrap_or(v)
    } else {
        steps.iter().rev().copied().find(|&s| s < v - 1e-3).unwrap_or(v)
    }
}

/// Map zoom and interface scale, kept across sessions. Both are relative to the screen's
/// pixel ratio, so 1 looks the same size on any display.
struct Scales {
    zoom: f32,
    ui: f32,
    /// What they are kept under.
    key: String,
}

impl Scales {
    fn load(key: String) -> Scales {
        let saved = storage::load(&key).and_then(|b| String::from_utf8(b).ok()).and_then(|text| {
            let mut v = text.split_whitespace().map(|x| x.parse::<f32>().ok());
            Some((v.next()??, v.next()??))
        });
        // By default the interface fits the original's minimum screen of 800×600.
        let (zoom, ui) = saved.unwrap_or_else(|| (1.0, (screen_width() / MIN_W).min(screen_height() / MIN_H).min(1.0)));
        Scales { zoom, ui, key }
    }

    /// Screen pixels per world pixel, and per interface pixel.
    fn effective(&self) -> (f32, f32) {
        (self.zoom * screen_dpi_scale(), self.ui * screen_dpi_scale())
    }

    fn store(&self) {
        storage::store(&self.key, format!("{} {}", self.zoom, self.ui).as_bytes());
    }
}

/// A player at this computer: its character, its interface and its look at the map, over the
/// whole screen, or over its half with two of them.
struct Seat {
    player: usize,
    hud: hud::Hud,
    scales: Scales,
    gestures: touch::Gestures,
    looking: Looking,
}

/// What a [`Seat`] keeps of its camera and cursor from a frame to the next.
#[derive(Clone, Copy)]
struct Looking {
    view: (i32, i32),
    cam: (i32, i32),
    /// The tick of the last step the arrow keys made (one a tick).
    stepped_at: Option<u64>,
    /// `CliqueSurTerrain`: the left button went down on the map, so its release acts there.
    pressed_on_map: bool,
    /// How far the fingers have pinched since the zoom last changed.
    pinched: f32,
    /// The camera dragged away from the character (top-left, map pixels), and the mouse's drag.
    free_cam: Option<(f32, f32)>,
    pan_from: Option<(f32, f32)>,
    panning: bool,
    /// The last frame's zoom, and the point of the screen (physical pixels) whose spot on the map
    /// stays put when the zoom changes with the camera free (the middle of the screen if `None`).
    last_zoom: f32,
    zoom_anchor: Option<(f32, f32)>,
}

impl Seat {
    fn new(player: usize, hud: hud::Hud, scales: Scales) -> Seat {
        let looking = Looking { view: (0, 0), cam: (0, 0), stepped_at: None, pressed_on_map: false, pinched: 1.0, free_cam: None, pan_from: None, panning: false, last_zoom: 0.0, zoom_anchor: None };
        Seat { player, hud, scales, gestures: Default::default(), looking }
    }
}

/// How near two characters must be for their screens to join (`screens=joined`), as a share of
/// the whole screen each way, and how far for them to part.
const JOIN: f64 = 0.6;
const PART: f64 = 0.8;

/// Where the left half of a single picture over both halves (each `view` big) starts, showing
/// both characters; none when they are too far apart for that (`joined`: they were not).
fn joined_cam(world: &World, players: (usize, usize), view: (i32, i32), joined: bool) -> Option<(i32, i32)> {
    let (a, b) = (&world.persos[players.0], &world.persos[players.1]);
    let (w, h) = world.terrain.size_px();
    let limit = if joined { PART } else { JOIN };
    // from the one to the other, the short way on a torus; then the picture around their middle
    let axis = |a: i64, b: i64, view: i64, map: i64| {
        let d = if world.terrain.torus { (b - a + map / 2).rem_euclid(map) - map / 2 } else { b - a };
        let start = a + d / 2 - view / 2;
        let start = if world.terrain.torus || map < view { start } else { start.clamp(0, map - view) };
        (d.abs() as f64 <= view as f64 * limit).then_some(start as i32)
    };
    Some(wrap_cam(world, (axis(a.x, b.x, view.0 as i64 * 2, w)?, axis(a.y, b.y, view.1 as i64, h)?)))
}

/// A camera drawing `size` units over the whole window, or its part `port` (physical pixels
/// from the bottom left; fractional sizes, so drawing and mouse use exactly the same scale).
/// The window is drawn to directly, in physical pixels.
fn camera(size: (f32, f32), port: Option<(i32, i32, i32, i32)>) -> Camera2D {
    let mut c = Camera2D::from_display_rect(Rect::new(0.0, 0.0, size.0, size.1));
    // `from_display_rect` is upside down on the window (it suits render targets).
    c.zoom.y = -c.zoom.y;
    c.viewport = port;
    c
}

/// `Scrolling_Immediat`: centre the player's top-left corner, clamped to the map. `view` is
/// the visible area in world pixels. Zoomed out beyond the map's size, the player simply stays
/// centred on that axis instead of the map sticking to the top-left corner.
/// See `load_game`.
const WORLD_WORK_PER_CELL: u64 = 4;

/// How far the mouse moves with its left button down (in CSS pixels) before it drags the map.
const PAN_SLOP: f32 = 6.0;

/// The characters of the people at this computer, with their places in `options.players`: by
/// their names, which tell who is who in a game resumed too. One there was no room for is
/// left out, but there is somebody for each of the `seats` as long as anybody is left.
fn party(world: &World, options: &options::Options, seats: usize) -> Vec<(usize, usize)> {
    let mut party: Vec<(usize, usize)> = Vec::new();
    for k in 0..options.players.len().max(seats) {
        let mut free = (0..world.persos.len()).filter(|&i| world.persos[i].player && !party.iter().any(|m| m.1 == i));
        let name = options.names.get(k).filter(|n| !n.is_empty());
        let found = match name {
            Some(name) => free.clone().find(|&i| world.persos[i].name == *name),
            None => free.clone().find(|&i| !options.names.contains(&world.persos[i].name)),
        };
        party.extend(found.or_else(|| free.next().filter(|_| k < seats)).map(|i| (k, i)));
    }
    party
}

/// Whether an order sends the character somewhere, or to act there: the camera then follows
/// it again.
fn sends_character(order: &Order) -> bool {
    use Order::*;
    matches!(
        order,
        Move { .. }
            | Step { .. }
            | Harvest { .. }
            | FindResource { .. }
            | GoOwnCastle { .. }
            | GoToCastle { .. }
            | GoHome { .. }
            | GoToHouse { .. }
            | BuildHouse { .. }
            | GoToTreasure { .. }
            | FindTreasure { .. }
            | GoSell { .. }
            | AttackPerso { .. }
            | AttackHouse { .. }
            | AttackCastle { .. }
            | AttackNearest { .. }
            | AttackGround { .. }
            | Give { .. }
            | Charge { .. }
    )
}

fn follow(world: &World, player: usize, view: (i32, i32)) -> (i32, i32) {
    let p = &world.persos[player];
    let axis = |pos: i64, view: i32, size: usize| {
        let centred = pos as i32 - view / 2;
        let max = size as i32 * 16 - view;
        if max < 0 || world.terrain.torus { centred } else { centred.min(max).max(0) }
    };
    wrap_cam(world, (axis(p.x, view.0, world.terrain.width), axis(p.y, view.1, world.terrain.height)))
}

/// On a torus, the camera brought back onto the map (the view continues across the edges).
fn wrap_cam(world: &World, cam: (i32, i32)) -> (i32, i32) {
    world.terrain.wrap32(cam)
}

/// The free camera's top-left kept on the map (or, zoomed out beyond the map's size, where it
/// is); on a torus, it goes round.
fn clamp_free_cam(world: &World, (x, y): (f32, f32), view: (i32, i32)) -> (f32, f32) {
    let (w, h) = world.terrain.size_px();
    let clamp = |v: f32, view: i32, size: i64| {
        let max = (size as i32 - view) as f32;
        if world.terrain.torus { v.rem_euclid(size as f32) } else if max < 0.0 { v } else { v.clamp(0.0, max) }
    };
    (clamp(x, view.0, w), clamp(y, view.1, h))
}

/// Whether the map can zoom out from showing `view`: while some of the map is out of view (on a
/// torus, the whole map then shows, with repeats around it, dimmed by `render::dim_copies`).
fn can_zoom_out(world: &World, view: (i32, i32)) -> bool {
    let (w, h) = world.terrain.size_px();
    view.0 < w as i32 || view.1 < h as i32
}

/// `TypeCurseur`: what the cursor's top-left (x, y) on the map is over, and its index
/// (`IndiceCible`), see `FrmMoteur2D.frm:1393-1460`. A ghost can only go to its castle, its
/// temples and graves (`ObstacleMort`); carrying something, the cursor gives it to allies or
/// sells it (`ObstacleAmi`).
fn cursor_type(world: &World, rules: &Rules, player: usize, x: i32, y: i32, army: bool) -> (i32, usize) {
    let p = &world.persos[player];
    let carrying = p.holding();
    if !p.alive() {
        return if carrying { (0, 0) } else { world.obstacle_dead(player, x, y) };
    }
    let giveable = p.resources_selected || p.selected_money > 0.0 || !rules.objects.get(p.selected_object as usize).is_some_and(|o| o.inseparable);
    let (cursor, hit) = if carrying {
        match world.obstacle_ally(player, x, y) {
            (1, j) if giveable => (14, j),
            // An allied market buys it.
            (2, j) if world.houses[j].market && world.houses[j].built => (6, j),
            (2, j) if giveable => (14, j),
            (3, j) => (6, j),
            (4, j) => (8, j),
            _ => (0, 0),
        }
    } else {
        let (cursor, hit) = world.obstacle_at(rules, player, x, y, 0, 0);
        // With soldiers selected, an ally (or its house) shows the shield: they would guard it.
        // (Unbuildable ground stays 999 then, where no order goes to the soldiers.)
        match world.obstacle_ally(player, x, y) {
            (1 | 2, j) if army && matches!(cursor, 0 | 1 | 7 | 999) => (17, j),
            _ => (cursor, hit),
        }
    };
    // Ctrl enters the finished home without repairing it, and repairs a damaged allied house.
    let ctrl = is_key_down(KeyCode::LeftControl) || is_key_down(KeyCode::RightControl);
    match cursor {
        4 if ctrl && world.houses[hit].built => (5, hit),
        7 if ctrl && world.houses[hit].life < world.houses[hit].max_life as f64 => (4, hit),
        c => (c, hit),
    }
}

/// Beyond this many ticks waiting, a network game catches up at once rather than at its pace.
const CATCH_UP_BACKLOG: usize = 10;
/// How long a frame may play ticks when catching up with a network game.
const CATCH_UP_SLICE: f64 = 0.03;
/// The network game's save (one at a time), and its room's code.
const NET_SAVE: &str = "net-save";
const NET_ROOM: &str = "net-room";

/// How often the game in progress is saved, in seconds.
const AUTOSAVE_INTERVAL: f64 = 5.0;
/// Ticks a frame may run to catch up with the clock.
const MAX_TICKS_PER_FRAME: u32 = 5;

/// A language's data files and font (see `assets::load_language`).
type LanguageFiles = (Vec<(String, Vec<u8>)>, Option<Vec<u8>>);

struct Loaded {
    options: options::Options,
    /// The text's language: its folder in `Donnees/`.
    lang: String,
    /// Those of `Langues.ini`, and every file, to change language during the game.
    languages: Vec<sim::rules::Language>,
    manifest: assets::Manifest,
    /// The world was just made, not resumed from the save.
    created: bool,
    music: music::Music,
    effects: effects::Effects,
    files: Files,
    rules: Rules,
    world: World,
    textures: assets::Textures,
}

/// Another language's files, once downloaded: its rules, and its font for the text.
fn take_language(files: &mut Files, folder: &str, (loaded, font): LanguageFiles) -> Result<Rules, String> {
    for (path, data) in loaded {
        files.insert(&path, data);
    }
    let rules = Rules::load(files, folder)?;
    text::set_fallback(font.as_deref());
    Ok(rules)
}

/// Downloads the data and images and creates the world, reporting progress.
async fn load_game(progress: loading::Progress) -> Result<Loaded, String> {
    let mut manifest = assets::Manifest::load().await?;
    // the language first, for the loading screen's labels
    let languages = load_string(manifest.url("Donnees/Langues.ini").unwrap_or_default()).await.unwrap_or_default();
    let languages = sim::rules::Language::list(&sim::ini::Ini::parse(&languages));
    let mut lang = lang::choose(&languages).folder;
    manifest.only_language(&languages, &lang);
    progress.load_decoration(&manifest, &lang).await;
    progress.set_total(manifest.data_bytes() + assets::image_work(manifest.image_estimate()));
    let mut files = assets::load_files(&manifest, &progress).await?;
    let mut rules = Rules::load(&files, &lang)?;
    // the characters the interface's font lacks (Chinese, Japanese)
    if let Some(url) = manifest.url(&format!("Polices/{lang}.otf")) {
        match load_file(url).await {
            Ok(bytes) => text::set_fallback(Some(&bytes)),
            Err(e) => {
                warn!("Polices/{lang}.otf: {e}");
            }
        }
    }
    let mut textures = assets::Textures::new(&manifest);
    let (terrain, persos) = render::images(&rules, &manifest, files.mods());
    let hud = hud::images(&rules, &languages);
    let all: Vec<String> = terrain.iter().chain(&persos).chain(&hud).cloned().collect();
    let images: u64 = textures.missing(&all).iter().map(|p| assets::image_work(manifest.size(p))).sum();
    progress.set_total(manifest.data_bytes() + images + effects::SOUND_WORK);
    textures.load_all(&manifest, &terrain, &progress, &progress.label(7)).await;
    render::add_border_tiles(&mut textures);
    textures.load_all(&manifest, &persos, &progress, &progress.label(6)).await;
    textures.load_all(&manifest, &hud, &progress, &progress.label(10)).await;
    progress.message(&progress.label(11));
    let mut effects = effects::Effects::new(&files, &progress).await;
    // The page loads the game behind its menus: the world waits for a game to be chosen.
    // (a frame at a time: `wait_seconds` takes off the last frame's duration, so it is over at
    // once after a slow frame, and would spin here forever)
    while !storage::started() {
        assets::yield_now().await;
    }
    let options = options::Options::load();
    // The mods of that game: only now are they known.
    if !options.mods.is_empty() {
        files.set_mods(&options.mods);
        rules = Rules::load(&files, &lang)?;
        let (terrain, persos) = render::images(&rules, &manifest, files.mods());
        let all: Vec<String> = terrain.into_iter().chain(persos).chain(hud::images(&rules, &languages)).collect();
        progress.expect(textures.missing(&all).iter().map(|p| assets::image_work(manifest.size(p))).sum());
        textures.load_all(&manifest, &all, &progress, &progress.label(6)).await;
        effects.add_mods(&files).await;
    }
    // a language chosen in the menus meanwhile (the game then finds its command done)
    let chosen = lang::choose(&languages).folder;
    if chosen != lang {
        let font = manifest.url(&format!("Polices/{chosen}.otf")).map(str::to_owned);
        match assets::load_language(manifest.language_files(&chosen), font).await.and_then(|l| take_language(&mut files, &chosen, l)) {
            Ok(r) => (rules, lang) = (r, chosen),
            Err(e) => {
                warn!("{chosen}: {e}");
            }
        }
    }
    progress.message(&progress.label(2));
    options.set_rules(&mut rules);
    let touch_screen = storage::touch_screen();
    layout::set_touch(storage::layout().or(options.touch).unwrap_or(touch_screen));
    let mut setup = WorldSetup { seed: (macroquad::miniquad::date::now() * 1000.0) as u64 as u32, ..Default::default() };
    setup.roads = if options.ring_roads { sim::world::Roads::Ring } else { sim::world::Roads::Nearest };
    setup.torus = !options.closed_edges;
    setup.landscape = if options.original_land { sim::landscape::Landscape::Original } else { sim::landscape::Landscape::Natural };
    // (a world type out of range: the last)
    setup.world_type = match options.world {
        Some(n) => Some((n - 1).min(rules.world_types.len().saturating_sub(1))),
        None if options.original_land => setup.world_type,
        None => None,
    };
    setup.shape = options.shape;
    setup.towns = if options.scattered_towns { sim::world::Towns::Scattered } else { sim::world::Towns::Compact };
    setup.monsters = if options.waiting_monsters { sim::world::Monsters::Wait } else { sim::world::Monsters::Roam };
    setup.paths = if options.greedy_paths { sim::path::Paths::Greedy } else { sim::path::Paths::Fastest };
    setup.chase = if options.direct_chase { sim::path::Chase::Direct } else { sim::path::Chase::Intercept };
    if let Some(speed) = options.speed {
        setup.speed = speed;
    }
    if let Some(seed) = options.seed {
        setup.seed = seed;
    }
    if let Some((w, h)) = options.size {
        // as many resource nodes per cell as the default 128×128 world
        setup.resources = setup.resources * w * h / (setup.width * setup.height);
        (setup.width, setup.height) = (w, h);
    }
    if !options.players.is_empty() {
        setup.players = options.players.clone();
    }
    if options.me.is_none() {
        setup.companions = setup.players.len().saturating_sub(if options.two_screens { 2 } else { 1 });
    }
    setup.names = options.names.clone();
    setup.characters = options.characters.clone();
    if options.me.is_some() && !options.saved_stats {
        for c in setup.characters.iter_mut().flatten() {
            c.progress = None;
        }
    }
    if options.fiefs.is_some() || options.villagers.is_some() {
        // The default fiefs keep their people; extra ones get a random one, like the original's
        // "Aléatoire", each fief its own team.
        let mut rng = sim::vb::Rnd::new(setup.seed);
        let citizens = options.villagers.unwrap_or(setup.fiefs[0].citizens);
        setup.fiefs = (0..options.fiefs.unwrap_or(setup.fiefs.len()))
            .map(|i| {
                let random = (rng.next() * rules.peoples.len() as f64) as usize % rules.peoples.len();
                let people = setup.fiefs.get(i).map_or(random, |f| f.people);
                sim::world::FiefSetup { people, team: i as i64 + 1, epoch: 0, citizens }
            })
            .collect();
    }
    options.set_up(&rules, &mut setup);
    // Making the world counts as so many bytes of data per cell (a 128×128 one takes about as
    // long as 65 KB of data, a 256×256 one as 260 KB).
    let world_work = (setup.width * setup.height) as u64 * WORLD_WORK_PER_CELL;
    progress.expect(world_work);
    // A saved game is resumed only with the setup options it was made with.
    let same_setup = !options.new && storage::load("setup").is_some_and(|k| k == options.setup_key().as_bytes());
    // Resume the saved game if there is one that fits these rules; in network play, the room's
    // own save when coming back to it.
    let saved = match options.me {
        None => storage::load("save").filter(|_| same_setup),
        Some(_) => storage::load(NET_SAVE).filter(|_| options.resume && storage::load(NET_ROOM).is_some_and(|r| r == options.room.as_bytes())),
    };
    let saved = saved.and_then(|bytes| match World::load(&rules, &bytes) {
        Ok(world) => Some(world),
        Err(e) => {
            warn!("discarding the saved game: {e}");
            None
        }
    });
    let mut created = false;
    let world = match saved {
        Some(world) => world,
        None => {
            created = true;
            if options.me.is_none() {
                storage::store("setup", options.setup_key().as_bytes());
            } else {
                // (no save for this room yet)
                storage::store(NET_ROOM, options.room.as_bytes());
                storage::store(NET_SAVE, &[]);
            }
            World::create(&rules, &files, &setup)?
        }
    };
    progress.work(world_work);
    Ok(Loaded { options, lang, languages, created, music: music::Music::new(&manifest), manifest, effects, files, rules, world, textures })
}

#[macroquad::main(window_conf)]
async fn main() {
    show_mouse(false);
    let screen = loading::LoadingScreen::new();
    let task = start_coroutine(load_game(screen.progress.clone()));
    while !task.is_done() {
        screen.draw();
        next_frame().await;
    }
    let Loaded { options, mut lang, languages, manifest, created, mut music, mut effects, mut files, mut rules, mut world, textures } = match task.retrieve().unwrap() {
        Ok(l) => l,
        Err(e) => loop {
            screen.progress.message(&format!("&{}#{e}", lang::tr(["Erreur", "Error", "Error", "エラー", "错误"])));
            screen.draw();
            next_frame().await;
        },
    };
    let mut net = options.me.map(|me| net::Net::new(&world, &options.players, &options.names, me, world.tick));
    let player = net.as_ref().and_then(|n| n.player()).or_else(|| world.persos.iter().position(|p| p.player)).unwrap();
    // The characters played at this computer, with their places in `options.players`.
    let other = options.two_screens && options.me.is_none();
    let party = if net.is_some() { vec![(0, player)] } else { party(&world, &options, if other { 2 } else { 1 }) };
    // The second player, if any, keeps its own; the first one had `world.player` last.
    let second = party.iter().find(|&&(k, _)| other && k == 1).map(|&(_, i)| i);
    let first = match net {
        Some(_) => player,
        None => world.player.filter(|&i| Some(i) != second && party.iter().any(|m| m.1 == i)).unwrap_or(party[0].1),
    };
    let players: Vec<usize> = std::iter::once(first).chain(second).collect();
    let player = first;
    let report_progress = |world: &World, rules: &Rules, new_game: bool| {
        for &(place, i) in &party {
            let p = &world.persos[i];
            storage::progress(&p.progress(rules).text(), new_game, place, p.frags, p.deaths);
        }
    };
    report_progress(&world, &rules, created);
    // In network play, the world starts with the server's first tick, once the players have made their worlds.
    // Coming back to a game in progress, the ticks missed are played first, as fast as can be.
    if let Some(net) = &mut net {
        if options.resume {
            info!("resuming at tick {}", world.tick);
            net.since();
        } else {
            net.loaded();
        }
        while net.backlog() == 0 {
            net.poll();
            let (ready, players) = net.waiting;
            screen.progress.message(&if options.resume {
                lang::tr(["Reprise de la partie…", "Resuming the game…", "Reanudando la partida…", "ゲームを再開中…", "正在恢复游戏…"]).to_owned()
            } else {
                format!("{} ({ready} / {players} {})…", lang::tr(["En attente des autres joueurs", "Waiting for the other players", "Esperando a los demás jugadores", "他のプレイヤーを待っています", "正在等待其他玩家"]), lang::tr(["prêts", "ready", "listos", "準備完了", "已就绪"]))
            });
            screen.draw();
            next_frame().await;
        }
        while net.backlog() > MAX_TICKS_PER_FRAME as usize {
            let start = perf::now();
            while perf::now() - start < CATCH_UP_SLICE && let Some(tick) = net.next_tick() {
                world.step(&rules, &tick);
                net.after_tick(&world);
            }
            net.poll();
            let left = net.backlog() as f64 / world.speed as f64;
            screen.progress.message(&format!("{} {left} {}", lang::tr(["Rattrapage de la partie : encore", "Catching up with the game:", "Alcanzando la partida: quedan", "ゲームに追いついています：残り", "正在追赶游戏进度：还剩"]), lang::tr(["s de jeu…", "s of play left…", "s de juego…", "秒…", "秒…"])));
            screen.draw();
            next_frame().await;
        }
    }
    screen.finish();
    // A resumed solo game takes the speed it is started with (a network one keeps the room's).
    if let (Some(speed), None) = (options.speed, options.me) {
        world.speed = speed;
    }
    if options.god {
        world.god = Some(player);
        // at once, for the still scenes of the rendering tests
        world.refill_god(&rules);
    }
    let fief = world.persos[player].fief;
    if let Some(object) = options.hold.filter(|&o| o < rules.objects.len()) {
        world.persos[player].selected_object = object as i64;
    }
    if options.emperor {
        world.change_emperor(&rules, fief, player as i64, false);
    }
    if let Some(pct) = options.advance {
        let speed = world.epoch_speed;
        world.fiefs[fief].change_epoch(&rules, &mut world.castles[fief], speed);
        let f = &mut world.fiefs[fief];
        f.epoch_timer = (f.epoch_timer as f64 * (1.0 - pct / 100.0)) as i64;
    }
    for &(object, left) in options.effects.iter().filter(|&&(o, _)| o < rules.objects.len()) {
        let p = &mut world.persos[player];
        let d = rules.objects[object].duration;
        p.add_effect(&rules, object, d, d, None);
        if let (Some(left), Some(e)) = (left, p.effects.last_mut()) {
            e.duration = left;
        }
    }
    if created {
        for (name, count) in &options.inventory {
            let object = name.parse::<usize>().ok().filter(|&o| o < rules.objects.len()).or_else(|| {
                rules.objects.iter().position(|o| o.name.to_lowercase() == name.to_lowercase())
            });
            match object {
                Some(object) => (0..*count).for_each(|_| world.persos[player].add_object(&rules, object)),
                None => {
                    warn!("inventory: no object {name}");
                }
            }
        }
    }
    // The interface's random choices (tracks, tips), not the world's: different each game.
    rand::srand((macroquad::miniquad::date::now() * 1000.0) as u64);
    // The game starts with a "Debut" track (`FrmMoteur2D.frm:405`).
    music.play(music::DEBUT, false);
    let mut last_save = get_time();
    let mut save_size = 0;
    let split = players.len() > 1;
    let touch_first = !split && storage::layout().or(options.touch).unwrap_or(storage::touch_screen());
    if split {
        controls::select(Device::Keyboard);
    }
    let new_hud = || hud::Hud::new(hud::Strings::load(&files, &lang), hud::WindowStrings::load(&files, &lang), hud::TooltipLabels::load(&files, &lang), &files, &lang, rules.objects.len());
    let mut hud = new_hud();
    for (i, &(object, left)) in options.recharges.iter().filter(|&&(o, _)| o < rules.objects.len()).enumerate() {
        let p = &mut world.persos[player];
        p.add_object(&rules, object);
        p.add_recharge(object, left);
        hud.bind_object(object, i as i32 + 1);
    }


    // `Afficher_Conseil`: a tip to start with (not in the still scenes of the rendering tests).
    if !options::test_mode() && storage::shows(storage::Show::Messages) && storage::shows(storage::Show::Tip) {
        hud.add_tip(rand::gen_range(0.0, 1.0));
    }
    if created && net.is_none() && party.len() < options.players.len() {
        // (a scenario's side: the page counts the places of the other worlds)
        hud.add_notice(lang::tr(["&Il n'y a pas assez de place pour tous vos personnages.", "&There is not enough room for all your characters.", "&No hay sitio suficiente para todos sus personajes.", "&すべてのキャラクターを配置する空きがありません。", "&没有足够的位置容纳您的所有角色。"]));
    }
    if party.len() > players.len() && !touch_first {
        hud.add_notice(lang::tr(["Touche ² (à gauche du 1) : changer de personnage.", "Key left of 1: switch character.", "Tecla a la izquierda del 1: cambiar de personaje.", "1 の左のキー：キャラクター切り替え。", "1 左侧的键：切换角色。"]));
    }
    // (two halves of the screen have scales of their own)
    let scales = || Scales::load(controls::key(if split { "settings-split" } else { "settings" }));
    let mut seats = vec![Seat::new(player, hud, scales())];
    if let Some(&second) = players.get(1) {
        controls::select(Device::Mouse);
        seats.push(Seat::new(second, new_hud(), scales()));
    }
    for seat in &mut seats {
        seat.hud.rebuild_elsewhere = options.rebuild_elsewhere;
    }
    // Both halves show a single picture (see `joined_cam`).
    let mut joined = false;
    let mut orders = Vec::new();
    // When the next tick is due, in solo and in network play.
    let mut next_tick = get_time();
    let mut net_due = 0.0f64;
    // Made the first time the map is zoomed far out.
    let mut overview: Option<render::Overview> = None;
    let mut perf = perf::Perf::default();
    let touch_screen = storage::touch_screen();
    // The speed the page's menu was told of.
    let mut shown_speed = None;
    let mut speech = speech::Speech::default();
    // Another language's files on their way (see `MenuCommand::Language`).
    let mut new_language: Option<(String, Coroutine<Result<LanguageFiles, String>>)> = None;
    loop {
        let frame_start = perf::now();
        // The interface the menu chose, else the address's, else the screen's; with the touch
        // one the fingers are read as such, not as a mouse.
        // (two players on a screen have a keyboard and a mouse)
        let touch = !split && storage::layout().or(options.touch).unwrap_or(touch_screen);
        layout::set_touch(touch);
        simulate_mouse_with_touch(!touch);
        perf.frame();
        // The frame covers the window; the map and the interface each have their own scale.
        // `screen_width()` and the mouse are in CSS pixels; the frame is in physical pixels.
        let dpi = screen_dpi_scale();
        let (full_w, h) = ((screen_width() * dpi) as i32, (screen_height() * dpi) as i32);
        // two players: a half of the screen each, side by side
        let w = full_w / seats.len() as i32;
        let joined_at = match &seats[..] {
            [a, b] if options.joined_screens && a.scales.zoom == b.scales.zoom && a.looking.free_cam.is_none() && b.looking.free_cam.is_none() => {
                joined_cam(&world, (a.player, b.player), a.looking.view, joined)
            }
            _ => None,
        };
        joined = joined_at.is_some();
        set_default_camera();
        clear_background(BLACK);
        for (k, seat) in seats.iter_mut().enumerate() {
            if split {
                controls::select(if k == 0 { Device::Keyboard } else { Device::Mouse });
            }
            let port = split.then_some((k as i32 * w, 0, w, h));
            let Seat { player, hud, scales, gestures, looking } = seat;
            let player = *player;
            let Looking { mut view, mut cam, mut stepped_at, mut pressed_on_map, mut pinched, mut free_cam, mut pan_from, mut panning, mut last_zoom, mut zoom_anchor } = *looking;
            let (zoom, ui) = scales.effective();
            // The touch interface fits a window in a phone's shorter side, whatever the setting;
            // a tablet's has room to spare.
            let ui = if touch { (w.min(h) as f32 / layout::TOUCH_SIDE).min(layout::TOUCH_MAX_SCALE * dpi) } else { ui };
            // (nor is a half of the screen smaller than the interface)
            let ui = if split { ui.min(w as f32 / MIN_W).min(h as f32 / MIN_H) } else { ui };
            let view_f = (w as f32 / zoom, h as f32 / zoom);
            let new_view = (view_f.0.ceil() as i32, view_f.1.ceil() as i32);
            if new_view != view {
                view = new_view;
                cam = follow(&world, player, view);
            }
            if let Some((fx, fy)) = free_cam
                && last_zoom > 0.0
                && zoom != last_zoom
            {
                let (ax, ay) = zoom_anchor.unwrap_or((w as f32 / 2.0, h as f32 / 2.0));
                let moved = (fx + ax / last_zoom - ax / zoom, fy + ay / last_zoom - ay / zoom);
                free_cam = Some(clamp_free_cam(&world, moved, view));
            }
            (last_zoom, zoom_anchor) = (zoom, None);
            let hud_f = (w as f32 / ui, h as f32 / ui);
            let hud_size = (hud_f.0 as i32, hud_f.1 as i32);
            layout::set_screen(hud_size.0, hud_size.1);
            hud.set_scale(ui);
            hud.cursor_css = 24.0 * ui / dpi;
            hud.set_zoom(scales.zoom, zoom);

            let fingers = if touch { gestures.poll(dpi) } else { touch::Frame::default() };
            let (mx, my) = if touch {
                fingers.pos
            } else {
                controls::pointer((k as i32 * w) as f32, (w as f32, h as f32), dpi)
            };
            // The interface's mouse (`SourisX/Y`), clamped to the screen like the original.
            let (hx, hy) = (((mx / ui) as i32).clamp(0, hud_size.0), ((my / ui) as i32).clamp(0, hud_size.1));
            let input = if touch { hud::Input::from_fingers((hx, hy), &fingers, ui) } else { hud::Input::poll((hx, hy)) };

            // Dragging the map looks elsewhere (not in the original, whose camera follows the
            // character but for the map window's): with the left button pressed on the map, once
            // the mouse has moved a few pixels (its release then does nothing), or with a finger
            // (unless it drags a building into place). The camera stays there until the character
            // is sent somewhere, Space, or the HUD's button or arrow.
            let pan = if touch {
                fingers.drag.filter(|_| hud.placing.is_none() && !hud.over_touch_ui(&world, &rules, player, (hx, hy)))
            } else if let (Some(from), true) = (pan_from, is_mouse_button_down(MouseButton::Left)) {
                if !panning && (mx - from.0).hypot(my - from.1) > PAN_SLOP * dpi {
                    panning = true;
                }
                pan_from = Some((mx, my));
                panning.then_some((mx - from.0, my - from.1))
            } else {
                None
            };
            if let Some((dx, dy)) = pan {
                let (fx, fy) = free_cam.unwrap_or((cam.0 as f32, cam.1 as f32));
                free_cam = Some(clamp_free_cam(&world, (fx - dx / zoom, fy - dy / zoom), view));
            }
            // (a release that ends a drag is not a click)
            let input = if panning && input.left_released { hud::Input { left_released: false, ..input } } else { input };
            // With soldiers, a button held on the map drags a rectangle to select them, as in the
            // original (instead of the map: only the others pan it).
            let army_ready = !touch && hud::Hud::army_ready(&world, player);
            let ended = hud.army.update(army_ready, (mx, my), hud::army::MIN_DRAG * ui, is_mouse_button_down(MouseButton::Left), is_mouse_button_down(MouseButton::Right));
            let input = if ended.is_some_and(|e| e.big && !e.right) { hud::Input { left_released: false, ..input } } else { input };
            if !is_mouse_button_down(MouseButton::Left) && !input.left_released {
                pan_from = None;
                panning = false;
            }
            if hud.take_follow_request() || is_key_pressed(KeyCode::Space) {
                free_cam = None;
                cam = follow(&world, player, view);
            }
            if let Some((fx, fy)) = free_cam {
                cam = (fx.round() as i32, fy.round() as i32);
            }
            if let Some((x, y)) = joined_at {
                cam = (x + k as i32 * view.0, y);
            }
            if let Some(c) = hud.camera() {
                cam = c;
            }
            cam = wrap_cam(&world, cam);
            let (mw, mh) = world.terrain.size_px();
            hud.set_view(cam, view, world.terrain.torus.then_some((mw as i32, mh as i32)));
            hud.set_free_camera(free_cam.map(|_| {
                let p = &world.persos[player];
                let (mw, mh) = world.terrain.size_px();
                let at = |v: i64, size: i64, c: i32, view: i32, map: i64| {
                    (render::rel(world.terrain.torus, (v + size / 2) as i32, c, view, map as i32) as f32 * zoom / ui) as i32
                };
                (at(p.x, p.w as i64, cam.0, view.0, mw), at(p.y, p.h as i64, cam.1, view.1, mh))
            }));
            // What is under the cursor on the map (`Obstacle` on the cursor's top-left).
            let to_world = |p: f32, c: i32| c + (p / zoom).floor() as i32;
            let (wx, wy) = (to_world(mx, cam.0), to_world(my, cam.1));
            let (hover, hit) = cursor_type(&world, &rules, player, wx, wy, hud.army.on);
            // The cursor image is drawn at the interface's scale: its centre on the map. With the
            // touch interface, the building being placed starts in the middle of the screen, then
            // goes where the fingers drag or tap it.
            let centre = if touch {
                let on_map = !hud.over_touch_ui(&world, &rules, player, (hx, hy));
                let drag = fingers.drag.filter(|_| on_map).map_or((0.0, 0.0), |(dx, dy)| (dx / zoom, dy / zoom));
                let tap = (on_map && fingers.tap).then_some((wx, wy));
                let (fw, fh) = (layout::screen_w() as f32 * ui, layout::screen_h() as f32 * ui);
                hud.touch_ghost(drag, tap, (to_world(fw / 2.0, cam.0), to_world(fh / 2.0, cam.1)))
            } else {
                (to_world(mx + 12.0 * ui, cam.0), to_world(my + 12.0 * ui, cam.1))
            };

            set_camera(&camera(view_f, port));
            sharp::begin_frame((w as f32, h as f32));
            let map_start = perf::now();
            let overview = if zoom < render::OVERVIEW_ZOOM {
                if overview.is_none() {
                    overview = render::Overview::new(&world, &textures);
                }
                overview.as_mut().map(|o| {
                    o.update(&world);
                    &*o
                })
            } else {
                None
            };
            // Zoomed far out, effects, numbers and speech would be illegible clutter.
            let far = overview.is_some();
            render::draw_world(&world, &rules, &textures, cam, player, hud.army.on.then_some(hud.army.selected.as_slice()), view, overview);
            if !far {
                for c in render::copies(&world, cam, view) {
                    effects.draw(&textures, c, view, zoom);
                }
            }
            render::dim_copies(&world, player, cam, view);
            let placement = hud.draw_placement(&world, &rules, player, centre, cam);
            // (changing the camera submits the map's drawings)
            set_camera(&camera(hud_f, port));
            let hud_start = perf::now();
            perf.add(perf::Part::Map, hud_start - map_start);
            if !far && storage::shows(storage::Show::Comments) {
                let (torus, (mw, mh)) = (world.terrain.torus, world.terrain.size_px());
                let at = |v: i64, c: i32, view: i32, map: i64| ((render::rel(torus, v as i32, c, view, map as i32) as f32) * zoom / ui) as i32;
                hud.draw_comments(&world, &speech, |x, y| (at(x, cam.0, view.0, mw), at(y, cam.1, view.1, mh)));
            }
            let radial_was_open = hud.radial_open();
            let given = orders.len();
            // The arrow keys walk the character while held (`ClsIntTouches.cls:302-345`, there
            // every frame; here once a tick, which is when it walks).
            let arrow = |minus, plus| is_key_down(plus) as i64 - is_key_down(minus) as i64;
            let (dx, dy) = (arrow(KeyCode::Left, KeyCode::Right), arrow(KeyCode::Up, KeyCode::Down));
            if (dx, dy) != (0, 0) && stepped_at != Some(world.tick) {
                stepped_at = Some(world.tick);
                orders.push(Order::Step { perso: player, dx, dy });
            }
            let on_ui = hud.frame(&world, &rules, &textures, player, &input, &mut orders);
            if input.left_pressed {
                pressed_on_map = !on_ui;
                if !touch && !on_ui && hud.placing.is_none() && !army_ready {
                    pan_from = Some((mx, my));
                }
            }
            if army_ready && !on_ui && hud.placing.is_none() && (input.left_pressed || input.right_pressed) {
                hud.army.begin((mx, my), !input.left_pressed);
            }
            hud.draw_army_drag(ui);
            let placed = !on_ui && hud.map_input(&world, &rules, player, &input, centre, &mut orders);
            let holding = world.persos[player].selected_object >= 0;
            // A rectangle dragged over soldiers selects them; so does a click, one soldier.
            if let Some(e) = ended.filter(|e| e.big) {
                let (x0, x1) = (to_world(e.from.0.min(e.to.0), cam.0), to_world(e.from.0.max(e.to.0), cam.0));
                let (y0, y1) = (to_world(e.from.1.min(e.to.1), cam.1), to_world(e.from.1.max(e.to.1), cam.1));
                hud.army.select(&world, player, (x0, y0, x1 - x0, y1 - y0), (input.shift, input.ctrl), true, (!e.right, e.right), &mut orders);
            }
            // With soldiers, the right button acts when it comes up (so as to tell a click from a
            // drag), and first selects the soldier under the cursor.
            let right_click = if army_ready { ended.is_some_and(|e| e.right && !e.big) } else { input.right_pressed };
            let mut right_acts = right_click;
            if right_click && army_ready && !on_ui && !placed {
                let ordering = hud.army.on && matches!(hover, 0 | 4..=11 | 16 | 17);
                let found = hud.army.select(&world, player, (wx, wy, 0, 0), (input.shift, input.ctrl), false, (false, true), &mut orders);
                if ordering && !found {
                    // Nothing there: the soldiers go back to their own ways.
                    hud.army.clear(&world, player, &mut orders);
                }
                right_acts = !ordering && !hud.army.on;
            }
            if !on_ui && !placed && right_acts && holding {
                // Right click while holding an object puts it back.
                orders.push(Order::Unselect { perso: player });
            } else if !on_ui && !placed && right_acts {
                // Right click on the map: the radial buttons (`FrmMoteur2D.frm:943-961`; the original
                // also moved the cursor onto one, which browsers do not allow).
                match hover {
                    0 | 1 | 4..=8 | 12 | 16 | 999 => hud.open_radial((hx, hy)),
                    // "Chargez!": the soldiers attack the enemy, house or castle.
                    9..=11 => orders.push(Order::Charge {
                        perso: player,
                        kind: (hover - 9) as i64,
                        target: hit as i64,
                        ctrl: is_key_down(KeyCode::LeftControl) || is_key_down(KeyCode::RightControl),
                        shift: is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift),
                    }),
                    _ => {}
                }
            }
            if !on_ui && !placed && input.left_released && pressed_on_map {
                // Left-release on the map (`FrmMoteur2D.frm:828-916`).
                let p = &world.persos[player];
                let perso = player;
                let held = p.selected_object;
                let carrying = p.holding() && p.alive();
                match hover {
                    // Carrying something: sell it in a castle or a market, else drop it, or put
                    // the held object into the own house.
                    // (soldiers selected: the click is for them, but where nothing is built)
                    0 | 16 | 999 if carrying => {
                        let market = world.houses.get(p.house_target).is_some_and(|m| m.market && m.built);
                        if p.in_own_castle || p.in_castle || p.in_house && market {
                            orders.push(Order::SellSelection { perso, fief: p.castle_target });
                        } else if held >= 0 && !rules.objects[held as usize].inseparable {
                            let object = held as usize;
                            orders.push(if p.in_own_house {
                                Order::DepositObject { perso, object, from_inventory: false }
                            } else {
                                Order::DropObject { perso, object, from_inventory: false }
                            });
                            orders.push(Order::SelectObject { perso, object: -1 });
                        } else {
                            orders.push(Order::DropSelection { perso });
                        }
                    }
                    0 | 16 if hud.army.on => orders.push(Order::ArmyMove {
                        perso,
                        soldiers: hud.army.selected.clone(),
                        x: wx as i64 - p.w as i64 / 2,
                        y: wy as i64 - p.h as i64 / 2,
                    }),
                    999 if hud.army.on => {}
                    9..=11 if hud.army.on => orders.push(Order::ArmyAttack { perso, soldiers: hud.army.selected.clone(), kind: (hover - 9) as i64, target: hit }),
                    17 => {
                        orders.push(Order::ArmyGuard { perso, soldiers: hud.army.selected.clone(), target: hit });
                        hud.army.clear(&world, player, &mut orders);
                    }
                    // Quirk: the market test reads the house of the castle's index too.
                    6 if carrying && world.houses.get(hit).is_some_and(|m| m.market && m.built) => {
                        orders.push(Order::GoSell { perso, target: hit, market: true })
                    }
                    6 if carrying => orders.push(Order::GoSell { perso, target: p.fief, market: false }),
                    // The original reads a stale target here; the castle is meant.
                    8 if carrying => orders.push(Order::GoSell { perso, target: hit, market: false }),
                    1 => orders.push(Order::Harvest { perso, node: hit }),
                    4 if hit == perso => orders.push(Order::GoHome { perso, enter: false }),
                    4 => orders.push(Order::GoToHouse { perso, house: hit, repair: true }),
                    5 => orders.push(Order::GoHome { perso, enter: true }),
                    6 => orders.push(Order::GoOwnCastle { perso }),
                    7 | 12 => orders.push(Order::GoToHouse { perso, house: hit, repair: false }),
                    8 => orders.push(Order::GoToCastle { perso, castle: hit }),
                    9 => orders.push(Order::AttackPerso { perso, target: hit }),
                    10 => orders.push(Order::AttackHouse { perso, house: hit }),
                    11 => orders.push(Order::AttackCastle { perso, castle: hit }),
                    13 => orders.push(Order::GoToTreasure { perso, treasure: hit }),
                    14 => orders.push(Order::Give { perso, target: hit }),
                    _ => orders.push(Order::Move {
                        perso,
                        x: wx as i64 - p.w as i64 / 2,
                        y: wy as i64 - p.h as i64 / 2,
                    }),
                }
            }
            if !on_ui && is_mouse_button_pressed(MouseButton::Middle) {
                // The middle button shoots at the ground, or at the house or castle under it
                // (`FrmMoteur2D.frm:681-685`).
                let p = &world.persos[player];
                let kind = match hover {
                    10 => 1,
                    11 => 2,
                    _ => 0,
                };
                orders.push(Order::AttackGround { perso: player, x: wx as i64 - p.w as i64 / 2, y: wy as i64 - p.h as i64 / 2, kind });
            }
            // Sending the character somewhere follows it again.
            if orders[given..].iter().any(sends_character) {
                free_cam = None;
            }
            hud.overlay(&world, &rules, &textures, player, &input, placement, (!on_ui).then_some((hover, hit)));
            if options.perf {
                hud.debug_lines(&perf.lines());
            }
            if let Some(net) = &net {
                hud.absent_lines(&net.absent());
            }
            let present_start = perf::now();
            perf.add(perf::Part::Hud, present_start - hud_start);
            // (going back to the default camera submits the interface's drawings)
            set_default_camera();
            let end = perf::now();
            perf.add(perf::Part::Present, end - present_start);

            // The wheel: scrolls the window lists under it (done by the HUD), rotates the radial
            // buttons, zooms the map, or scales the rest of the interface.
            let wheel = mouse_wheel().1;
            if wheel != 0.0 && !radial_was_open {
                let up = wheel > 0.0;
                match hud.over_window(&world, &rules, player, (hx, hy)) {
                    // Over a status bar the wheel sets the restoring threshold (done by the HUD).
                    _ if hud.over_status_bar((hx, hy)) => {}
                    Some(true) => {}
                    Some(false) => scales.ui = step(&UI_SCALES, scales.ui, up),
                    None if on_ui => scales.ui = step(&UI_SCALES, scales.ui, up),
                    // out only while some of the map is out of view
                    None if up || can_zoom_out(&world, view) => {
                        scales.zoom = step(&ZOOMS, scales.zoom, up);
                        zoom_anchor = Some((mx, my));
                    }
                    None => {}
                }
                scales.store();
            }

            // Two fingers zoom the map, a step each time they have pinched by a quarter.
            if !fingers.down {
                pinched = 1.0;
            }
            pinched *= fingers.pinch;
            if touch && (pinched > 1.25 || pinched < 0.8) {
                let up = pinched > 1.0;
                pinched = 1.0;
                if up || can_zoom_out(&world, view) {
                    scales.zoom = step(&ZOOMS, scales.zoom, up);
                    zoom_anchor = Some((mx, my));
                    scales.store();
                }
            }
            *looking = Looking { view, cam, stepped_at, pressed_on_map, pinched, free_cam, pan_from, panning, last_zoom, zoom_anchor };
        }
        // The line between the two halves (`FrmMoteur2D.frm:2761`).
        if split && !joined {
            draw_rectangle((screen_width() / 2.0).floor() - 1.0, 0.0, 2.0, screen_height(), BLACK);
        }
        perf.add(perf::Part::Frame, perf::now() - frame_start);

        // Every tick due by now, so that the world keeps its pace when frames are slower than
        // ticks; beyond MAX_TICKS_PER_FRAME the backlog is dropped and the world slows down.
        // In network play, the server's ticks instead (and pausing does not stop the world).
        if let Some(net) = &mut net {
            let Seat { hud, looking, .. } = &mut seats[0];
            net.poll();
            for order in orders.drain(..) {
                net.send_order(&order);
            }
            // The ticks are played on a local clock, from a small buffer that absorbs the jitter
            // of their arrival: played as they come, they would bunch up (two steps in a frame,
            // then none). The buffer adapts: starved, the clock waits a tick more (a tick more of
            // delay); with ticks piling up, it runs a little faster. Far behind (a hidden tab, a
            // reconnection), it catches up at once.
            let now = get_time();
            let period = 1.0 / world.speed as f64;
            let catch_up = net.backlog() > CATCH_UP_BACKLOG;
            let start = perf::now();
            net_due = net_due.max(now - period);
            let mut ticks = 0;
            while (if catch_up { perf::now() - start < CATCH_UP_SLICE } else { now >= net_due }) && let Some(tick) = net.next_tick() {
                ticks += 1;
                net_due = if catch_up { now + period } else { net_due + period * if net.backlog() >= 2 { 0.9 } else { 1.0 } };
                perf.time(perf::Part::Tick, || world.step(&rules, &tick));
                net.after_tick(&world);
                effects.tick(&world.events);
                speech.tick(&world, &rules);
                hud.update_messages(&world, &rules, player);
                if net.settled() {
                    hud.automatic_actions(&world, player, &mut orders);
                    hud.craft_from_queue(&world, &rules, player, &mut orders);
                }
            }
            if !catch_up && net.backlog() == 0 && now >= net_due {
                net_due = now + period;
            }
            if ticks > 0 {
                looking.cam = follow(&world, player, looking.view);
            }
            for notice in net.take_notices() {
                hud.add_notice(&notice);
            }
            if std::mem::take(&mut net.closed) {
                hud.add_notice(lang::tr(["&Connexion au serveur perdue : reconnexion…", "&Connection to the server lost: reconnecting…", "&Conexión con el servidor perdida: reconectando…", "&サーバーとの接続が切れました：再接続中…", "&与服务器的连接已断开：正在重新连接…"]));
            }
            if std::mem::take(&mut net.reconnected) {
                info!("reconnected at tick {}", world.tick);
                hud.add_notice(lang::tr(["Reconnecté au serveur.", "Reconnected to the server.", "Reconectado al servidor.", "サーバーに再接続しました。", "已重新连接到服务器。"]));
            }
            if let Some(tick) = net.desync.take() {
                warn!("desync at tick {}", tick);
                let desync = lang::tr(["&Désynchronisation au tick", "&Desync at tick", "&Desincronización en el tick", "&非同期：tick", "&不同步：tick"]);
                let differ = lang::tr([
                    " : les mondes des joueurs diffèrent.",
                    ": the players' worlds differ.",
                    ": los mundos de los jugadores difieren.",
                    "：プレイヤー間でワールドが異なります。",
                    "：玩家的世界不一致。",
                ]);
                hud.add_notice(&format!("{desync} {tick}{differ}"));
            }
        }
        // Switching to another of the characters selected for the game (`Nopersos`), leaving the
        // one played so far to the AI. Not to the second player's.
        if net.is_none() {
            let seated: Vec<usize> = seats.iter().map(|s| s.player).collect();
            for Seat { player, hud, looking, .. } in &mut seats {
                let free: Vec<usize> = party.iter().map(|m| m.1).filter(|i| i == player || !seated.contains(i)).collect();
                let at = free.iter().position(|i| i == player).unwrap_or(0) as i32;
                let to = |by: i32| free[(at + by).rem_euclid(free.len() as i32) as usize];
                if let Some(to) = hud.take_switch_request().map(to).filter(|to| to != player) {
                    hud.switch(&world, *player, to, &mut orders);
                    orders.push(Order::Switch { perso: *player, to });
                    hud.add_notice(&format!("{} {}", lang::tr(["Vous contrôlez", "You control", "Usted controla a", "操作中：", "您控制着"]), world.persos[to].name));
                    *player = to;
                    looking.cam = follow(&world, to, looking.view);
                    looking.stepped_at = None;
                }
                hud.next_character = {
                    let at = free.iter().position(|i| i == player).unwrap_or(0);
                    (free.len() > 1).then(|| world.persos[free[(at + 1) % free.len()]].name.clone())
                };
            }
        }
        // The in-game menu (the page's): it pauses a solo game, not a network one, where the
        // character stands still meanwhile. Quitting saves first.
        for seat in &mut seats {
            if seat.hud.take_menu_request() {
                storage::open_menu();
            }
            seat.hud.set_menu_open(storage::menu_open());
        }
        if shown_speed != Some(world.speed) {
            shown_speed = Some(world.speed);
            storage::show_speed(world.speed, net.is_some());
        }
        let mut quit = false;
        let mut language_changed = false;
        loop {
            match storage::menu_command() {
                storage::MenuCommand::None => break,
                storage::MenuCommand::Quit => quit = true,
                storage::MenuCommand::Language => language_changed = true,
                storage::MenuCommand::Zoom(up) => {
                    for Seat { scales, looking, .. } in &mut seats {
                        if up || can_zoom_out(&world, looking.view) {
                            scales.zoom = step(&ZOOMS, scales.zoom, up);
                        }
                    }
                }
                storage::MenuCommand::Interface(up) => seats.iter_mut().for_each(|s| s.scales.ui = step(&UI_SCALES, s.scales.ui, up)),
                // (in network play, the room's)
                storage::MenuCommand::Speed(v) if net.is_none() => world.speed = v.clamp(options::SPEEDS.0, options::SPEEDS.1),
                storage::MenuCommand::Speed(_) => {}
            }
            seats.iter().for_each(|s| s.scales.store());
        }
        // The page's menu changed the language: the port's own texts follow at once, those of
        // the data once its files are there, the game going on meanwhile.
        if language_changed {
            let folder = lang::choose(&languages).folder;
            new_language = (folder != lang).then(|| {
                let font = manifest.url(&format!("Polices/{folder}.otf")).map(str::to_owned);
                let task = start_coroutine(assets::load_language(manifest.language_files(&folder), font));
                (folder, task)
            });
        }
        if let Some((folder, task)) = new_language.take_if(|(_, task)| task.is_done()) {
            match task.retrieve().unwrap().and_then(|l| take_language(&mut files, &folder, l)) {
                Ok(mut r) => {
                    options.set_rules(&mut r);
                    for Seat { hud, .. } in &mut seats {
                        hud.set_texts(hud::Strings::load(&files, &folder), hud::WindowStrings::load(&files, &folder), hud::TooltipLabels::load(&files, &folder), &files, &folder);
                    }
                    (rules, lang) = (r, folder);
                }
                Err(e) => {
                    warn!("{folder}: {e}");
                }
            }
        }
        let still = seats.iter().any(|s| s.hud.paused()) || options::test_mode() || net.is_some();
        if still {
            next_tick = get_time() + 1.0 / world.speed as f64;
        }
        let mut ticks = 0;
        while !still && get_time() >= next_tick && ticks < MAX_TICKS_PER_FRAME {
            next_tick += 1.0 / world.speed as f64;
            ticks += 1;
            perf.time(perf::Part::Tick, || world.step(&rules, &orders));
            orders.clear();
            effects.tick(&world.events);
            speech.tick(&world, &rules);
            for Seat { player, hud, .. } in &mut seats {
                hud.update_messages(&world, &rules, *player);
                hud.automatic_actions(&world, *player, &mut orders);
                hud.craft_from_queue(&world, &rules, *player, &mut orders);
            }
        }
        if ticks == MAX_TICKS_PER_FRAME {
            next_tick = next_tick.max(get_time());
        }
        if ticks > 0 {
            for Seat { player, looking, .. } in &mut seats {
                looking.cam = follow(&world, *player, looking.view);
            }
        }
        // Quitting saves now (not the original's `ToucheSauvegarderMonde`, F12: the game is saved
        // every few seconds anyway).
        let save_now = !options::test_mode() && quit;
        // Big worlds are saved less often: a second per megabyte (51 MB at 15000 characters).
        if save_now || get_time() - last_save > AUTOSAVE_INTERVAL.max(save_size as f64 / 1e6) {
            last_save = get_time();
            perf.time(perf::Part::Save, || {
                let bytes = world.save();
                save_size = bytes.len();
                storage::store(if net.is_some() { NET_SAVE } else { "save" }, &bytes);
            });
            report_progress(&world, &rules, false);
        }
        if quit {
            storage::quit();
        }
        // The mood's music, every frame (`FrmMoteur2D.frm:426-438`).
        let player = seats[0].player;
        let p = &world.persos[player];
        if world.victorious(p.team) {
            music.play(music::VICTOIRE, false);
        } else if world.defeated(player) {
            music.play(music::DEFAITE, false);
        } else if (300..400).contains(&p.action) {
            music.play(if p.action == 302 { music::BOSS } else { music::COMBAT }, false);
        } else if !p.alive() {
            music.play(music::MORT, false);
        } else if p.emperor {
            music.play(music::EMPEREUR, true);
        } else {
            music.play(music::VILLE, true);
        }
        if !options::test_mode() {
            music.update();
        }
        next_frame().await;
    }
}
