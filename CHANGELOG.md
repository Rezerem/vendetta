# Changelog

## v1.4 (2026-12-28)

- **Port of the online games' server**: chosen in the Multijoueur tab ("Numéro de port"), when the server is stopped, and kept for the next times. Left empty, it is 8766 as before, or another one if it is not free.

## v1.3 (2026-12-28)

- **Several characters in a game**: as in the original, all the characters selected in Charger personnage (Ctrl or Shift and a click, or the + on a touch screen) join the game, each in its team. The AI plays them, but for the one the player controls; the key ² (left of 1, with Shift for the previous one), or Déplacer > Changer de personnage on a touch screen, switches between them. Each keeps what it earns and has its line in the end-of-game report. Not in online games.
- **AI editor**: the original's (Options > Editer IAs, Ctrl+F). It changes the AIs of the villagers or makes new ones, as lists of actions for each age, with the original's manual; .ia files can be imported and exported. The new tab IA of a character chooses the one it follows when the player does not control it, or in automatic mode. Online games only use the game's own.

## v1.2 (2026-12-27)

- **Mods**: the original's three mods, each on or off in Options > Mods: SylPack (the centaur and the imp to play, the golem people, 25 objects), Magie effigique (the sculpture workshop and its ten effigies) and Magie shamanique (the grove, its bears and tigers). A saved game keeps its own; in a room, the host's hold for everyone. What characters earn from a mod is kept while it is off.

## v1.1 (2026-12-27)

- **Characters as files**: Personnages > Exporter saves the selected characters in a text file, which can be changed in a text editor; Importer, or dropping the file on the menus, adds them to another player's. The HTML sheet is now Personnages > Fiche du personnage.

## v1.0 (2026-12-27)

The original's experience, complete but for the campaigns and the editors:

- **Race treasures**: each character has a fortune, a twelfth of its skill levels, to spend on its race's treasures in the new Trésors tab. It takes the ones it chose into each of its games.
- **Two players on one computer**: the original's split screen, the first player with the keyboard (the numeric pad moves a cursor), the second one with the mouse. The Multijoueur tab sets it up, or an online game.
- **Online games from `Vendetta.cmd`**: creating a game starts the server, open to the local network: the others join with the game's link, in their browser. The Multijoueur tab shows whether it runs and can stop it; closing the game stops it too.
- **Options window**: the original's (Options > Paramètres, Ctrl+O), with its tree of pages. It holds the port's rules and the original's two, multiple summons and objects' cooldowns, which are now adjustable, and chooses what the interface, the messages and the characters show.
- **Menu bar**: the original's missing menus and their keys. *Mondes* renames, comments and deletes the saved game; *Personnages* exports, selects and sorts skills; *Documents* has the buildings, bestiary, objects, resources, peoples and artworks; *?* has the summary and the help.

## v0.2 (2026-12-27)

More of the original's menus:

- **Menu music**: the original's menu tracks play one after the other in the menus. Options > Musique (Ctrl+M) turns them off.
- **Races window**: picking a race for a new character opens the original's window about it, with its portrait, description, attributes, strengths, weaknesses, traits and special abilities. In French and English; the other languages show the English one.
- **End-of-game report**: quitting a game shows what the character did and gained in it (frags, deaths, levels, attributes, skills, bestiary), laid out as the original's page. The last 50 games are kept, and can be saved as an HTML file.
- **Documents menu**: Races (F6) and Statistiques (F8).

## v0.1 (2026-12-27)

First version of this fork:

- **Setup screen**: the page opens on the original's tabbed screen, with the characters on the right and a menu bar.
- **Game modes**: battlefield and scenarios, on top of custom worlds, saved games and multiplayer.
- **World settings**: difficulty, number and speed of resurrections, and each people's race, team and villagers.
- **Windows**: `Vendetta.cmd` starts the game in its own window, without a Unix shell to build it.
