import { defineConfig } from 'astro/config';
import tailwindcss from '@tailwindcss/vite';

export default defineConfig({
  site: 'https://sandikodev.github.io',
  base: '/subpixel',
  output: 'static',
  vite: {
    plugins: [tailwindcss()],
  },
});
