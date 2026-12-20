# Menu system: submenus, a menu bar, context menus

## Goal

A complete menu system for svision4: a `MenuBar` widget with menus that
drop down from it, submenus at any depth, and context menus, all built on
the popup menus and actions that exist today. Mouse and keyboard work as
on the desktops svision4 imitates (Windows, KDE, GNOME); everything is
drawn by the theme. Right-to-left layouts are not implemented yet, but the
menu system is written so they need no rework: see §0.

Reference (svision3, inspiration and not a port):
- `../svision3/include/svision3/menubar.hpp`, `src/svision3/menubar.cpp`
- `../svision3/include/svision3/menu.hpp`, `src/svision3/menu.cpp`
- `../svision3/include/svision3/context_menu.hpp`
- `../svision3/demo/demo_declarative.cpp`: the demo's File, Edit and Help
  menus (around line 847).

## What exists

- `crates/svision-core/src/menu.rs`:
  - `PopupMenu`: a flat list of `MenuItem::Action(Action)` and
    `MenuItem::Separator`, plus `MenuKind` (`Menu` or a combo box's
    `List`), `min_width`, a first highlighted item and `on_close`;
  - `shown()` drops hidden actions and stray separators;
  - `Popup { at, serial }`: what the host is to show;
  - `MenuState`: the menu showing, with its highlight, stepping and
    mnemonic lookup;
  - `place()`: where a menu goes on the screen, for hosts that place
    menus themselves (X11).
- `Ui` (`crates/svision-core/src/ui.rs`, around lines 1340-1670):
  - it keeps one menu, `menu: Option<MenuState>`;
  - `popup_menu(menu, at, widget)`, `close_menu()`;
  - for the host: `popup()`, `menu()`, `menu_highlighted()`,
    `take_menu_dirty()`, `menu_size()`, `menu_item_rect()`,
    `paint_menu()`, `menu_event()`;
  - while a menu shows, `dispatch()` gives it the keys (`menu_key`), and
    a press elsewhere closes it;
  - triggering an item closes the menu, then triggers the action, with
    the opener widget in the `ActionCtx`.
- The winit host (`crates/svision-winit/src/lib.rs`, `sync_menu`,
  `open_menu`, `paint_menu`, `handle_menu_event`) shows one menu window:
  an `xdg_popup` with a keyboard grab on Wayland (`popup_window`, which
  already takes an anchor `Rect`), and an override-redirect window on X11
  (`x11_menu`, placed with `menu::place`). The GDI+ host shows no menus.
- Users of `popup_menu`: a button's attached menu (`button.rs`), a combo
  box's list (`combobox.rs`), a text field's context menu (`input.rs`).
- Theme: `MenuMetrics`, `draw_menu_frame`, `draw_menu_item` with
  `MenuItemSpec`, `draw_menu_separator`, `menu_font`, the `menu_*`
  colours, `MnemonicDisplay`.
- Actions (`action.rs`): shared `Action`s with title and mnemonic,
  shortcuts, enabled, visible, checkable. The Ui runs a key press's
  shortcut on the focus chain's actions, then the program's
  (`Ui::add_action`); then the program's actions' mnemonics, then
  widgets' (`Widget::mnemonic`, `activate_mnemonic`). In debug builds,
  `log_key_collision` logs every claimant of a key.
- JSON (`json.rs`): `menu_to_json` and `WidgetLoader::menu`, a list of
  actions and `{"separator": true}`.
- The demo has a `MenuBar` placeholder at the top and a
  "Menu / ContextMenu" placeholder tab.

Missing: submenus, more than one menu window at a time, placement beside
an anchor (below a title, right of an item), the menu bar, keyboard menu
navigation from the bar, and shortcuts of actions only the menu bar holds.

## Design

### 0. Ready for right to left

svision4 has no layout direction yet. Menus are the first code that
needs one, so add the least of it now, and write every menu in its
terms; the rest of the toolkit picks it up later.

