use std::{
    cell::{Cell, RefCell},
    error::Error,
    path::{Path, PathBuf},
    rc::Rc,
    time::Duration,
};

use svision_backend_softbuffer::SoftbufferBackend;
use svision_core::{
    FileBrowser, FileDialog, IconGrid, Item, MessageBox, MessageButtons, MessageIcon,
    StandardItemModel, StandardTreeModel, home_dir, icons, prelude::*,
};
use svision_desktop::DesktopLook;
use svision_winit::{WindowConfig, run};

mod songs;

const TITLE: &str = "svision4 - legacy demo port";
const WIDTH: f32 = 1000.0;
const HEIGHT: f32 = 700.0;
/// Where Export to JSON writes the window.
const EXPORT_PATH: &str = "svision-demo.json";
/// Writes the window as JSON, to the file after it, and quits.
const EXPORT_FLAG: &str = "--export";

/// The demo's icons: a Windows 11 look-alike XDG icon theme, shipped in
/// `icons/win11`. An application bundles its own folder the same way; it is
/// searched before the desktop's icon theme.
fn add_demo_icons() {
    svision_desktop::add_icon_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/icons/win11"));
}

fn main() -> Result<(), Box<dyn Error>> {
    // `svision-demo [image]`, or `svision-demo --export file.json`.
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let [flag, path] = args.as_slice()
        && flag == EXPORT_FLAG
    {
        return export_offscreen(Path::new(path));
    }
    add_demo_icons();
    let config = WindowConfig::default().title(TITLE).size(WIDTH, HEIGHT);
    run::<SoftbufferBackend, _>(config, |ui| {
        build(ui);
    })
}

/// `--export file.json`: builds the window without showing it, with the
/// fonts it would show, and writes it as JSON.
fn export_offscreen(path: &Path) -> Result<(), Box<dyn Error>> {
    add_demo_icons();
    // `run` detects the desktop; this path does not go through it.
    svision_desktop::look();
    let ui = Ui::new();
    if let Some(engine) = svision_backend_softbuffer::default_rasterizer().text_engine() {
        ui.set_text_engine(engine);
    }
    ui.set_size(Size::new(WIDTH, HEIGHT));
    let themes = build(&ui);
    ui.layout();
    write_json(&ui, &themes, path)?;
    eprintln!("[demo] exported the window to {}", path.display());
    Ok(())
}

