//! The tab "Multijoueur": two players on this computer (the original's "Mode 2 joueurs", for
//! the games of the other tabs), or online. Online, a player enters a room by creating it, on
//! the server of their own program (`host.rs`), or by its address and code; each picks a
//! people, and the host sets the world and starts. See the `server` crate for the messages.

use super::characters::MODS;
use super::parameters::{COAST, RULES, SHAPES};
use super::profile::{Character, Record, Room as Place, Tab};
use super::ui::{self, Font, GREY, INK, NOTE, RED, Ui, id};
use super::{Menus, encoded, setup::TABS};
use crate::{host, link};
use macroquad::prelude::*;
use serde::Deserialize;
use serde_json::{Value, json};

/// The narrowest window for two (a half of the screen has to hold the interface).
const DUO_WIDTH: f32 = 1000.0;
const SIZES: [i64; 8] = [128, 192, 256, 384, 512, 640, 768, 1024];
/// How long to wait for the slowest players, and what their characters come with (`stats=`).
const WAITS: [(&str, &str); 4] = [("", "sans limite"), ("1.5", "1,5 × le plus rapide"), ("2", "2 × le plus rapide"), ("3", "3 × le plus rapide")];
const STATS: [(&str, &str); 2] = [("", "neufs (leurs gains leur restent)"), ("saved", "tels que sauvegardés")];

#[derive(Clone, Deserialize)]
struct Player {
    name: String,
    fief: usize,
    character: String,
    ready: bool,
    online: bool,
}

/// The room we are in, as the server told it.
#[derive(Clone, Deserialize)]
struct Room {
    room: String,
    you: usize,
    host: usize,
    token: String,
    players: Vec<Player>,
    items: Vec<String>,
}

impl Room {
    fn hosts(&self) -> bool {
        self.you == self.host
    }

    fn get(&self, k: &str) -> &str {
        self.items.iter().find_map(|o| o.strip_prefix(k)?.strip_prefix('=')).unwrap_or("")
    }

    fn set(&mut self, k: &str, v: &str) {
        self.items.retain(|o| o.split('=').next() != Some(k));
        if !v.is_empty() {
            self.items.push(format!("{k}={v}"));
        }
    }

    fn mods(&self) -> Vec<String> {
        self.get("mods").split('+').filter(|m| !m.is_empty()).map(str::to_owned).collect()
    }
}

/// How we asked to enter a room.
#[derive(Clone, Copy, Default, PartialEq)]
enum Entry {
    #[default]
    Create,
    Join,
    Rejoin,
}

#[derive(Default)]
pub struct Lobby {
    room: Option<Room>,
    entry: Entry,
    /// Asked to enter a room, and no answer yet.
    asking: bool,
    /// The code as typed.
    code: String,
    error: String,
    /// The character and name last told to the room.
    told: Option<(String, String)>,
    /// The window of the original's rules.
    rules: bool,
}

/// What the player asked of the page.
enum Asked {
    Nothing,
    Create,
    Join,
    Leave,
    Stop,
    Say(Value),
    /// The host changed the world's options.
    Settings,
}

fn say(message: &Value) {
    link::send(message.to_string());
}

impl Menus {
    pub(super) fn multi_page(&mut self) {
        let title = self.t("Partie multijoueur");
        let (local, online) = (self.t("Local (2 joueurs sur cet ordinateur)"), self.t("En ligne"));
        let u = &mut self.ui;
        u.frame(Rect::new(12.0, 62.0, 677.0, 43.0), &title);
        let duo = &mut self.p.duo;
        let x = 21.0 + 17.0 + u.width(&local, Font::Normal) + 24.0;
        let was = duo.online;
        if u.radio(21.0, 81.0, !was, &local, true) {
            duo.online = false;
        }
        if u.radio(x.round(), 81.0, was, &online, true) {
            duo.online = true;
        }
        self.dirty |= duo.online != was;
        if duo.online {
            self.online_page();
        } else {
            self.duo_page();
        }
    }

    // --- two on this computer

