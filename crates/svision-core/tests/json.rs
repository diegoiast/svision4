// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! Export to JSON: a window saved as JSON loads back as the same window.

use std::{cell::RefCell, rc::Rc};

use svision_core::{
    json::{
        JsonObject, JsonRead, LoadError, Value, WidgetLoader,
        serde_json::{self, json},
    },
    prelude::*,
};

// Helpers used by the tests below; not tests themselves.

/// Helper: a window of every built-in widget, set away from its defaults.
fn every_widget(ui: &Ui) {
    let root = ui.set_root(Column::new().spacing(4.0).padding(6.0));
    let toolbar = ui.add_child(&root, ToolBar::new());
    let save = Action::new("&Save", "file.save")
        .tooltip("Save the file")
        .shortcut(Shortcut::new(Modifiers::CTRL, Key::Character('s')));
    ui.add_child(&toolbar, ToolButton::new(save));
    ui.add_child(&toolbar, ToolSeparator::new());
    let bold = Action::new("Bold", "format.bold").checkable().checked(true);
    ui.add_child(&toolbar, ToolButton::new(bold).auto_repeat(true));

    let tabs = ui
        .add_child(
            &root,
            TabWidget::new(["One", "Two"])
                .orientation(TabOrientation::WestVertical)
                .movable(false)
                .closable(true)
                .with_tab_background(1, Color::rgba(10, 20, 30, 40))
                .draw_page_background(1, false),
        )
        .cast::<TabWidget>()
        .unwrap();
    let one = ui.add_child(&tabs.handle(), Row::new().align(Align::Center).debug(true));
    let menu = PopupMenu::new()
        .action(Action::new("Open &File", "open.file"))
        .separator()
        .action(Action::new("Open Image", "open.image").enabled(false));
    ui.add_child(
        &one,
        Button::new("&Open")
            .menu(menu)
            .flat(true)
            .min_width(120.0)
            .auto_repeat_delay(0.2),
    );
    ui.add_child(&one, Button::new("Toggle").toggle(true).primary().bold());
    ui.add_child(
        &one,
        Checkbox::new("&Tri")
            .tri_state(true)
            .check_state(CheckState::PartiallyChecked),
    );
    let group = ui.add_child(&one, RadioButtonGroup::new().spacing(3.0));
    ui.add_child(&group, RadioButton::new("&Light").id("light"));
    ui.add_child(&group, RadioButton::new("&Dark").id("dark").selected(true));
    ui.add_child(&one, Spacer::horizontal_stretch());

    let two = ui.add_child(&tabs.handle(), Stack::new().background(Color::rgb(1, 2, 3)));
    ui.add_child(
        &two,
        ComboBox::new(["A", "B"]).selected(1).placeholder("Pick"),
    );
    ui.add_child(
        &two,
        Input::new()
            .placeholder("Name")
            .password(true)
            .clear_button(true)
            .validation_mode(ValidationMode::Notify),
    );
    ui.add_child(
        &two,
        Label::new("Muted")
            .muted()
            .align(TextAlign::Right)
            .color(Color::rgb(9, 8, 7)),
    );
    ui.add_child(
        &two,
        ListView::new(["x", "y", "z"]).selected(2).alternating(true),
    );
    ui.add_child(&two, ProgressBar::new().value(0.25));
    ui.add_child(
        &two,
        ScrollBar::new(Orientation::Vertical)
            .range(0.0, 50.0)
            .value(10.0)
            .step_page(5.0),
    );
    ui.add_child(
        &two,
        Slider::new(Orientation::Horizontal)
            .range(-1.0, 1.0)
            .value(0.5),
    );
    ui.add_child(&two, SpinBox::new().range(-5, 5).step(2).value(3));
    ui.add_child(
        &two,
        ImageView::new()
            .zoom(Zoom::Fixed(2.0))
            .filter(Some(ImageFilter::Pixelated)),
    );
    ui.add_child(&two, TabBar::new(["p", "q"]).closable(true).font_size(11.0));
    tabs.edit(|tabs| tabs.set_selected(1));

    let mut status = StatusBar::new();
    status.add_section("status", "Ready");
    status.add_section("work", "Working");
    ui.add_child(&root, status);
}

fn laid_out(build: impl FnOnce(&Ui)) -> Ui {
    let ui = Ui::new();
    ui.set_size(Size::new(800.0, 600.0));
    build(&ui);
    ui.layout();
    ui
}

fn load(document: &Value, loader: &WidgetLoader) -> Ui {
    laid_out(|ui| {
        ui.load_json(document, loader).expect("loads");
    })
}

/// Helper: the root's object.
fn root(document: &Value) -> &JsonObject {
    document["root"].as_object().unwrap()
}

