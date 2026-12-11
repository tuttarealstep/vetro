import { unified } from '@astrojs/markdown-remark';
import sitemap from '@astrojs/sitemap';
import { defineConfig } from 'astro/config';
import llms from 'astro-llms-md';
import { rehypeDocLinks } from './scripts/rehype-doc-links.mjs';
import { remarkRustExamples } from './scripts/remark-rust-examples.mjs';

// GitHub Pages passes the real origin and base path (see .github/workflows/docs-pages.yml).
// The fallback is the project's Pages address, so local builds produce the same absolute URLs.
const site = process.env.VETRO_DOCS_ORIGIN || 'https://tuttarealstep.github.io';
const base = process.env.VETRO_DOCS_BASE || '/';

export default defineConfig({
  site,
  base,
  server: { host: '127.0.0.1' },
  trailingSlash: 'always',
  markdown: {
    processor: unified({ remarkPlugins: [remarkRustExamples], rehypePlugins: [[rehypeDocLinks, { base }]] }),
    shikiConfig: {
      themes: { light: 'github-light', dark: 'github-dark' },
      // `language-rust` on <code> keeps the language in the Markdown copies (```rust).
      transformers: [{ code(node) { this.addClassToHast(node, `language-${this.options.lang}`); } }],
    },
  },
  integrations: [
    sitemap(),
    // llms.txt, llms-full.txt and a Markdown copy of every page, made from the built HTML.
    llms({
      siteUrl: new URL(base, site).href.replace(/\/$/, ''),
      name: 'Vetro',
      description:
        'Liquid glass components for GPUI (Rust), drawn by a WGSL shader that bends, frosts and tints what the window drew beneath them. A Rust port of Liquid Glass UI.',
      exclude: ['index.html', 'demos/**'],
      trailingSlash: 'always',
      excludeSelectors: ['[data-wasm-preview]', '.page-links'],
    }),
  ],
});
