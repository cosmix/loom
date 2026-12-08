//! The one rule for parent cycles, shared by the live flow and `loom usage`:
//! an agent on a parent cycle (a self-parent is a cycle of one) has no parent,
//! and an agent whose parent lies on a cycle keeps that parent. Stored parent
//! ids come from untrusted files, so the walk is iterative and visits each
//! agent once.

#[derive(Clone, Copy, PartialEq)]
enum Visit {
    Unvisited,
    OnPath,
    Done,
}

/// `parents[i]` is the position of agent `i`'s parent, if it has one. Returns
/// the same vector with the parent of every agent on a cycle dropped.
pub(crate) fn without_cycles(mut parents: Vec<Option<usize>>) -> Vec<Option<usize>> {
    let mut state = vec![Visit::Unvisited; parents.len()];
    let mut path = Vec::new();
    for start in 0..parents.len() {
        let mut next = Some(start);
        while let Some(node) = next.filter(|node| state[*node] == Visit::Unvisited) {
            state[node] = Visit::OnPath;
            path.push(node);
            next = parents[node];
        }
        if let Some(entry) = next.filter(|node| state[*node] == Visit::OnPath) {
            let from = path.iter().position(|node| *node == entry).unwrap_or(0);
            for node in &path[from..] {
                parents[*node] = None;
            }
        }
        for node in path.drain(..) {
            state[node] = Visit::Done;
        }
    }
    parents
}

#[cfg(test)]
mod tests {
    use super::without_cycles;

    #[test]
    fn drops_the_parent_of_every_node_on_a_cycle_only() {
        // 0 -> 1 -> 0 is a cycle, 2 hangs off it, 3 is its own parent, 4 is a root's child.
        let parents = vec![Some(1), Some(0), Some(0), Some(3), Some(5), None];
        assert_eq!(
            without_cycles(parents),
            vec![None, None, Some(0), None, Some(5), None]
        );
    }
}
