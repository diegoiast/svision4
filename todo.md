# svision4 – Task List

Legend: [x] done [ ] pending

Rust rewrite / next iteration of the svision toolkit (see `../svision3` for the C++ reference).

## next

2. On mouse up - on tabwidget select tab, widget select, input cursor position
3. Button - attach menu
4. Export to json
5. Preview json
6. Debug UI using JSON data
7. Menu
8. Desktop integration (fonts, default light/dark, mouse clicks?) 
9. XDG icon loading
10. Set icons on buttons, and actions

## Core Architecture

1. [x] Core UI tree (`Ui`, widget nodes, child/parent relationships).
2. [x] Widget trait (`measure`/`arrange`/`paint`/`event`, focusable, size policy).
3. [x] Geometry/types (`Point`, `Rect`, `Size`, `Insets`, alignment).
4. [x] Event system (mouse/key/focus/cursor events).
5. [x] Painter/rasterizer abstraction.
6. [x] Theme abstraction (`Theme` trait, frame/button/checkbox/radio/tab specs).
7. [x] Focus handling.
8. [x] Soft rasterizer backend (`svision-raster-soft`).
9. [x] winit integration (`svision-winit`).
10. [x] Softbuffer backend (`svision-backend-softbuffer`).
11. [x] GDI+ backend (`svision-backend-gdiplus`).
12. [ ] Clipboard.
13. [x] Undo/redo framework.
14. [ ] Command/action abstraction (menus/toolbars/shortcuts).
15. [ ] Declarative UI / builder ergonomics parity.
16. [ ] Accessibility.
17. [ ] Drag and drop.
18. [ ] Multi-window support.
19. [ ] Image loading / image abstraction.
20. [ ] Text shaping/BiDi support.
21. [ ] Export to JSON
22. [ ] Preview JSON
23. [ ] Debug UI using JSON data
24. [x] Image loader support
25. [ ] XDG icon support
26. [ ] OS support: use theme matching the OS.
27. [ ] OS support: use colors (dark, light) matching the OS.
28. [ ] OS supprot: use fonts family+size matching the OS.
29. [ ] CSD
30. [ ] Focus widget ring (? needed?)
31. [ ] i18n
32. [ ] Rich text support - label
32. [ ] Rich text support - tooltips

## intenazionalization
1. [ ] load catalog
2. [ ] create catalogs command line
2. [ ] merge catalogs command line
4. [ ] on build, merge POT with currently available translations
5. [ ] build the translations into the library
6. [ ] On loading - read LANG and use proper catalog

## Layouts

1. [x] `Row` / `HBoxLayout` (horizontal).
2. [x] `Column` / `VBoxLayout` (vertical).
3. [x] `Stack` / stacked container.
4. [x] `Spacer`.
5. [ ] `GridLayout`.
6. [ ] `FormLayout` (label + field pairs).
7. [ ] Layout API parity: insert/remove/release/clear items.
8. [ ] Layout API parity: per-item stretch/alignment model (svision3-style).
9. [ ] Margins/padding/spacing API parity with svision3 (`Margins` semantics).

## Client side decoration

1. [ ] API set CSD: follow theme, follow platform. ???
2. [ ] Themes should provide a title bar. 
3. [ ] API to add a custom leading/trailing widget after the title in the title bar.
4. [ ] API to replace the title (like chrome - uses the tab header)
5. [ ] API to fully replace the title.
6. [ ] On Wayland - emulate shadow. 

## Widgets (present)

1. [x] `Button`.
2. [x] `Checkbox`.
3. [x] `ComboBox`.
4. [x] `Input` (single-line).
5. [x] `Label`.
6. [x] `ListView`.
7. [x] `RadioButton` + `RadioButtonGroup`.
8. [x] `ScrollBar`.
9. [x] `TabBar`.
10. [x] `TabWidget`.
11. [ ] `TextEdit` (multiline).
12. [ ] `RichLabel`.
13. [x] `ProgressBar`.
14. [x] `Slider`.
15. [x] `SpinBox`.
16. [x] `ImageWidget`.
17. [ ] `ToastWidget`.
18. [ ] `ScrollArea`.
19. [ ] `Splitter`.
20. [ ] `DockArea`.
21. [x] `ToolBar`.
22. [ ] `MenuBar` / `Menu` / `ContextMenu`.
23. [x] `StatusBar`.
24. [ ] `WindowTitleBar` / CSD widgets.
25. [ ] `TableView`.
26. [ ] `TreeView`.
27. [ ] `IconGrid`.
28. [ ] `FileBrowserWidget`.
29. [ ] `HtmlView`.
30. [ ] Charts (`AreaChart`, `BarChart`, `CandlestickChart`, `Histogram`, `LineChart`, `PieChart`, `ScatterPlot`, `StackedBarChart`).

