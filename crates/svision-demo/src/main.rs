use std::{
    cell::Cell,
    error::Error,
    path::{Path, PathBuf},
    rc::Rc,
    time::Duration,
};

use svision_backend_softbuffer::SoftbufferBackend;
use svision_core::prelude::*;
use svision_winit::{WindowConfig, run};

fn main() -> Result<(), Box<dyn Error>> {
    let config = WindowConfig::default()
        .title("svision4 - legacy demo port")
        .size(1000.0, 700.0);
    run::<SoftbufferBackend, _>(config, build)
}

/// Adds a line input whose tooltip is its placeholder text.
fn add_input(ui: &Ui, parent: &WidgetHandle, input: Input) -> WidgetHandle {
    let tooltip = input.placeholder_text().unwrap_or_default().to_string();
    let handle = ui.add_child(parent, input);
    handle.set_tooltip(tooltip);
    handle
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

fn add_image_codecs(ui: &Ui) {
    let codecs = ui.image_codecs();
    codecs.add_platform();
    // On Linux, the pure-Rust codecs too: they outrank libpng and libjpeg.
    #[cfg(target_os = "linux")]
    {
        codecs.add(Rc::new(svision_image::PngCodec));
        codecs.add(Rc::new(svision_image::JpegCodec));
    }
}

fn build(ui: &Ui) {
    add_image_codecs(ui);
    let root = ui.set_root(Column::new().spacing(0.0).padding(0.0).margin(0.0));

    // MenuBar / Toolbar are missing in svision4.
    placeholder(ui, &root, "MenuBar");
    placeholder(ui, &root, "Toolbar");

    let debug_ui = ui.clone();
    let stats_ui = ui.clone();
    let tabs = ui
        .add_child(
            &root,
            TabWidget::new([
                "Main",
                "Inputs",
                "Lists",
                "Tab styles",
                "Image",
                "Views (missing)",
                "Layout (missing)",
            ])
            .orientation(TabOrientation::WestVertical)
            .movable(false)
            // The image view covers its page.
            .draw_page_background(4, false)
            .trailing(CheckboxColumn::new(vec![
                Checkbox::new("Layout debug").on_change(move |state, _ctx| {
                    let on = matches!(state, CheckState::Checked);
                    debug_ui.set_layout_debug(on);
                    eprintln!("[demo] layout debug: {on}");
                }),
                Checkbox::new("Print statistics").on_change(move |state, _ctx| {
                    let on = matches!(state, CheckState::Checked);
                    stats_ui.set_statistics_enabled(on);
                    eprintln!("[demo] print statistics: {on}");
                }),
            ])),
        )
        .cast::<TabWidget>()
        .expect("tab widget");

    build_main_tab(ui, &tabs.handle());
    build_inputs_tab(ui, &tabs.handle());
    build_lists_tab(ui, &tabs.handle());
    build_tab_styles_tab(ui, &tabs.handle());
    build_image_tab(ui, &tabs.handle());
    build_views_tab(ui, &tabs.handle());
    build_layout_tab(ui, &tabs.handle());

    let mut status_bar = StatusBar::new();
    status_bar.add_section("status", "Ready");
    status_bar
        .add_section("progress", "Connecting...")
        .appear(Duration::from_millis(250));
    status_bar
        .add_section("work", "Processing")
        .spinner(Duration::from_millis(100));
    status_bar
        .add_section("pulse", "Scanning")
        .pulse(Duration::from_millis(100));
    ui.add_child(&root, status_bar);
}

/// Checkboxes stacked in a column, for the tab widget's trailing corner: it
/// holds one widget, which is not part of the widget tree, so a layout of
/// tree children cannot go there.
struct CheckboxColumn {
    checkboxes: Vec<Checkbox>,
    /// Each checkbox's height, from the last measure.
    heights: Vec<f32>,
    /// Where the pointer was last seen over the column.
    pointer: Option<Point>,
    /// The theme's padding around the column and spacing between the
    /// checkboxes, as a `Column` has them; from the last measure.
    padding: Insets,
    spacing: f32,
}

impl CheckboxColumn {
    fn new(checkboxes: Vec<Checkbox>) -> Self {
        Self {
            checkboxes,
            heights: Vec::new(),
            pointer: None,
            padding: Insets::ZERO,
            spacing: 0.0,
        }
    }

    /// The checkbox rectangles, top to bottom inside `bounds`.
    fn rects(&self, bounds: Rect) -> impl Iterator<Item = Rect> + '_ {
        let content = bounds.inset(self.padding);
        self.heights.iter().scan(content.y, move |y, &height| {
            let rect = Rect::new(content.x, *y, content.width, height);
            *y += height + self.spacing;
            Some(rect)
        })
    }
}

