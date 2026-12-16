# Theme / Palette / Style Separation (svision4 vs svision3)

## Goal

Match svision3's separation so visual *style* (drawing/metrics), *palette* (colors/fonts), and *color scheme* (light/dark/variant) can evolve independently.

Reference (svision3):
- `../svision3/include/svision3/theme.hpp` (`Palette`, `Style`, `ColorScheme`, `ThemeStyle`, `Theme`)
- `../svision3/include/svision3/theme_base.hpp` (`BaseTheme` takes `ColorScheme` + optional `Palette`)
- `../svision3/include/svision3/theme_factory.hpp` (`ThemeFactory::create(style, scheme)`)

## Current svision4 state

Source:
- `crates/svision-core/src/theme.rs`
- `crates/svision-core/src/themes/mod.rs`
- `crates/svision-core/src/themes/windows11.rs`
- `crates/svision-core/src/themes/windows95.rs`

What exists:
- `Palette` is a separate **color-only** struct.
- `Theme` is a trait (abstract interface used by widgets: `palette()` + draw methods + default metric/color accessors).
- `BaseTheme` is a shared infra struct (palette + radius) embedded by concrete themes; this mirrors svision3's `BaseTheme` role as common theme infrastructure (Rust uses composition instead of inheritance).
- Concrete themes (`Windows11Theme`, `Windows95Theme`, `PlasmaTheme`, `GnomeTheme`, `MacOSTheme`, `MaterialTheme`) embed `BaseTheme` and expose `light()`, `dark()`, `with_palette(...)`, `base()`.
- `themes::Style` enum maps style -> palette/radius/theme using a `dark: bool`.
- Widget painting is delegated to `Theme` draw methods/specs (button/input/label/list/combobox/scrollbar/tabs/frames/panels/container debug). Most widget draw methods currently have default implementations in `Theme`; concrete themes override only a subset.
- `TextRasterizer` supports oriented text (`Horizontal`, `VerticalCCW`, `VerticalCW`) so the shared tab drawing can render West/East tabs like svision3.

Gaps vs svision3:
- No separate `Style` metrics struct (padding/radius/scrollbar/menu/tab/layout/focus metrics are not centralized/configurable as data).
- No `ColorScheme` enum (only `dark: bool`).
- No theme factory API equivalent to `ThemeFactory::create(style, scheme)`.
- Palette is narrower than svision3 (missing fonts, auto-repeat timings, semantic colors like success/warning/error, and fields like `text_disabled`, `placeholder`, `link`, `tooltip`, `alternate`, `window_inactive`).
- No explicit "default palette per scheme" contract beyond per-theme constants.
- Theme metrics/defaults are methods/constants, not an overridable style bundle.
- `BaseTheme` currently holds only palette+radius; it does not yet hold a full `Style`/metrics bundle or shared drawing defaults.

## What’s needed

1. **Introduce `ColorScheme`** (at least `Light`/`Dark`; keep room for system/variants).
2. **Split metrics into a `Style`/`Metrics` struct** (or equivalent) owned by theme/config:
   - corner radius, border widths, spacing/padding defaults;
   - control-specific metrics (button/input/menu/tab/scrollbar/list/tree/icon-grid/progress/slider/focus);
   - font size/default font selection hooks (as svision4’s text model allows).
3. **Expand `Palette` to cover semantic/UI roles used by widgets** (align with svision4 needs, informed by svision3):
   - disabled/placeholder/link/tooltip/alternate/window-inactive;
   - semantic success/warning/error;
   - optional pressed/hover backgrounds where useful;
   - font/auto-repeat timing policy (or a separate `UiMetrics`/`Settings` struct if preferred).
4. **Standardize theme construction**:
   - `Theme::default_palette(scheme)` or style-level `default_palette(style, scheme)`;
   - constructors like `with_palette(scheme, palette_override)` / `from_palette(...)`;
   - a factory (`ThemeFactory`/`Style::create`) returning `Rc<dyn Theme>`/`Arc<dyn Theme>`.
5. **Decouple selection from hardcoded booleans**:
   - replace `dark: bool` plumbing with `ColorScheme` (keep convenience helpers).
6. **Make overrides ergonomic**:
   - allow custom palette over a built-in style without reimplementing drawing;
   - allow style/metric tweaks without copying theme code.
7. **Migration/compat**:
   - keep `Style::theme(bool)`/existing constructors as thin wrappers during transition;
   - update widgets to read semantic colors/metrics from theme/palette/style instead of local constants where appropriate.
8. **Tests/docs**:
   - unit tests for scheme->palette selection and palette override behavior;
   - document the intended layering: `Style (drawing family) + ColorScheme/Palette (colors) + Metrics (sizes)`.

## Suggested layering (target)

- `Style` / theme family: how controls are drawn (Windows95, Windows11, ...).
- `Palette`: colors (and text-related roles) for a scheme/variant.
- `Metrics` (`Style` in svision3 terms): sizes/padding/radii/timings.
- `Theme` object: combines the above and exposes draw/measure helpers used by widgets.
