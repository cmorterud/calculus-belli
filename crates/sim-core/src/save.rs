//! Saved matches: a match under way, whole, to go on with later as if it had never stopped.
//!
//! A replay holds the orders and plays the match again to reach a moment, which takes minutes
//! for a long match and only works in the build that recorded it. A saved match holds the moment
//! itself: the world, what the AI players or the campaign's script are thinking, and the orders
//! waiting for the next tick. It opens at once, and goes on to the same checksums as the match
//! that was saved (`tests/save_test.rs`).
//!
//! The bytes are gzip'd MessagePack with every field's name. What the match's settings give
//! again is left out and put back from a fresh start of the same match (`wake`): the map's
//! ground, the unit data, the AI's skill, the campaign level.
//!
//! A newer game opens an older save where it can: it goes on with the new game's rules and unit
//! data. Where it cannot, because a field, a map, a mission or the list of units has changed, it
//! says so. Give a field added to anything saved a `#[serde(default)]` if older saves can do
//! without it, and raise `FORMAT` where they would open but play wrongly.

use std::hash::Hasher;
use std::io::{Read, Write};

use serde::{Deserialize, Serialize};
use twox_hash::XxHash64;

use crate::ai::AiBrain;
use crate::campaign::Director;
use crate::sim::commands::SimCommand;
use crate::sim::world::SimWorld;

/// The version of what a save means. One of another version does not open.
pub const FORMAT: u32 = 1;
/// The most bytes a save unpacks to, so that a damaged file cannot fill the memory.
const MOST_UNPACKED: u64 = 512 << 20;

/// A match at a moment between two ticks.
pub struct Moment {
    pub world: SimWorld,
    /// The AI players, as the match's driver keeps them.
    pub brains: Vec<AiBrain>,
    /// The campaign level's script, in a campaign level.
    pub director: Option<Director>,
    /// The player's orders given since the last tick, such as while paused.
    pub pending: Vec<SimCommand>,
}

/// What a save says of itself before the rest is read.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Header {
    format: u32,
    /// `crate::VERSION` when it was saved.
    game_version: String,
    /// `BlueprintDb::roster_hash`.
    roster: u64,
    /// The campaign level's hash (`mission_hash`), in a campaign level.
    mission: Option<u64>,
    checksum: u64,
}

#[derive(Serialize)]
struct Writing<'a> {
    header: Header,
    world: &'a SimWorld,
    brains: &'a [AiBrain],
    director: Option<&'a Director>,
    pending: &'a [SimCommand],
}

#[derive(Deserialize)]
struct Reading {
    world: SimWorld,
    brains: Vec<AiBrain>,
    director: Option<Director>,
    pending: Vec<SimCommand>,
}

/// Why a saved match cannot be opened.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SaveError {
    /// Not a saved match, or a damaged one.
    Damaged(String),
    /// Saved by another version of the game, which had something this one has not.
    OtherVersion { saved_with: String },
}

impl std::fmt::Display for SaveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Damaged(why) => write!(f, "this saved match is damaged and cannot be opened ({why})"),
            Self::OtherVersion { saved_with } => write!(f, "this match was saved with another version of the game ({saved_with}), and too much has changed since to go on with it"),
        }
    }
}

/// Names a campaign level's whole script: a changed one could not go on from a save, whose
/// director holds places in its lists.
fn mission_hash(director: &Director) -> u64 {
    let mut hasher = XxHash64::with_seed(0);
    hasher.write(format!("{:?}", director.level()).as_bytes());
    hasher.finish()
}

/// Saves a match as it stands between two ticks.
pub fn to_bytes(world: &SimWorld, brains: &[AiBrain], director: Option<&Director>, pending: &[SimCommand]) -> Result<Vec<u8>, String> {
    let header = Header {
        format: FORMAT,
        game_version: crate::VERSION.to_string(),
        roster: world.blueprints.roster_hash(),
        mission: director.map(mission_hash),
        checksum: world.compute_checksum(),
    };
    let saved = rmp_serde::to_vec_named(&Writing { header, world, brains, director, pending }).map_err(|error| error.to_string())?;
    // Fast rather than small: a match saves itself as it is played.
    let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    encoder.write_all(&saved).and_then(|()| encoder.finish()).map_err(|error| error.to_string())
}

impl Moment {
    /// Opens a saved match. `start` is the same match as it began, from the settings kept with
    /// the save: its world, its AI players and its campaign script.
    pub fn from_bytes(bytes: &[u8], start: &Self) -> Result<Self, SaveError> {
        let damaged = |why: &str| SaveError::Damaged(why.to_string());
        let mut saved = Vec::new();
        flate2::read::GzDecoder::new(bytes).take(MOST_UNPACKED + 1).read_to_end(&mut saved).map_err(|error| damaged(&error.to_string()))?;
        if saved.len() as u64 > MOST_UNPACKED {
            return Err(damaged("it is far larger than any match"));
        }
        // The header first, so that a save from another version says so instead of failing on a
        // field.
        #[derive(Deserialize)]
        struct Peek {
            header: Header,
        }
        let Peek { header } = rmp_serde::from_slice(&saved).map_err(|error| damaged(&error.to_string()))?;
        let same_build = header.game_version == crate::VERSION;
        let refused = |why: &str| if same_build { damaged(why) } else { SaveError::OtherVersion { saved_with: header.game_version.clone() } };
        if header.format != FORMAT || header.roster != start.world.blueprints.roster_hash() || header.mission != start.director.as_ref().map(mission_hash) {
            return Err(refused("it is of another match"));
        }
        let Reading { mut world, mut brains, mut director, pending } = rmp_serde::from_slice(&saved).map_err(|error| refused(&error.to_string()))?;
        if !world.wake(&start.world) || brains.len() != start.brains.len() || director.is_some() != start.director.is_some() {
            return Err(refused("it is of another match"));
        }
        for (brain, start) in brains.iter_mut().zip(&start.brains) {
            brain.wake(start, &world);
        }
        if let (Some(director), Some(start)) = (&mut director, &start.director) {
            director.wake(start);
        }
        // Another version may count the checksum another way.
        if same_build && world.compute_checksum() != header.checksum {
            return Err(damaged("its checksum is wrong"));
        }
        Ok(Self { world, brains, director, pending })
    }

    /// `to_bytes`.
    pub fn to_bytes(&self) -> Result<Vec<u8>, String> {
        to_bytes(&self.world, &self.brains, self.director.as_ref(), &self.pending)
    }
}
