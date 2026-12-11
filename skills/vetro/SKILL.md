---
name: vetro
description: Build liquid glass interfaces in Rust GPUI apps with vetro (cards, buttons, switches, sliders, tabs, menus, selects, popovers, dialogs, toasts, inputs, search, date reels, slide to confirm, the sweep page transition). Use when a GPUI app needs glass UI, when the user mentions vetro or Liquid Glass UI in Rust, or when adding one of these components to a GPUI view.
---

# vetro

vetro is a set of liquid glass components for [GPUI](https://www.gpui.rs) (Rust), drawn by a
WGSL shader that reads what the window drew beneath them. It is a port of Liquid Glass UI.

Documentation: https://tuttarealstep.github.io/vetro/ — the index for models is
https://tuttarealstep.github.io/vetro/llms.txt, every page is also available as Markdown
(`https://tuttarealstep.github.io/vetro/component/<slug>.md`), and
https://tuttarealstep.github.io/vetro/llms-full.txt holds everything in one file. Read the
component's page before using a method you have not seen in it.

## Rules

1. **Use the components; never reimplement the glass.** Do not write your own blur, shader or
   "frosted" `div` with transparency. A glass look in a GPUI app comes from a vetro component.
2. **Do not copy or edit vetro's source or `patches/`.** Depend on the repository and configure
   behaviour through the builder methods.
3. **The patch is mandatory and goes in the workspace root.** Without it vetro does not compile
   (it uses `Window::paint_backdrop`, which stock GPUI lacks).
4. **Draw the backdrop before the glass, in the same window.** The glass bends what was painted
   under it. A flat background makes the effect subtle; that is expected.
5. **Ask before choosing between similar components** only if the request is really ambiguous;
   otherwise follow the table below.

## Install

vetro is not on crates.io. In the `Cargo.toml` at the **workspace root**:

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

- If the app already depends on another GPUI version, tell the user: vetro needs exactly GPUI
  0.3.0 with this patch.
- `x11`/`wayland` are needed for a window on Linux (without them GPUI runs headless);
  `font-kit` is the macOS text system. Keep them.
- Add the same `rev = "…"` to all five git entries when the user wants a pinned build.

## Set up once

```rust
use vetro::{GlassPage, Rgb};

// In the application's run closure, before opening windows: the colour of the page the glass lies on.
cx.set_global(GlassPage(Rgb::hex(0xf2f2f5)));
```

Layers that must read the whole window go **last** in the root element:
`GlassToaster::new()` (for `vetro::toast`) and `GlassPageTurn::new()` (for the sweep).

## Choosing a component

| The user wants | Use | Docs slug |
| --- | --- | --- |
| A glass panel or surface | `GlassCard` | `card` |
| A button | `GlassButton` (`.tinted(Rgb::hex(..))` for a coloured one) | `button` |
| A button for async work with pending/success states | `GlassActionButton` + `ActionHandle::succeed/fail` | `action-button` |
| Related actions in one body | `GlassButtonGroup` | `button-group` |
| A destructive or irreversible action behind a gesture | `GlassSlideToConfirm` + `SlideHandle` | `slide-to-confirm` |
| A status label | `GlassBadge` | `badge` |
| On/off | `GlassSwitch` | `switch` |
| Checked/unchecked | `GlassCheckbox` | `checkbox` |
| A number in a range | `GlassSlider` | `slider` |
| One of a few views or ranges | `GlassTabs` | `tabs` |
| A text field | `GlassInput` (`.invalid`, `.error`) | `input` |
| Search over several sources | `GlassSearch` + `SearchLayer` | `search` |
| Pick a value from a list | `GlassSelect` | `select` |
| A date and/or time | `GlassDateReel` + `ReelDate` | `date-reel` |
| A list of commands | `GlassMenu` + `MenuItem` | `menu` |
| Custom content anchored to a button | `glass_popover` + `PopupHandle` | `popover` |
| A modal decision | `GlassDialog` + `DialogAction` | `dialog` |
| A transient notification | `GlassToaster` + `vetro::toast(cx, Toast::new(..))` | `toast` |
| FAQ-style expanding tiles | `GlassAccordion` | `accordion` |
| Compact pills that expand into cards | `GlassPillAccordion` | `pill-accordion` |
| A page transition after an action | `GlassPageTurn` + `GlassActionButton::sweep(SweepFrom::Control, change)` | `sweep` |

## Patterns

Every interactive component takes a stable element id as its first argument
(`GlassSwitch::new("wifi")`): keep it the same across renders. Components keep their own state
and follow the value you pass when it changes; report changes through `on_change`/`on_select`
and store them in your view, then call `cx.notify()`.

```rust
// Inside `impl Render for Settings { fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) … }`
let view = cx.entity();
GlassSwitch::new("wifi").checked(self.wifi).label("Wi-Fi").on_change(move |on, _, cx| {
    view.update(cx, |this, cx| {
        this.wifi = on;
        cx.notify();
    })
});
```

Async work with an action button (the `cx.update` in the task returns `()`, do not call `.ok()`):

```rust
GlassActionButton::new("deploy", "Deploy").pending_label("Deploying…").success_label("Deployed")
    .on_action(|done, _, cx| {
        cx.spawn(async move |cx| {
            let ok = deploy().await;
            cx.update(|cx| if ok { done.succeed(cx) } else { done.fail(cx) });
        })
        .detach();
    });
```

Callbacks take the value itself, not an event: `on_change(|value, window, cx|)`,
`on_select(|index, window, cx|)`, `on_action(|handle, window, cx|)`. `cx.listener(...)` fits only
`GlassButton::on_click`, whose first argument is a `&ClickEvent`; elsewhere capture the view's
`Entity` as above.

## Before you finish

- `cargo build` succeeds with the patch in the workspace root.
- The glass sits over something drawn earlier in the same window.
- Toaster and page turn, if used, are the last children of the root.
