//! Multi-user multiplexing: combine per-user coded bit streams into a single
//! transport block according to a [`ScheduleDecision`]'s resource-block
//! assignment.

use crate::ScheduleDecision;

/// A user's coded bits plus the grant describing where to place them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserBitGrant {
    /// The grant (resource blocks, mcs, harq id).
    pub grant: crate::UserGrant,
    /// The user's coded bits (length aligned to the allocated resource blocks).
    pub bits: Vec<u8>,
}

/// Multiplex several users' bit streams onto one shared resource grid using
/// their grants. Each user's bits are placed contiguously in the order of
/// their assigned resource blocks; the result is a flat bit vector sized to
/// `total_resource_blocks` (one bit-group per RB).
///
/// Returns one `u8` per resource block: the interleaved user-id (0xFF for an
/// idle RB) followed conceptually by the user's payload. For simplicity here
/// we emit a `Vec<u8>` where index `rb` holds `user_id` if the RB is assigned,
/// else `0xFF`. The full coded bits are returned separately keyed by user.
///
/// # Panics
/// Panics if any `UserGrant::user_id` exceeds `u8::MAX` (255), since the
/// per-RB map uses a `u8` to store the user id.
pub fn multiplex_users(grants: &[UserBitGrant], total_resource_blocks: usize) -> Vec<u8> {
    let mut map = vec![0xFFu8; total_resource_blocks];
    for ug in grants {
        assert!(
            ug.grant.user_id <= u8::MAX as usize,
            "user_id {} exceeds u8::MAX (255)",
            ug.grant.user_id
        );
        for &rb in &ug.grant.resource_blocks {
            if rb < total_resource_blocks {
                map[rb] = ug.grant.user_id as u8;
            }
        }
    }
    map
}

/// Convenience: multiplex directly from a [`ScheduleDecision`] plus the
/// per-user coded bits (indexed by user id).
pub fn multiplex_from_decision(
    decision: &ScheduleDecision,
    user_bits: &[Vec<u8>],
    total_resource_blocks: usize,
) -> Vec<u8> {
    let grants: Vec<UserBitGrant> = decision
        .grants
        .iter()
        .map(|g| UserBitGrant {
            grant: g.clone(),
            bits: user_bits.get(g.user_id).cloned().unwrap_or_default(),
        })
        .collect();
    multiplex_users(&grants, total_resource_blocks)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Mcs, UserGrant as Grant};

    fn grant(user_id: usize, rbs: &[usize]) -> UserBitGrant {
        UserBitGrant {
            grant: Grant {
                user_id,
                resource_blocks: rbs.to_vec(),
                mcs: Mcs::MAX,
                harq_id: user_id,
            },
            bits: vec![1u8; rbs.len()],
        }
    }

    #[test]
    fn multiplex_assigns_rbs() {
        let grants = vec![grant(0, &[0, 1]), grant(1, &[2, 3])];
        let map = multiplex_users(&grants, 4);
        assert_eq!(map, vec![0, 0, 1, 1]);
    }

    #[test]
    fn idle_rbs_marked() {
        let grants = vec![grant(0, &[0])];
        let map = multiplex_users(&grants, 4);
        assert_eq!(map, vec![0, 0xFF, 0xFF, 0xFF]);
    }

    #[test]
    fn from_decision() {
        let decision = ScheduleDecision {
            grants: vec![
                Grant {
                    user_id: 0,
                    resource_blocks: vec![0, 1],
                    mcs: Mcs::MAX,
                    harq_id: 0,
                },
                Grant {
                    user_id: 1,
                    resource_blocks: vec![2, 3],
                    mcs: Mcs::MAX,
                    harq_id: 1,
                },
            ],
        };
        let bits = vec![vec![1u8; 2], vec![0u8; 2]];
        let map = multiplex_from_decision(&decision, &bits, 4);
        assert_eq!(map, vec![0, 0, 1, 1]);
    }
}