    /// The way to play that "Jouer" starts.
    pub(super) fn game_tab(&self) -> Tab {
        let s = &self.p.setup;
        if s.tab == Tab::Multi && !self.p.duo.online { s.game } else { s.tab }
    }

    fn duo_ready(&self) -> bool {
        let there = |c: Option<&Character>| c.is_some_and(|c| self.available(c));
        there(self.chosen()) && there(self.p.characters.iter().find(|c| c.name == self.p.duo.second)) && self.p.duo.second != self.p.chosen
    }

    /// The second player's character, when the games are played by two.
    pub(super) fn second(&self) -> Option<Character> {
        let two = self.p.duo.on && screen_width() >= DUO_WIDTH && self.duo_ready();
        self.p.characters.iter().find(|c| two && c.name == self.p.duo.second).cloned()
    }

    fn duo_page(&mut self) {
        if !self.p.characters.iter().any(|c| c.name == self.p.duo.second) {
            self.p.duo.second = self.p.characters.iter().find(|c| c.name != self.p.chosen).map_or(String::new(), |c| c.name.clone());
        }
        let ready = self.duo_ready();
        let t = |s: &str| self.data.tr(&self.p.language, s).to_owned();
        let state = format!(
            "{}. {}{}",
            t(if self.second().is_some() { "Mode 2J activé" } else { "Mode 2J désactivé" }),
            t("Jouer lancera alors : "),
            TABS.iter().find(|x| x.0 == self.p.setup.game).map_or(String::new(), |x| t(x.1))
        );
        let narrow = t("Le mode duo est impossible avec la résolution d'affichage actuelle.");
        // (some captions of the game end a quote they do not start)
        let help = [
            vec!["Situé sur la partie gauche de l'écran.", "Utilise uniquement le clavier.", "Le pavé numérique sert à diriger le curseur.", "0 inser\" correspond au clique gauche de la souris.", "Entr\" correspond au clique droit de la souris.", ". Suppr\" correspond au clique central de la souris."],
            vec!["Situé sur la partie droite de l'écran.", "Utilise uniquement la souris."],
        ]
        .map(|lines| lines.iter().map(|l| t(l)).map(|l| if l.contains('"') { format!("\"{l}") } else { l }).collect::<Vec<_>>().join("\n"));
        let texts = ["Mode 2 joueurs", "Sélectionnez 2 personnages différents.", "Activer le mode 2 joueurs sur cet ordinateur.", "Toujours maintenir les 2 écrans séparés.", "Joueur 1", "Joueur 2"].map(t);
        let names: Vec<(String, bool)> = self.p.characters.iter().map(|c| (c.name.clone(), false)).collect();
        let at = |name: &str| names.iter().position(|n| n.0 == name).unwrap_or(usize::MAX);
        let mut chosen = [at(&self.p.chosen), at(&self.p.duo.second)];
        let u = &mut self.ui;
        u.frame(Rect::new(12.0, 115.0, 677.0, 288.0), &texts[0]);
        if !ready && get_time() % 1.0 < 0.5 {
            u.text(677.0 - u.width(&texts[1], Font::Normal), 134.0, &texts[1], RED, Font::Normal);
        }
        let duo = &mut self.p.duo;
        let mut refused = false;
        if u.checkbox(21.0, 134.0, &mut duo.on, &texts[2], ready) {
            refused = duo.on && screen_width() < DUO_WIDTH;
            duo.on &= !refused;
            self.dirty = true;
        }
        self.dirty |= u.checkbox(21.0, 157.0, &mut duo.apart, &texts[3], true);
        let mut picked = None;
        for k in 0..2 {
            let x = 21.0 + 335.0 * k as f32;
            u.frame(Rect::new(x, 180.0, 324.0, 182.0), &texts[4 + k]);
            if u.select(id("duo", k), Rect::new(x + 97.0, 199.0, 130.0, 21.0), &names, &mut chosen[k], !names.is_empty()) {
                picked = Some((k, names[chosen[k]].0.clone()));
            }
            u.text_box(id("duo-help", k), Rect::new(x + 9.0, 230.0, 306.0, 122.0), &help[k], NOTE);
        }
        u.label(21.0, 376.0, &state);
        match picked {
            Some((0, name)) => self.choose_character(name),
            Some((_, name)) => {
                self.p.duo.second = name;
                self.dirty = true;
            }
            None => {}
        }
        if refused {
            self.tell(narrow);
        }
    }