impl Widget for CheckboxColumn {
    fn measure(&mut self, ctx: &mut MeasureCtx, available: Size) -> Size {
        let sizes: Vec<Size> = self
            .checkboxes
            .iter_mut()
            .map(|checkbox| checkbox.measure(ctx, available))
            .collect();
        self.heights = sizes.iter().map(|size| size.height).collect();
        let theme = ctx.theme();
        self.padding = Insets::all(theme.padding());
        self.spacing = theme.spacing();
        let gaps = sizes.len().saturating_sub(1) as f32 * self.spacing;
        let content = sizes.iter().fold(Size::ZERO, |total, size| {
            Size::new(total.width.max(size.width), total.height + size.height)
        });
        Size::new(
            content.width + self.padding.horizontal(),
            content.height + gaps + self.padding.vertical(),
        )
    }

    fn paint(&self, ctx: &mut PaintCtx) {
        for (checkbox, bounds) in self.checkboxes.iter().zip(self.rects(ctx.bounds)) {
            let mut state = ctx.state;
            // The corner has one hover state for all of it: show it only on
            // the checkbox under the pointer.
            let under = self.pointer.is_some_and(|p| bounds.contains(p));
            if !under {
                state.interaction = ButtonState::Normal;
            }
            let mut child = PaintCtx {
                rasterizer: &mut *ctx.rasterizer,
                ui: ctx.ui,
                theme: ctx.theme.clone(),
                bounds,
                state,
            };
            checkbox.paint(&mut child);
        }
    }

    fn event(&mut self, ctx: &mut EventCtx, event: &Event) -> bool {
        if let Event::CursorMoved { position } = event {
            self.pointer = Some(*position);
        }
        let bounds = ctx.bounds;
        let rects: Vec<Rect> = self.rects(bounds).collect();
        let mut handled = false;
        for (checkbox, rect) in self.checkboxes.iter_mut().zip(rects) {
            ctx.bounds = rect;
            handled |= checkbox.event(ctx, event);
        }
        ctx.bounds = bounds;
        handled
    }

    impl_widget_any!();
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

    ui.add_child(&tab, Label::new("Progress (driven by a timer)").muted());
    let progress = ui
        .add_child(&tab, ProgressBar::new())
        .cast::<ProgressBar>()
        .expect("progress bar");
    // Busy, but the program can still be used: the arrow with a spinner.
    progress.set_cursor_shape(Some(CursorShape::Progress));
    // 1% every 50ms: full in five seconds, then it starts over.
    let bar = progress.clone();
    ui.start_timer(Duration::from_millis(50), true, move |_| {
        bar.edit(|bar: &mut ProgressBar| {
            let next = bar.current_value() + 0.01;
            bar.set_value(if next > 1.0 { 0.0 } else { next });
        });
    });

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

    let sliders = ui.add_child(&tab, Row::new().spacing(12.0).padding(0.0).margin(0.0));
    let horizontal = ui.add_child(&sliders, Column::new().spacing(6.0).padding(0.0).margin(0.0));
    let value_label = ui
        .add_child(&horizontal, Label::new("Value: 40"))
        .cast::<Label>()
        .expect("label");
    let label = value_label.clone();
    ui.add_child(
        &horizontal,
        Slider::horizontal()
            .value(40.0)
            .on_change(move |value, _ctx| {
                label.edit(|label: &mut Label| label.set_text(format!("Value: {value:.0}")));
            }),
    );
    let ranged_label = ui
        .add_child(&horizontal, Label::new("Range -1..1: 0.00"))
        .cast::<Label>()
        .expect("label");
    let label = ranged_label.clone();
    ui.add_child(
        &horizontal,
        Slider::horizontal()
            .range(-1.0, 1.0)
            .on_change(move |value, _ctx| {
                label.edit(|label: &mut Label| {
                    label.set_text(format!("Range -1..1: {value:.2}"));
                });
            }),
    );
    let disabled = ui.add_child(&horizontal, Slider::horizontal().value(70.0));
    disabled.set_enabled(false);
    ui.add_child(&sliders, Slider::vertical().value(30.0));
    ui.add_child(&sliders, Slider::vertical().value(80.0));
    placeholder(ui, &tab, "ImageWidget / pixmap icon");
    ui.add_child(
        &tab,
        Label::new(format!(
            "Platform: {} | Painter: {}",
            ui.platform_name(),
            ui.painter_name()
        )),
    );
}

