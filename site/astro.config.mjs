import { defineConfig } from 'astro/config';
import mdx from '@astrojs/mdx';

export default defineConfig({
  site: 'https://badetitou.github.io',
  base: '/fluid-coding-site',
  output: 'static',
  integrations: [mdx()],
});
