# Theming Lion

Two palettes and one scene decide how Lion looks. All three are meant to be
edited by hand.

## 1. The chrome: `godot/ui/lion_theme.tres`

This is a normal Godot `Theme` resource. The project applies it globally
(`gui/theme/custom`), so every control inherits it.

Core colours, all in the zinc/amber ramps:

| Token | Value | Used for |
|---|---|---|
| background | `#0a0a0b` | page and panel background |
| surface | `#121216` | bars |
| surface raised | `#1a1a20` | tab, address field |
| text | `#f4f4f5` | primary text |
| muted | `#a1a1aa` | secondary text |
| faint | `#63636b` | labels, hints |
| hairline | `#26262c` | 1px rules |
| accent | `#fbbf24` | focus, caret, brand mark, LIONCA badge |
| danger | `#f43f5e` | the "no transport" dot |

### Type variations

The scene never sets fonts or sizes directly; it uses variations so one edit
changes every use:

| Variation | Font | Size | Colour |
|---|---|---|---|
| `Brand` | Segoe UI Variable bold | 13 | text |
| `Eyebrow` | Cascadia Mono | 10 | faint |
| `MonoSmall` | Cascadia Mono | 11 | muted |
| `MonoValue` | Cascadia Mono | 12 | muted |
| `MonoAccent` | Cascadia Mono | 11 | accent |
| `TabTitle` | Segoe UI semibold | 12 | muted |
| `Heading` | Segoe UI semibold | 15 | text |

`Control/fonts/mono` is the font `LionView` asks for when a text run is marked
monospaced. Rename or replace it there, not in Rust.

To restyle: edit the `[sub_resource]` colours and the `[resource]` block. To add
a bar, add a `StyleBoxFlat` plus a `<Name>/styles/panel` entry, then set
`theme_type_variation = &"<Name>"` on the `PanelContainer`.

## 2. The page palette: `crates/lion-engine/src/theme.rs`

The start page paints itself with the same colours, expressed in Rust so the
engine does not depend on Godot. Change `DARK` and the page follows. When the
LionCSS token table lands (M3) this becomes a generated mapping instead of a
hand-written palette.

## 3. The scene: `godot/ui/browser.tscn`

Structure:

```
Browser
└ Shell (PanelContainer)
  └ Layout (VBox)
    ├ TitleBar    brand, active tab, network label
    ├ NavBar      back/forward/reload, address, devtools button
    ├ Content     PageView (LionView)
    ├ DevTools    hidden drawer, three columns
    └ StatusBar   page title, protocol, TLS, port, CA
```

Safe to edit: sizes, separations, margins, labels, which bars exist, button
icons, devtools columns. `PageView` must stay a node of type `LionView` and
must keep expanding, or the page will not receive its size.

## 4. Behaviour: `godot/ui/browser.gd`

Wires buttons, `Ctrl+L` / `Ctrl+R` / `F12`, and the frame capture used by
`scripts/shot.ps1`. Add chrome behaviour here. Do not implement page features
here: those belong in the engine.

## 5. The renderer: `crates/lion-gdext/src/render.rs`

Only touch this when the display list gains a feature. It maps item variants to
Godot draw calls: plain rects, `StyleBoxFlat` for radius/border/shadow, and
`draw_string_ex` for text. Text is drawn with the theme font until M3 replaces
it with the engine's glyph atlas; the item shape will not change.