/// A loose email check, like the C++ demo's pattern
/// `[a-zA-Z0-9._%+-]+@[a-zA-Z0-9.-]+\.[a-zA-Z]{2,}`.
fn looks_like_email(text: &str) -> bool {
    let Some((local, domain)) = text.split_once('@') else {
        return false;
    };
    let Some((host, tld)) = domain.rsplit_once('.') else {
        return false;
    };
    let local_ok = !local.is_empty()
        && local
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "._%+-".contains(c));
    let host_ok = !host.is_empty()
        && host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || ".-".contains(c));
    let tld_ok = tld.len() >= 2 && tld.chars().all(|c| c.is_ascii_alphabetic());
    local_ok && host_ok && tld_ok
}

fn build_inputs_tab(ui: &Ui, tabs: &WidgetHandle) {
    let tab = ui.add_child(tabs, Column::new().spacing(10.0).padding(16.0));
    section_title(ui, &tab, "Inputs");

    let username_row = ui.add_child(
        &tab,
        Row::new().spacing(8.0).padding(0.0).margin(0.0).align(Align::Center),
    );
    let username_label = ui.add_child(&username_row, Label::new("&Username"));
    let username = add_input(
        ui,
        &username_row,
        Input::new()
            .placeholder("Enter username")
            .on_submit(|input, _ctx| eprintln!("[demo] username: {}", input.text())),
    );
    username_label.edit(|label: &mut Label| label.set_buddy(Some(username.id())));
    let password = Input::new().password(true).placeholder("Password");
    let password = add_input(ui, &tab, password)
        .cast::<Input>()
        .expect("password input");
    let toggles = ui.add_child(&tab, Row::new().spacing(16.0).padding(0.0).margin(0.0));
    let target = password.clone();
    ui.add_child(
        &toggles,
        Checkbox::new("Reveal button")
            .selected(true)
            .on_change(move |state, _ctx| {
                let on = state == CheckState::Checked;
                target.edit(|input: &mut Input| input.set_reveal_button(on));
            }),
    );
    let target = password.clone();
    ui.add_child(
        &toggles,
        Checkbox::new("Sticky eye").on_change(move |state, _ctx| {
            let sticky = state == CheckState::Checked;
            target.edit(|input: &mut Input| input.set_reveal_sticky(sticky));
        }),
    );
    let target = password.clone();
    ui.add_child(
        &toggles,
        Checkbox::new("Caps lock icon")
            .selected(true)
            .on_change(move |state, _ctx| {
                let on = state == CheckState::Checked;
                target.edit(|input: &mut Input| input.set_caps_lock_icon(on));
            }),
    );
    let target = password.clone();
    ui.add_child(
        &toggles,
        Checkbox::new("Clear button")
            .selected(true)
            .on_change(move |state, _ctx| {
                let on = state == CheckState::Checked;
                target.edit(|input: &mut Input| input.set_clear_button(on));
            }),
    );
    add_input(
        ui,
        &tab,
        Input::new()
            .placeholder("Numbers only (Blocking)")
            .caps_lock_icon(false)
            .validator(|text| text.chars().all(|c| c.is_ascii_digit()))
            .validation_mode(ValidationMode::Block),
    );

    let email_row = ui.add_child(&tab, Row::new().spacing(10.0).padding(0.0).margin(0.0));
    let email_status = Label::new("Empty").bold().color(ui.theme().warning());
    let status = add_input(
        ui,
        &email_row,
        Input::new()
            .placeholder("Email address (Visual)")
            .validator(|text| text.is_empty() || looks_like_email(text))
            .validation_mode(ValidationMode::Notify),
    )
    .cast::<Input>()
    .expect("email input");
    let status_label = ui
        .add_child(&email_row, email_status)
        .cast::<Label>()
        .expect("status label");
    status.edit(|input: &mut Input| {
        input.set_on_change(move |input, ctx| {
            let theme = ctx.theme();
            let (word, color) = if input.text().is_empty() {
                ("Empty", theme.warning())
            } else if input.is_valid() {
                ("Valid", theme.success())
            } else {
                ("Invalid", theme.error())
            };
            status_label.edit(|label: &mut Label| {
                label.set_text(word);
                label.set_color(Some(color));
            });
        });
    });

    placeholder(ui, &tab, "TextEdit (multiline)");
    ui.add_child(
        &tab,
        SpinBox::new()
            .range(0, 200)
            .value(10)
            .step(5)
            .on_change(|value, _ctx| eprintln!("[demo] spin box: {value}")),
    );
}

