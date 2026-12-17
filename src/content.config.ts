import { defineCollection, z } from 'astro:content';
import { glob } from 'astro/loaders';

const docs = defineCollection({
  loader: glob({ pattern: '**/*.md', base: './src/content/docs' }),
  schema: z.object({
    title: z.string(),
    description: z.string(),
    section: z.enum(['architecture', 'ecosystem', 'openkb']),
    order: z.number(),
    badge: z.string().optional(),
  }),
});

export const collections = { docs };
