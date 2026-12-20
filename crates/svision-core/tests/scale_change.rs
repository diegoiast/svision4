// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! A scale-change handler edits a widget: the text is read from the Ui
//! before the edit, because an edit runs while the Ui is borrowed.

use svision_core::{Column, Label, Ui};

#[test]
fn a_handler_edits_a_label_with_text_read_before_the_edit() {
    let ui = Ui::new();
    let root = ui.set_root(Column::new());
    let label = ui.add_child(&root, Label::new("Scale: 1"));
    let handler_ui = ui.clone();
    ui.on_scale_change(move |_| {
        let text = format!("Scale: {}", handler_ui.scale_factor());
        label.edit(|label: &mut Label| label.set_text(text));
    });
    ui.set_scale_factor(2.0);
    assert_eq!(ui.scale_factor(), 2.0);
}