- `geometry.rs`, beside `Rect`:

  ```rust
  #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
  pub enum LayoutDirection {
      #[default]
      LeftToRight,
      RightToLeft,
  }
  ```

  with `is_rtl()`, and `Rect::mirrored(self, within: Rect) -> Rect` (the
  rect reflected about `within`'s vertical centre line).
- `Ui::layout_direction()` and `set_layout_direction()`, left to right by
  default, marking the window dirty and closing any open menu. Nothing
  sets it yet but tests (and later the locale).
- Logical words, not left and right, in every new menu API:
  - a menu opens `Below` its anchor, start edges lined up, or `After` it
    (a submenu: right of its row in LTR, left in RTL);
  - a menu bar steps to its `Next` or `Previous` menu;
  - a menu's columns are, from its start edge: check mark, label,
    shortcut, submenu arrow.
- One way to lay out: compute every rect left to right, as today, then
  mirror once with `Rect::mirrored` when the direction is RTL:
  `menu_layout`'s rows, the menu bar's title rects, the anchors given to
  `open_menu`. Hit testing and painting use the mirrored rects, so they
  agree with no further code. Never write `x + width` to mean "next to"
  outside that one place.
- Keys map through the direction: a helper
  `LayoutDirection::forward_key()` (Right in LTR, Left in RTL) and
  `back_key()`. The key tables below say forward and back.
- Themes get the direction in `MenuItemSpec` and `MenuBarItemSpec`
  (`direction: LayoutDirection`): the submenu arrow points forward, the
  label aligns to the start, the shortcut to the end (or to the start of
  its column, for `shortcuts_left_aligned`). Default drawing code must
  honour it; concrete themes only through the shared helpers
  (`draw_menu_item_text`).
- Placement mirrors too: `place_beside` takes the direction; `After`
  prefers the forward side and flips to the back side at the screen's
  edge; `Below` lines up the start edges and flips likewise. On Wayland,
  the anchor and gravity mirror (bottom-right for `Below` in RTL,
  top-left for `After`).
- Out of scope: bidirectional text (shaping and reordering a label mixing
  scripts). Labels are drawn as the text engine draws them today.
- Every test of §Tests that involves sides, keys or placement runs in
  both directions (a helper looping over `LayoutDirection`), so RTL
  stays working while nothing else uses it.

### 1. Submenus in `PopupMenu`

Add a third kind of item:

```rust
pub enum MenuItem {
    Action(Action),
    Separator,
    /// A menu inside the menu: its title (with `&` for the mnemonic) and
    /// its items. Opens beside its row.
    Submenu(Submenu),
}

#[derive(Clone, Debug)]
pub struct Submenu {
    title: String,
    menu: PopupMenu,
}
```

- Builders: `PopupMenu::submenu(title, menu)` and `add_submenu`, next to
  `action` and `separator`.
- `Submenu::label()`, `mnemonic()`, `mnemonic_index()` use
  `parse_mnemonic`, as `Action` does.
- `shown()` applies itself to submenus, and drops a submenu left empty,
  before it drops the separators that leaves stray.
- An item is enabled (`is_enabled`) when it is an enabled action, or a
  submenu with an enabled item at any depth. A disabled submenu is
  greyed out and does not open.
- `MenuState::mnemonic` and stepping treat submenus as items.

No new "menu" type: `PopupMenu` stays what a menu is, in a bar, a
submenu, a button or a context menu. Renaming it is out of scope.

### 2. Placement beside an anchor

A menu opens beside a rectangle, not only at a point:

```rust
/// Which side of its anchor a menu opens on; it flips to the other side
/// where the screen ends. Logical: see §0.
pub enum PopupSide {
    /// Below, start edges lined up: a menu bar's title, a button.
    Below,
    /// After it (right in LTR, left in RTL), top edges lined up: a
    /// submenu's row.
    After,
}

pub struct Placement {
    /// In the coordinates of the window the menu opens from: the main
    /// window, or the parent menu's window for a submenu.
    pub anchor: Rect,
    pub side: PopupSide,
}
```

- `Placement::at(point)` is a 1x1 anchor below the point: today's
  context menu behaviour.
- `Popup` gains `anchor: Rect`, `side: PopupSide`, `direction:
  LayoutDirection` and `level: usize`
  (0 for the root menu, 1 for its submenu, and so on). `at` stays, as
  the anchor's top left, so existing code keeps working.
- `menu::place(at, size, screen)` becomes a wrapper of a new
  `place_beside(anchor, side, direction, size, screen)`, used by X11.
- Wayland: `popup_window` already takes an anchor; it gains the side
  (in LTR, anchor and gravity bottom-left for `Below`, top-right for
  `After`; mirrored in RTL; flips allowed), and the parent window becomes the parent menu's
  window for a submenu.
- A submenu lines its first item up with its row: its anchor is the row
  moved up by the menu's top padding (`MenuMetrics::padding.height + 1`,
  as `menu_layout` lays rows out).

### 3. A stack of menus in the `Ui`

