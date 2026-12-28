//! Saving and restoring a game in progress (the whole `World`; rules come from the data).

use crate::rules::Rules;
use crate::world::World;

/// Bump when the layout of the saved types changes, so old saves are discarded instead of
/// misread.
const FORMAT: u32 = 11;
const MAGIC: &[u8; 4] = b"VNDT";

impl World {
    pub fn save(&self) -> Vec<u8> {
        let mut bytes = MAGIC.to_vec();
        bytes.extend(FORMAT.to_le_bytes());
        postcard::to_extend(self, bytes).expect("serialising the world")
    }

    /// Restores a save made by [`World::save`], checking it matches these rules.
    pub fn load(rules: &Rules, bytes: &[u8]) -> Result<World, String> {
        let body = bytes
            .strip_prefix(MAGIC.as_slice())
            .and_then(|b| b.strip_prefix(FORMAT.to_le_bytes().as_slice()))
            .ok_or("not a save of this version")?;
        let mut world: World = postcard::from_bytes(body).map_err(|e| format!("corrupt save: {e}"))?;
        let consistent = world.persos.iter().all(|p| p.race < rules.races.len())
            && world.fiefs.iter().all(|f| f.people < rules.peoples.len())
            && world.houses.iter().all(|h| h.kind < rules.buildings.len());
        if !consistent {
            return Err("save made with other game data".into());
        }
        // The AI files by name: the player may have added some, or removed them, since (another
        // one then does).
        let players: Vec<usize> = (0..rules.ais.len()).filter(|&k| rules.ais[k].player).collect();
        for (i, p) in world.persos.iter_mut().enumerate().filter(|(_, p)| p.choose_ai) {
            p.ai_index = crate::ia_file::find(&rules.ais, &p.ai_file);
            if p.ai_index < 0 && !players.is_empty() {
                let k = players[i % players.len()];
                p.ai_index = k as i64;
                p.ai_file.clone_from(&rules.ais[k].name);
            }
        }
        world.terrain.builds = world.towns == crate::world::Towns::Compact;
        world.prepare_paths(rules);
        Ok(world)
    }
}
