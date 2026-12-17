# svision4 – Task List

Legend: [x] done [ ] pending

Rust rewrite / next iteration of the svision toolkit (see `../svision3` for the C++ reference).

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
13. [ ] Undo/redo framework.
14. [ ] Command/action abstraction (menus/toolbars/shortcuts).
15. [ ] Declarative UI / builder ergonomics parity.
16. [ ] Accessibility.
17. [ ] Drag and drop.
18. [ ] Multi-window support.
19. [ ] Image loading / image abstraction.
20. [ ] Text shaping/BiDi support.
21. [ ] Export to JSON
22. [ ] Previrew JSON
23. [ ] Debug UI using JSON data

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
14. [ ] `Slider`.
15. [ ] `SpinBox`.
16. [ ] `ImageWidget`.
17. [ ] `ToastWidget`.
18. [ ] `ScrollArea`.
19. [ ] `Splitter`.
20. [ ] `DockArea`.
21. [ ] `ToolBar`.
22. [ ] `MenuBar` / `Menu` / `ContextMenu`.
23. [ ] `StatusBar`.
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
2. [ ] Mnemonic/accelerator support.
3. [ ] Command/action binding.
4. [ ] Attached menu.
5. [ ] Flat style.
6. [ ] `on_toggle(bool)` callback.

### Checkbox

1. [ ] Mnemonic support.
2. [x] Tri-state (`CheckState` / indeterminate).
3. [x] `on_state_change` callback.

### RadioButton / RadioButtonGroup

1. [ ] Mnemonic support.
2. [ ] Group selection callback parity (index/id semantics as needed).

### Input (LineInput)

1. [ ] Text selection (mouse/keyboard).
2. [ ] Clipboard (cut/copy/paste).
3. [ ] Undo/redo.
4. [ ] Context menu.
5. [ ] Password mode + peek.
6. [ ] Validation modes/validator.
7. [ ] Leading/trailing icons (clear/caps-lock/custom).
8. [ ] BiDi/text direction support.
9. [ ] Submit callback.
10. [ ] Horizontal scroll/caret visibility management for long text.

### Label

1. [ ] Mnemonic + buddy.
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