`menu: Option<MenuState>` becomes `menus: Vec<MenuState>`: the root menu
first, each open submenu after its parent.

- `MenuState` gains `level` and `opened_from: Option<usize>`: the row of
  the parent menu that opened it.
- New entry point:

  ```rust
  pub fn open_menu(&self, menu: PopupMenu, placement: Placement, widget: Option<WidgetHandle>)
  ```

  It replaces the whole stack, as `popup_menu` replaces the menu today.
  `popup_menu(menu, at, widget)` stays as
  `open_menu(menu, Placement::at(at), widget)`.
- Opening a submenu (internal, `open_submenu(level, row)`) closes the
  levels above `level` and pushes the new one, with the anchor taken from
  `menu_item_rect(level, row)`.
- Closing:
  - `close_menu()` closes all levels (as today); `on_close` runs for each,
    deepest first, with the Ui free (it is `MenuState`'s `Drop` now:
    keep it so, and drop them outside the borrow);
  - `close_menus_above(level)` closes the submenus of `level`.
- Host API, per level:
  - `popups() -> Vec<Popup>`: what to show, root first;
  - `menu_size_at(level)`, `menu_item_rect_at(level, row)`,
    `paint_menu_at(level, rasterizer)`, `menu_event_at(level, event)`,
    `menu_highlighted_at(level)`;
  - `take_menu_dirty()` stays one flag: the host repaints every menu
    window it shows (they are small).
  - The existing level-less functions stay as the root's (`popup()` is
    `popups().first()`, `menu_size()` is `menu_size_at(0)`, and so on),
    so the existing tests and the combo box keep working. In particular
    `crates/svision-core/tests/interaction.rs` must not need edits: do not
    edit it without asking the user.

#### Pointer

- `menu_event_at(level, CursorMoved)` highlights the row under the
  pointer in that level. When the highlight moves to another row of a
  level that has a submenu open:
  - over the row of the open submenu: nothing changes;
  - over a submenu row: start the submenu timer;
  - over anything else: start the timer to close the open submenu.
- The submenu timer uses `Ui::start_timer` (`ui.rs`, around line 1086),
  with `SUBMENU_DELAY` (0.25 s). Add the `// FIXME: timeouts should derive
  from platform` note, as other delays have it. When it fires, it opens
  the highlighted row's submenu or closes the open one, whichever the
  row asks for.
- `MouseUp` on a submenu row opens it at once (no trigger). On an action,
  it closes the whole stack, then triggers the action (as
  `activate_menu_item` does).
- `CursorLeft` of a level clears its highlight, unless its submenu is
  open: then the submenu's row stays highlighted, so the path to the open
  menu shows.
- No "safe triangle" (keeping a submenu open while the pointer crosses
  other rows diagonally) in the first pass; the delay covers most of it.

#### Keys

Keys go to the deepest open menu (`menu_key` gets the level). Forward
and back are the arrows of §0: Right and Left in LTR, the other way in
RTL.

| Key | Does |
|---|---|
| Up, Down, Home, End, PageUp, PageDown | As today, in that level |
| Forward, Enter, Space | On a submenu row: open it, its first enabled item highlighted |
| Enter, Space | On an action: close all, trigger it |
| Back, Escape | In a submenu: close that level only, its row stays highlighted |
| Escape | In the root menu: close it (see the menu bar for what follows) |
| A letter | The row it is the mnemonic of: open a submenu, trigger an action |
| Back in the root, Forward on a row that is not a submenu | Step out sideways, see below |

Stepping sideways is how a menu bar moves to its next menu. A
`PopupMenu` gains

```rust
/// Back in the menu (not in a submenu) or forward on an item that opens
/// nothing: the opener moves to its previous or next menu. Called with
/// the Ui free.
pub fn on_step(self, callback: impl Fn(&Ui, Step) + 'static) -> Self

pub enum Step { Previous, Next }
```

Without `on_step`, the keys do nothing there, as today. Call it after the
Ui's borrow is released (as `activate_menu_item` releases it before
triggering the action), since the callback opens another menu.

#### Presses outside

Today a press anywhere in the main window closes the menu, and does
nothing more. The menu bar needs a press on another title to open that
title's menu at once, and a press on the open title to close it, without
reopening it. So a `PopupMenu` gains

```rust
/// Presses inside `rect` (main window coordinates) close the menu and
/// then reach the widget under them, as if no menu showed.
pub fn press_through(self, rect: Rect) -> Self
```

