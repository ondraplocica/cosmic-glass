# cosmic-glass

A liquid glass design system for [libcosmic](https://github.com/pop-os/libcosmic) apps, ported
from the [liquid glass kit](https://liquidglass.onemorethink.dev)
([source](https://github.com/bilalgursen/liquid-glass), MIT).

It brings the kit's design tokens, its glass and its components to Rust: the tokens, live
reload and a libcosmic theme built from them, the kit's glass shader as a wgpu primitive, and
dialogs, toasts and menus made of that glass.

`cargo run --example gallery [light] [dialog] [toast]` shows them over a busy page.

## The token file

Every app that uses cosmic-glass reads one file: `$XDG_CONFIG_HOME/glass/tokens.json`
(usually `~/.config/glass/tokens.json`).

- **No file:** the kit's own values.
- **Partial file:** whatever it sets is laid over the defaults, key by key.
- **A file that doesn't parse, or has an unknown key:** the last good values stay, and the app
  logs one warning naming the key.
- **Saving the file** restyles running apps, without a restart.

To start from the defaults:

```sh
mkdir -p ~/.config/glass
cargo run --example print-tokens > ~/.config/glass/tokens.json
```

The file holds colours for `light` and `dark` (`#rgb`, `#rrggbb` or `#rrggbbaa`), corner
radii (`radius`), spacing (`space`), row heights (`row`), the fonts (`font.family`, `font.mono`)
and motion (`motion.tempo`: `"default"` or `"quick"`,
`motion.reduce`). The glass's own optics are not tokens: they stay as the kit tunes them.

The kit bundles its two fonts, DM Sans for text and Geist Mono for labels and numbers (both
SIL OFL 1.1, licences in `fonts/`), and those are the defaults: nothing has to be installed.
`font.family` and `font.mono` name other families; one that isn't installed falls back to the
bundled one with a warning, and `null` keeps the app's own font. An app loads them with
`cosmic_glass::fonts::load()` before it starts, passes the tokens' font through
`fonts::resolved`, and sets `fonts::iced_font(family)` as its default font: libcosmic picks
that once, at start-up, so a new text family reaches the whole app at its next start (the
theme's named fonts follow at once).

The colours named as in the kit's `tokens.ts` are `surface`, `track`, `accent`, `accentDeep`,
`frostCenter`, `frostEdge`, `text`, `textMuted` and `well`. The others are colours the kit's
components hard-code: `groupTint`, `tabsLens`, `tabsTrack`, `dialogPrimary`, `destructive`,
`clearTint`, `panelFill` and `panelBorder`.

`clearTint` says what clear glass is tinted with, where the kit uses white or black:

- `"wallpaper"` (the default): the desktop wallpaper's colour. The wallpaper is the one
  DankMaterialShell's session names (`$XDG_STATE_HOME/DankMaterialShell/session.json`). The
  tint is Material You's primary container of its main colour, as matugen works it out, and
  it follows when the wallpaper changes. Until the colour is known, or without that session,
  the glass takes the page's colour. An image's colour is cached in
  `$XDG_CACHE_HOME/glass/wallpaper.json`.
- `"page"` (or `null`): `surface`, the page's own colour.
- a colour, such as `"#7462a9"`.

`clearTintAmount` (0 to 1, default 0.6) is how much of the tint covers what shows through.
`reload::save_tint` writes both into a token file for a settings page, keeping the rest.

`pageOpacity` (0 to 1, default 0.7) is how much the page hides the desktop behind the
window. Below 1 the desktop shows through the page, as the compositor blurs it; the app's
window must be transparent for that (`cosmic::app::Settings::transparent`). The panels
libcosmic draws on the page take the same opacity; text and glass stay opaque.
`reload::save_page_opacity` writes it, keeping the rest of the file.

## Icons

`icons::Icon` holds the kit's line icons, from Lucide 1.94.0 (ISC licence in
`icons/lucide/LICENSE`), with their lines drawn 2.25 units wide instead of 2 so that they
are as heavy as the text at 16 px. `Icon::handle` gives a symbolic libcosmic icon, drawn in
the colour around it. `Icon::for_name` maps freedesktop names such as `go-next-symbolic`
or `drive-harddisk-symbolic` to the kit's icon, so an app can ask the kit first and the
icon theme after.

## In an app

```rust
// first frame
let tokens = cosmic_glass::reload::load_desktop();

// subscription
cosmic_glass::reload::watch().map(Message::GlassTokens)
cosmic_glass::appearance::color_scheme().map(Message::ColorScheme)

// on either message
let dark = cosmic_glass::appearance::resolve_dark(self.color_scheme, self.core.system_is_dark());
cosmic::command::set_theme(cosmic_glass::theme::cosmic_theme(&self.tokens, dark))
```

The window surface must be copyable for glass to see what is behind it. Point the iced crates
at [ondraplocica/iced, branch `backdrop-copy`](https://github.com/ondraplocica/iced/tree/backdrop-copy),
as this crate's `Cargo.toml` does in its `[patch]` section.

## Glass and components

- `glass::glass(content, Look::clear(palette))`: a control's glass. `Look::search` and
  `Look::tinted` are the kit's other two; `Look::pane` frosts, as the kit's dialogs, toasts and
  menus do.
- `dialog::dialog(&kit)`: the libcosmic dialog builder, drawn as the kit's dialog, for an app's
  `dialog()`. Its buttons are `dialog::quiet`, `dialog::solid` and `dialog::destructive`.
- `toast::Toasts` and `toast::toaster(&kit, &toasts, content)`: libcosmic's toaster API, with
  the kit's toasts.
- `menu::menu_button(&kit, trigger, items)` grows a menu out of its button's glass;
  `menu::context_menu(&kit, content, items)` opens one at the pointer on a right click. Both
  take `menu::Item`s: actions with an icon, a shortcut or a check, submenus and dividers.
- `controls::toggler(&kit, on)`, `controls::checkbox(&kit, checked).label(words)` and
  `controls::slider(&kit, range, value, on_change)`: the kit's switch, checkbox and slider, on
  its own springs and lens. They take the same builder calls as libcosmic's (`on_toggle`,
  `step`, `on_release`). A switch can be dragged and flicked; a held slider thumb turns into a
  big lens.

`kit` is `tokens.kit(dark)`. The menus are drawn inside the window, so they can't reach past its
edges.

## The kit's layout rules

- Glass on the controls, plain panels: buttons, toolbars, tabs, sliders and menus are glass;
  sidebars and inspectors are plain panels.
- Give clear glass something to bend. Over a flat colour only its rim and shadow show.
- One height per row: 32, 40 or 48 px, and every control in the row takes that size. A row with
  a search field is 48 px.
- Separate glass buttons stay at least 8 px apart. Actions that belong together share one group.
- Icons for actions, words for choices. Every icon-only control has an accessibility label.

## Licence

MIT, see [LICENSE](LICENSE). The kit's and Glass HQ's notices are in [NOTICE](NOTICE).
