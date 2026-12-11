import type { APIRoute } from 'astro';
import { getCollection } from 'astro:content';
import { documentPath } from '../lib/site-path';

export const prerender = true;

function searchableProse(markdown: string): string {
  return markdown
    .replace(/^ {0,3}(`{3,}|~{3,})[^\n]*\n[\s\S]*?^ {0,3}\1[ \t\r]*$/gm, ' ')
    .replace(/<!--[\s\S]*?-->/g, ' ')
    .replace(/\{\{rust:[^}]+\}\}/g, ' ')
    .replace(/\[([^\]]+)\]\([^\n)]*\)/g, '$1')
    .replace(/[|#*_`]+/g, ' ')
    .replace(/\s+/g, ' ')
    .trim();
}

export const GET: APIRoute = async () => {
  const entries = (await getCollection('docs')).sort((a, b) => a.data.order - b.data.order);
  const index = entries.map(({ id, data, body }) => ({
    title: data.title,
    description: data.description,
    kind: data.demo ? 'Component' : 'Guide',
    url: documentPath(id, Boolean(data.demo)),
    text: [data.instruction, searchableProse(body ?? '')].filter(Boolean).join(' '),
  }));

  return Response.json(index);
};