    // --- the room

    /// The mods whose races and objects the menus show: the room's, in one.
    pub(super) fn mods_wanted(&self) -> Vec<String> {
        self.lobby.room.as_ref().map_or_else(|| self.p.setup.mods.clone(), Room::mods)
    }

    /// Takes in what the server says; a frame at a time, whatever the tab.
    pub(super) fn hear(&mut self) {
        while self.start.is_none()
            && let Some(text) = link::receive()
        {
            let Ok(msg) = serde_json::from_str::<Value>(&text) else { continue };
            match msg["t"].as_str() {
                Some("lobby") => {
                    if let Ok(room) = serde_json::from_value(msg) {
                        self.enter(room);
                    }
                }
                Some("start") => self.start_online(&msg),
                Some("error") => self.refused(&msg),
                _ => {}
            }
        }
        if let Some(why) = link::failure() {
            let text = self.t(match why {
                link::Failure::NoAnswer => "Le serveur ne répond pas.",
                link::Failure::Lost => "Connexion au serveur perdue.",
            });
            self.leave_room();
            self.lobby.error = text;
        }
        if self.mods_wanted() != self.mods_shown {
            self.use_mods();
        }
        self.tell_character();
    }

    fn enter(&mut self, mut room: Room) {
        let l = &mut self.lobby;
        let first = l.room.is_none();
        l.asking = false;
        l.error.clear();
        if first {
            l.told = None;
            self.p.room = Place { code: room.room.clone(), token: room.token.clone(), address: self.p.address.clone() };
            l.code = room.room.clone();
            self.dirty = true;
            // (the room's mods are first those of the options)
            if l.entry == Entry::Create && !self.p.setup.mods.is_empty() {
                room.set("mods", &self.p.setup.mods.join("+"));
                say(&json!({"t": "settings", "items": room.items}));
            }
        } else if room.hosts()
            && let Some(own) = l.room.take().filter(Room::hosts)
        {
            // what the server tells back of our options may be older than they are
            room.items = own.items;
        }
        l.room = Some(room);
    }

    /// The server's errors, as sentences.
    fn refused(&mut self, msg: &Value) {
        self.lobby.asking = false;
        if self.lobby.entry == Entry::Rejoin && self.lobby.room.is_none() && msg["code"] != "version" {
            // that game is over for us: the room anew (its lobby, if it is still one)
            self.p.room = Place::default();
            self.dirty = true;
            return self.join();
        }
        let text = match msg["code"].as_str() {
            Some("version") => self.t("Version ou fichiers du jeu différents de ceux de la partie."),
            _ => {
                let text = self.t(msg["message"].as_str().unwrap_or("?"));
                let end = if matches!(self.p.language.as_str(), "JA" | "ZH") { "。" } else { "." };
                let first = text.chars().next().map_or(String::new(), |c| c.to_uppercase().collect());
                format!("{first}{}{end}", text.chars().skip(1).collect::<String>())
            }
        };
        self.lobby.error = text;
        if self.lobby.room.is_none() {
            link::close();
        }
    }

    /// Our character (and its name, else ours) to the room, when it changed.
    fn tell_character(&mut self) {
        let Some(room) = &self.lobby.room else { return };
        let c = self.chosen().filter(|c| self.available(c));
        let character = c.map_or(String::new(), |c| if room.get("stats") == "saved" { c.as_option() } else { c.as_new() });
        let now = (character, c.map_or(&self.p.player_name, |c| &c.name).clone());
        if self.lobby.told.as_ref() != Some(&now) {
            say(&json!({"t": "character", "character": now.0, "name": now.1}));
            self.lobby.told = Some(now);
        }
    }

    fn connect(&mut self, entry: Entry, address: &str, mut message: Value) {
        message["version"] = self.version.clone().into();
        self.lobby = Lobby { entry, asking: true, code: std::mem::take(&mut self.lobby.code), ..Default::default() };
        link::connect(address, message.to_string());
    }