The menu bar sets it to its own bounds. The bar then knows, from its own
state, whether the title pressed was the one open (close only) or another
(open it).

### 4. The host: one window per level

`svision-winit` keeps `menus: Vec<MenuWindow<B>>` instead of one.

- `sync_menu` compares `ui.popups()` with the windows shown, level by
  level, by serial: it closes the windows from the first level that
  differs, then opens the missing ones, each the child of the window
  below it (the main window for level 0).
- X11: a submenu's anchor is in its parent menu's coordinates; the host
  converts it to screen coordinates with the position it placed the
  parent at, and places it with `place_beside`.
- Wayland: each level is an `xdg_popup` whose parent is the level
  below. The compositor dismisses the whole chain on a click outside;
  `CloseRequested` on any level calls `ui.close_menu()`.
- `handle_menu_event` finds the level by window id and calls
  `menu_event_at(level, …)`; keys still go through `handle_key`, to
  `dispatch`.
- The GDI+ host does not show menus today; leave it so (out of scope).

### 5. Drawing submenus

- `MenuItemSpec` gains `submenu: bool`. A submenu row has no shortcut;
  the theme draws an arrow pointing forward (right in LTR, left in RTL) at
the row's end.
- `draw_menu_item`'s default draws it through a new
  `Theme::draw_menu_submenu_arrow(rasterizer, rect, color, direction)`, a chevron
  as `draw_menu_indicator` draws the down arrow. Themes override it
  where their platform's arrow differs (Windows 95: a solid triangle).
- `menu_layout` reserves the arrow's width (a new
  `MenuMetrics::submenu_arrow_width`) when any row is a submenu.
- A row whose submenu is open is drawn highlighted.

### 6. The `MenuBar` widget

New file `crates/svision-core/src/widgets/menubar.rs`:

```rust
let bar = MenuBar::new()
    .menu("&File", PopupMenu::new()
        .action(new)
        .action(open)
        .separator()
        .submenu("Recent &Files", recent)
        .separator()
        .action(quit))
    .menu("&Edit", edit_menu)
    .menu("&Help", help_menu);
```

- State: `menus: Vec<(String title, PopupMenu)>`, `hovered`, `open:
  Option<usize>`, `keyboard: bool` (navigating by keys), and the title
  rects from the last arrange.
- API: `menu(title, menu)`, `add_menu`, `insert_menu(index, …)`,
  `remove_menu(index)`, `set_menu(index, menu)` (for menus that change,
  such as recent files), `menu_count()`, `menu_at(index)`,
  `find_menu(title)`, `open(index)`. A title whose menu shows nothing
  (`shown()` is empty) is not drawn and is skipped by the keys, as in
  svision3.
- Measure and arrange: titles in a row from the start edge (mirrored in
  RTL, §0), each `label width + 2 *
  item_padding.width`. Its height comes from a new `Theme::menubar_metrics()`
  returning `MenuBarMetrics { padding, item_padding, item_margin,
  item_radius }`. It is fixed height, horizontal stretch.
- Paint: `Theme::draw_menubar(rasterizer, rect)` (background, a bottom
  line where the platform has one) and
  `Theme::draw_menubar_item(rasterizer, rect, &MenuBarItemSpec { label,
  mnemonic, enabled, hovered, open, font })`. Defaults in `theme.rs`
  derive from the menu colours. Every theme should look right: check
  each in a render, and override where it doesn't.
- Opening the menu of title `index`:
  `ui.open_menu(menu.shown().press_through(bounds).on_step(..).on_close(..),
  Placement { anchor: title_rect, side: Below }, Some(handle))`.
  `on_close` clears `open` (the widget is out of the tree during
  dispatch, so reach it with `ctx.ui().defer` or a shared `Cell`, as
  `Button` keeps track of its menu: read `button.rs` around line 350
  first).

Mouse:
- A press on a title opens its menu; a press on the open title closes
  it.
- While a menu is open, moving the pointer over another title opens that
  title's menu instead (the bar gets the pointer moves of the main
  window while the menu shows; `dispatch` passes them through today).
- Hovering a title with no menu open only highlights it.

Keyboard:
- Alt + a title's mnemonic opens that menu, its first item highlighted.
- F10, or Alt pressed and released alone, enters keyboard mode: the first
  title highlighted, mnemonics shown. In it:
  - forward and back (§0) move along the titles, skipping empty ones;
  - Down, Enter or Space open the highlighted one;
  - a letter opens the title it is the mnemonic of;
  - Escape, F10, a lone Alt, or a press anywhere leave it.
  - The bar takes keyboard focus while in keyboard mode, and gives it
    back to the widget that had it when it leaves.