## Missing features

### Button

1. [ ] Icon support.
2. [x] Mnemonic/accelerator support.
3. [x] Command/action binding.
4. [ ] Attached menu.
5. [x] Flat style.
6. [x] `on_toggle(bool)` callback.

### Checkbox

1. [x] Mnemonic support.
2. [x] Tri-state (`CheckState` / indeterminate).
3. [x] `on_state_change` callback.

### RadioButton / RadioButtonGroup

1. [x] Mnemonic support.
2. [ ] Group selection callback parity (index/id semantics as needed).

### Input (LineInput)

1. [x] Text selection (mouse/keyboard).
2. [x] Clipboard (cut/copy/paste).
3. [x] Undo/redo.
4. [x] Context menu.
5. [x] Password mode + peek.
6. [x] Read only mode.
7. [x] Validation modes/validator.
8. [x] Leading/trailing icons (clear/caps-lock/custom).
9. [ ] BiDi/text direction support.
10. [x] Submit callback.
11. [x] Horizontal scroll/caret visibility management for long text.
12. [ ] Cursor blink

### Label

1. [x] Mnemonic + buddy.
2. [ ] Shrinkable/elide behavior parity.

### ListView

1. [ ] Item model abstraction (not string-only).
2. [ ] Multi-selection / range selection.
3. [ ] Rich item roles (icon/text/etc.).

### ComboBox

1. [ ] Dropdown scroll/viewport for long lists.
2. [ ] Proper popup/overlay behavior (not measured inline expansion only).
3. [ ] Disabled items / richer item model.

### ScrollBar

1. [ ] API/behavior parity pass (track page-click semantics, min/max helpers).

### TabBar / TabWidget

1. [x] Closable tabs.
2. [x] Movable/reorderable tabs.
3. [x] Overflow scroll + prev/next buttons.
4. [x] Tab orientation (North/South/East/West) for `TabBar`/`TabWidget` (West/East use vertical side strips with rotated vertical text).
5. [x] Leading/trailing tab-bar widgets.
6. [ ] Per-tab tooltips.
7. [ ] Collapsible/collapsed mode.
8. [ ] Focus behavior options (focus-on-click / focus-content-on-change).
9. [ ] Multi-listener current-changed signal.
10. [ ] Tab sizing/font config.

### Slider
1. [ ] Ticks support
2. [ ] Labels on the botttom 

## Theming

1. [x] Windows 95 theme.
2. [x] Windows 11 theme.
3. [x] Base theme infra (`Theme` trait + `BaseTheme` state struct embedded by concrete themes).
4. [x] Ported theme palettes/variants from svision3: Plasma, GNOME, macOS, Material (light/dark), wired into `themes::Style`.
5. [x] Delegate widget drawing to `Theme` (button/input/label/list/combobox/scrollbar/container debug); widgets no longer draw shapes/text directly.
6. [ ] Theme/palette/style separation parity with svision3 (see `docs/theme-palette-separation.md`).
7. [ ] Theme palette loading / runtime selection.
8. [ ] Theme-driven metrics parity (spacing/padding/scroll size).
9. [ ] Refine ported theme draw behavior (most widget draw methods currently use shared default implementations; per-theme overrides needed for svision3 parity).

## Platform / Backends

1. [x] Linux/winit + softbuffer path.
2. [x] Windows GDI+ backend.
3. [ ] Native dialogs (file/message).
4. [ ] IME/input method support.
5. [ ] System tray / notifications.

## Tests / Demos

1. [x] Basic interaction tests (`svision-core/tests/interaction.rs`).
2. [x] Demo app (`svision-demo`).
3. [ ] Widget/layout parity tests against svision3 behavior.
4. [ ] Screenshot/golden tests.
