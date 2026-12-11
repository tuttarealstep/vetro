<div align="center">

<img src="website/public/favicon.svg" alt="" width="72" height="66">

# vetro

**Liquid glass components for [GPUI](https://www.gpui.rs), drawn by a real shader.**

[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Rust 1.100](https://img.shields.io/badge/rust-1.100-orange.svg)](rust-toolchain.toml)
[![GPUI 0.3.0, patched](https://img.shields.io/badge/GPUI-0.3.0%20%2B%20patch-5263d5.svg)](patches/README.md)
[![Documentation](https://img.shields.io/badge/docs-website-5263d5.svg)](https://tuttarealstep.github.io/vetro/)

[Documentation](https://tuttarealstep.github.io/vetro/) ·
[Install](#getting-started) ·
[Components](#components) ·
[For AI agents](#use-it-with-an-ai-agent) ·
[Credits](#credits)

![Vetro's glass cards and buttons over a light page](docs/img/light.jpg)

</div>

vetro brings liquid glass to Rust desktop apps built with GPUI, the UI framework of Zed. Cards,
buttons, switches, menus, fields, pickers, toasts and page transitions are drawn by a WGSL shader
that bends, frosts and tints what the window drew beneath them, with the springs and motion of
the original.

It is a Rust port of [Liquid Glass UI](https://liquidglass.onemorethink.dev) by Bilal Abdullah
Gürşen: the same lens, the same constants, the same springs.

> [!WARNING]
> vetro is early and pre-1.0: the API changes between commits and nothing is on crates.io yet.

## Features

- **Real refraction.** The glass reads the pixels under it and bends them at the rim, blurs and
  tints them; a light page and a dark page get their own look.
- **21 components** ported from Liquid Glass UI, from Card and Button to Search, Date Reel,
  Slide to Confirm and the Sweep page transition.
- **Motion that responds.** Spring physics in a pure, tested crate (`vetro-core`): buttons
  stretch when pulled, switches follow a flick, menus grow out of their trigger.
- **Keyboard support** for menus, selects, button groups, tabs, sliders, reels and dialogs.
- **Linux, Windows, macOS and the browser**: wgpu (Vulkan), Direct3D 11, Metal and WebGPU.
- **Screenshot tests** that render every component headless, even without a GPU.

![Vetro on a dark page](docs/img/dark.jpg)

## Getting started

### Prerequisites

- Rust 1.100 (`rustup toolchain install 1.100`).
- The system requirements of GPUI for [Linux](https://gpui.rs/docs/platforms/linux/),
  [macOS](https://gpui.rs/docs/platforms/macos/) or
  [Windows](https://gpui.rs/docs/platforms/windows/).

### Install

vetro is not on crates.io: depend on this repository. Add vetro and the patched GPUI to the
`Cargo.toml` at the root of your workspace:

```toml
[dependencies]
gpui = "=0.3.0"
gpui_platform = { version = "=0.3.0", features = ["x11", "wayland", "font-kit"] }
vetro = { git = "https://github.com/tuttarealstep/vetro" }

[patch.crates-io]
gpui = { git = "https://github.com/tuttarealstep/vetro" }
gpui_renderer_wgpu = { git = "https://github.com/tuttarealstep/vetro" }
gpui_renderer_d3d11 = { git = "https://github.com/tuttarealstep/vetro" }
gpui_platform_apple = { git = "https://github.com/tuttarealstep/vetro" }
```

> [!IMPORTANT]
> Cargo applies `[patch.crates-io]` only from the workspace root, so the four patch lines must be
> there even when vetro is used by a crate deeper in the workspace. Pin all five entries to the
> same `rev = "…"` for a reproducible build.

The `gpui_platform` features choose the Linux display servers (`x11`, `wayland`; without them a
Linux app runs headless and opens no window) and the macOS text system (`font-kit`). Each is
ignored on the other platforms. With a local checkout, use `path = "../vetro/crates/vetro"` and
`path = "../vetro/patches/<crate>"` instead.

### A first window

Tell vetro the colour of the page, draw something behind the glass, and put a card on it:

```rust
use gpui::{div, px, rgb, ParentElement, Styled};
use vetro::{GlassButton, GlassCard, GlassPage, Rgb};

cx.set_global(GlassPage(Rgb::hex(0xe7eaf4))); // the page the glass lies on

div().size_full().bg(rgb(0xe7eaf4)).child(
    GlassCard::new()
        .w(px(288.))
        .p(px(24.))
        .child("First window with Vetro")
        .child(GlassButton::new("go", "Get started").on_click(|_, _, _| {})),
);
```

The whole app is [`crates/vetro/examples/first_window.rs`](crates/vetro/examples/first_window.rs)
and the [First window](https://tuttarealstep.github.io/vetro/first-window/) guide walks through
it. From a checkout, run it with `just first-window` and the gallery of every component with
`just gallery`.

## Components

Every component has a page with a live WebAssembly preview in the
[documentation](https://tuttarealstep.github.io/vetro/).

| Group | Components |
| --- | --- |
| Surfaces and effects | [Card](https://tuttarealstep.github.io/vetro/component/card/), [Badge](https://tuttarealstep.github.io/vetro/component/badge/), [Accordion](https://tuttarealstep.github.io/vetro/component/accordion/), [Pill Accordion](https://tuttarealstep.github.io/vetro/component/pill-accordion/), [Sweep](https://tuttarealstep.github.io/vetro/component/sweep/) |
| Controls | [Switch](https://tuttarealstep.github.io/vetro/component/switch/), [Checkbox](https://tuttarealstep.github.io/vetro/component/checkbox/), [Slider](https://tuttarealstep.github.io/vetro/component/slider/), [Tabs](https://tuttarealstep.github.io/vetro/component/tabs/) |
| Actions | [Button](https://tuttarealstep.github.io/vetro/component/button/), [Action Button](https://tuttarealstep.github.io/vetro/component/action-button/), [Button Group](https://tuttarealstep.github.io/vetro/component/button-group/), [Slide to Confirm](https://tuttarealstep.github.io/vetro/component/slide-to-confirm/) |
| Fields | [Input](https://tuttarealstep.github.io/vetro/component/input/), [Search](https://tuttarealstep.github.io/vetro/component/search/), [Select](https://tuttarealstep.github.io/vetro/component/select/), [Date Reel](https://tuttarealstep.github.io/vetro/component/date-reel/) |
| Overlays | [Menu](https://tuttarealstep.github.io/vetro/component/menu/), [Popover](https://tuttarealstep.github.io/vetro/component/popover/), [Dialog](https://tuttarealstep.github.io/vetro/component/dialog/), [Toast](https://tuttarealstep.github.io/vetro/component/toast/) |

A few of them in code:

```rust
GlassSwitch::new("wifi").checked(on).label("Wi-Fi").on_change(|on, _, _| println!("{on}"));
GlassSlider::new("volume").value(30.).label("Volume").on_change(|v, _, _| println!("{v}"));
GlassMenu::new("file", "File").item("New").item(MenuItem::new("Open…").detail("⌘O")).on_select(|i, _, _| {});
GlassInput::new("email").placeholder("Email").on_change(|text, _, _| println!("{text}"));
vetro::toast(cx, Toast::new("Changes saved").description("Friday at 10").success());
```

| | |
| --- | --- |
| ![Switches, checkboxes and sliders](docs/img/controls.jpg) | ![A menu growing out of its button](docs/img/menu.jpg) |
| ![Text fields with a clear button](docs/img/input.jpg) | ![The sweep's wave turning the page](docs/img/sweep.jpg) |

<details>
<summary><b>Component by component, compared with Liquid Glass UI</b></summary>

What each component does in vetro and where it still differs from the original.

| Liquid Glass UI | vetro |
| --- | --- |
| Card | `GlassCard` |
| Button (press, swell, light of a press, pull) | `GlassButton`: held and dragged it follows the pointer through a rubber band, stretches and swings back (`pull(false)` keeps it still; Button Group too, the Action Button not yet; the label moves but is not stretched) |
| Sweep (the page leans in while the work runs, is struck, and turns behind Distortion Waves) | `GlassPageTurn` with `begin_turn`, `finish_turn` and `cancel_turn`, or the Action Button's `sweep`, for the whole turn; `sweep_layer` and `Sweep` for the wave alone, from a side, a point or out of the control as a ring (`SweepFrom::Control`) |
| Switch (tap, drag, flick) | `GlassSwitch` |
| Checkbox | `GlassCheckbox` |
| Slider (jump, drag, stretch, a smaller held lens) | `GlassSlider`, with `lens_scale` for the size of the lens while held |
| Tabs (the lens that travels, opens in place, is dragged; labels take the selected colour under it) | `GlassTabs` |
| Menu (the button is thrown towards the list as a pill, swells into it, lands a little past it and comes back; the items come into focus a fifth larger and settle) | `GlassMenu` (the items fade in at their own size, without the zoom) |
| Popover (the button morphs into the surface over it) | `glass_popover`, or `GlassPopup::morph` for one of your own: thrown by the press, the button opens round out of its own box, is carried past its place and comes up into it, then its corners, frost and content settle; it goes back on one calm spring (the content moves with the glass but is not blurred or scaled, the label does not come back letter by letter) |
| Dialog (alert layout, dim, rise and sink) | `GlassDialog` |
| Toast (arrive, pile, list, action, close, swipe away) | `GlassToaster` and `toast(cx, Toast::new(…))`: pulled sideways past 40 px, or flicked, it leaves that way; less and it goes back. As a toast arrives the page leans in towards it and ripples as it lets go (`gather(false)` keeps it still; `Gather` and `gather_layer` do the same for a point of your own) |
| Cohesion (glass melting into its neighbours) | buttons closer than 6 px melt into one body, each drawing its side of the bridge |
| Badge (a drop of tinted glass, its label flowing through) | `GlassBadge` (hover speeds the flow up on the badge itself, not on its parent) |
| Action Button (the drop melts in, spinner, check, the glass swells on a success) | `GlassActionButton` with `on_action` and an `ActionHandle` (the label's box eases to each new label's width; `sweep(from, change)` turns the page on a success; each letter comes out of a blur, approximated by twelve faint copies spread on a spiral that close in) |
| Dropdown Menu (hairlines, destructive options) and Select (a field whose list is as wide as itself) | `GlassMenu::separator`, `MenuItem::destructive`, `GlassSelect`; from the keyboard the arrows, Home and End move in the list, Enter or Space chooses, Escape closes and typed letters find an option (`KeyOptions` for a `GlassPopup` of your own) |
| Button Group (one body for related actions, separators, text, stacked) | `GlassButtonGroup`; from the keyboard it is one stop, the arrows, Home and End move among its items and Enter or Space uses one; `reveal_item` is an icon whose word comes in beside it under the pointer or the keyboard |
| Input (the clear button is a drop of the field; a shake when invalid) | `GlassInput` with `error` for the pill (selection with Shift, the mouse, double and triple clicks, Ctrl+A, copy, cut, paste, word jumps; no input method yet, no scrolling of a text longer than the field) |
| Search (one body that grows down into its results; ranking, completion, layer chips) | `GlassSearch`; layers that answer later through `on_query`, `SearchLayer::found` and `loading`, with a spinner while they look; waited on empty, the layers bud off its end as droplets (`layers_after`, `SearchLayer::icon`) and a placeholder too long flows through it (the icons clear out of a blur approximated by faint copies) |
| Accordion, tiles (a block of tiles that part to let one open, with a bounce) | `GlassAccordion` |
| Accordion, pills (a pill grows into its card, up and down step, close or Escape) | `GlassPillAccordion` (the buttons sit above the list; the glass is redrawn each frame instead of reading a taller picture) |
| Slide to Confirm (the thumb turns to clear glass, stretches with its speed, pulls the fill; spinner, check) | `GlassSlideToConfirm` with `on_confirm` and a `SlideHandle`; the label shimmers while it waits, and while the action runs the track draws into a ring around the thumb with the status beside it (the fill is a plain pill without the thinning bridge, the track does not bulge around the held thumb) |
| Date Reel (drum, flick with friction, stretch past the ends, tap, wheel, keys, the way in) | `GlassDateReel` and `ReelDate`; digits typed into a reel set it and move on, `unavailable` marks dates that can't be chosen in red (rows shrink with the drum instead of being squashed only in height) |
| --- | --- |
| `just check` | `cargo fmt --check`, `cargo clippy -D warnings` and every test, the screenshots included |
| `just gallery` | The gallery in a window (`VETRO_DARK=1` for the dark page) |
| `just first-window` | The first-window example |
| `just shots` | Only the screenshot tests; the PNGs land in `target/gallery/` |

</details>

## Use it with an AI agent

The documentation is published for language models as well as people:

- [`llms.txt`](https://tuttarealstep.github.io/vetro/llms.txt) lists every page;
  [`llms-full.txt`](https://tuttarealstep.github.io/vetro/llms-full.txt) holds all of them in one
  file, and every page has a Markdown copy (`…/component/card.md`).
- A skill teaches coding agents (Claude Code, Codex, Cursor and others) how to install vetro and
  use the components instead of rebuilding them:

  ```sh
  npx skills add tuttarealstep/vetro
  ```

A prompt that works:

```text
Add a glass "Deploy" button that shows "Deploying…" then "Deployed" with a check.
Use vetro (https://tuttarealstep.github.io/vetro/llms.txt): add it and its GPUI patch
as the docs say, use GlassActionButton as documented, and do not reimplement the glass.
```

More in [For AI agents](https://tuttarealstep.github.io/vetro/ai/).

## How it works

GPUI 0.3 cannot run a custom shader, and liquid glass is one. [`patches/`](patches/README.md)
holds GPUI 0.3.0 and its renderers with a small patch: a *backdrop* primitive, a WGSL fragment
shader that reads what the window drew beneath it (`Window::paint_backdrop`).

> [!NOTE]
> The glass samples pixels rendered in the same window: the desktop behind a transparent window
> is not part of it. Backends and surfaces that cannot supply a snapshot skip the effect. The
> patch tracks GPUI 0.3.0 exactly; a newer GPUI needs the patch ported.

The repository:

- `crates/vetro-core`: the pure part, no GPUI. Springs, colours, the lens and its parameters,
  the components' state machines. Tested without a window.
- `crates/vetro`: the GPUI components, the shaders (`src/shaders/*.wgsl`), the examples and the
  tests.
- `examples/web`: the WebAssembly build behind the documentation's previews.
- `patches/`: the patched GPUI crates.
- `website/`: the documentation site ([how to run it](website/README.md)).

## Development

On Debian or Ubuntu, GPUI needs these libraries (the same list as the CI):

```sh
sudo apt-get install libasound2-dev libfontconfig-dev libwayland-dev libxkbcommon-x11-dev \
  libxkbcommon-dev libx11-xcb-dev libxcb1-dev libssl-dev libzstd-dev libvulkan-dev mesa-vulkan-drivers
```

`mesa-vulkan-drivers` brings lavapipe, which renders the screenshot tests without a GPU. With
[`just`](https://github.com/casey/just):

| Command | What it does |
| --- | --- |
| `just check` | `cargo fmt --check`, `cargo clippy -D warnings` and every test, the screenshots included |
| `just gallery` | The gallery in a window (`VETRO_DARK=1` for the dark page) |
| `just first-window` | The first-window example |
| `just shots` | Only the screenshot tests; the PNGs land in `target/gallery/` |

The CI runs only when dispatched by hand for now, so run `just check` before a pull request.
Contributors and coding agents working on vetro itself: read [`AGENTS.md`](AGENTS.md).

## Credits

vetro would not exist without [Liquid Glass UI](https://liquidglass.onemorethink.dev)
([source](https://github.com/bilalgursen/liquid-glass)) by Bilal Abdullah Gürşen: the look, the
lens, the constants and the motion of the components come from there. Through it, vetro also
uses [Glisse](https://github.com/0kzh/glisse) for the bezel optics,
[Distortion Waves](https://libraries.dev/waves) for the sweep's wave and
[glimm](https://glimm.dev) for the page's lean. GPUI is by
[Zed Industries](https://github.com/zed-industries/zed). Licences are listed in
[`NOTICE.md`](NOTICE.md); vetro itself is [MIT](LICENSE).
