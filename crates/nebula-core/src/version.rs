//! Per-file version vectors (#5): which device made which edits, so peers
//! can tell "newer", "older" and "edited concurrently" apart without trusting
//! clocks (Parker et al., 1983).
//!
//! Counters are **clock-stamped**: `bump` sets a device's entry to
//! `max(previous + 1, now_ns)`. A device that lost its database restarts from
//! an empty vector, and plain `+1` counters would then make its new edits look
//! *older* than ones it made before (capstone audit fix 5c4bc9e). Stamping
//! with the clock keeps them newer.
//!
//! SCAFFOLD (#5): replace every `unimplemented!` and remove the
//! `#[ignore = "scaffold #5"]` lines in the tests below.
//! Reference: capstone `crates/nebula-core/src/version.rs`.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::DeviceId;

/// How one version relates to another, from `self`'s point of view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Causality {
    Equal,
    /// `self` includes every edit in `other`, plus more: self is newer.
    After,
    /// `other` is newer.
    Before,
    /// Each side has edits the other hasn't seen: a conflict.
    Concurrent,
}

impl Causality {
    /// The same relation seen from the other side.
    pub fn reversed(self) -> Self {
        match self {
            Causality::After => Causality::Before,
            Causality::Before => Causality::After,
            other => other,
        }
    }
}

/// Map from device to that device's latest counter. A missing entry and an
/// entry of 0 mean the same thing.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VersionVector(BTreeMap<DeviceId, u64>);

impl VersionVector {
    pub fn new() -> Self {
        Self::default()
    }

    /// The counter for `device`, 0 if it never edited.
    pub fn get(&self, device: &DeviceId) -> u64 {
        let _ = device;
        unimplemented!("#5: VersionVector::get")
    }

    /// Record a new edit by `device` at `now_ns` (ns since the Unix epoch):
    /// its entry becomes `max(previous + 1, now_ns)`. Returns the new value.
    pub fn bump(&mut self, device: DeviceId, now_ns: u64) -> u64 {
        let _ = (device, now_ns);
        unimplemented!("#5: VersionVector::bump")
    }

    /// Entry-wise maximum: afterwards `self` has seen everything either had.
    pub fn merge(&mut self, other: &Self) {
        let _ = other;
        unimplemented!("#5: VersionVector::merge")
    }

    pub fn merged(&self, other: &Self) -> Self {
        let _ = other;
        unimplemented!("#5: VersionVector::merged")
    }

    /// Compare in O(n + m). Zero entries count as absent.
    pub fn compare(&self, other: &Self) -> Causality {
        let _ = other;
        unimplemented!("#5: VersionVector::compare")
    }

    /// True if no device has a non-zero entry.
    pub fn is_empty(&self) -> bool {
        unimplemented!("#5: VersionVector::is_empty")
    }

    pub fn iter(&self) -> impl Iterator<Item = (&DeviceId, &u64)> {
        self.0.iter()
    }
}

impl PartialEq for VersionVector {
    /// Equal as versions, so `{a: 0}` equals `{}`.
    fn eq(&self, other: &Self) -> bool {
        self.compare(other) == Causality::Equal
    }
}

