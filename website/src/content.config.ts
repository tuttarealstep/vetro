import { defineCollection } from 'astro:content';
import { glob } from 'astro/loaders';
import { z } from 'astro/zod';
import { docSections } from './lib/doc-sections';

const docs = defineCollection({
  loader: glob({ base: './src/content/docs', pattern: '*.md' }),
  schema: z.object({
    title: z.string(),
    description: z.string(),
    group: z.enum(Object.keys(docSections) as [keyof typeof docSections, ...(keyof typeof docSections)[]]),
    order: z.number(),
    demo: z.string().regex(/^[a-z]+(?:-[a-z]+)*$/).optional(),
    instruction: z.string().optional(),
  }),
});

export const collections = { docs };