fn build_lists_tab(ui: &Ui, tabs: &WidgetHandle) {
    let tab = ui.add_child(tabs, Column::new().spacing(10.0).padding(16.0));
    section_title(ui, &tab, "Lists / selection");

    ui.add_child(&tab, Label::new("ComboBox").muted());
    ui.add_child(&tab, ComboBox::new(["One", "Two", "Three"]).selected(0));

    ui.add_child(&tab, Label::new("Filterable ListView").muted());
    let search = add_input(ui, &tab, Input::new().placeholder("Filter..."))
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
        inp.set_on_change(move |input, _ctx| {
            list_for_input.edit(|lv: &mut ListView| lv.set_filter(input.text()));
        });
    });

    placeholder(ui, &tab, "TableView");
    placeholder(ui, &tab, "TreeView");
    placeholder(ui, &tab, "IconGrid");
}

/// Page colour for the side tabs: five shades, then they repeat.
fn shade(i: usize) -> f32 {
    1.0 - (((i - 1) % 5 + 1) as f32) * 0.1
}

fn south_bg(i: usize) -> Color {
    let c = (shade(i) * 255.0) as u8;
    Color::rgb(255, c, c)
}

fn west_bg(i: usize) -> Color {
    let c = (shade(i) * 255.0) as u8;
    Color::rgb(c, 255, c)
}

fn east_bg(i: usize) -> Color {
    let c = (shade(i) * 255.0) as u8;
    Color::rgb(c, c, 255)
}

/// Appends a "`name` `n`" tab with a coloured page; returns its index.
fn add_side_tab(tabs: &TypedWidgetHandle<TabWidget>, name: &str, n: usize, bg: Color) -> usize {
    let page = tabs.add_tab(
        format!("{name} {n}"),
        Column::new().padding(12.0).spacing(4.0).background(bg),
    );
    tabs.handle().ui().add_child(
        &page,
        Label::new(format!("{name} tab {n} content"))
            .align(TextAlign::Center)
            .with_size_policy(SizePolicy2D::new(SizePolicy::Expanding, SizePolicy::Expanding)),
    );
    let index = tabs.children().len() - 1;
    // The page's own colour covers it.
    tabs.edit(|t: &mut TabWidget| t.set_draw_page_background(index, false));
    index
}

