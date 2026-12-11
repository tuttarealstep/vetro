# vetro: notes for contributors and coding agents

vetro is a set of liquid glass components for GPUI, ported from
[Liquid Glass UI](https://liquidglass.onemorethink.dev) (MIT). Read [`README.md`](README.md)
first: it shows every component and its current gaps. This file covers how the repository is
put together and the rules for changing it.

## Layout

| Path | What it is |
| --- | --- |
| `crates/vetro-core` | The pure part: springs, colours, the lens and its parameters, styles, the state machines of the components. No GPUI, tested without a window. |
| `crates/vetro` | The GPUI components (`src/*.rs`), the WGSL shaders (`src/shaders/`), the examples (`examples/gallery.rs`, `examples/first_window.rs`) and the tests (`tests/`, with `tests/support` for the headless app). |
| `examples/web` | The WebAssembly entry point behind the documentation's live previews (`vetro-web`, not published). |
| `patches/` | GPUI 0.3.0 and its renderers with the backdrop primitive. Excluded from the workspace, applied through `[patch.crates-io]`. |
| `website/` | The documentation site (Astro). Component pages in `src/content/docs/*.md`; `llms.txt`, `llms-full.txt`, a `.md` copy of each page and the sitemap are generated at build time. |
| `skills/vetro/` | The skill for agents that *use* vetro in an app (`npx skills add tuttarealstep/vetro`). Keep its install block and component table in step with the README and the docs. |
| `docs/img/` | The README's screenshots. |

## Rules

- **The look comes from Liquid Glass UI.** Constants, springs and shader maths are ported
  as they are; do not retune them by eye. When a behaviour differs from the original, say so in
  the component's row of the README's comparison table.
- **`vetro-core` does not depend on GPUI.** Anything that can be computed without a window
  (motion, geometry, hit-testing, text editing) goes there, with unit tests.
- **`patches/` changes only for the backdrop primitive.** Keep the change as small as
  possible, keep it working on all three desktop renderers (wgpu, Direct3D 11, Metal) and the
  web, and update `patches/README.md`. Moving to another GPUI version is its own commit.
- **Shaders are checked by `tests/shaders.rs`** (naga parses and validates each WGSL file
  with the backdrop prelude); a new shader gets a test there.
- **Screenshots are tests.** `tests/gallery.rs` renders the components headless (lavapipe works
  without a GPU) into `target/gallery/` and asserts what can be measured. A visible change gets
  a screenshot or an assertion there; refresh the matching `docs/img/*.jpg` when the README
  picture is out of date.
- **The docs pull code from the examples.** `website/scripts/remark-rust-examples.mjs` replaces
  `{{rust:<slug>}}` in a page with the code between `// docs:start <slug>` and
  `// docs:end <slug>` in `examples/web/src/*.rs` (or `crates/vetro/examples/first_window.rs`
  for `card`, `button` and `first-window`). Do not rename or remove a marker without updating
  the page; the site build fails on a missing one.
- **A new component** needs: the component and its `vetro-core` part, tests, a row in the README's
  component list and comparison table, a story in `examples/web`, a page in
  `website/src/content/docs/` with light and dark preview images in `website/public/media/`,
  and a row in the skill's table (`skills/vetro/SKILL.md`).
- **Frontmatter of the docs pages is YAML**: quote a value that contains `: ` (the site build
  fails otherwise).
- **Text:** identifiers, docs and commit messages in English. The README describes behaviour in
  plain words (what the person sees), not implementation.
- **Rust and GPUI versions** are pinned (`rust-toolchain.toml`, `gpui = "=0.3.0"` through the
  patch). Bump them only in a dedicated commit.

## Commands

| Command | What it does |
| --- | --- |
| `just check` | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`. Must pass before a merge. |
| `just gallery` / `just first-window` | Run an example in a window (adds the Linux display-server or macOS font features). |
| `just shots` | Only the screenshot tests. |
| `cd website && npm ci && npm run dev` | The documentation site with the WebAssembly previews (needs `wasm32-unknown-unknown` and `wasm-bindgen-cli` at the version in `Cargo.lock`; see `website/README.md`). |

On Debian or Ubuntu the system libraries are listed in the README's Develop section. The CI
workflow (`.github/workflows/ci.yml`) and the Pages workflow run only when dispatched by hand:
`just check` locally is the gate.

## Commits and pull requests

Small commits whose message says what changes for the person using the component (for example
"Toast: swipe sideways to dismiss"). One branch per piece of work, pull requests towards `main`.
