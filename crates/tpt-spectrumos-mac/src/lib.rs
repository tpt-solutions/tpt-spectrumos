//! MAC layer: scheduling, HARQ, and multiplexing.
//!
//! ## MAC↔PHY interface contract
//!
//! A [`ScheduleDecision`] is produced by a [`Scheduler`] from a
//! [`SchedulingContext`] and describes, per user, the radio resources granted
//! for the next transmission: a set of resource-block indices, the chosen
//! modulation-and-coding scheme ([`Mcs`]), and a HARQ process id. The PHY
//! pipeline (`tpt-spectrumos-phy`) consumes these decisions to place each
//! user's coded bits into the resource grid. This crate depends on `phy` to
//! make that coupling explicit.

pub mod harq;
pub mod multiplexing;
pub mod scheduler;

pub use harq::HarqProcess;
pub use multiplexing::multiplex_users;
pub use scheduler::RoundRobinScheduler;

/// Modulation-and-coding scheme index (0..=15) chosen per user by the
/// scheduler; higher index => higher spectral efficiency, less robustness.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mcs(pub u8);

impl Mcs {
    /// Highest MCS index (most aggressive).
    pub const MAX: Mcs = Mcs(15);

    /// Lowest MCS index (most robust).
    pub const MIN: Mcs = Mcs(0);
}

/// A single user's scheduled grant within one scheduling interval.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserGrant {
    /// Identifier of the UE / user (0-based index).
    pub user_id: usize,
    /// Resource-block (subcarrier group) indices assigned to this user.
    pub resource_blocks: Vec<usize>,
    /// Chosen modulation-and-coding scheme.
    pub mcs: Mcs,
    /// HARQ process id used for this transmission.
    pub harq_id: usize,
}

/// Context a [`Scheduler`] uses to make a scheduling decision.
///
/// Carries the set of active users and the total number of resource blocks
/// available in the scheduling interval.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SchedulingContext {
    /// Number of active users.
    pub num_users: usize,
    /// Total resource blocks available this interval.
    pub total_resource_blocks: usize,
    /// Per-user buffer occupancy (bits pending), indexed by user id.
    pub pending_bits: Vec<usize>,
}

/// A scheduling decision produced by a [`Scheduler`]: one grant per active
/// user.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScheduleDecision {
    /// Per-user grants, in user-id order.
    pub grants: Vec<UserGrant>,
}

/// Assigns radio resources to users each scheduling interval.
pub trait Scheduler {
    /// Produce a scheduling decision for the given context.
    fn schedule(&mut self, ctx: &SchedulingContext) -> ScheduleDecision;
}