- With a menu open, Escape closes it and leaves the bar in keyboard mode
  with that title highlighted (svision3's `CloseReason::EscapePressed`);
  triggering an item or pressing elsewhere leaves keyboard mode.
- `on_step` moves to the previous or next shown title, in logical order and opens its
  menu, first item highlighted.
- A lone Alt: there is no `Key` for Alt; the Ui sees it as
  `Event::ModifiersChanged`. Alt going down then up with no key between
  is a lone Alt. Detect it in the Ui (it sees every event) and offer it
  to the widgets as a new `Widget` hook, or a `KeyDown` of a new
  `Key::Alt`; choose whichever keeps the existing key handling unchanged,
  and note the choice in the commit.
- macOS: menus there live in the system's menu bar, and a window's own
  bar has no Alt or F10 activation. On `KeyPlatform::MacOS`, skip lone
  Alt and F10, and do not show mnemonics. A native global menu is out of
  scope for now: the bar is drawn in the window on every platform. Keep
  the door open for it (see "Global menus, later" below).

#### Global menus, later

Not to implement now. On macOS, and on KDE with its global menu, the
menu bar belongs to the system; a later host may show the bar's menus
there. The one requirement on this work: keep what the bar holds apart
from how it draws it.

- The menus are plain data: titles and `PopupMenu`s of shared `Action`s
  and submenus. All the bar's state beyond that (hover, open, keyboard
  mode, title rects) is drawing state, and nothing outside the widget
  depends on it.
- Triggering an item goes through `Action::trigger`, never through
  code only the in-window menu reaches, so a native menu can trigger
  the same actions.

How it would work then, for whoever does it:
- The host tells the Ui it shows a global menu bar. `MenuBar` then hides
  itself and offers its menus through something like `Ui::global_menu()`,
  with a flag for when they change.
- A macOS host builds an `NSMenu` tree from them (`objc2-app-kit`); each
  item calls back to trigger its `Action`. Enabled and checked states are
  read only when a menu opens (`menuNeedsUpdate:`). Shortcuts become Cmd
  key equivalents; mnemonics do not apply. Standard actions map to the
  native selectors (`copy:`, `paste:`, `terminate:`); About and Quit move
  to the application menu; Window and Help menus behave as the system's.
- On Linux, the same model goes over D-Bus (`com.canonical.dbusmenu`)
  for KDE's global menu.
- This belongs in the platform layer meant to replace winit, which has no
  menu support. The `muda` crate does this, but would bypass the
  toolkit's actions.

#### Several mnemonics in one widget

`Widget::mnemonic()` returns one letter; the bar has one per title. Add,
in `widget.rs`, with defaults that keep every widget as it is:

```rust
/// The letters Alt opens something with: the mnemonic, by default.
fn mnemonics(&self) -> Vec<char> {
    self.mnemonic().into_iter().collect()
}

/// Alt and `letter`, one of `mnemonics()`, was pressed.
fn activate_mnemonic_letter(&mut self, ctx: &mut EventCtx, _letter: char) -> bool {
    self.activate_mnemonic(ctx)
}
```

Forward both in `WidgetWrapper` and the blanket impl, as the other hooks
are. Make `mnemonic_widgets`, `run_widget_mnemonic` and
`log_key_collision` use them.

### 7. Shortcuts of the menu bar's actions

An action may be only in the bar, never added with `Ui::add_action`. Its
shortcut must still work wherever the focus is, as in svision3
(`MenuBar::find_shortcut`). Add a `Widget` hook:

```rust
/// Actions this widget offers the whole window, wherever the focus is:
/// their shortcuts work while the widget shows and is enabled.
fn window_actions(&self) -> Vec<Action> {
    Vec::new()
}
```

- `MenuBar` returns every action of its menus, at any depth.
- `run_shortcut` asks the focus chain's actions, then the program's,
  then the shown and enabled widgets' `window_actions`, in tree order.
  Only shortcuts: the actions' own mnemonics work only inside an open
  menu.
- An action in both the program's actions and the bar is the same
  `Action` (`Action::same`): `log_key_collision` must not report it
  twice. It must list the bar's actions and its title mnemonics among
  the claimants.

### 8. Context menus

A context menu is a `PopupMenu` opened at the pointer, which works today
(`input.rs`). With submenus it needs nothing more. Two small additions:

