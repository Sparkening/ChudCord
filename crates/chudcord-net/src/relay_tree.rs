use std::collections::BTreeMap;

use chudcord_core::model::PeerHint;

/// Manages opt-in "Watch Stream" viewers using:
/// - Direct P2P fan-out for 1–3 viewers (`MAX_DIRECT_VIEWERS = 3`)
/// - Automatic 2-hop peer-relay tree when 4+ viewers watch simultaneously
///   so the broadcaster's upload never exceeds 3x stream bitrate.
#[derive(Debug, Default, Clone)]
pub struct RelayTreeManager {
    /// Ordered list of active viewer PeerHints keyed by endpoint_id.
    viewers: BTreeMap<String, PeerHint>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelayTopology {
    /// Tier-1 viewers receiving stream directly from the broadcaster (up to 3).
    pub direct_tier1: Vec<PeerHint>,
    /// Tier-1 endpoint_id -> list of Tier-2 child viewers that this Tier-1 peer should forward to.
    pub tier1_children: BTreeMap<String, Vec<PeerHint>>,
}

impl RelayTreeManager {
    pub const MAX_DIRECT_VIEWERS: usize = 3;

    pub fn add_viewer(&mut self, hint: PeerHint) -> RelayTopology {
        self.viewers.insert(hint.endpoint_id.clone(), hint);
        self.compute_topology()
    }

    pub fn remove_viewer(&mut self, endpoint_id: &str) -> RelayTopology {
        self.viewers.remove(endpoint_id);
        self.compute_topology()
    }

    pub fn clear(&mut self) {
        self.viewers.clear();
    }

    pub fn viewer_count(&self) -> usize {
        self.viewers.len()
    }

    pub fn compute_topology(&self) -> RelayTopology {
        let all: Vec<PeerHint> = self.viewers.values().cloned().collect();
        let direct_count = all.len().min(Self::MAX_DIRECT_VIEWERS);
        let direct_tier1 = all[..direct_count].to_vec();
        let mut tier1_children: BTreeMap<String, Vec<PeerHint>> = BTreeMap::new();

        for tier1 in &direct_tier1 {
            tier1_children.insert(tier1.endpoint_id.clone(), Vec::new());
        }

        if all.len() > Self::MAX_DIRECT_VIEWERS {
            for (idx, tier2_peer) in all[Self::MAX_DIRECT_VIEWERS..].iter().enumerate() {
                let parent = &direct_tier1[idx % direct_tier1.len()];
                tier1_children
                    .entry(parent.endpoint_id.clone())
                    .or_default()
                    .push(tier2_peer.clone());
            }
        }

        RelayTopology {
            direct_tier1,
            tier1_children,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn peer(n: usize) -> PeerHint {
        PeerHint {
            endpoint_id: format!("peer-{n:02}"),
            relay_url: None,
            direct_addrs: vec![],
        }
    }

    #[test]
    fn direct_up_to_three_and_two_hop_tree_for_four_plus() {
        let mut tree = RelayTreeManager::default();
        for i in 1..=3 {
            let topo = tree.add_viewer(peer(i));
            assert_eq!(topo.direct_tier1.len(), i);
            assert!(topo.tier1_children.values().all(Vec::is_empty));
        }

        // Adding viewers 4..=9 distributes them evenly across the 3 Tier-1 peers (2 children each).
        let mut topo = tree.compute_topology();
        for i in 4..=9 {
            topo = tree.add_viewer(peer(i));
        }
        assert_eq!(topo.direct_tier1.len(), 3);
        let total_tier2: usize = topo.tier1_children.values().map(Vec::len).sum();
        assert_eq!(total_tier2, 6);
        for children in topo.tier1_children.values() {
            assert_eq!(children.len(), 2);
        }

        // Removing a Tier-1 peer re-balances automatically so 3 direct + 5 tier2 remain.
        let after_drop = tree.remove_viewer("peer-01");
        assert_eq!(after_drop.direct_tier1.len(), 3);
        let remaining_tier2: usize = after_drop.tier1_children.values().map(Vec::len).sum();
        assert_eq!(remaining_tier2, 5);
    }
}