#[test]
fn every_built_in_widget_loads_back_the_same() {
    let ui = laid_out(every_widget);
    let saved = ui.to_json();
    let loader = WidgetLoader::new();
    let copy = load(&saved, &loader);
    assert_eq!(loader.warnings(), Vec::<String>::new());
    let again = copy.to_json();
    assert_eq!(
        serde_json::to_string_pretty(&saved).unwrap(),
        serde_json::to_string_pretty(&again).unwrap()
    );
}

#[test]
fn a_widget_gives_its_own_data_and_its_handle_the_rest() {
    let button = Button::new("&Open").flat(true);
    let own = button.to_json();
    assert_eq!(own.get_str("text"), Some("&Open"));
    assert_eq!(own.get_bool("flat"), Some(true));
    // Not what the window keeps, nor the type: the handle adds those.
    for key in ["type", "rect", "visible", "enabled", "children"] {
        assert!(own.get(key).is_none(), "{key}");
    }

    let ui = laid_out(|ui| {
        let root = ui.set_root(Column::new());
        ui.add_child(&root, button);
    });
    let handle = &ui.root().unwrap().children()[0];
    let whole = handle.to_json();
    assert_eq!(whole["type"], "Button");
    assert_eq!(whole["visible"], true);
    for (key, value) in &own {
        assert_eq!(&whole[key], value, "{key}");
    }
}

#[test]
fn the_document_names_its_format_and_size() {
    let ui = laid_out(every_widget);
    let saved = ui.to_json();
    assert_eq!(saved["format"], "svision4-ui");
    assert_eq!(saved["version"], 1);
    assert_eq!(saved["size"], json!({"width": 800.0, "height": 600.0}));
    let root = root(&saved);
    assert_eq!(root.get_str("type"), Some("Column"));
    assert_eq!(root["rect"], json!([0.0, 0.0, 800.0, 600.0]));
}

#[test]
fn numbers_are_written_as_the_program_wrote_them() {
    let ui = laid_out(|ui| {
        let root = ui.set_root(Column::new());
        ui.add_child(&root, ProgressBar::new().value(0.2));
    });
    let saved = ui.to_json();
    let bar = &root(&saved)["children"][0];
    assert_eq!(bar["value"].to_string(), "0.2");
}

#[test]
fn the_tab_widget_keeps_its_tabs_and_pages() {
    let ui = laid_out(every_widget);
    let copy = load(&ui.to_json(), &WidgetLoader::new());
    let tabs = copy.root().unwrap().children()[1]
        .cast::<TabWidget>()
        .unwrap();
    tabs.with(|tabs| {
        assert_eq!(tabs.titles(), ["One", "Two"]);
        assert_eq!(tabs.selected(), 1);
        assert_eq!(tabs.orientation_value(), TabOrientation::WestVertical);
        assert!(!tabs.is_movable());
        assert_eq!(tabs.tab_background(1), Some(Color::rgba(10, 20, 30, 40)));
        assert!(!tabs.draws_page_background(1));
    });
    assert_eq!(tabs.handle().children().len(), 2);
}

#[test]
fn what_the_window_keeps_loads_back() {
    let ui = laid_out(|ui| {
        let root = ui.set_root(Column::new());
        let hidden = ui.add_child(&root, Label::new("Hidden"));
        hidden.set_visible(false);
        let off = ui.add_child(&root, Button::new("Off"));
        off.set_enabled(false);
        off.set_tooltip("Not now");
        let input = ui.add_child(&root, Input::new());
        ui.set_focus(Some(input.id()));
    });
    let saved = ui.to_json();
    let children = root(&saved)["children"].as_array().unwrap();
    assert_eq!(children[0]["visible"], false);
    assert_eq!(children[1]["enabled"], false);
    assert_eq!(children[1]["tooltip"], "Not now");
    assert_eq!(children[2]["focused"], true);
    assert!(children[0].get("focused").is_none());

    let copy = load(&saved, &WidgetLoader::new());
    let children = copy.root().unwrap().children();
    assert!(!children[0].is_visible());
    assert!(!children[1].is_enabled());
    assert_eq!(children[1].tooltip().as_deref(), Some("Not now"));
    assert_eq!(copy.focused(), Some(children[2].id()));
}

#[test]
fn actions_keep_their_state_and_call_the_loaders_callback() {
    let ui = laid_out(every_widget);
    let triggered = Rc::new(RefCell::new(Vec::new()));
    let seen = triggered.clone();
    let loader = WidgetLoader::new().on_trigger(move |id, _ctx| {
        seen.borrow_mut().push(id.to_string());
    });
    let copy = load(&ui.to_json(), &loader);
    let toolbar = copy.root().unwrap().children()[0].clone();
    let save = toolbar.children()[0]
        .with_concrete::<ToolButton, _>(|button| button.action().clone())
        .unwrap();
    assert_eq!(save.id(), "file.save");
    assert_eq!(save.title(), "&Save");
    assert_eq!(save.tooltip_text().as_deref(), Some("Save the file"));
    assert_eq!(
        save.shortcut_list(),
        [Shortcut::new(Modifiers::CTRL, Key::Character('s'))]
    );
    let bold = toolbar.children()[2]
        .with_concrete::<ToolButton, _>(|button| button.action().clone())
        .unwrap();
    assert!(bold.is_checkable() && bold.is_checked());

    // The window has no code of its own: the loader's callback runs.
    assert!(save.trigger(&copy, None));
    assert_eq!(*triggered.borrow(), ["file.save"]);
}

