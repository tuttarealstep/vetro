# Third-party work in vetro

vetro is a Rust port of [Liquid Glass UI](https://liquidglass.onemorethink.dev) by Bilal Abdullah
Gürşen. Its look, lens, constants and motion come from that library.

| What | Where in vetro | Source | Licence |
| --- | --- | --- | --- |
| The glass: lens shader, its constants, springs, the components' look and motion | `crates/vetro/src/shaders/glass.wgsl`, `crates/vetro/src/shaders/knob.wgsl`, `crates/vetro-core` | [Liquid Glass UI](https://liquidglass.onemorethink.dev) ([source](https://github.com/bilalgursen/liquid-glass)), Bilal Abdullah Gürşen | MIT |
| The bezel optics | `glass.wgsl` (bezel bend and rim shine) | [Glisse](https://github.com/0kzh/glisse), Kelvin Zhang, via Liquid Glass UI | [MIT](LICENSE) |
| The sweep's wave: its timeline and its shader | `crates/vetro-core/src/wave.rs`, `crates/vetro/src/shaders/wave.wgsl` | [Distortion Waves](https://libraries.dev/waves), Jakub Antalik, via Liquid Glass UI | MIT |
| The page's lean before the sweep | `crates/vetro/src/shaders/gather.wgsl`, `crates/vetro-core/src/gather.rs` | [glimm](https://glimm.dev), Noman Ijaz, via Liquid Glass UI | [MIT](LICENSE) |
| GPUI and its desktop renderers, with the backdrop patch | `patches/gpui`, `patches/gpui_renderer_*`, `patches/gpui_platform_apple` | [Zed](https://github.com/zed-industries/zed), Zed Industries | Apache-2.0 |
| IBM Plex Sans (the browser demo's font) | `examples/web/fonts` | [IBM Plex](https://github.com/IBM/plex), IBM | SIL OFL 1.1 |

The ports keep the original constants: the look comes from them. The root [MIT license](LICENSE)
includes the Liquid Glass UI, Glisse and glimm copyright notices. The Distortion Waves notice
is in [wave.rs](crates/vetro-core/src/wave.rs). The GPUI and IBM Plex license notices are in
`patches/*/LICENSE-APACHE` and [the font license](examples/web/fonts/license.txt).

The crates in `patches/` are GPUI 0.3.0 as published on crates.io, modified by the vetro
contributors to add the backdrop primitive; [`patches/README.md`](patches/README.md) describes
the changes.
