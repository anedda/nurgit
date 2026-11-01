use super::*;

fn p(rows: &[&[usize]]) -> Vec<Vec<Option<usize>>> {
    rows.iter()
        .map(|r| r.iter().map(|&x| Some(x)).collect())
        .collect()
}

fn nodes(g: &[GraphRow]) -> Vec<u16> {
    g.iter().map(|r| r.node).collect()
}

#[test]
fn a_linear_history_is_one_column() {
    // 0 <- 1 <- 2 <- 3 (3 is the root)
    let g = layout(&p(&[&[1], &[2], &[3], &[]]));
    assert_eq!(nodes(&g), vec![0, 0, 0, 0]);
    assert!(g.iter().all(|r| r.width == 1));
    // The first row has no line coming in from above; the last none going down.
    assert!(!g[0].segments.iter().any(|s| s.top.is_some()));
    assert!(!g[3].segments.iter().any(|s| s.bottom.is_some()));
    // One colour all along.
    assert!(g.iter().all(|r| r.color == g[0].color));
}

#[test]
fn a_branch_and_its_merge() {
    // 0 = merge of 1 (first parent, main) and 2 (the branch); 1 and 2 both have 3 as parent; 3 is the root.
    let g = layout(&p(&[&[1, 2], &[3], &[3], &[]]));
    assert_eq!(nodes(&g), vec![0, 0, 1, 0]);
    // Row 0 opens a second column for the branch.
    assert_eq!(g[0].width, 2);
    assert!(g[0].segments.contains(&Segment {
        top: None,
        bottom: Some(1),
        color: g[0].segments[1].color
    }));
    // Row 2 (the branch commit, column 1) leads into column 0 where 3 waits.
    assert!(g[2]
        .segments
        .iter()
        .any(|s| s.top == Some(1) && s.bottom.is_none()));
    assert!(g[2]
        .segments
        .iter()
        .any(|s| s.top.is_none() && s.bottom == Some(0)));
    // Row 3 receives both: one line from column 0 and... the branch joined column 0 already.
    assert_eq!(g[3].width, 1);
}

#[test]
fn the_branch_gets_a_new_colour() {
    let g = layout(&p(&[&[1, 2], &[3], &[3], &[]]));
    let main = g[0].color;
    let branch = g[0]
        .segments
        .iter()
        .find(|s| s.bottom == Some(1))
        .unwrap()
        .color;
    assert_ne!(main, branch);
    // The branch keeps its colour in its own commit.
    assert_eq!(g[2].color, branch);
}

#[test]
fn two_tips_side_by_side() {
    // 0 and 1 are tips of two branches, both with parent 2.
    let g = layout(&p(&[&[2], &[2], &[]]));
    assert_eq!(nodes(&g), vec![0, 1, 0]);
    assert_eq!(g[1].width, 2);
}

#[test]
fn a_tip_whose_parent_is_already_waiting_joins_that_line() {
    // Three tips with the same parent: the second and third open a column for a moment and fall into the first line.
    let g = layout(&p(&[&[3], &[3], &[3], &[]]));
    assert_eq!(nodes(&g), vec![0, 1, 1, 0]);
    assert_eq!(g[3].width, 1);
    // Row 1: its own line goes down into column 0.
    assert!(g[1]
        .segments
        .iter()
        .any(|s| s.top.is_none() && s.bottom == Some(0)));
}

#[test]
fn an_octopus_merge_opens_one_column_per_extra_parent() {
    // 0 merges 1, 2, 3; each of them has 4 as parent.
    let g = layout(&p(&[&[1, 2, 3], &[4], &[4], &[4], &[]]));
    assert_eq!(g[0].width, 3);
    // Columns after the commits: [4,2,3] -> 2 joins 4 -> [4,3]: commit 3 is now in column 1.
    assert_eq!(nodes(&g), vec![0, 0, 1, 1, 0]);
}

#[test]
fn a_second_parent_goes_right_next_to_the_node_and_shifts_the_columns_after() {
    // Rows: 0 tip (parent 3), 1 tip (parent 4), 2 merges 5 and 6 and sits in column... the order of tips:
    // 0 -> column 0, 1 -> column 1, 2 -> column 2.
    // 2's parents (5, 6) take column 2 and a new column 3.
    let g = layout(&p(&[&[3], &[4], &[5, 6], &[7], &[7], &[7], &[7], &[]]));
    assert_eq!(nodes(&g)[..3], [0, 1, 2]);
    assert_eq!(g[2].width, 4);
}

#[test]
fn a_parent_already_waiting_is_joined_not_duplicated() {
    // 0 merges 1 and 2; 1's parent is 2 (the branch is a fast-forward chain): the line of 2 is shared.
    let g = layout(&p(&[&[1, 2], &[2], &[]]));
    assert_eq!(nodes(&g), vec![0, 0, 0]);
    // After row 1 only one column is left.
    assert_eq!(g[2].width, 1);
}

#[test]
fn a_parent_missing_from_the_list_just_ends_the_line() {
    let g = layout(&[vec![Some(1), None], vec![None]]);
    assert_eq!(g[0].width, 1);
    assert!(!g[1].segments.iter().any(|s| s.bottom.is_some()));
}

#[test]
fn passing_lines_keep_their_colour() {
    // A long-lived line in column 1 passes behind the commits of column 0.
    let g = layout(&p(&[&[2], &[4], &[3], &[4], &[]]));
    let passing: Vec<&Segment> = g[2]
        .segments
        .iter()
        .filter(|s| s.top == Some(1) && s.bottom == Some(1))
        .collect();
    assert_eq!(passing.len(), 1);
    assert_eq!(passing[0].color, g[1].color);
}
