# SVision4 - a traditional retained widget toolkit in rust

A Rust retained widgets traditional GUI toolkit.

The main goal is to make a toolkit comparable to Qt-Widgets, in Rust. Trying
to make as many 3rd parties as possible, trying to avoid the NIH syndrome.
There are platform abstractions to use "native" painters:

- gdi+ on windows
- ???

The goal is to make a library for traditional desktop development, without
data binding being the focus. The inspiration is Qt, TurboVision, WxWidgets
and FLTK.

Having said that - the UI should look and behave modern, and native to the platform.
There are Themes to emulate look and feel of each platform, while also having
a Palette to change colors (thus supporting dark/light themes).

Code is in development - this document is more or less a whish list.

## Features

- Layouts: `HBoxLayout`, `VBoxLayout` with margins, spacing, and stretch factors
- Widgets: `Button`, `Label`, `Checkbox`, `RadioButton`, `Combobox`, `LineInput`,
  `SpinBox`, `ProgressBar`, `TabWidget`, `ListView`, `ContextMenu`
- Keyboard navigation (Tab/Shift-Tab), mnemonics (`&ok` renders as underlined `o`),
  focus management
- Menus, toolbars. popups and dialogs (including using native file dialogs, or
  svision3 dialogs on request).
- Clipboard (copy/paste), timers, tooltips, cursor shapes
- Markdown support, using [litethtml](https://github.com/litehtml/litehtml), meaning
  you can also display simple HTML documents.
- Filterable list adapter with async progress reporting.
- Thread-safe `Application::post_to_main_thread()` for background work.
- Client side decorations on all platforms.
- Multiple theme styles (macOS, Windows, Linux) and color schemes (Light, Dark).
- Runtime backend selection via environment variables.
- Widget instrospoection on runtime (view properties, or layouts).
- XDG icon support (even on Windows and macOS - you just need to provide a theme).
- SQLite support. API is flixible to support other DBMS.
- Ability to dump the UI state into JSON and reload it later on.
- Available on connan.io (soon).

## History - why SVision4?

1. SVision(1) - I wrote in TP7, in the late 1999.
1. SVision2 - is reboot of that idea - in C++, written manually.
1. SVision3 - is another reboot, I made with Agentic programming. this was a
   huge succes, and I was able to create a very powerful library in a very.
1. SVision4 - is another reboot - but in Rust. The industry moved to Rust, and
   a C++ library will have a very limited audience, so I decided to switch
   my efforts to a Rust based library. I am porting "ideas" from the C++ version
   and maybe some APIs. But I want this to be a Rust project, not a binding of
   the C++ library.