impl Eq for VersionVector {}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn dev(n: u8) -> DeviceId {
        DeviceId::from_bytes([n; 32])
    }

    fn vv(entries: &[(u8, u64)]) -> VersionVector {
        VersionVector(entries.iter().map(|&(d, n)| (dev(d), n)).collect())
    }

    #[test]
    #[ignore = "scaffold #5"]
    fn compare_basics() {
        assert_eq!(vv(&[]).compare(&vv(&[])), Causality::Equal);
        assert_eq!(vv(&[(1, 1)]).compare(&vv(&[])), Causality::After);
        assert_eq!(vv(&[]).compare(&vv(&[(1, 1)])), Causality::Before);
        assert_eq!(
            vv(&[(1, 2), (2, 1)]).compare(&vv(&[(1, 1), (2, 1)])),
            Causality::After
        );
        assert_eq!(vv(&[(1, 1)]).compare(&vv(&[(2, 1)])), Causality::Concurrent);
        assert_eq!(
            vv(&[(1, 2), (2, 1)]).compare(&vv(&[(1, 1), (2, 2)])),
            Causality::Concurrent
        );
    }

    #[test]
    #[ignore = "scaffold #5"]
    fn zero_entries_count_as_absent() {
        assert_eq!(vv(&[(1, 0)]).compare(&vv(&[])), Causality::Equal);
        assert_eq!(vv(&[(1, 0)]), vv(&[]));
        assert!(vv(&[(1, 0), (2, 0)]).is_empty());
        assert_eq!(
            vv(&[(1, 0), (2, 3)]).compare(&vv(&[(2, 3)])),
            Causality::Equal
        );
        assert_eq!(vv(&[(3, 7)]).get(&dev(9)), 0);
    }

    #[test]
    #[ignore = "scaffold #5"]
    fn bump_is_clock_stamped_and_strictly_increasing() {
        let mut v = VersionVector::new();
        assert_eq!(v.bump(dev(1), 100), 100);
        assert_eq!(v.bump(dev(1), 100), 101, "same clock: still +1");
        assert_eq!(v.bump(dev(1), 50), 102, "clock went backwards: still +1");
        assert_eq!(v.bump(dev(1), 1_000), 1_000, "clock jumps ahead");
        assert_eq!(v.get(&dev(1)), 1_000);
    }

    #[test]
    #[ignore = "scaffold #5"]
    fn bump_makes_the_new_version_newer() {
        let old = vv(&[(1, 5), (2, 9)]);
        let mut new = old.clone();
        new.bump(dev(2), 1);
        assert_eq!(new.compare(&old), Causality::After);
        assert_eq!(old.compare(&new), Causality::Before);
    }

    #[test]
    #[ignore = "scaffold #5"]
    fn device_that_lost_its_history_still_wins_with_a_later_edit() {
        // Device 1 edits at t=1000 and the edit syncs to device 2.
        let mut synced = VersionVector::new();
        synced.bump(dev(1), 1_000);
        // Device 1 loses its database and starts again from an empty vector,
        // then edits the same file later at t=2000.
        let mut fresh = VersionVector::new();
        fresh.bump(dev(1), 2_000);
        // With plain +1 counters this would be {1:1} < {1:1000} and the new
        // edit would be overwritten. Clock-stamping keeps it newer.
        assert_eq!(fresh.compare(&synced), Causality::After);
    }

    #[test]
    #[ignore = "scaffold #5"]
    fn merge_takes_the_entrywise_max() {
        let mut a = vv(&[(1, 3), (2, 1)]);
        a.merge(&vv(&[(2, 4), (3, 2)]));
        assert_eq!(a, vv(&[(1, 3), (2, 4), (3, 2)]));
        assert_eq!(vv(&[(1, 1)]).merged(&vv(&[(2, 1)])), vv(&[(1, 1), (2, 1)]));
    }

    fn any_vv() -> impl Strategy<Value = VersionVector> {
        prop::collection::btree_map(0u8..4, 0u64..4, 0..4)
            .prop_map(|m| VersionVector(m.into_iter().map(|(d, n)| (dev(d), n)).collect()))
    }

    proptest! {
        #[test]
        #[ignore = "scaffold #5"]
        fn compare_is_antisymmetric(a in any_vv(), b in any_vv()) {
            prop_assert_eq!(a.compare(&b), b.compare(&a).reversed());
        }

        #[test]
        #[ignore = "scaffold #5"]
        fn merge_is_commutative_associative_and_idempotent(a in any_vv(), b in any_vv(), c in any_vv()) {
            prop_assert_eq!(a.merged(&b), b.merged(&a));
            prop_assert_eq!(a.merged(&b).merged(&c), a.merged(&b.merged(&c)));
            prop_assert_eq!(a.merged(&a), a.clone());
        }

        #[test]
        #[ignore = "scaffold #5"]
        fn merged_has_seen_both_inputs(a in any_vv(), b in any_vv()) {
            let m = a.merged(&b);
            prop_assert!(matches!(m.compare(&a), Causality::After | Causality::Equal));
            prop_assert!(matches!(m.compare(&b), Causality::After | Causality::Equal));
        }
    }
}
