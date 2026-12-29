//! Enemy instances, projectiles and pickups.

use serde::{Deserialize, Serialize};

use crate::config::{EnemyDef, EnemyKind};
use crate::hex::{Hex, Pos};

/// Why an enemy died.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KillCause {
    /// Killed by tower damage.
    Tower,
    /// Killed by stranding damage-over-time.
    Stranded,
    /// Killed by the Ebb Horn's stranding effect.
    Horn,
    /// Reached the core (not a kill; no bounty).
    ReachedCore,
}

/// Runtime enemy.
#[derive(Clone, Debug)]
pub struct Enemy {
    /// Unique id.
    pub id: u32,
    /// Kind.
    pub kind: EnemyKind,
    /// Current health.
    pub hp: f32,
    /// Maximum health (already scaled).
    pub max_hp: f32,
    /// Armour fraction.
    pub armor: f32,
    /// Base movement speed in tiles/s (already scaled).
    pub speed: f32,
    /// Core damage.
    pub core_damage: f32,
    /// Pearl bounty before pearl multipliers.
    pub bounty: f32,
    /// Visual/logic radius.
    pub radius: f32,
    /// Channel index 0..4.
    pub channel: u8,
    /// Route parameter: 0 = open water, 4 = core.
    pub s: f32,
    /// Lateral lane offset.
    pub lane: f32,
    /// Current slow fraction (0..1).
    pub current_slow: f32,
    /// True while stranded (fall phase or horn active).
    pub stranded: bool,
    /// Immune to slow effects.
    pub slow_immune: bool,
    /// Heal amount per pulse.
    pub heal_amount: f32,
    /// Heal radius.
    pub heal_radius: f32,
    /// Seconds until next heal pulse.
    pub heal_timer: f32,
    /// Seconds between heal pulses.
    pub heal_interval: f32,
    /// Damage-over-time multiplier while stranded.
    pub strand_resist: f32,
    /// Boss split flag.
    pub split_at_half: bool,
    /// Boss split count.
    pub split_count: u32,
    /// Whether the boss has already split.
    pub split_done: bool,
    /// Boss presentation flag.
    pub boss: bool,
    /// Marked for removal this tick.
    pub dead: bool,
    /// Cause of death when `dead` is set.
    pub kill_cause: Option<KillCause>,
    /// Seconds since spawn (for animations).
    pub age: f32,
}

impl Enemy {
    /// Builds a scaled enemy from a definition.
    #[must_use]
    pub fn from_def(
        id: u32,
        kind: EnemyKind,
        def: &EnemyDef,
        hp_scale: f32,
        speed_scale: f32,
        bounty_scale: f32,
        channel: u8,
        s: f32,
        lane: f32,
    ) -> Self {
        let max_hp = def.hp * hp_scale;
        Self {
            id,
            kind,
            hp: max_hp,
            max_hp,
            armor: def.armor,
            speed: def.speed * speed_scale,
            core_damage: def.core_damage,
            bounty: def.bounty * bounty_scale,
            radius: def.radius,
            channel,
            s,
            lane,
            current_slow: 0.0,
            stranded: false,
            slow_immune: def.slow_immune,
            heal_amount: def.heal_amount,
            heal_radius: def.heal_radius,
            heal_timer: if def.heal_interval > 0.0 {
                def.heal_interval * 0.6
            } else {
                0.0
            },
            heal_interval: def.heal_interval,
            strand_resist: def.strand_resist,
            split_at_half: def.split_at_half,
            split_count: def.split_count,
            split_done: false,
            boss: def.boss,
            dead: false,
            kill_cause: None,
            age: 0.0,
        }
    }

    /// Current world position, given the map routes.
    #[must_use]
    pub fn pos(&self, channels: &[crate::map::Channel; 4]) -> Pos {
        channels[usize::from(self.channel.min(3))].route_pos(self.s, self.lane)
    }

    /// True if this enemy can still be targeted.
    #[must_use]
    pub const fn is_alive(&self) -> bool {
        !self.dead
    }
}

/// Projectile kinds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ProjectileKind {
    /// Fast homing harpoon.
    Harpoon,
    /// Arcing splash mortar shell.
    Mortar,
}

/// Runtime projectile (2D simulation; app renders arcs/height).
#[derive(Clone, Debug)]
pub struct Projectile {
    /// Unique id.
    pub id: u32,
    /// Kind.
    pub kind: ProjectileKind,
    /// Owner building id.
    pub owner: u32,
    /// Current ground position.
    pub pos: Pos,
    /// Launch position.
    pub start: Pos,
    /// Target ground position (mortar impact, or last known harpoon target).
    pub target_pos: Pos,
    /// Homing target id for harpoons.
    pub target_enemy: Option<u32>,
    /// Linear progress 0..=1 for mortar.
    pub t: f32,
    /// Mortar flight duration.
    pub duration: f32,
    /// Harpoon speed (units/s).
    pub speed: f32,
    /// Final base damage (before target-specific modifiers).
    pub damage: f32,
    /// Splash radius for mortars.
    pub splash_radius: f32,
    /// Fraction of armour ignored.
    pub armor_pierce: f32,
    /// Whether this is a heavy hit (for feedback).
    pub heavy: bool,
    /// Marked for removal.
    pub dead: bool,
}

/// Pickup kinds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PickupKind {
    /// Glowing pearl clam.
    PearlClam,
    /// Bundle of driftwood.
    Driftwood,
}

/// Runtime collectible.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pickup {
    /// Unique id.
    pub id: u32,
    /// Kind.
    pub kind: PickupKind,
    /// Tile it sits on.
    pub tile: Hex,
    /// Position.
    pub pos: Pos,
    /// Wood granted when collected.
    pub wood: f32,
    /// Pearls granted when collected.
    pub pearls: f32,
    /// Seconds since spawn (for bob animation).
    pub age: f32,
}
