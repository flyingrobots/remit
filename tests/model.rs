//! External scheduling model only. No runtime, credential or admission adapter.
#![forbid(unsafe_code)]

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Key {
    NodePrefix(&'static str),
    Node(&'static str),
    Outgoing(char),
}

fn overlaps(peer: &[Key]) -> Vec<(Key, Key)> {
    let mut pairs = Vec::new();
    for reserved in [Key::NodePrefix("N"), Key::Outgoing('X')] {
        for other in peer {
            if match (reserved, *other) {
                (Key::NodePrefix(prefix), Key::Node(node)) => node.starts_with(prefix),
                (Key::Outgoing(a), Key::Outgoing(b)) => a == b,
                _ => false,
            } {
                pairs.push((reserved, *other));
            }
        }
    }
    pairs
}
#[test]
fn model_independent_overlaps() {
    use Key::{Node, NodePrefix, Outgoing};
    let range = (Outgoing('X'), Outgoing('X'));
    let prefix = (NodePrefix("N"), Node("N1"));
    assert_eq!(overlaps(&[Node("N1")]), [prefix]);
    assert_eq!(overlaps(&[Node("N1"), Outgoing('X')]), [prefix, range]);
    assert_eq!(overlaps(&[Outgoing('W')]), []);
    assert_eq!(overlaps(&[Outgoing('X')]), [range]);
}
#[test]
fn model_removal_does_not_establish_enforcement() {
    use Key::Outgoing;
    // Reserve before business evaluation. Screening precedes admission.
    let survivors = |submitted: bool, screened: bool, valid: bool| {
        let held = submitted && (!screened || valid);
        ['X', 'Z']
            .into_iter()
            .filter(|key| !held || overlaps(&[Outgoing(*key)]).is_empty())
            .collect::<Vec<_>>()
    };
    assert_eq!(survivors(true, true, false), survivors(false, false, false));
    assert_eq!(survivors(true, true, false), ['X', 'Z']);
    assert_eq!(survivors(true, false, false), ['Z']);
    assert_eq!(survivors(true, true, true), ['Z']);
}
