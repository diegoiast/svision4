use std::{cell::Cell, error::Error, rc::Rc};

use svision_backend_softbuffer::SoftbufferBackend;
use svision_core::prelude::*;
use svision_winit::{WindowConfig, run};

fn main() -> Result<(), Box<dyn Error>> {
    let config = WindowConfig::default()
        .title("svision4 - legacy demo port")
        .size(1000.0, 700.0);
    run::<SoftbufferBackend, _>(config, build)
}

fn placeholder(ui: &Ui, parent: &WidgetHandle, name: &str) {
    let row = ui.add_child(
        parent,
        Row::new()
            .spacing(4.0)
            .padding_xy(6.0, 2.0)
            .margin(0.0)
            .background(Color::rgb(255, 165, 0)),
    );
    ui.add_child(
        &row,
        Label::new(format!("[missing widget: {name}]")).font_size(13.0),
    );
}

fn section_title(ui: &Ui, parent: &WidgetHandle, text: &str) {
    ui.add_child(parent, Label::new(text).font_size(18.0).bold());
}

fn build(ui: &Ui) {
    let root = ui.set_root(Column::new().spacing(0.0).padding(0.0).margin(0.0));

    // MenuBar / Toolbar / StatusBar are missing in svision4.
    placeholder(ui, &root, "MenuBar");
    placeholder(ui, &root, "Toolbar");

    let debug_ui = ui.clone();
    let tabs = ui
        .add_child(
            &root,
            TabWidget::new([
                "Main",
                "Inputs",
                "Lists",
                "Tab styles",
                "Views (missing)",
                "Layout (missing)",
            ])
            .orientation(TabOrientation::WestVertical)
            .on_tab_moved(|from, to, _ctx| eprintln!("[demo] tab moved {from} -> {to}"))
            .trailing(
                Checkbox::new("Layout debug").on_change(move |state, _ctx| {
                    let on = matches!(state, CheckState::Checked);
                    debug_ui.set_layout_debug(on);
                    eprintln!("[demo] layout debug: {on}");
                }),
            ),
        )
        .cast::<TabWidget>()
        .expect("tab widget");

    build_main_tab(ui, &tabs.handle());
    build_inputs_tab(ui, &tabs.handle());
    build_lists_tab(ui, &tabs.handle());
    build_tab_styles_tab(ui, &tabs.handle());
    build_views_tab(ui, &tabs.handle());
    build_layout_tab(ui, &tabs.handle());

    placeholder(ui, &root, "StatusBar");
}

fn build_main_tab(ui: &Ui, tabs: &WidgetHandle) {
    let tab = ui.add_child(tabs, Column::new().spacing(10.0).padding(16.0));
    section_title(ui, &tab, "Main controls");

    ui.add_child(&tab, Label::new("Hello שלום مرحبا  世界 — code 你好 नमस्ते ☆ ✓ ∑ ∞ ★"));
    placeholder(ui, &tab, "RichLabel (markdown/rich text)");

    ui.add_child(
        &tab,
        Checkbox::new("Enable notifications")
            .selected(true)
            .on_change(|state, _ctx| {
                eprintln!("[demo] notifications checkbox: {state:?}");
            }),
    );

    ui.add_child(
        &tab,
        Checkbox::new("Tri-state option")
            .tri_state(true)
            .check_state(CheckState::PartiallyChecked)
            .on_change(|state, _ctx| {
                eprintln!("[demo] tri-state checkbox: {state:?}");
            }),
    );

    ui.add_child(&tab, Label::new("Theme style").muted());
    let style = Rc::new(Cell::new(Style::Plasma));
    let dark = Rc::new(Cell::new(false));
    let apply = {
        let ui = ui.clone();
        let style = style.clone();
        let dark = dark.clone();
        move || ui.set_theme(style.get().theme(dark.get()))
    };

    let default_style_index = Style::ALL
        .iter()
        .position(|s| *s == Style::Plasma)
        .unwrap_or(0);
    let theme_combo = ui
        .add_child(
            &tab,
            ComboBox::new(Style::ALL.iter().map(|s| s.name()).collect::<Vec<_>>())
                .selected(default_style_index),
        )
        .cast::<ComboBox>()
        .expect("combo");
    let style_for_combo = style.clone();
    let apply_for_combo = apply.clone();
    theme_combo.edit(|combo: &mut ComboBox| {
        combo.set_on_change(move |index, _ctx| {
            if let Some(s) = Style::ALL.get(index).copied() {
                style_for_combo.set(s);
                apply_for_combo();
            }
        });
    });

    ui.add_child(&tab, Label::new("Color scheme").muted());
    let scheme = ui.add_child(&tab, RadioButtonGroup::new().on_change({
        let dark = dark.clone();
        let apply = apply.clone();
        move |id| {
            dark.set(id == "dark");
            apply();
        }
    }));
    ui.add_child(&scheme, RadioButton::new("Light").id("light").selected(true));
    ui.add_child(&scheme, RadioButton::new("Dark").id("dark"));

    placeholder(ui, &tab, "ProgressBar");

    let repeat_row = ui.add_child(&tab, Row::new().spacing(8.0));
    let count = Rc::new(Cell::new(0));
    let count_label = ui
        .add_child(&tab, Label::new("Count: 0"))
        .cast::<Label>()
        .expect("label");
    let c = count.clone();
    let l = count_label.clone();
    ui.add_child(
        &repeat_row,
        Button::new("Auto repeat")
            .auto_repeat(true)
            .auto_repeat_delay(1.0)
            .auto_repeat_interval(0.2)
            .on_click(move |_ctx| {
                let v = c.get() + 1;
                c.set(v);
                l.edit(|label: &mut Label| label.set_text(format!("Count: {v}")));
            }),
    );
    placeholder(ui, &repeat_row, "Command/action-bound Button");

    let buttons = ui.add_child(&tab, Row::new().spacing(8.0));
    ui.add_child(&buttons, Button::new("Open (no icon/menu)").min_width(120.0));
    ui.add_child(
        &buttons,
        Button::new("Toggle me")
            .toggle(true)
            .min_width(120.0)
            .on_click(|_ctx| {
                eprintln!("[demo] toggle button clicked");
            }),
    );

    placeholder(ui, &tab, "Slider + value label");
    placeholder(ui, &tab, "ImageWidget / pixmap icon");
}

