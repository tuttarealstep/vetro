import { basename } from 'node:path';

// Turns relative links in a docs page (`../button/`) into site paths (`/vetro/component/button/`),
// so they still lead to the right page from the Markdown copy, which lives at another depth.
export function rehypeDocLinks({ base = '/' } = {}) {
  const root = base.endsWith('/') ? base : `${base}/`;
  return (tree, file) => {
    const frontmatter = file.data.astro?.frontmatter ?? {};
    const page = new URL(`${root}${frontmatter.demo ? 'component/' : ''}${basename(file.path, '.md')}/`, 'https://vetro.invalid');
    const visit = (node) => {
      const href = node.type === 'element' && node.tagName === 'a' ? node.properties?.href : undefined;
      if (typeof href === 'string' && href.startsWith('.')) {
        const target = new URL(href, page);
        node.properties.href = `${target.pathname}${target.hash}`;
      }
      node.children?.forEach(visit);
    };
    visit(tree);
  };
}