#[test]
fn a_buttons_menu_loads_back() {
    let ui = laid_out(every_widget);
    let copy = load(&ui.to_json(), &WidgetLoader::new());
    let tabs = copy.root().unwrap().children()[1].clone();
    let open = tabs.children()[0].children()[0].clone();
    let items = open
        .with_concrete::<Button, _>(|button| button.attached_menu().unwrap().items().to_vec())
        .unwrap();
    assert_eq!(items.len(), 3);
    assert!(matches!(&items[0], MenuItem::Action(action) if action.id() == "open.file"));
    assert!(matches!(items[1], MenuItem::Separator));
    assert!(matches!(&items[2], MenuItem::Action(action) if !action.is_enabled()));
}

#[test]
fn an_unknown_widget_shows_as_a_placeholder_with_its_children() {
    let document = json!({
        "format": "svision4-ui",
        "version": 1,
        "root": {
            "type": "Column",
            "children": [
                { "type": "Gauge", "children": [ { "type": "Label", "text": "inside" } ] }
            ]
        }
    });
    let loader = WidgetLoader::new();
    let copy = load(&document, &loader);
    let placeholder = copy.root().unwrap().children()[0].clone();
    let texts: Vec<String> = placeholder
        .children()
        .iter()
        .filter_map(|child| child.with_concrete::<Label, _>(|label| label.text().to_string()))
        .collect();
    assert_eq!(texts, ["[unknown widget: Gauge]", "inside"]);
    assert_eq!(loader.warnings().len(), 1);
    assert!(loader.warnings()[0].contains("Gauge"));
}

#[test]
fn documents_it_cannot_read_are_errors() {
    let loader = WidgetLoader::new();
    let ui = Ui::new();
    let cases = [
        (json!([1, 2]), LoadError::NotAnObject),
        (
            json!({"format": "other", "root": {"type": "Column"}}),
            LoadError::WrongFormat("\"other\"".into()),
        ),
        (
            json!({"version": 99, "root": {"type": "Column"}}),
            LoadError::NewerVersion(99),
        ),
        (json!({"format": "svision4-ui"}), LoadError::NoRoot),
        (json!({"root": {"text": "no type"}}), LoadError::BadRoot),
    ];
    for (document, error) in cases {
        assert_eq!(ui.load_json(&document, &loader).err(), Some(error));
    }
}

/// Helper: a widget of the program's own, saved as itself.
struct Gauge {
    level: f32,
}

impl Widget for Gauge {
    fn measure(&mut self, _ctx: &mut MeasureCtx, _available: Size) -> Size {
        Size::new(10.0, 10.0)
    }

    fn to_json(&self) -> JsonObject {
        let mut json = JsonObject::new();
        json.insert("level".into(), self.level.into());
        json
    }

    impl_widget_any!();
}

#[test]
fn a_program_registers_its_own_widgets() {
    let ui = laid_out(|ui| {
        let root = ui.set_root(Column::new());
        ui.add_child(&root, Gauge { level: 0.5 });
    });
    let saved = ui.to_json();
    assert_eq!(root(&saved)["children"][0]["type"], "Gauge");

    let mut loader = WidgetLoader::new();
    assert!(!loader.knows("Gauge"));
    loader.register("Gauge", |json, _loader| Gauge {
        level: json.get_f32("level").unwrap_or(0.0),
    });
    let copy = load(&saved, &loader);
    let gauge = copy.root().unwrap().children()[0].clone();
    assert_eq!(
        gauge.with_concrete::<Gauge, _>(|gauge| gauge.level),
        Some(0.5)
    );
    assert!(loader.warnings().is_empty());
}

/// Helper: adds behaviour to a column, nothing to save.
struct Panel {
    column: Column,
}

impl WidgetWrapper for Panel {
    fn inner(&self) -> &dyn Widget {
        &self.column
    }

    fn inner_mut(&mut self) -> &mut dyn Widget {
        &mut self.column
    }
}

#[test]
fn a_wrapper_is_saved_as_what_it_wraps() {
    let ui = laid_out(|ui| {
        let root = ui.set_root(Column::new());
        let panel = ui.add_child(
            &root,
            Panel {
                column: Column::new().spacing(7.0),
            },
        );
        ui.add_child(&panel, Label::new("in the panel"));
    });
    let saved = ui.to_json();
    let panel = &root(&saved)["children"][0];
    assert_eq!(panel["type"], "Column");
    assert_eq!(panel["spacing"], 7.0);
    assert_eq!(panel["children"][0]["text"], "in the panel");
}
