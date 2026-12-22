//! Caret, hit testing, selection and cursor movement for one line of text,
//! worked out from the text's clusters. A cluster is a run of text drawn as
//! one unit, with its visual edges. Engines (cosmic-text, DirectWrite,
//! CoreText) report the clusters; the rules here turn them into caret
//! positions, which follow the visual order of mixed-direction text.

use crate::TextCluster;

/// A visual direction of cursor movement.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Left,
    Right,
}

/// Where the caret stands for the byte index `index`: at the edge of the
/// character after it. The edge is the cluster's left or right side,
/// depending on the cluster's direction. At the end of the text, the caret
/// stands after the last cluster.
pub fn caret_x(clusters: &[TextCluster], index: usize) -> f32 {
    if let Some(cluster) = clusters.iter().find(|c| c.start == index) {
        return if cluster.rtl {
            cluster.right
        } else {
            cluster.left
        };
    }
    if let Some(cluster) = clusters.iter().rev().find(|c| c.end == index) {
        return if cluster.rtl {
            cluster.left
        } else {
            cluster.right
        };
    }
    0.0
}

/// The byte index of the caret boundary nearest `x`, which is a visual
/// position. Each cluster has two boundaries, one at each visual edge.
pub fn index_at(clusters: &[TextCluster], x: f32) -> usize {
    let mut best = (f32::INFINITY, 0);
    for cluster in clusters {
        let (left_index, right_index) = if cluster.rtl {
            (cluster.end, cluster.start)
        } else {
            (cluster.start, cluster.end)
        };
        for (edge, index) in [(cluster.left, left_index), (cluster.right, right_index)] {
            let distance = (edge - x).abs();
            if distance < best.0 {
                best = (distance, index);
            }
        }
    }
    best.1
}

/// The visual spans (left, right) that cover the bytes `start..end`, in
/// visual order. Spans that touch are joined, so a selection through
/// mixed-direction text has one span per visual run.
pub fn selection_spans(clusters: &[TextCluster], start: usize, end: usize) -> Vec<(f32, f32)> {
    let mut spans: Vec<(f32, f32)> = clusters
        .iter()
        .filter(|c| c.start < end && c.end > start)
        .map(|c| (c.left.min(c.right), c.left.max(c.right)))
        .collect();
    spans.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut merged: Vec<(f32, f32)> = Vec::new();
    for (left, right) in spans {
        match merged.last_mut() {
            Some(last) if left <= last.1 + 0.5 => last.1 = last.1.max(right),
            _ => merged.push((left, right)),
        }
    }
    merged
}

/// The caret boundary one visual step from `index`: the nearest boundary
/// strictly to the left or right of the caret. Returns `index` when there
/// is none (the caret is at the edge of the text).
pub fn move_visual(
    clusters: &[TextCluster],
    index: usize,
    len: usize,
    direction: Direction,
) -> usize {
    let current = caret_x(clusters, index);
    let eps = 0.01;
    let mut best: Option<(f32, usize)> = None;
    let mut consider = |x: f32, at: usize| {
        let better = match direction {
            Direction::Left => x < current - eps && best.is_none_or(|(bx, _)| x > bx),
            Direction::Right => x > current + eps && best.is_none_or(|(bx, _)| x < bx),
        };
        if better {
            best = Some((x, at));
        }
    };
    for cluster in clusters {
        let (left_index, right_index) = if cluster.rtl {
            (cluster.end, cluster.start)
        } else {
            (cluster.start, cluster.end)
        };
        consider(cluster.left, left_index);
        consider(cluster.right, right_index);
    }
    consider(caret_x(clusters, 0), 0);
    consider(caret_x(clusters, len), len);
    best.map_or(index, |(_, at)| at)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cluster(start: usize, end: usize, left: f32, right: f32, rtl: bool) -> TextCluster {
        TextCluster {
            start,
            end,
            left,
            right,
            rtl,
        }
    }

    /// "ab" drawn left to right, 10 pixels each.
    fn latin() -> Vec<TextCluster> {
        vec![
            cluster(0, 1, 0.0, 10.0, false),
            cluster(1, 2, 10.0, 20.0, false),
        ]
    }

    /// Two 2-byte letters drawn right to left: the first is at the right.
    fn hebrew() -> Vec<TextCluster> {
        vec![
            cluster(0, 2, 10.0, 20.0, true),
            cluster(2, 4, 0.0, 10.0, true),
        ]
    }

    #[test]
    fn a_left_to_right_caret_is_at_the_left_of_the_next_character() {
        let c = latin();
        assert_eq!(caret_x(&c, 0), 0.0);
        assert_eq!(caret_x(&c, 1), 10.0);
        assert_eq!(caret_x(&c, 2), 20.0);
    }

    #[test]
    fn a_right_to_left_caret_starts_at_the_right() {
        let c = hebrew();
        assert_eq!(caret_x(&c, 0), 20.0);
        assert_eq!(caret_x(&c, 2), 10.0);
        assert_eq!(caret_x(&c, 4), 0.0);
    }

    #[test]
    fn every_boundary_is_found_again_by_its_position() {
        for (c, boundaries) in [(latin(), [0, 1, 2]), (hebrew(), [0, 2, 4])] {
            for index in boundaries {
                let x = caret_x(&c, index);
                assert_eq!(index_at(&c, x), index, "boundary {index} at {x}");
            }
        }
    }

    #[test]
    fn a_click_maps_to_the_nearer_boundary() {
        assert_eq!(index_at(&latin(), 4.0), 0);
        assert_eq!(index_at(&latin(), 6.0), 1);
        assert_eq!(index_at(&hebrew(), 18.0), 0);
        assert_eq!(index_at(&hebrew(), 2.0), 4);
    }

    #[test]
    fn moving_right_follows_the_screen_in_right_to_left_text() {
        let c = hebrew();
        // Right moves toward the right edge: from the start (at x 20, the
        // right) there is nothing further right.
        assert_eq!(move_visual(&c, 0, 4, Direction::Right), 0);
        // Left moves from the start to the next letter, which is on the left.
        assert_eq!(move_visual(&c, 0, 4, Direction::Left), 2);
        assert_eq!(move_visual(&c, 2, 4, Direction::Left), 4);
        assert_eq!(move_visual(&c, 4, 4, Direction::Left), 4);
    }

    #[test]
    fn moving_steps_through_each_boundary() {
        let c = latin();
        assert_eq!(move_visual(&c, 0, 2, Direction::Right), 1);
        assert_eq!(move_visual(&c, 1, 2, Direction::Right), 2);
        assert_eq!(move_visual(&c, 2, 2, Direction::Left), 1);
    }

    #[test]
    fn a_selection_across_two_directions_has_two_spans() {
        let mut c = latin();
        c.push(cluster(2, 4, 20.0, 30.0, true)); // "ש" drawn right to left
        // Bytes 1..3 are the 'b' and the first letter: separate visual runs
        // only when they do not touch.
        let spans = selection_spans(&c, 1, 3);
        assert_eq!(spans, vec![(10.0, 30.0)]);
        assert_eq!(selection_spans(&c, 0, 1), vec![(0.0, 10.0)]);
    }
}
