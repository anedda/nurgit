//! The lanes of the commit graph.
//!
//! Input: the commits in topological order (every commit before its parents, as `git log --topo-order`
//! prints them), each with the row numbers of its parents. Output: for every row where the node goes and which
//! line segments cross it.
//!
//! The columns follow the algorithm of `git log --graph` (graph.c): a commit takes the column that was waiting
//! for it (a new column on the right if none was), its parents are put in that very place (the first parent
//! continues the line, the others open new columns right of it, shifting the columns after), a parent that
//! is already waiting in another column is joined instead, and columns that wait for the same commit merge into
//! its node. So a commit sits in the same column as in git's own drawing.
//!
//! Each row is drawn between two horizontal boundaries (top and bottom of the row): a [`Segment`] says
//! where a line meets each boundary; the node is in between.

use serde::Serialize;

/// A line crossing a row. `top`/`bottom` are columns at the upper/lower edge of the row;
/// `None` means that end is the node of the row (a line coming into the node, or leaving it).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Segment {
    pub top: Option<u16>,
    pub bottom: Option<u16>,
    /// A colour number; the interface takes it modulo the size of its palette.
    pub color: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GraphRow {
    /// Column of the node of this commit.
    pub node: u16,
    pub color: u16,
    pub segments: Vec<Segment>,
    /// Columns this row needs (the highest column used, plus one).
    pub width: u16,
}

#[derive(Clone, Copy)]
struct Column {
    /// The commit (row number) this column is waiting for.
    waiting: usize,
    color: u16,
}

/// Lays out the graph. `parents[i]` are the rows of the parents of commit `i`, in order; a parent that is not
/// among the rows (a shallow clone, a limited log) is `None`: its line just ends at the node.
/// Every parent row must be greater than the row of its child.
pub fn layout(parents: &[Vec<Option<usize>>]) -> Vec<GraphRow> {
    let mut rows = Vec::with_capacity(parents.len());
    let mut cols: Vec<Column> = Vec::new();
    let mut next_color: u16 = 0;
    let fresh = |next: &mut u16| {
        let c = *next;
        *next = next.wrapping_add(1);
        c
    };

    for (i, plist) in parents.iter().enumerate() {
        let waiting_here: Vec<usize> = cols
            .iter()
            .enumerate()
            .filter(|(_, c)| c.waiting == i)
            .map(|(j, _)| j)
            .collect();
        // The node: the first column that waits for it, or a new one on the right.
        let (node, node_color) = match waiting_here.first() {
            Some(&j) => (j, cols[j].color),
            None => (cols.len(), fresh(&mut next_color)),
        };

        // The columns after this row: walk the old ones, and put the parents where the node's column was.
        let mut next: Vec<Column> = Vec::with_capacity(cols.len() + plist.len());
        // `mapping[j]` = where old column j continues in `next` (None if it ends in the node).
        let mut mapping: Vec<Option<usize>> = vec![None; cols.len()];
        let mut parent_cols: Vec<usize> = Vec::new();
        let mut insert_parents =
            |next: &mut Vec<Column>, color_counter: &mut u16, first_color: u16| {
                for (k, p) in plist.iter().enumerate() {
                    let Some(p) = *p else { continue };
                    let at = match next.iter().position(|c| c.waiting == p) {
                        Some(at) => at, // already waiting: the line joins it
                        None => {
                            let color = if k == 0 {
                                first_color
                            } else {
                                fresh(color_counter)
                            };
                            next.push(Column { waiting: p, color });
                            next.len() - 1
                        }
                    };
                    parent_cols.push(at);
                }
            };
        let mut placed = false;
        for (j, col) in cols.iter().enumerate() {
            if col.waiting == i {
                if !placed {
                    insert_parents(&mut next, &mut next_color, node_color);
                    placed = true;
                }
            } else {
                // Another column waiting for the same commit as an earlier one joins it.
                let at = match next.iter().position(|c| c.waiting == col.waiting) {
                    Some(at) => at,
                    None => {
                        next.push(*col);
                        next.len() - 1
                    }
                };
                mapping[j] = Some(at);
            }
        }
        if !placed {
            // A new tip: its parents open columns at the right end.
            insert_parents(&mut next, &mut next_color, node_color);
        }

        let mut segments = Vec::new();
        for (j, col) in cols.iter().enumerate() {
            match mapping[j] {
                Some(at) => segments.push(Segment {
                    top: Some(j as u16),
                    bottom: Some(at as u16),
                    color: col.color,
                }),
                None => segments.push(Segment {
                    top: Some(j as u16),
                    bottom: None,
                    color: col.color,
                }),
            }
        }
        for &at in &parent_cols {
            segments.push(Segment {
                top: None,
                bottom: Some(at as u16),
                color: next[at].color,
            });
        }
        let width = cols.len().max(next.len()).max(node + 1);
        rows.push(GraphRow {
            node: node as u16,
            color: node_color,
            segments,
            width: width as u16,
        });
        cols = next;
    }
    rows
}

#[cfg(test)]
mod tests;