fn build_inputs_tab(ui: &Ui, tabs: &WidgetHandle) {
    let tab = ui.add_child(tabs, Column::new().spacing(10.0).padding(16.0));
    section_title(ui, &tab, "Inputs");

    ui.add_child(&tab, Label::new("Username (label buddy missing)").muted());
    ui.add_child(&tab, Input::new().placeholder("Enter username"));

    ui.add_child(&tab, Input::new().placeholder("Regular input"));
    placeholder(ui, &tab, "LineInput password mode");
    ui.add_child(&tab, Input::with_text("Read-only input")); // not actually read-only
    placeholder(ui, &tab, "LineInput read-only mode");
    placeholder(ui, &tab, "LineInput validation (numbers only)");
    placeholder(ui, &tab, "LineInput validation (email, visual)");

    ui.add_child(&tab, Label::new("Live input value:").muted());
    let status = ui
        .add_child(&tab, Label::new("(type below)"))
        .cast::<Label>()
        .expect("label");
    let input = ui
        .add_child(&tab, Input::new().placeholder("Type here..."))
        .cast::<Input>()
        .expect("input");
    let status_for_input = status.clone();
    input.edit(|inp: &mut Input| {
        inp.set_on_change(move |text, _ctx| {
            status_for_input.edit(|l: &mut Label| l.set_text(text.to_string()));
        });
    });

    placeholder(ui, &tab, "TextEdit (multiline)");
    placeholder(ui, &tab, "SpinBox");
}

fn build_lists_tab(ui: &Ui, tabs: &WidgetHandle) {
    let tab = ui.add_child(tabs, Column::new().spacing(10.0).padding(16.0));
    section_title(ui, &tab, "Lists / selection");

    ui.add_child(&tab, Label::new("ComboBox").muted());
    ui.add_child(&tab, ComboBox::new(["One", "Two", "Three"]).selected(0));

    ui.add_child(&tab, Label::new("Filterable ListView").muted());
    let search = ui
        .add_child(&tab, Input::new().placeholder("Filter..."))
        .cast::<Input>()
        .expect("input");
    let list = ui
        .add_child(
            &tab,
            ListView::new(["Alpha", "Beta", "Gamma", "Delta", "Epsilon", "Zeta", "Eta", "Theta"])
                .alternating(true)
                .min_width(260.0),
        )
        .cast::<ListView>()
        .expect("list");
    let list_for_input = list.clone();
    search.edit(|inp: &mut Input| {
        inp.set_on_change(move |text, _ctx| {
            list_for_input.edit(|lv: &mut ListView| lv.set_filter(text));
        });
    });

    placeholder(ui, &tab, "TableView");
    placeholder(ui, &tab, "TreeView");
    placeholder(ui, &tab, "IconGrid");
}

