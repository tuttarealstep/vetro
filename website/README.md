# Vetro documentation

The site uses Astro and Markdown pages in `src/content/docs`. Guides have top-level URLs, and component pages use `/component/<slug>/`. Search loads a static index of the guides and components. Open it from the header or press Ctrl+K (Cmd+K on macOS).

The site and previews follow the system color scheme until you choose a theme in the header. The choice is saved in the browser. The component previews load the same Rust WebAssembly module on demand and open the requested story in an iframe. Live previews require WebGPU. The site and demos have been tested in Chrome on Windows.

## Run locally

Install Node.js 22.23.4 or newer and the Rust toolchain for the workspace. From the repository root:

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.130 --locked
cd website
npm ci
npm run dev
```

Open [the local documentation site](http://127.0.0.1:4321/). Set `VETRO_WASM_BINDGEN` to the executable path if it is outside your `PATH`. Running `npm run wasm` refreshes the browser module after editing Rust. `npm run build` stages the module and builds the complete static site under `dist`. `npm run preview` serves that build locally.

On Windows, if your MSVC build shell exports MinGW compilers through `CC` or `CXX`, unset those variables in that shell before starting the site. Cargo also builds host components with MSVC while compiling the browser module.

## Search engines and language models

The build adds, with no extra step:

- `sitemap-index.xml` ([@astrojs/sitemap](https://docs.astro.build/en/guides/integrations-guide/sitemap/)) and `robots.txt`;
- a canonical URL, Open Graph and Twitter card tags (image `public/og.jpg`) and schema.org JSON-LD on every page, set in `src/layouts/SiteLayout.astro`;
- `llms.txt`, `llms-full.txt` and a Markdown copy of every page (`installation.md`, `component/card.md`), made from the built HTML by [astro-llms-md](https://github.com/tfmurad/astro-llms-md). The live preview and the previous/next links are left out (`excludeSelectors` in `astro.config.mjs`, or `data-llms-ignore` on an element). Relative links in the Markdown pages are rewritten to site paths (`scripts/rehype-doc-links.mjs`) so they work from the copies too.

Absolute URLs use `VETRO_DOCS_ORIGIN` and `VETRO_DOCS_BASE`; without them the build assumes `https://tuttarealstep.github.io` and `/`. `npm run preview` does not serve the `.md` and `.txt` files at the `/vetro` base; to check them, serve `dist` with any static server. On a project site, `robots.txt` sits under `/vetro/` where crawlers do not look for it: the sitemap is still found through the `<link rel="sitemap">` of each page and can be submitted to search consoles.

The [For AI agents](src/content/docs/ai.md) page describes these files and the skill in `skills/vetro/SKILL.md`.

## GitHub Pages

To test the static build at the GitHub project URL path, set `VETRO_DOCS_BASE` to `/vetro` for both `npm run build` and `npm run preview`. Open `/vetro/` on the preview server. Leave the variable unset for local development at `/`.

The [GitHub Pages workflow](../.github/workflows/docs-pages.yml) runs only when manually dispatched. When ready to publish, select **GitHub Actions** as the Pages source in the repository settings and run **Publish documentation to GitHub Pages**. The workflow reads the site's origin and base path from Pages and uploads the complete `dist` folder, including the JS and WASM assets.

## Edit the docs

- Add content in the Markdown files. Navigation order, page descriptions, and the optional demo are set in frontmatter.
- The `{{rust:...}}` tokens pull snippets from the first-window example or the Rust source for that component’s live demo.
- The browser entry point lives in `examples/web`. A component slug such as `?demo=card` selects a demo. Save the light and dark screenshots as `public/media/<slug>.png` and `public/media/dark/<slug>.png` so the page can show a preview before starting WebAssembly.
