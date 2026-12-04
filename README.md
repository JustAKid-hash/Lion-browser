# Lion

A browser, a protocol, a name service and a certificate authority for a network
we own. Written in Rust, presented by Godot.

**Status: M0 — the shell runs.** The page surface, the wire format types and
the browser chrome are real. Nothing is fetched yet; that is M1.

## What works today

- Rust workspace with four crates: `lion-proto`, `lion-paint`, `lion-engine`,
  `lion-gdext` (47 unit tests, `cargo test`).
- `LION/1.0` and `LIONDNS/1.0` message types: status codes, headers, the
  `HELLO` / `HELLO-ACK` handshake, requests, responses, signed-record syntax.
- A engine-owned display list with colours, rounded panels, borders, shadows,
  text runs, images, groups and scroll.
- A Godot `LionView` control that paints that display list, plus a browser
  shell with tabs, address bar, devtools drawer and status bar.
- A start page and an "unfetched" page built from the same display list a real
  document will use, so the renderer is already exercised.

## What does not work yet

- No sockets, no TLS, no DNS, no certificates: `lion://` addresses other than
  `lion://start` show an explanatory page.
- No HTML, LionCSS, layout engine, JavaScript, Lua or Node backends.
- Back/forward are disabled until history exists.

## Requirements

| Tool | Version | Notes |
|---|---|---|
| Rust | 1.85+ | `cargo` on PATH |
| Godot | 4.7.2 | expected at `C:\Tools\Godot`; set `LION_GODOT` to override |
| OS | Windows 10/11 | MSVC toolchain; the crates themselves are portable |

## Run it

```powershell
.\scripts\build.ps1     # cargo build + copy lion_gdext.dll into godot\bin
.\scripts\dev.ps1       # build, then launch Godot with the project
```

Or open `godot/project.godot` in the Godot editor and press F5. If you change
Rust code, re-run `build.ps1` and restart the project.

Visual check without touching the window:

```powershell
.\scripts\shot.ps1      # writes godot\screenshot.png
```

The shot script resizes the window to 1440×900 before capturing, so successive
screenshots are comparable. For a specific page or the devtools drawer:

```powershell
godot --path godot -- --shot --url=lion://blog.lion --devtools
```

## Controls

| Input | Action |
|---|---|
| `Ctrl+L` | focus the address bar |
| `Ctrl+R` | reload |
| `F12` | toggle the devtools drawer |
| Wheel, `PgUp`/`PgDn`, `Home`/`End` | scroll the page |
| `Esc` | return focus to the page |

## Where things live

```
crates/lion-proto/   LION/1.0 + LIONDNS/1.0 wire formats, no I/O
crates/lion-paint/   display list: the engine/renderer boundary
crates/lion-engine/  routing, palette, start page, unfetched page
crates/lion-gdext/   LionView Control + display-list renderer
godot/               project, browser chrome, theme, devtools
scripts/             build / dev / screenshot
docs/                protocol spec and theming guide
```

## Roadmap

| Milestone | Outcome |
|---|---|
| M0 | shell, display list, protocol types — **done** |
| M1 | LIONCA, `liond` on 5466, HELLO → 101 → TLS 1.3, real page bytes |
| M2 | LIONDNS, `.lion` zone, `register.dns`, signed records, cert pinning |
| M3 | HTML parser, LionCSS, custom layout, text shaping, real rendering |
| M4 | navigation, history, forms, images, cookies, cache, devtools inspector |
| M5 | flexbox, grid, positioning, full Tailwind palette in LionCSS |
| M6 | QuickJS: DOM API, `fetch()`, `WebSocket`, timers |
| M7 | Lua `lion.*` API (tween, download, listeners), Node site backends |
| M8 | Lion Search over the `.lion` network, settings, packaging |

## Design notes

- **Layout never touches a GPU.** The engine emits a display list; any backend
  can paint it. Text metrics will be identical everywhere once M3 adds the
  engine's own glyph atlas.
- **HTTP status codes keep their meaning.** Lion adds a 6xx range for failures
  that only exist on this network (`601` version mismatch, `602` untrusted
  certificate, `605` domain not registered).
- **The cleartext `101` cannot be trusted alone.** LIONDNS signs the server's
  certificate-key hash, so a stripped or replaced upgrade is rejected even
  against a valid certificate. `lion+tls://` skips the cleartext phase.
