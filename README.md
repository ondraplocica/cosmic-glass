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
radii (`radius`), spacing (`space`), row heights (`row`), the interface font (`font.family`)
and motion (`motion.tempo`: `"default"` or `"quick"`,
`motion.reduce`). The glass's own optics are not tokens: they stay as the kit tunes them.

`font.family` is not fully applied yet: libcosmic picks most of an app's text font once, at
start-up, so a family set here only reaches text drawn in libcosmic's named fonts. Leave it
`null` for now.

The colours named as in the kit's `tokens.ts` are `surface`, `track`, `accent`, `accentDeep`,
`frostCenter`, `frostEdge`, `text`, `textMuted` and `well`. The others are colours the kit's
components hard-code: `groupTint`, `tabsLens`, `tabsTrack`, `dialogPrimary`, `destructive`,
`clearTint`, `panelFill` and `panelBorder`. `clearTint` is `null` unless set: clear glass is
then tinted with `surface`, the page's own colour, where the kit uses white or black.

## In an app

```rust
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