    /// The player's name, else the character's; asks for one if there is none.
    fn online_name(&mut self) -> Option<String> {
        let name = self.p.player_name.trim();
        let name = if name.is_empty() { &self.p.chosen } else { name }.to_owned();
        if name.is_empty() {
            self.lobby.error = self.t("Choisissez un nom.");
            self.ui.focus_on(id("online-name", 0), "");
            return None;
        }
        Some(name)
    }

    fn create(&mut self) {
        let Some(name) = self.online_name() else { return };
        match host::start() {
            Ok(port) => {
                // (it is on this computer's own server)
                self.p.address.clear();
                self.dirty = true;
                self.connect(Entry::Create, &format!("127.0.0.1:{port}"), json!({"t": "create", "name": name}));
            }
            Err(e) => self.lobby.error = format!("{} ({e})", self.t("Le serveur n'a pas pu démarrer.")),
        }
    }

    fn join(&mut self) {
        let code = self.lobby.code.trim().to_uppercase();
        let typed = self.p.address.trim().to_owned();
        let address = match host::port() {
            Some(port) if typed.is_empty() => format!("127.0.0.1:{port}"),
            None if typed.is_empty() => {
                self.lobby.error = self.t("Entrez l'adresse du serveur.");
                return self.ui.focus_on(id("address", 0), "");
            }
            _ => host::with_port(&typed),
        };
        if code.is_empty() {
            self.lobby.error = self.t("Entrez le code de la partie.");
            return self.ui.focus_on(id("code", 0), "");
        }
        // one's place back in a game in progress, with its token
        let last = &self.p.room;
        if last.code == code && last.address == typed && !last.token.is_empty() {
            let message = json!({"t": "rejoin", "room": code, "token": last.token});
            return self.connect(Entry::Rejoin, &address, message);
        }
        let Some(name) = self.online_name() else { return };
        self.connect(Entry::Join, &address, json!({"t": "join", "room": code, "name": name}));
    }

    pub(super) fn leave_room(&mut self) {
        link::close();
        self.lobby = Lobby { code: std::mem::take(&mut self.lobby.code), ..Default::default() };
    }

    /// Back in the menus from a game.
    pub(super) fn after_online(&mut self) {
        self.leave_room();
        if !self.p.room.code.is_empty() {
            self.lobby.code = self.p.room.code.clone();
        }
    }

    /// The host started: the room's options, its seed, everyone's people and our place.
    fn start_online(&mut self, msg: &Value) {
        let texts = |k: &str| msg[k].as_array().into_iter().flatten().map(|v| v.as_str().unwrap_or("").to_owned()).collect::<Vec<_>>();
        let all = |v: Vec<String>| v.iter().map(|s| encoded(s)).collect::<Vec<_>>().join("+");
        let place = &self.p.room;
        let resume = msg["resume"] == true;
        let mut options = texts("items");
        let players: Vec<String> = msg["players"].as_array().into_iter().flatten().map(Value::to_string).collect();
        options.extend([
            format!("seed={}", msg["seed"]),
            format!("players={}", players.join("+")),
            format!("names={}", all(texts("names"))),
            format!("characters={}", all(texts("characters"))),
            format!("me={}", msg["you"]),
            format!("room={}", place.code),
        ]);
        if resume {
            options.push("resume".into());
        }
        link::keep(json!({"t": "rejoin", "room": place.code, "token": place.token, "version": self.version}).to_string());
        // (back in it, it goes on with the character it started with)
        let game = format!("net:{}", place.code);
        self.p.records.retain(|k, _| !k.starts_with("net:") || (resume && *k == game));
        let character = self.chosen().filter(|c| self.available(c)).map_or(String::new(), |c| c.name.clone());
        self.p.records.entry(game).or_insert(Record { character, last: None });
        self.dirty = true;
        // (their copies of the profile would be older than what the game adds to it)
        (self.parameters, self.sheet, self.note) = (None, None, None);
        self.start = Some(options.join("&"));
    }