fn build_tab_styles_tab(ui: &Ui, tabs: &WidgetHandle) {
    let tab = ui.add_child(tabs, Column::new().spacing(0.0).padding(0.0).margin(0.0));

    let page_bg = |i: usize| -> Color {
        let shade = 1.0 - (i as f32) * 0.1;
        Color::rgb(255, (shade * 255.0) as u8, (shade * 255.0) as u8)
    };
    let west_bg = |i: usize| -> Color {
        let shade = 1.0 - (i as f32) * 0.1;
        Color::rgb((shade * 255.0) as u8, 255, (shade * 255.0) as u8)
    };
    let east_bg = |i: usize| -> Color {
        let shade = 1.0 - (i as f32) * 0.1;
        Color::rgb((shade * 255.0) as u8, (shade * 255.0) as u8, 255)
    };

    // West + East side by side
    let side = ui.add_child(&tab, Row::new().spacing(0.0).padding(0.0).margin(0.0));
    let west = ui
        .add_child(
            &side,
            TabWidget::new(["West 1", "West 2", "West 3", "West 4", "West 5"])
                .orientation(TabOrientation::West)
                .leading(Button::new("+").on_click(|_| eprintln!("[demo] west tab leading + clicked")))
                .trailing(Button::new("x").on_click(|_| eprintln!("[demo] west tab trailing x clicked"))),
        )
        .cast::<TabWidget>()
        .expect("tab widget");
    for i in 1..=5 {
        let page = ui.add_child(
            &west.handle(),
            Column::new().padding(12.0).spacing(4.0).background(west_bg(i)),
        );
        ui.add_child(&page, Label::new(format!("West tab {i} content")));
    }

    let east = ui
        .add_child(
            &side,
            TabWidget::new(["East 1", "East 2", "East 3", "East 4", "East 5"])
                .orientation(TabOrientation::East)
                .leading(Button::new("+").on_click(|_| eprintln!("[demo] east tab leading + clicked")))
                .trailing(Button::new("x").on_click(|_| eprintln!("[demo] east tab trailing x clicked"))),
        )
        .cast::<TabWidget>()
        .expect("tab widget");
    for i in 1..=5 {
        let page = ui.add_child(
            &east.handle(),
            Column::new().padding(12.0).spacing(4.0).background(east_bg(i)),
        );
        ui.add_child(&page, Label::new(format!("East tab {i} content")));
    }

    // South
    let south = ui
        .add_child(
            &tab,
            TabWidget::new(["South 1", "South 2", "South 3", "South 4", "South 5"])
                .orientation(TabOrientation::South)
                // Like svision3: only the West/East row expands; South keeps
                // its preferred height.
                .with_size_policy(SizePolicy2D::new(SizePolicy::Expanding, SizePolicy::Preferred))
                .leading(Button::new("+").on_click(|_| eprintln!("[demo] south tab leading + clicked")))
                .trailing(Button::new("x").on_click(|_| eprintln!("[demo] south tab trailing x clicked"))),
        )
        .cast::<TabWidget>()
        .expect("tab widget");
    for i in 1..=5 {
        let page = ui.add_child(
            &south.handle(),
            Column::new().padding(12.0).spacing(4.0).background(page_bg(i)),
        );
        ui.add_child(&page, Label::new(format!("South tab {i} content")));
    }

    ui.add_child(&tab, Label::new("West/East/South tabs show leading (+) and trailing (x) buttons.").muted());
}

fn build_views_tab(ui: &Ui, tabs: &WidgetHandle) {
    let tab = ui.add_child(tabs, Column::new().spacing(10.0).padding(16.0));
    section_title(ui, &tab, "Missing view widgets");

    placeholder(ui, &tab, "ScrollArea");
    placeholder(ui, &tab, "Splitter");
    placeholder(ui, &tab, "HtmlView");
    placeholder(ui, &tab, "TextEdit / Markdown preview");
    placeholder(ui, &tab, "DockArea");
    placeholder(ui, &tab, "Charts");
}

fn build_layout_tab(ui: &Ui, tabs: &WidgetHandle) {
    let tab = ui.add_child(tabs, Column::new().spacing(10.0).padding(16.0));
    section_title(ui, &tab, "Missing layout / app chrome");

    placeholder(ui, &tab, "GridLayout");
    placeholder(ui, &tab, "FormLayout");
    placeholder(ui, &tab, "Menu / ContextMenu");
    placeholder(ui, &tab, "ToolBar");
    placeholder(ui, &tab, "StatusBar");
    placeholder(ui, &tab, "WindowTitleBar / CSD");
    placeholder(ui, &tab, "Dialogs (file/message/directory)");
    placeholder(ui, &tab, "System tray / notifications");

    ui.add_child(&tab, Label::new("Note: this tab recreates the legacy demo structure; missing widgets are shown as orange placeholders.").muted());
}