- `Widget::context_menu(&self, ctx) -> Option<PopupMenu>`, default
  `None`. The Ui opens it on a right-button release (or the Menu key, or
  Shift+F10) over a widget, walking up to the parent while a widget has
  none. The text field moves its right-click code to this hook.
- `WidgetHandle::set_context_menu(menu)`, so the program can give one to
  any widget; it wins over the widget's own. Store it on the node, as
  tooltips and actions are stored.

### 9. JSON

- A submenu in `menu_to_json`: `{"title": "Recent &Files", "menu": [ … ]}`;
  `WidgetLoader::menu` reads it back.
- `MenuBar::to_json`: `{"type": "MenuBar", "menus": [{"title": "&File",
  "menu": [ … ]}, …]}`; register a loader for it, so
  `svision-json-viewer` shows the demo's bar.
- A widget's context menu set with `set_context_menu` is saved as
  `"context_menu"` with the node's other attributes.
- Extend the JSON round-trip test (`tests/json.rs`) with a bar holding a
  submenu.

## Order of work

Each step builds, passes all tests and could be a commit on its own:

1. `LayoutDirection` (§0), submenus in `PopupMenu` (§1), placement (§2), the stack in the `Ui`
   (§3), the winit host (§4), drawing (§5).
2. `MenuBar` with the mouse (§6, mouse and painting).
3. `MenuBar` keyboard: mnemonics, F10 and lone Alt, stepping (§6, the
   rest).
4. Window-wide shortcuts and the collision log (§7).
5. Context menus (§8).
6. JSON (§9).
7. The demo: replace the `MenuBar` placeholder with File, Edit and Help
   as in svision3's `demo_declarative.cpp`, using the demo's existing
   actions where they exist (the "Open" button's menu has some). Fill the
   "Menu / ContextMenu" tab as svision3's demo does there; add no
   explanatory labels the original doesn't have.

## Tests

In `crates/svision-core/tests/` (new files, such as `menubar.rs` and
`submenu.rs`; not `interaction.rs`), headless, without a host, as the
existing menu tests in `tests/menu.rs` do with `menu_event` and
`dispatch`; time moves with a `ManualClock` (`Ui::set_clock`):

- Submenus:
  - hovering a submenu row opens it after the delay, not before;
  - moving to another row closes it after the delay;
  - forward opens it with the first enabled item highlighted, back and
    Escape close only it, in both directions;
  - triggering an item in a submenu closes every level and triggers the
    action once, with the opener in the `ActionCtx`;
  - `on_close` runs once per level;
  - hidden and empty submenus are not shown; disabled ones don't open.
- Placement: `place_beside` flips at each screen edge, for both sides
  and both directions.
- Mirroring: in RTL, a menu's rows, the bar's titles and the submenu
  anchors are the LTR rects mirrored; a click on a mirrored rect hits the
  same item.
- The menu bar:
  - a press opens and closes a title's menu; a press on another title
    switches at once;
  - pointer moves switch menus while one is open, not while none is;
  - Alt+mnemonic, F10 and lone Alt; forward and back in the bar and in
    its open menus (`on_step`), skipping empty titles, in both
    directions; Escape back to the bar;
  - focus is given back on leaving keyboard mode.
- Shortcuts: an action only in the bar runs from a focused text field;
  not while the bar is hidden; the collision log lists it once.
- Context menus: the program's menu wins over the widget's; the parent's
  is used when the widget has none.
- JSON round trip of a bar with a submenu.

Render the bar and an open submenu offscreen in every theme, in both
directions, (the
SoftRasterizer, as the demo's `export_offscreen` does) and look at them
before calling the theme work done. Run the demo briefly
(`timeout 5 cargo run -q -p svision-demo`), but never inject input into
the user's desktop session.

## Conventions for whoever implements this

- Read `todo.md`; the menu items there are "7. Menu" and
  "22. `MenuBar` / `Menu` / `ContextMenu`". Do not commit `todo.md`
  unless the user says so.
- Commit only when the user asks. Subjects as `file.rs: summary`, then
  `- ` bullets.
- Never run rustfmt on `lib.rs` or `mod.rs`. Run it on a whole file only
  if the file was rustfmt-clean at HEAD; otherwise format your lines by
  hand. Check with `rustfmt --edition 2024 --style-edition 2021 --check`
  on a copy.
- No new clippy or rustdoc warnings; check the macOS target builds
  (`cargo clippy -p svision-core --target aarch64-apple-darwin`).
- All drawing goes through the theme; widgets compute specs, themes
  draw.
