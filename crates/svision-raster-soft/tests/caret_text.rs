//! Caret positions from the real shaping: every cluster boundary is found
//! again from its position, in Latin, Hebrew and mixed text.

use svision_core::{Direction, FontSpec, TextEngine, caret_x, index_at, move_visual};
use svision_raster_soft::TextSystemEngine;

fn boundaries(text: &str) -> Vec<usize> {
    let mut out: Vec<usize> = text.char_indices().map(|(b, _)| b).collect();
    out.push(text.len());
    out
}

#[test]
fn every_boundary_is_found_again_by_its_position() {
    let engine = TextSystemEngine::cosmic().expect("engine");
    let spec = FontSpec::new(24.0);
    for text in ["Hello", "שלום", "Hello שלום world", "مرحبا بالعالم"] {
        let clusters = engine.clusters(text, &spec);
        assert!(!clusters.is_empty(), "{text:?} has clusters");
        for index in boundaries(text) {
            if clusters.iter().all(|c| c.start != index && c.end != index) {
                continue; // inside a cluster
            }
            // Where the caret is drawn, a click finds a boundary drawn at the
            // same place. Two boundaries can share a place at a change of
            // direction, so the index itself may differ.
            let x = caret_x(&clusters, index);
            let found = index_at(&clusters, x);
            assert!(
                (caret_x(&clusters, found) - x).abs() < 0.5,
                "{text:?}: boundary {index} at {x}, click found {found}"
            );
        }
    }
}

#[test]
fn hebrew_starts_at_the_right_edge() {
    let engine = TextSystemEngine::cosmic().expect("engine");
    let spec = FontSpec::new(24.0);
    let text = "שלום";
    let clusters = engine.clusters(text, &spec);
    let width = engine.measure(text, &spec).width;
    assert!(clusters.iter().all(|c| c.rtl));
    assert!(
        (caret_x(&clusters, 0) - width).abs() < 0.5,
        "caret starts at the right"
    );
    assert!(
        caret_x(&clusters, text.len()).abs() < 0.5,
        "caret ends at the left"
    );
}

#[test]
fn right_moves_toward_the_screen_right_in_hebrew() {
    let engine = TextSystemEngine::cosmic().expect("engine");
    let spec = FontSpec::new(24.0);
    let text = "שלום";
    let clusters = engine.clusters(text, &spec);
    // From the start (the right edge), Left goes into the text; Right has
    // nowhere further right to go.
    let left = move_visual(&clusters, 0, text.len(), Direction::Left);
    assert_ne!(left, 0);
    assert_eq!(move_visual(&clusters, 0, text.len(), Direction::Right), 0);
}
