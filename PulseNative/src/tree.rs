use super::*;
use std::collections::HashSet;
pub struct Item<'a> {
    pub row: &'a Row,
    pub depth: usize,
    pub children: usize,
}
// Process IDs can be reused. Reject a parent that started after its child.
pub fn order<'a>(rows: Vec<&'a Row>, expanded: &HashSet<Key>) -> Vec<Item<'a>> {
    let ids: HashMap<_, _> = rows.iter().map(|r| (r.id, r.born)).collect();
    let mut children: HashMap<u32, Vec<&Row>> = HashMap::new();
    let mut roots = vec![];
    for r in rows {
        if ids
            .get(&r.parent)
            .is_some_and(|born| *born < r.born || *born == r.born && r.parent < r.id)
        {
            children.entry(r.parent).or_default().push(r)
        } else {
            roots.push((r, 0))
        }
    }
    roots.reverse();
    let mut visible = vec![];
    while let Some((r, depth)) = roots.pop() {
        let group = children.get(&r.id);
        visible.push(Item {
            row: r,
            depth,
            children: group.map_or(0, Vec::len),
        });
        if let Some(kids) = group
            && expanded.contains(&key(r))
        {
            roots.extend(kids.iter().rev().map(|r| (*r, depth + 1)));
        }
    }
    visible
}
#[test]
fn pid_reuse_and_nested_groups() {
    let mut r = Row {
        id: 1,
        born: 5,
        ..Default::default()
    };
    let b = Row {
        id: 2,
        born: 6,
        parent: 1,
        ..Default::default()
    };
    let c = Row {
        id: 3,
        born: 7,
        parent: 2,
        ..Default::default()
    };
    let open = HashSet::from([key(&r), key(&b)]);
    assert_eq!(order(vec![&c, &b, &r], &open)[2].depth, 2);
    assert_eq!(order(vec![&c, &b, &r], &HashSet::new()).len(), 1);
    r.born = 8;
    assert_eq!(order(vec![&c, &b, &r], &HashSet::new()).len(), 2);
}