    fn online_page(&mut self) {
        let mut l = std::mem::take(&mut self.lobby);
        let mut u = std::mem::replace(&mut self.ui, Ui::empty());
        let asked = if l.room.is_some() { self.room_page(&mut u, &mut l) } else { self.entrance(&mut u, &mut l) };
        self.ui = u;
        self.lobby = l;
        match asked {
            Asked::Nothing => {}
            Asked::Create => self.create(),
            Asked::Join => self.join(),
            Asked::Leave => {
                self.p.room = Place::default();
                self.dirty = true;
                self.leave_room();
            }
            Asked::Stop => {
                // (our own room was on it)
                if self.lobby.room.is_some() && self.p.address.is_empty() {
                    self.leave_room();
                }
                host::stop();
            }
            Asked::Say(message) => say(&message),
            Asked::Settings => {
                if let Some(room) = &self.lobby.room {
                    say(&json!({"t": "settings", "items": room.items}));
                }
            }
        }
    }

    /// The server's state, and how to stop it.
    fn server_frame(&self, u: &mut Ui) -> bool {
        let port = host::port();
        u.frame(Rect::new(12.0, 115.0, 677.0, 68.0), &self.t("Serveur"));
        let on = Color::from_rgba(0x18, 0xB0, 0x18, 255);
        draw_circle(27.0, 141.0, 5.5, if port.is_some() { on } else { GREY });
        u.label(41.0, 135.0, &self.t(if port.is_some() { "Serveur lancé" } else { "Serveur arrêté" }));
        let stop = self.t("Arrêter le serveur");
        let w = u.width(&stop, Font::Normal) + 28.0;
        let stopped = u.button(Rect::new(680.0 - w, 129.0, w, 26.0), &stop, port.is_some());
        if let (Some(port), Some(ip)) = (port, host::address()) {
            let text = self.t("Depuis un autre ordinateur du réseau local :");
            u.label(21.0, 161.0, &text);
            let address = if port == host::PORT { ip.to_string() } else { format!("{ip}:{port}") };
            u.text(27.0 + u.width(&text, Font::Normal), 160.0, &address, INK, Font::LargeBold);
        }
        stopped
    }

    fn entrance(&mut self, u: &mut Ui, l: &mut Lobby) -> Asked {
        let mut asked = if self.server_frame(u) { Asked::Stop } else { Asked::Nothing };
        let t = |s: &str| self.data.tr(&self.p.language, s).to_owned();
        let [player, name, create, join, code, enter, address] = ["Joueur", "Votre nom", "Créer une partie", "Rejoindre une partie", "Code de la partie", "Rejoindre", "Adresse du serveur"].map(t);
        let by_itself = t("cet ordinateur");
        u.frame(Rect::new(12.0, 193.0, 677.0, 51.0), &player);
        u.label(21.0, 214.0, &name);
        self.dirty |= u.field(id("online-name", 0), Rect::new(180.0, 210.0, 170.0, 21.0), &mut self.p.player_name, 24);
        u.frame(Rect::new(12.0, 254.0, 333.0, 120.0), &create);
        let w = u.width(&create, Font::Normal) + 28.0;
        if u.button(Rect::new((178.5 - w / 2.0).floor(), 300.0, w, 28.0), &create, !l.asking) {
            asked = Asked::Create;
        }
        u.frame(Rect::new(356.0, 254.0, 333.0, 120.0), &join);
        u.label(365.0, 275.0, &address);
        u.label(365.0, 304.0, &code);
        let r = Rect::new(520.0, 271.0, 160.0, 21.0);
        let own = id("address", 0);
        self.dirty |= u.field(own, r, &mut self.p.address, 60);
        if self.p.address.is_empty() && host::port().is_some() && u.focus != own {
            u.text(r.x + 4.0, r.y + 4.0, &by_itself, GREY, Font::Normal);
        }
        if u.field(id("code", 0), Rect::new(520.0, 300.0, 160.0, 21.0), &mut l.code, 8) {
            l.code = l.code.to_uppercase();
        }
        let typing = u.focus == own || u.focus == id("code", 0);
        let w = u.width(&enter, Font::Normal) + 28.0;
        if !l.asking && (u.button(Rect::new((522.5 - w / 2.0).floor(), 334.0, w, 28.0), &enter, true) || typing && (u.key(KeyCode::Enter) || u.key(KeyCode::KpEnter))) {
            asked = Asked::Join;
        } else if l.asking {
            u.button(Rect::new((522.5 - w / 2.0).floor(), 334.0, w, 28.0), &enter, false);
            u.label(12.0, 386.0, &t("Connexion…"));
        }
        for (k, line) in u.wrap(&l.error, 670.0, Font::Normal).iter().enumerate() {
            u.text(12.0, 386.0 + ui::TEXT_H * k as f32, line, RED, Font::Normal);
        }
        asked
    }