/// Writes the window as JSON ([`Ui::to_json`]), with its title and theme
/// for the viewer (svision-json-viewer) to show it as here.
fn write_json(ui: &Ui, themes: &ThemeControls, path: &Path) -> std::io::Result<()> {
    let mut document = svision_core::json::Map::new();
    document.insert("title".into(), TITLE.into());
    document.insert("style".into(), themes.style.get().name().into());
    document.insert("dark".into(), themes.dark.get().into());
    if let svision_core::json::Value::Object(window) = ui.to_json() {
        document.extend(window);
    }
    let text = svision_core::json::serde_json::to_string_pretty(&document)
        .map_err(std::io::Error::other)?;
    std::fs::write(path, text + "\n")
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

fn build(ui: &Ui) -> Rc<ThemeControls> {
    let desktop = svision_desktop::look();
    add_image_codecs(ui);
    let root = ui.set_root(Column::new().spacing(0.0).padding(0.0).margin(0.0));

    // Help > About and the About button: one action, so they share its state.
    let about = Action::new("&About", "demo.help.about")
        .icon(icons::actions::HELP_ABOUT)
        .on_trigger(|ctx| show_about(ctx.ui));
    build_menu_bar(ui, &root, &about);
    let themes = ThemeControls::new(ui, desktop);
    themes.apply();
    // On the toolbar and on the main tab's auto repeat button; F4 anywhere
    // in the window, as in the legacy demo.
    let count = Action::new("Increase count", "demo.count")
        .tooltip("Increase the counter")
        .icon(icons::actions::LIST_ADD)
        .shortcut(Shortcut::new(Modifiers::NONE, Key::F4));
    ui.add_action(count.clone());
    build_toolbar(ui, &root, &themes, &count);

    let stats_ui = ui.clone();
    let debug_ui = ui.clone();
    let inspector_ui = ui.clone();
    let tabs = ui
        .add_child(
            &root,
            TabWidget::new([
                "Main",
                "Inputs",
                "Lists",
                "Table",
                "Tree",
                "Tab styles",
                "Image",
                "Icon Grid",
                "File browser",
                "Directory browser",
                "Views (missing)",
                "Layout (missing)",
            ])
            .orientation(TabOrientation::WestVertical)
            .movable(false)
            // The image view covers its page.
            .draw_page_background(6, false)
            .with_tab_tooltip(0, "Main: the window's own controls: buttons, a counter, and the theme and style choosers.")
            .with_tab_tooltip(1, "Inputs: text fields for a username and a password, with validation, a reveal button, and a numbers-only field.")
            .with_tab_tooltip(2, "Lists: combo boxes and other lists of choices.")
            .with_tab_tooltip(3, "Table: the songs with their album, year and duration. Click a header to sort; Enter activates a row. svision3's table.")
            .with_tab_tooltip(4, "Tree: folders that open and shut, with their files. Click an arrow to open a folder; Enter activates the selected item. svision3's tree tab.")
            .with_tab_tooltip(5, "Tab styles: tab bars on the west, east and south edges, with coloured tabs. Some of them can be added and closed.")
            .with_tab_tooltip(6, "Image: an image view of the picture named on the command line, or the demo picture. Its page is not filled with the background.")
            .with_tab_tooltip(7, "Icon Grid: the items of a model in columns, with icons and labels: select, drag a rubber band, and activate them. Svision3's grid tab.")
            .with_tab_tooltip(8, "File browser: the folders and files of your home folder, with back, forward, up and home, and a path you can type. Activate a folder to open it; activating a file logs its path. Svision3's file browser, without the dialog parts yet.")
            .with_tab_tooltip(9, "Directory browser: folders only, as svision3's directory chooser. Choose reports the folder shown; Cancel reports nothing.")
            .with_tab_tooltip(10, "Views: placeholders for views not built in svision4 yet: scroll area, splitter, HTML view, text editor, dock area and charts.")
            .with_tab_tooltip(11, "Layout: placeholders for layouts and window parts not built yet: grid and form layouts, menus, toolbars, status bar, dialogs and the system tray.")
            .trailing(CheckboxColumn::new(vec![
                Checkbox::new("Layout debug").on_change(move |state, _ctx| {
                    let on = matches!(state, CheckState::Checked);
                    debug_ui.set_layout_debug(on);
                    eprintln!("[demo] layout debug: {on}");
                }),
                // As svision3's.
                Checkbox::new("Show widget inspector").on_change(move |state, _ctx| {
                    let on = matches!(state, CheckState::Checked);
                    inspector_ui.set_inspector(on);
                    eprintln!("[demo] widget inspector: {on}");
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

    build_main_tab(ui, &tabs.handle(), &themes, &count);
    build_inputs_tab(ui, &tabs.handle());
    build_lists_tab(ui, &tabs.handle());
    build_table_tab(ui, &tabs.handle());
    build_tree_tab(ui, &tabs.handle());
    build_tab_styles_tab(ui, &tabs.handle());
    build_image_tab(ui, &tabs.handle());
    build_icon_grid_tab(ui, &tabs.handle());
    build_file_browser_tab(ui, &tabs.handle());
    build_directory_browser_tab(ui, &tabs.handle());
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

    // As svision3's: below the tabs (its Toast: svision4 has none yet).
    let bottom = ui.add_child(&root, Row::new().spacing(8.0).align(Align::Center));
    ui.add_child(&bottom, Button::new("About").action(about.clone()));
    ui.add_child(&bottom, Spacer::horizontal_stretch());
    let exporting = themes.clone();
    ui.add_child(
        &bottom,
        Button::new("Export JSON").on_click(move |ctx| {
            let themes = exporting.clone();
            // After the click: the button is out of the tree while it runs.
            ctx.ui().defer(move |ui| {
                let path = Path::new(EXPORT_PATH);
                match write_json(ui, &themes, path) {
                    Ok(()) => eprintln!("[demo] exported the window to {}", path.display()),
                    Err(error) => eprintln!("[demo] cannot write {}: {error}", path.display()),
                }
            });
        }),
    );
    ui.add_child(
        &bottom,
        Button::new("&Quit").on_click(|ctx| ctx.ui().request_close()),
    );

    ui.add_child(&root, status_bar);
    themes
}

/// The theme the demo shows, and the controls choosing it (the toolbar's
/// and the main tab's), kept showing the same.
struct ThemeControls {
    ui: Ui,
    style: Cell<Style>,
    dark: Cell<bool>,
    font_size: Cell<f32>,
    // Plain handles: editing the control busy calling back (out of the
    // tree while it does) does nothing, where a typed handle would panic.
    combos: RefCell<Vec<WidgetHandle>>,
    light_boxes: RefCell<Vec<WidgetHandle>>,
    schemes: RefCell<Vec<WidgetHandle>>,
}

impl ThemeControls {
    /// Starts from the desktop's look; what it does not name is Material,
    /// light, and the themes' own text size.
    fn new(ui: &Ui, desktop: &DesktopLook) -> Rc<Self> {
        Rc::new(Self {
            ui: ui.clone(),
            style: Cell::new(desktop.style_or(Style::Material)),
            dark: Cell::new(desktop.dark.unwrap_or(false)),
            font_size: Cell::new(desktop.font_size()),
            combos: RefCell::default(),
            light_boxes: RefCell::default(),
            schemes: RefCell::default(),
        })
    }

    fn style_index(&self) -> usize {
        Style::ALL
            .iter()
            .position(|style| *style == self.style.get())
            .unwrap_or(0)
    }

    fn set_style(&self, style: Style) {
        if self.style.replace(style) != style {
            self.apply();
        }
    }

    fn set_dark(&self, dark: bool) {
        if self.dark.replace(dark) != dark {
            self.apply();
        }
    }

    /// Sets the theme, and shows it on every control (the one changed
    /// shows it already).
    fn apply(&self) {
        let dark = self.dark.get();
        self.ui
            .set_theme(self.style.get().theme_sized(dark, self.font_size.get()));
        let index = self.style_index();
        for combo in self.combos.borrow().iter() {
            combo.edit(|combo: &mut ComboBox| combo.set_selected(Some(index)));
        }
        let light = if dark {
            CheckState::Unchecked
        } else {
            CheckState::Checked
        };
        for checkbox in self.light_boxes.borrow().iter() {
            checkbox.edit(|checkbox: &mut Checkbox| checkbox.set_state(light));
        }
        let scheme = if dark { "dark" } else { "light" };
        for group in self.schemes.borrow().iter() {
            group.edit(|group: &mut RadioButtonGroup| group.select(scheme, &self.ui));
        }
    }

    /// A combo box of all the styles, choosing the theme's.
    fn add_combo(self: &Rc<Self>, ui: &Ui, parent: &WidgetHandle) {
        let names: Vec<&str> = Style::ALL.iter().map(|style| style.name()).collect();
        let themes = self.clone();
        let combo =
            ComboBox::new(names)
                .selected(self.style_index())
                .on_change(move |index, _ctx| {
                    if let Some(style) = Style::ALL.get(index).copied() {
                        themes.set_style(style);
                    }
                });
        let combo = ui.add_child(parent, combo);
        self.combos.borrow_mut().push(combo);
    }
}

/// The menu bar: File, with Open, a separator and Exit; Help, with About.
/// Open and About log to the console; Exit quits.
fn build_menu_bar(ui: &Ui, parent: &WidgetHandle, about: &Action) {
    // A nested submenu, to test them: Recent, with a submenu in it.
    let archive = PopupMenu::new().action(
        Action::new("&Archive", "demo.file.recent.archive").on_trigger(|_| {
            eprintln!("[demo] File > Recent > More > Archive");
        }),
    );
    let more = PopupMenu::new()
        .action(
            Action::new("&Notes", "demo.file.recent.notes").on_trigger(|_| {
                eprintln!("[demo] File > Recent > Notes");
            }),
        )
        .separator()
        .submenu("&More", archive);
    let recent = PopupMenu::new()
        .action(
            Action::new("&Report", "demo.file.recent.report").on_trigger(|_| {
                eprintln!("[demo] File > Recent > Report");
            }),
        )
        .submenu("&More", more);
    let file = PopupMenu::new()
        .action(
            Action::new("&Open", "demo.file.open")
                .icon(icons::actions::DOCUMENT_OPEN)
                .on_trigger(|_| {
                    eprintln!("[demo] File > Open");
                }),
        )
        .submenu("&Recent", recent)
        .separator()
        .action(
            Action::new("E&xit", "demo.file.exit")
                .icon(icons::actions::APPLICATION_EXIT)
                .on_trigger(|ctx| ctx.ui.request_close()),
        );
    let help = PopupMenu::new().action(about.clone());
    ui.add_child(
        parent,
        MenuBar::new().menu("&File", file).menu("&Help", help),
    );
}

/// Help > About: an information box.
fn show_about(ui: &Ui) {
    MessageBox::new(
        "About svision4",
        "svision4 - legacy demo port.\n\nA message box, as svision3's.",
    )
    .icon(MessageIcon::Information)
    .on_result(|_, result| eprintln!("[demo] About: {result:?}"))
    .show(ui);
}

/// The toolbar, as the legacy demo's: OK, Exit, Disabled and Increase
/// count, then the theme at the right end.
fn build_toolbar(ui: &Ui, parent: &WidgetHandle, themes: &Rc<ThemeControls>, count: &Action) {
    let bar = ui.add_child(parent, ToolBar::new());
    // "dialog-ok" is not in the constants: any icon name works.
    let ok = Action::new("OK", "demo.ok")
        .tooltip("Trigger the OK action")
        .icon("dialog-ok");
    let exit = Action::new("Exit", "demo.exit")
        .tooltip("Close the application")
        .icon(icons::actions::APPLICATION_EXIT)
        .on_trigger(|ctx| ctx.ui.request_close());
    let disabled = Action::new("Disabled", "demo.disabled")
        .tooltip("This action is disabled")
        .enabled(false);
    ui.add_child(&bar, ToolButton::new(ok));
    ui.add_child(&bar, ToolButton::new(exit));
    ui.add_child(&bar, ToolSeparator::new());
    ui.add_child(&bar, ToolButton::new(disabled));
    ui.add_child(&bar, ToolButton::new(count.clone()));
    // The theme's controls go to the right end.
    ui.add_child(&bar, Spacer::horizontal_stretch());
    ui.add_child(&bar, ToolSeparator::new());

    let on_light = themes.clone();
    let light = Checkbox::new("Light theme")
        .selected(!themes.dark.get())
        .on_change(move |state, _ctx| on_light.set_dark(state != CheckState::Checked));
    let light = ui.add_child(&bar, light);
    themes.light_boxes.borrow_mut().push(light);
    themes.add_combo(ui, &bar);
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

/// Asks for a file with the file dialog and logs the one chosen.
fn open_file(ui: &Ui, title: &'static str) {
    FileDialog::new(title)
        .filter("All files", Vec::<String>::new())
        .on_choose(move |_, path| {
            eprintln!("[demo] {title}: {}", path.display());
        })
        .show(ui);
}

fn build_main_tab(ui: &Ui, tabs: &WidgetHandle, themes: &Rc<ThemeControls>, increase: &Action) {
    let tab = ui.add_child(tabs, Column::new().spacing(10.0).padding(16.0));

    ui.add_child(
        &tab,
        Label::new("Hello שלום مرحبا  世界 — code 你好 नमस्ते ☆ ✓ ∑ ∞ ★"),
    );
    placeholder(ui, &tab, "RichLabel (markdown/rich text)");

    ui.add_child(
        &tab,
        Checkbox::new("Enable &notifications")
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

    themes.add_combo(ui, &tab);

    let on_scheme = themes.clone();
    let scheme = ui.add_child(
        &tab,
        RadioButtonGroup::new().on_change(move |id| on_scheme.set_dark(id == "dark")),
    );
    ui.add_child(
        &scheme,
        RadioButton::new("&Light")
            .id("light")
            .selected(!themes.dark.get()),
    );
    ui.add_child(
        &scheme,
        RadioButton::new("&Dark")
            .id("dark")
            .selected(themes.dark.get()),
    );
    themes.schemes.borrow_mut().push(scheme);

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

    let buttons = ui.add_child(&tab, Row::new().spacing(8.0).align(Align::Center));
    let count = Rc::new(Cell::new(0));
    ui.add_child(
        &buttons,
        Button::new("Auto &repeat")
            .auto_repeat(true)
            .auto_repeat_delay(1.0)
            .auto_repeat_interval(0.2)
            .action(increase.clone()),
    );

    // Open File and Open Document ask for a file with the file dialog; the
    // document one is the native dialog's place, for now the same dialog.
    let open_menu = PopupMenu::new()
        .action(
            Action::new("Open File", "demo.open.file")
                .icon(icons::actions::DOCUMENT_OPEN)
                .on_trigger(|ctx| open_file(ctx.ui, "Open File")),
        )
        .action(
            Action::new("Open Document (native)", "demo.open.document")
                .icon("document-open-folder")
                .on_trigger(|ctx| open_file(ctx.ui, "Open Document")),
        )
        .action(
            Action::new("Open Image", "demo.open.image")
                .icon("image-x-generic")
                .on_trigger(|_| {
                    eprintln!("[demo] Open Image");
                }),
        )
        .separator()
        .action(
            Action::new("&Yes/No/Cancel...", "demo.open.question").on_trigger(|ctx| {
                MessageBox::new("Save changes?", "Save the changes before closing?")
                    .icon(MessageIcon::Question)
                    .buttons(MessageButtons::YesNoCancel)
                    .on_result(|_, result| {
                        eprintln!("[demo] Yes/No/Cancel: {result:?}");
                    })
                    .show(ctx.ui);
            }),
        );
    ui.add_child(
        &buttons,
        Button::new("Open")
            .icon(icons::actions::DOCUMENT_OPEN)
            .menu(open_menu),
    );

    let toggled = Rc::new(Cell::new(false));
    ui.add_child(
        &buttons,
        Button::new("Toggle me").toggle(true).on_click(move |_ctx| {
            toggled.set(!toggled.get());
            eprintln!("[demo] Button toggled: {}", toggled.get());
        }),
    );

    let count_label = ui
        .add_child(&buttons, Label::new("Count: 0"))
        .cast::<Label>()
        .expect("label");
    // The toolbar's Increase count: the same action.
    let c = count.clone();
    let l = count_label.clone();
    increase.connect(move |_| {
        let v = c.get() + 1;
        c.set(v);
        l.edit(|label: &mut Label| label.set_text(format!("Count: {v}")));
    });

    let sliders = ui.add_child(&tab, Row::new().spacing(12.0).padding(0.0).margin(0.0));
    let horizontal = ui.add_child(
        &sliders,
        Column::new().spacing(6.0).padding(0.0).margin(0.0),
    );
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

    let username_row = ui.add_child(
        &tab,
        Row::new()
            .spacing(8.0)
            .padding(0.0)
            .margin(0.0)
            .align(Align::Center),
    );
    let username_label = ui.add_child(&username_row, Label::new("&Username"));
    // The callback runs later, so it owns a handle to the UI rather than a borrow.
    let greeting_ui = ui.clone();
    let username = add_input(
        ui,
        &username_row,
        Input::new()
            .placeholder("Enter username")
            .on_submit(move |input, _ctx| {
                eprintln!("[demo] username: {}", input.text());
                MessageBox::new("Your name", format!("Hello {}", input.text()))
                    .icon(MessageIcon::Information)
                    .on_result(|_, result| eprintln!("[demo] About: {result:?}"))
                    .show(&greeting_ui);
            }),
    );
    add_input(
        ui,
        &tab,
        Input::new()
            .placeholder("This text cannot be changed")
            .caps_lock_icon(false)
            .readonly(true),
    );
    add_input(
        ui,
        &tab,
        Input::new()
            .placeholder("This text is disabled")
            .enabled(false),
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
    let filter = add_input(ui, &tab, Input::new().placeholder("Filter songs..."));
    filter.set_tooltip("Type to filter the song list");
    let search = filter.cast::<Input>().expect("input");
    let list = ui
        .add_child(
            &tab,
            ListView::new(songs::SONGS.iter().copied())
                .alternating(true)
                .multi_select(true)
                .min_width(260.0)
                .on_selection_changed(|index| {
                    if let Some(index) = index {
                        eprintln!("[demo] Songs selected: row {index}");
                    }
                }),
        )
        .cast::<ListView>()
        .expect("list");
    let list_for_input = list.clone();
    search.edit(|inp: &mut Input| {
        inp.set_on_change(move |input, _ctx| {
            list_for_input.edit(|lv: &mut ListView| lv.set_filter(input.text()));
        });
    });
}

/// svision3's declarative demo's Table tab: the songs with their album, year
/// and duration. A header click sorts (by value for numbers); Enter, or a
/// double activation, reports the row.
fn build_table_tab(ui: &Ui, tabs: &WidgetHandle) {
    let tab = ui.add_child(tabs, Column::new().spacing(10.0).padding(16.0));
    let model = Rc::new(StandardTableModel::new(
        ["Song", "Album", "Year", "Duration"],
        songs::ALBUM_SONGS.iter().copied(),
    ));
    ui.add_child(
        &tab,
        TableView::new(model)
            .alternating(true)
            .multi_select(true)
            .on_activate(|row| eprintln!("[demo] Table activated: row {row}"))
            .on_sort(|column, order| eprintln!("[demo] Table sorted: column {column}, {order:?}")),
    );
}

/// svision3's declarative demo's Tree tab: the folders and files of svision3's
/// tree model, with Documents and its Projects open. Enter reports the node.
fn build_tree_tab(ui: &Ui, tabs: &WidgetHandle) {
    let tab = ui.add_child(tabs, Column::new().spacing(10.0).padding(16.0));
    let model = Rc::new(StandardTreeModel::new());
    let documents = model.add_root("Documents");
    model.add_child(documents, "resume.pdf");
    model.add_child(documents, "cover_letter.pdf");
    let projects = model.add_child(documents, "Projects").expect("folder");
    for name in ["svision", "toolkit", "web"] {
        model.add_child(projects, name);
    }
    let music = model.add_root("Music");
    let beatles = model.add_child(music, "Beatles").expect("folder");
    for album in ["Abbey Road", "Revolver", "Sgt. Pepper's"] {
        model.add_child(beatles, album);
    }
    model.add_child(music, "Pink Floyd");
    model.add_child(music, "Queen");
    let pictures = model.add_root("Pictures");
    let y2024 = model.add_child(pictures, "2024").expect("folder");
    model.add_child(y2024, "vacation.jpg");
    model.add_child(y2024, "family.png");
    for number in 1..=19 {
        model.add_child(y2024, format!("cats {number}.png"));
    }
    model.add_child(pictures, "2025");
    let downloads = model.add_root("Downloads");
    model.add_child(downloads, "archive.tar.gz");
    model.add_child(downloads, "installer.dmg");

    let names = model.clone();
    ui.add_child(
        &tab,
        TreeView::new(model)
            .alternating(true)
            .expanded(documents)
            .expanded(projects)
            .on_activate(move |node| {
                eprintln!("[demo] Tree activated: {}", names.text(node));
            }),
    );
}

/// The file browser: the home folder, as svision3's browser starts in it.
fn build_file_browser_tab(ui: &Ui, tabs: &WidgetHandle) {
    let tab = ui.add_child(tabs, Column::new().spacing(10.0).padding(16.0));
    ui.add_child(
        &tab,
        Label::new("FileBrowser: back, forward, up and home; activate a folder to open it").muted(),
    );
    FileBrowser::new(home_dir())
        .on_file_activated(|path| {
            eprintln!("[demo] File activated: {}", path.display());
        })
        .add(ui, &tab);
}

/// The directory chooser: folders only, with Choose and Cancel as svision3's.
fn build_directory_browser_tab(ui: &Ui, tabs: &WidgetHandle) {
    let tab = ui.add_child(tabs, Column::new().spacing(10.0).padding(16.0));
    ui.add_child(
        &tab,
        Label::new("DirectoryBrowser: folders only. Choose takes the folder shown.").muted(),
    );
    let browser = FileBrowser::new(home_dir())
        .directories_only(true)
        .add(ui, &tab);
    let result = ui.add_child(&tab, Label::new("Nothing chosen yet").muted());
    let row = ui.add_child(&tab, Row::new().spacing(8.0).align(Align::Center));
    ui.add_child(&row, Spacer::horizontal_stretch());
    let chosen_browser = browser.clone();
    let chosen_result = result.clone();
    ui.add_child(
        &row,
        Button::new("Choose").on_click(move |_| {
            let chosen = chosen_browser.path();
            eprintln!("[demo] Directory chosen: {}", chosen.display());
            chosen_result.edit(|label: &mut Label| {
                label.set_text(format!("Chosen: {}", chosen.display()));
            });
        }),
    );
    ui.add_child(
        &row,
        Button::new("Cancel").on_click(move |_| {
            result.edit(|label: &mut Label| label.set_text("Cancelled"));
        }),
    );
}

/// The grid's own tab, as svision3's.
fn build_icon_grid_tab(ui: &Ui, tabs: &WidgetHandle) {
    let tab = ui.add_child(tabs, Column::new().spacing(10.0).padding(16.0));
    build_icon_grid(ui, &tab);
}

/// svision3's icon grid tab: the same items, the icon size, and Scale Icons.
fn build_icon_grid(ui: &Ui, parent: &WidgetHandle) {
    const ITEMS: [(&str, &str); 21] = [
        ("Folder", "inode-directory"),
        ("Document", "text-x-generic"),
        ("Image", "image-x-generic"),
        ("Audio", "audio-x-generic"),
        ("Video", "video-x-generic"),
        ("Archive", "application-x-archive"),
        ("Executable", "application-x-executable"),
        ("Computer", "computer"),
        ("Harddisk", "drive-harddisk"),
        ("Removable", "drive-removable-media"),
        ("Keyboard", "input-keyboard"),
        ("Mouse", "input-mouse"),
        ("Game", "input-gaming"),
        ("Calculator", "accessories-calculator"),
        ("Editor", "accessories-text-editor"),
        ("Terminal", "utilities-terminal"),
        ("Browser", "internet-web-browser"),
        ("System", "preferences-system"),
        ("Error", "dialog-error"),
        ("Warning", "dialog-warning"),
        ("Info", "dialog-information"),
    ];
    let names: Vec<&str> = ITEMS.iter().map(|(text, _)| *text).collect();
    let model =
        Rc::new(StandardItemModel::new(ITEMS.iter().map(|(text, icon)| {
            Item::new(*text).icon(*icon).tooltip(*text)
        })));

    // The controls come before the grid, and act on it: they find it here,
    // once it is made.
    let grid_slot: Rc<RefCell<Option<WidgetHandle>>> = Rc::new(RefCell::new(None));
    let controls = ui.add_child(parent, Row::new().spacing(10.0));
    ui.add_child(&controls, Label::new("Icon Size:"));
    let size_label = ui
        .add_child(&controls, Label::new("48px"))
        .cast::<Label>()
        .expect("label");
    let slot = grid_slot.clone();
    ui.add_child(
        &controls,
        Slider::horizontal()
            .range(16.0, 256.0)
            .value(48.0)
            .on_change(move |value, _ctx| {
                let size = value.round() as u16;
                size_label.edit(|label: &mut Label| label.set_text(format!("{size}px")));
                if let Some(grid) = slot.borrow().as_ref() {
                    let grid = grid.cast::<IconGrid>().expect("an icon grid");
                    grid.edit(|grid: &mut IconGrid| grid.set_icon_size(size));
                }
            }),
    );
    let slot = grid_slot.clone();
    ui.add_child(
        &controls,
        Checkbox::new("Scale Icons").on_change(move |state, _ctx| {
            if let Some(grid) = slot.borrow().as_ref() {
                let grid = grid.cast::<IconGrid>().expect("an icon grid");
                grid.edit(|grid: &mut IconGrid| grid.set_scale_icons(state == CheckState::Checked));
            }
        }),
    );

    let grid = ui.add_child(
        parent,
        IconGrid::new(model)
            .on_selection_changed(|indices| {
                if indices.is_empty() {
                    eprintln!("[demo] Icon Grid selection cleared");
                } else {
                    eprintln!("[demo] Icon Grid selected: {} item(s)", indices.len());
                }
            })
            .on_item_activated(move |index| {
                eprintln!("[demo] Icon Grid activated: {}", names[index]);
            }),
    );
    *grid_slot.borrow_mut() = Some(grid);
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
            .with_size_policy(SizePolicy2D::new(
                SizePolicy::Expanding,
                SizePolicy::Expanding,
            )),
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
    let bar = ui.add_child(
        &tab,
        Row::new().spacing(8.0).padding(8.0).align(Align::Center),
    );
    let view = ui.add_child(&tab, ImageView::new());
    ui.add_child(
        &bar,
        Button::new("Open Image...")
            .icon("image-x-generic")
            .on_click({
                let ui = ui.clone();
                let view = view.clone();
                move |_| open_image(&ui, &view)
            }),
    );

    let path = std::env::args_os()
        .nth(1)
        .filter(|arg| arg != EXPORT_FLAG)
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

/// Asks for an image file, offering the formats the app's codecs can read,
/// and shows the chosen one in `view`.
fn open_image(ui: &Ui, view: &WidgetHandle) {
    let extensions = ui.image_codecs().decodable_extensions();
    let codecs = ui.clone();
    let view = view.clone();
    FileDialog::new("Open Image")
        .filter("Images", extensions)
        .filter("All files", Vec::<String>::new())
        .on_choose(move |_, path| match codecs.image_codecs().load(path) {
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
        })
        .show(ui);
}

fn build_views_tab(ui: &Ui, tabs: &WidgetHandle) {
    let tab = ui.add_child(tabs, Column::new().spacing(10.0).padding(16.0));

    placeholder(ui, &tab, "Splitter");
    placeholder(ui, &tab, "HtmlView");
    placeholder(ui, &tab, "TextEdit / Markdown preview");
    placeholder(ui, &tab, "DockArea");
    placeholder(ui, &tab, "Charts");
}

fn build_layout_tab(ui: &Ui, tabs: &WidgetHandle) {
    let tab = ui.add_child(tabs, Column::new().spacing(10.0).padding(16.0));

    placeholder(ui, &tab, "GridLayout");
    placeholder(ui, &tab, "FormLayout");
    placeholder(ui, &tab, "WindowTitleBar / CSD");
    placeholder(ui, &tab, "Dialogs (file/message/directory)");
    placeholder(ui, &tab, "System tray / notifications");

    ui.add_child(&tab, Label::new("Note: this tab recreates the legacy demo structure; missing widgets are shown as orange placeholders.").muted());
}