/// Closable tabs (also by middle click); "+" adds a tab and selects it, "x"
/// closes the selected tab.
///
/// The buttons live inside the tab widget, which is busy handling the click,
/// so the change is deferred until the event is done.
fn add_close_buttons(widget: TabWidget, name: &'static str, bg: fn(usize) -> Color) -> TabWidget {
    let next = Rc::new(Cell::new(6usize));
    widget
        .closable(true)
        .on_tab_close(move |index, _ctx| {
            eprintln!("[demo] {name}: closing tab {index}");
            true
        })
        .on_tab_middle_click(move |index, ctx| {
            // Follow the page, not the index, in case the tabs change first.
            let tabs = ctx.handle();
            let Some(page) = tabs.children().get(index).map(|page| page.id()) else {
                return;
            };
            ctx.ui().defer(move |_| {
                let Some(tabs) = tabs.cast::<TabWidget>() else {
                    return;
                };
                if let Some(index) = tabs.children().iter().position(|child| child.id() == page)
                    && tabs.remove_tab(index)
                {
                    eprintln!("[demo] {name}: middle-click closed tab {index}");
                }
            });
        })
        .leading(Button::new("+").flat(true).on_click(move |ctx| {
            let tabs = ctx.handle();
            let next = next.clone();
            ctx.ui().defer(move |_| {
                let Some(tabs) = tabs.cast::<TabWidget>() else {
                    return;
                };
                let n = next.get();
                next.set(n + 1);
                let index = add_side_tab(&tabs, name, n, bg(n));
                tabs.edit(|t: &mut TabWidget| t.set_selected(index));
                eprintln!("[demo] {name}: added tab {n}");
            });
        }))
        .trailing(Button::new("x").flat(true).on_click(move |ctx| {
            let tabs = ctx.handle();
            ctx.ui().defer(move |_| {
                let Some(tabs) = tabs.cast::<TabWidget>() else {
                    return;
                };
                let index = tabs.with(|t: &TabWidget| t.selected());
                let title = tabs.with(|t: &TabWidget| t.titles().get(index).cloned());
                if tabs.remove_tab(index) {
                    eprintln!("[demo] {name}: closed {}", title.unwrap_or_default());
                }
            });
        }))
}

fn build_tab_styles_tab(ui: &Ui, tabs: &WidgetHandle) {
    let tab = ui.add_child(tabs, Column::new().spacing(0.0).padding(0.0).margin(0.0));
    let red = Color::rgb(220, 50, 50);

    // West + East side by side
    let side = ui.add_child(&tab, Row::new().spacing(0.0).padding(0.0).margin(0.0));
    let west = ui
        .add_child(
            &side,
            add_close_buttons(
                TabWidget::new(Vec::<String>::new()).orientation(TabOrientation::West),
                "West",
                west_bg,
            ),
        )
        .cast::<TabWidget>()
        .expect("tab widget");
    for i in 1..=5 {
        add_side_tab(&west, "West", i, west_bg(i));
    }
    west.edit(|t: &mut TabWidget| {
        t.set_tab_background(1, Some(red));
        t.set_tab_title(1, "red tab");
    });

    let east = ui
        .add_child(
            &side,
            add_close_buttons(
                TabWidget::new(Vec::<String>::new()).orientation(TabOrientation::East),
                "East",
                east_bg,
            ),
        )
        .cast::<TabWidget>()
        .expect("tab widget");
    for i in 1..=5 {
        add_side_tab(&east, "East", i, east_bg(i));
    }
    east.edit(|t: &mut TabWidget| {
        t.set_tab_background(1, Some(red));
        t.set_tab_title(1, "red tab");
    });

    // South
    let south = ui
        .add_child(
            &tab,
            add_close_buttons(
                TabWidget::new(Vec::<String>::new())
                    .orientation(TabOrientation::South)
                    // Like svision3: only the West/East row expands; South
                    // keeps its preferred height.
                    .with_size_policy(SizePolicy2D::new(
                        SizePolicy::Expanding,
                        SizePolicy::Preferred,
                    )),
                "South",
                south_bg,
            ),
        )
        .cast::<TabWidget>()
        .expect("tab widget");
    for i in 1..=5 {
        add_side_tab(&south, "South", i, south_bg(i));
    }

    ui.add_child(
        &tab,
        Label::new("West/East/South: + adds a tab, x closes the selected one.").muted(),
    );
}

/// The image viewer, showing the file named on the command line, or the
/// picture at the top of the source tree.
fn build_image_tab(ui: &Ui, tabs: &WidgetHandle) {
    let tab = ui.add_child(tabs, Column::new().spacing(0.0).padding(0.0).margin(0.0));
    placeholder(ui, &tab, "Open Image button (needs a FileDialog)");
    let view = ui.add_child(&tab, ImageView::new());

    let path = std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../vampire-riding-a-dinozaur.png")
        });
    match ui.image_codecs().load(&path) {
        Ok(image) => {
            eprintln!(
                "[demo] {}: {}x{}",
                path.display(),
                image.width(),
                image.height()
            );
            view.edit(|view: &mut ImageView| view.set_image(Some(image)));
        }
        Err(error) => eprintln!("[demo] {}: {error}", path.display()),
    }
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