    /// The race of a character as the room has it (`characters=`).
    fn race_of(&self, character: &str) -> String {
        let mut parts = character.split(':');
        let race = parts.next().and_then(|r| r.parse().ok()).and_then(|r| self.data.race(r));
        race.map_or_else(|| self.t("Un villageois"), |r| super::races::race_name(r, &self.p.language, parts.next() == Some("f")))
    }

    fn room_page(&mut self, u: &mut Ui, l: &mut Lobby) -> Asked {
        let mut asked = if self.server_frame(u) { Asked::Stop } else { Asked::Nothing };
        let Some(room) = &mut l.room else { return asked };
        let t = |s: &str| self.data.tr(&self.p.language, s).to_owned();
        let host = room.hosts();

        // the players
        u.frame(Rect::new(12.0, 193.0, 677.0, 178.0), &t("Joueurs"));
        let game = t("Partie");
        u.label(21.0, 214.0, &game);
        u.text(29.0 + u.width(&game, Font::Normal), 207.0, &room.room, INK, Font::Title);
        let fiefs = room.get("fiefs").parse().unwrap_or(4usize).clamp(2, 200);
        let people = t("Peuple ");
        let peoples: Vec<(String, bool)> = (1..=fiefs).map(|f| (format!("{people}{f}"), false)).collect();
        let area = Rect::new(14.0, 236.0, 673.0, 132.0);
        let from = u.scroll(id("players", 0), area, room.players.len() as f32 * 25.0 + 4.0);
        u.clip(Rect::new(area.x, area.y, area.w - 14.0, area.h));
        for (k, p) in room.players.iter().enumerate() {
            let y = area.y + 2.0 + 25.0 * k as f32 - from;
            if y < area.y - 25.0 || y > area.bottom() {
                continue;
            }
            let own = k == room.you;
            let c = if p.online { INK } else { GREY };
            let name = format!("{}{}{}", p.name, if k == room.host { t(" (hôte)") } else { String::new() }, if own { t(" (vous)") } else { String::new() });
            u.text(21.0, y + 4.0, &name, c, if own { Font::Bold } else { Font::Normal });
            let mut at = p.fief.saturating_sub(1);
            if !own {
                u.text(286.0, y + 4.0, &format!("{people}{}", p.fief), c, Font::Normal);
            } else if u.select(id("own-fief", 0), Rect::new(280.0, y, 110.0, 21.0), &peoples, &mut at, true) {
                asked = Asked::Say(json!({"t": "fief", "fief": at + 1}));
            }
            u.text(405.0, y + 4.0, &self.race_of(&p.character), c, Font::Normal);
            let mut ready = p.ready;
            if own && !host {
                if u.checkbox(570.0, y + 4.0, &mut ready, &t("Prêt"), true) {
                    asked = Asked::Say(json!({"t": "ready", "ready": ready}));
                }
            } else if k != room.host && p.ready {
                u.check_mark(Rect::new(570.0, y + 4.0, 13.0, 13.0), true, false, false);
                u.text(587.0, y + 4.0, &t("Prêt"), c, Font::Normal);
            }
        }
        u.unclip();

        // the world, and the game
        let mut changed = false;
        u.frame(Rect::new(12.0, 381.0, 333.0, 260.0), &t("Monde (choisi par l'hôte)"));
        u.frame(Rect::new(356.0, 381.0, 333.0, 260.0), &t("Partie (choisie par l'hôte)"));
        let any = ("".to_owned(), t("au hasard"));
        let sizes: Vec<(String, String)> = SIZES.iter().map(|n| (if *n == 128 { String::new() } else { n.to_string() }, format!("{n} × {n}"))).collect();
        let mut worlds = vec![any.clone()];
        worlds.extend(self.data.names_of(&self.p.language, "worlds").iter().enumerate().map(|(k, n)| ((k + 1).to_string(), n.clone())));
        let own = |all: &[(&str, &str)]| -> Vec<(String, String)> { all.iter().map(|(v, s)| (v.to_string(), t(s))).collect() };
        let shapes: Vec<(&str, &str)> = SHAPES.into_iter().chain([COAST]).collect();
        let lists = [
            (21.0, 0, "size", "Taille de la carte", sizes),
            (21.0, 1, "world", "Type de monde", worlds),
            (21.0, 2, "shape", "Forme du pays", own(&shapes)),
            (365.0, 2, "wait", "Attendre les plus lents", own(&WAITS)),
            (365.0, 3, "stats", "Personnages", own(&STATS)),
        ];
        let line = |row: usize| 400.0 + 29.0 * row as f32;
        for (x, row, key, caption, choices) in lists {
            u.label(x, line(row) + 4.0, &t(caption));
            let mut at = choices.iter().position(|c| c.0 == room.get(key)).unwrap_or(0);
            let names: Vec<(String, bool)> = choices.iter().map(|c| (c.1.clone(), false)).collect();
            if u.select(id(key, 70), Rect::new(x + 135.0, line(row), 180.0, 21.0), &names, &mut at, host) {
                room.set(key, &choices[at].0);
                changed = true;
            }
        }
        for (x, row, key, caption, usual, range) in [(21.0, 3, "fiefs", "Peuples", 4, (2, 200)), (21.0, 4, "villagers", "Villageois par peuple", 10, (1, 2000)), (365.0, 1, "speed", "Vitesse", 10, crate::options::SPEEDS)] {
            u.label(x, line(row) + 4.0, &t(caption));
            let mut v = room.get(key).parse().unwrap_or(usual);
            if u.number(id(key, 70), Rect::new(x + 135.0, line(row), 60.0, 21.0), &mut v, range, host) {
                room.set(key, &if v == usual { String::new() } else { v.to_string() });
                changed = true;
            }
        }
        u.label(21.0, line(5) + 4.0, &t("Graine"));
        let r = Rect::new(156.0, line(5), 100.0, 21.0);
        let mut seed = room.get("seed").to_owned();
        if !host {
            u.sunken(r, ui::PAPER);
            u.text(r.x + 4.0, r.y + 4.0, if seed.is_empty() { &any.1 } else { &seed }, GREY, Font::Normal);
        } else {
            if u.field(id("room-seed", 0), r, &mut seed, 9) {
                seed.retain(|c| c.is_ascii_digit());
                room.set("seed", &seed);
                changed = true;
            }
            if seed.is_empty() && u.focus != id("room-seed", 0) {
                u.text(r.x + 4.0, r.y + 4.0, &any.1, GREY, Font::Normal);
            }
        }
        u.label(365.0, line(0) + 4.0, &t("Règles de l'original"));
        let count = RULES.iter().filter(|r| room.get(r.0) == r.1).count();
        let how = match count {
            0 => t("aucune"),
            n if n == RULES.len() => t("toutes"),
            n => format!("{n} / {}", RULES.len()),
        };
        if u.button(Rect::new(500.0, line(0) - 2.0, 180.0, 25.0), &format!("{how} …"), true) {
            l.rules = true;
        }
        u.label(365.0, line(4) + 4.0, &t("Mods"));
        for (k, (folder, name, _)) in MODS.iter().enumerate() {
            let mut mods = room.mods();
            let mut on = mods.iter().any(|m| m == folder);
            if u.checkbox(500.0, line(4) + 4.0 + 21.0 * k as f32, &mut on, name, host) {
                mods.retain(|m| m != folder);
                if on {
                    mods.push((*folder).to_owned());
                }
                mods.sort();
                room.set("mods", &mods.join("+"));
                changed = true;
            }
        }

        let (leave, play) = (t("Quitter la partie"), t("Jouer"));
        let w = u.width(&leave, Font::Normal) + 28.0;
        if u.button(Rect::new(12.0, 657.0, w, 28.0), &leave, true) {
            asked = Asked::Leave;
        }
        if host {
            let ready = room.players.iter().enumerate().all(|(k, p)| p.ready || k == room.host);
            if u.button_in(Rect::new(589.0, 655.0, 100.0, 31.0), &play, ready, Font::Bold) {
                asked = Asked::Say(json!({"t": "start"}));
            }
        }
        u.text(24.0 + w, 664.0, &l.error, RED, Font::Normal);
        if changed { Asked::Settings } else { asked }
    }

