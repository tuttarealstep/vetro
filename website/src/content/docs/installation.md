---
title: Installation
description: Add Vetro to a Rust app and configure GPUI for glass rendering.
group: start
order: 1
---

## Prerequisites

Vetro is not published on crates.io yet: an app depends on the GitHub repository or on a local checkout. The examples use the repository’s Rust 1.100 toolchain. Install it with `rustup toolchain install 1.100`, then set up the tools for your platform.

| Platform | Tools |
| --- | --- |
| Windows | Rust MSVC toolchain, C++ build tools, and the Windows SDK. [GPUI Windows guide](https://gpui.rs/docs/platforms/windows/) |
| macOS | Xcode and Metal tools. [GPUI macOS guide](https://gpui.rs/docs/platforms/macos/) |
| Linux | Development libraries for X11 or Wayland and a compatible graphics driver. [GPUI Linux guide](https://gpui.rs/docs/platforms/linux/) |

## Add Vetro to your app

From the directory containing the `vetro` checkout, create a Rust project alongside it.

```sh
cargo +1.100 new vetro-hello
cd vetro-hello
```

Keep the `[package]` section in your project’s `Cargo.toml` and add these dependencies and patches. If the app belongs to a Cargo workspace, put `[patch.crates-io]` in the workspace root manifest and make the paths relative to that location.

```toml
[dependencies]
gpui = "=0.3.0"
gpui_platform = { version = "=0.3.0", default-features = false, features = ["font-kit", "x11", "wayland"] }
vetro = { path = "../vetro/crates/vetro" }

[patch.crates-io]
gpui = { path = "../vetro/patches/gpui" }
gpui_renderer_wgpu = { path = "../vetro/patches/gpui_renderer_wgpu" }
gpui_renderer_d3d11 = { path = "../vetro/patches/gpui_renderer_d3d11" }
gpui_platform_apple = { path = "../vetro/patches/gpui_platform_apple" }
```

Without a local checkout, point the same five entries at the repository instead. Add `rev = "<commit>"` to all of them for a reproducible build.

```toml
[dependencies]
gpui = "=0.3.0"
gpui_platform = { version = "=0.3.0", default-features = false, features = ["font-kit", "x11", "wayland"] }
vetro = { git = "https://github.com/tuttarealstep/vetro" }

[patch.crates-io]
gpui = { git = "https://github.com/tuttarealstep/vetro" }
gpui_renderer_wgpu = { git = "https://github.com/tuttarealstep/vetro" }
gpui_renderer_d3d11 = { git = "https://github.com/tuttarealstep/vetro" }
gpui_platform_apple = { git = "https://github.com/tuttarealstep/vetro" }
```

The `x11` and `wayland` features let a Linux app open a window; without them GPUI runs headless. `font-kit` selects the macOS text system. Each feature is ignored on the other platforms.

The patches add a rendering pass that gives Vetro’s shader access to pixels already drawn in the window. Cargo reads the patch configuration from the app’s workspace root.

Continue to [First window](../first-window/) to add a card and a button to the app.

## Try the desktop gallery

Run the component gallery from the `vetro` repository root.

```sh
cargo run --locked -p vetro --example gallery
```

On Linux, add `--features gpui_platform/x11,gpui_platform/wayland` before `--example gallery`. On macOS, add `--features gpui_platform/font-kit`. With [just](https://github.com/casey/just) installed, `just gallery` adds the right features for you. To try the components in a browser, open [Card](../component/card/) or [Button](../component/button/) in Chrome with WebGPU available.

## Credits

Vetro is a Rust port of [Liquid Glass UI](https://liquidglass.onemorethink.dev) by Bilal Abdullah Gürşen (MIT). The look, the lens and the motion of the components come from it. See [NOTICE.md](https://github.com/tuttarealstep/vetro/blob/main/NOTICE.md) for every third-party source.
