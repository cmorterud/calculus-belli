//! What a screen reader hears during a match, for players who turn it on (Settings > Sound >
//! Screen reader; off by default): each battlefield alert as it comes, and on F1 the status,
//! the economy, what is selected and the latest alert, read out. On desktop the words go into
//! egui's accessibility tree as a live region, which AccessKit hands to the system; in the
//! browser `menu_access::WebMirror::say` writes them into a live region in the page.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use crate::sim::blueprints::{BlueprintDb, BlueprintId};
use crate::sim::components::SimId;
use crate::sim::world::{EconomyView, SimSnapshot};

/// What the selected units are, from the snapshot they are in.
pub fn kinds_of(snapshot: &SimSnapshot, selected: &[SimId]) -> Vec<BlueprintId> {
    selected
        .iter()
        .filter_map(|id| snapshot.units.binary_search_by_key(id, |unit| unit.id).ok())
        .map(|index| snapshot.units[index].blueprint)
        .filter(|blueprint| *blueprint != u16::MAX)
        .map(BlueprintId)
        .collect()
}

/// What there is to say: the last thing said, kept for the desktop's live region, and what
/// the browser's live region has yet to be handed.
#[derive(Debug, Default)]
pub struct Announcer {
    latest: Option<String>,
    unsaid: Vec<String>,
}

impl Announcer {
    pub fn say(&mut self, words: String) {
        self.unsaid.push(words.clone());
        self.latest = Some(words);
    }

    /// What was said since last asked, as one line, for the browser's live region.
    pub fn take_unsaid(&mut self) -> Option<String> {
        let unsaid = std::mem::take(&mut self.unsaid);
        (!unsaid.is_empty()).then(|| unsaid.join(". "))
    }

    /// Puts what was last said into egui's accessibility tree as a live region, which a screen
    /// reader reads out as it changes. Call every frame, as egui writes its tree afresh each one.
    pub fn show(&self, ctx: &egui::Context) {
        let Some(words) = &self.latest else { return };
        ctx.accesskit_node_builder(egui::Id::unique("announcements"), |builder| {
            builder.set_role(egui::accesskit::Role::Status);
            builder.set_live(egui::accesskit::Live::Polite);
            builder.set_label(words.clone());
        });
    }
}

/// One resource's line: what is stored, out of what can be, and whether it is rising or
/// falling, as the resource bar shows them.
fn resource(name: &str, stored: i64, capacity: i64, income: i64, demand: i64) -> String {
    let net = income - demand;
    let trend = match net {
        0 => "steady".to_string(),
        net if net > 0 => format!("gaining {net}"),
        net => format!("losing {}", -net),
    };
    format!("{name} {stored} of {capacity}, {trend}")
}

/// The status F1 reads out: materiel and energy, a stall, what is selected, and the latest
/// alert.
pub fn status(economy: &EconomyView, db: &BlueprintDb, selected: &[BlueprintId], latest_alert: Option<&str>) -> String {
    let e = economy;
    let mut words = format!(
        "{}. {}.",
        resource("Materiel", e.mass, e.mass_capacity, e.mass_income, e.mass_demand),
        resource("Energy", e.energy, e.energy_capacity, e.energy_income, e.energy_demand),
    );
    if e.satisfaction_permille < 1000 {
        let _ = write!(words, " Stalled: building at {}%.", e.satisfaction_permille / 10);
    }
    // What is selected, by kind, the most numerous first.
    let mut kinds: BTreeMap<&str, usize> = BTreeMap::new();
    for blueprint in selected {
        *kinds.entry(db.get(*blueprint).name.as_str()).or_default() += 1;
    }
    let mut kinds: Vec<(&str, usize)> = kinds.into_iter().collect();
    kinds.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    if kinds.is_empty() {
        words.push_str(" Nothing selected.");
    } else {
        let list: Vec<String> = kinds.iter().map(|(name, count)| if *count == 1 { (*name).to_string() } else { format!("{name}: {count}") }).collect();
        let _ = write!(words, " Selected: {}.", list.join(", "));
    }
    match latest_alert {
        Some(alert) => {
            let _ = write!(words, " Latest alert: {alert}.");
        }
        None => words.push_str(" No alerts."),
    }
    words
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_status_reads_economy_selection_and_alert() {
        let db = BlueprintDb::standard();
        let economy = EconomyView { mass: 240, mass_capacity: 650, mass_income: 12, mass_demand: 20, energy: 3_000, energy_capacity: 4_000, energy_income: 50, energy_demand: 50, satisfaction_permille: 600, ..Default::default() };
        let (tank, engineer) = (db.id("t1_medium_tank"), db.id("t1_engineer"));
        let words = status(&economy, &db, &[tank, engineer, tank, tank], Some("Base under attack"));
        let (tank, engineer) = (&db.get(tank).name, &db.get(engineer).name);
        assert_eq!(words, format!("Materiel 240 of 650, losing 8. Energy 3000 of 4000, steady. Stalled: building at 60%. Selected: {tank}: 3, {engineer}. Latest alert: Base under attack."));
        let quiet = status(&EconomyView { satisfaction_permille: 1000, ..economy }, &db, &[], None);
        assert!(quiet.ends_with("Nothing selected. No alerts."), "{quiet}");
    }
}