    /// The window of the original's rules, of the room.
    pub(super) fn show_room_rules(&mut self) {
        let mut l = std::mem::take(&mut self.lobby);
        let mut u = std::mem::replace(&mut self.ui, Ui::empty());
        if let Some(room) = l.room.as_mut().filter(|_| l.rules) {
            let t = |s: &str| self.data.tr(&self.p.language, s).to_owned();
            let host = room.hosts();
            u.veil(0.45);
            let r = Rect::new(296.0, 150.0, 420.0, 402.0);
            l.rules = !u.window(r, &t("Règles de l'original"), true) && !u.key(KeyCode::Escape);
            let (x, list) = (r.x + 15.0, |y: f32| Rect::new(r.right() - 205.0, y, 190.0, 21.0));
            let mut y = r.y + 35.0;
            let mut changed = false;
            u.label(x, y + 4.0, &t("Invocations multiples (%)"));
            let mut summons = room.get("summons").parse().unwrap_or(50);
            if u.number(id("room-summons", 0), Rect::new(list(y).x, y, 60.0, 21.0), &mut summons, (0, 200), host) {
                room.set("summons", &if summons == 50 { String::new() } else { summons.to_string() });
                changed = true;
            }
            y += 29.0;
            let mut recharge = room.get("recharge") != "off";
            if u.checkbox(x, y + 2.0, &mut recharge, &t("Délais de rechargement pour les objets."), host) {
                room.set("recharge", if recharge { "" } else { "off" });
                changed = true;
            }
            y += 25.0;
            let mut every = RULES.iter().all(|r| room.get(r.0) == r.1);
            if u.checkbox(x, y + 2.0, &mut every, &t("Tout comme l'original"), host) {
                RULES.iter().for_each(|r| room.set(r.0, if every { r.1 } else { "" }));
                changed = true;
            }
            y += 25.0;
            for (k, (option, value, caption, choices)) in RULES.iter().enumerate() {
                u.label(x, y + 4.0, &t(caption));
                let mut at = (room.get(option) == *value) as usize;
                let names = choices.map(|c| (t(c), false));
                if u.select(id("room-rule", k), list(y), &names, &mut at, host) {
                    room.set(option, if at == 1 { value } else { "" });
                    changed = true;
                }
                y += 29.0;
            }
            let close = t("Fermer");
            let w = u.width(&close, Font::Normal) + 28.0;
            if u.button(Rect::new((r.x + (r.w - w) / 2.0).floor(), r.bottom() - 38.0, w, 27.0), &close, true) {
                l.rules = false;
            }
            if changed {
                say(&json!({"t": "settings", "items": room.items}));
            }
        }
        self.ui = u;
        self.lobby = l;
    }

    pub(super) fn room_rules_open(&self) -> bool {
        self.lobby.rules
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn options_of_a_room() {
        let mut r = Room { room: "ABCD".into(), you: 0, host: 0, token: String::new(), players: Vec::new(), items: vec!["size=256".into(), "mods=a+b".into()] };
        r.set("size", "");
        r.set("roads", "ring");
        r.set("roads", "ring");
        assert_eq!(r.items, ["mods=a+b", "roads=ring"]);
        assert_eq!((r.get("roads"), r.get("size"), r.mods().len()), ("ring", "", 2));
    }
}
