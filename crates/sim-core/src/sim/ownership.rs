//! Keeping each player to their own units. The simulation applies whatever ids a command
//! names, which is right for one person at one machine. Online, every machine runs every
//! player's commands, so each command is first cut down to what its sender owns: the same
//! cut on every machine, from the same world, so it cannot make them part ways.

use super::commands::{PlayerCommand, SimCommand};
use super::components::{PlayerId, SimId, UnitStats};
use super::world::SimWorld;

impl SimWorld {
    /// Whether `id` is a live unit of `player`'s.
    pub fn owns(&self, player: PlayerId, id: SimId) -> bool {
        self.unit_entity(id).and_then(|entity| self.ecs.get::<&UnitStats>(entity).ok().map(|stats| stats.owner == player)).unwrap_or(false)
    }

    /// The command with only the units, factories and transports `player` owns among those it
    /// gives orders to, or `None` when that leaves nothing to order. What it aims at (a target,
    /// a transport to board, an airfield) is left alone: aiming at someone else's is how
    /// attacking, assisting and capturing work.
    pub fn owned_by(&self, player: PlayerId, command: &SimCommand) -> Option<SimCommand> {
        let mine = |units: &[SimId]| -> Option<Vec<SimId>> {
            let kept: Vec<SimId> = units.iter().copied().filter(|&id| self.owns(player, id)).collect();
            (!kept.is_empty()).then_some(kept)
        };
        let one = |id: SimId| self.owns(player, id).then_some(());
        let mut command = command.clone();
        match &mut command {
            SimCommand::Faced { order, .. } => {
                **order = self.owned_by(player, order)?;
            }
            SimCommand::Discharge { unit, .. } => one(*unit)?,
            SimCommand::QueueUnit { factory, .. }
            | SimCommand::ClearQueue { factory }
            | SimCommand::RemoveQueued { factory, .. }
            | SimCommand::RemoveQueuedBefore { factory, .. }
            | SimCommand::SetRepeat { factory, .. }
            | SimCommand::SetRally { factory, .. }
            | SimCommand::AddRally { factory, .. }
            | SimCommand::MoveRally { factory, .. } => one(*factory)?,
            // Only out of their own store. Who may be given anything is for the order itself
            // (`world/sharing.rs`).
            SimCommand::SendResources { from, .. } => (*from == player).then_some(())?,
            SimCommand::SetFerry { factory, transport } => {
                one(*factory)?;
                one(*transport)?;
            }
            other => {
                let units = other.units_mut().expect("every other command gives orders to a list of units");
                *units = mine(units)?;
            }
        }
        Some(command)
    }

    /// A tick's commands from several players, each cut down to its sender's own units, in order.
    pub fn owned_commands(&self, commands: &[PlayerCommand]) -> Vec<SimCommand> {
        commands.iter().filter_map(|given| self.owned_by(given.player, &given.command)).collect()
    }
}
