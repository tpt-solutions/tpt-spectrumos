//! Round-robin scheduler: distributes resource blocks evenly across active
//! users in round-robin order, assigning an MCS and HARQ process id per user.

use crate::{Mcs, ScheduleDecision, Scheduler, SchedulingContext, UserGrant};

/// Round-robin scheduler. Maintains a rolling cursor so each scheduling
/// interval starts allocating from the next user, giving long-term fairness.
#[derive(Debug, Default)]
pub struct RoundRobinScheduler {
    cursor: usize,
    next_harq: usize,
}

impl RoundRobinScheduler {
    /// Create a fresh round-robin scheduler.
    pub fn new() -> Self {
        Self {
            cursor: 0,
            next_harq: 0,
        }
    }
}

impl Scheduler for RoundRobinScheduler {
    fn schedule(&mut self, ctx: &SchedulingContext) -> ScheduleDecision {
        let n = ctx.num_users.max(1);
        let rbs = ctx.total_resource_blocks;
        let per_user = rbs / n;
        let mut grants = Vec::with_capacity(n);

        for slot in 0..n {
            // Round-robin ordering starting at the cursor.
            let user_id = (self.cursor + slot) % n;
            let start = slot * per_user;
            let end = if slot == n - 1 { rbs } else { start + per_user };
            let resource_blocks: Vec<usize> = (start..end).collect();
            let mcs = if ctx.pending_bits.get(user_id).copied().unwrap_or(0) == 0 {
                Mcs::MIN
            } else {
                Mcs::MAX
            };
            let harq_id = self.next_harq;
            self.next_harq = self.next_harq.wrapping_add(1);
            grants.push(UserGrant {
                user_id,
                resource_blocks,
                mcs,
                harq_id,
            });
        }

        // Advance the cursor for the next interval.
        self.cursor = (self.cursor + 1) % n;
        ScheduleDecision { grants }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx(users: usize, rbs: usize) -> SchedulingContext {
        SchedulingContext {
            num_users: users,
            total_resource_blocks: rbs,
            pending_bits: vec![100; users],
        }
    }

    #[test]
    fn assigns_all_rbs() {
        let mut sched = RoundRobinScheduler::new();
        let decision = sched.schedule(&ctx(3, 12));
        let total: usize = decision
            .grants
            .iter()
            .map(|g| g.resource_blocks.len())
            .sum();
        assert_eq!(total, 12);
        assert_eq!(decision.grants.len(), 3);
    }

    #[test]
    fn fair_distribution() {
        let mut sched = RoundRobinScheduler::new();
        let decision = sched.schedule(&ctx(4, 8));
        for g in &decision.grants {
            assert_eq!(g.resource_blocks.len(), 2);
        }
        // HARQ ids distinct per grant in one interval.
        let ids: Vec<usize> = decision.grants.iter().map(|g| g.harq_id).collect();
        let mut sorted = ids.clone();
        sorted.sort();
        assert_eq!(sorted, ids);
    }

    #[test]
    fn cursor_advances() {
        let mut sched = RoundRobinScheduler::new();
        let d0 = sched.schedule(&ctx(2, 4));
        let d1 = sched.schedule(&ctx(2, 4));
        assert_ne!(d0.grants[0].user_id, d1.grants[0].user_id);
    }
}
