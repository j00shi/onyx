// @ts-check
import { defineConfig } from 'astro/config';
import starlight from '@astrojs/starlight';

// Deployed to GitHub Pages at https://j00shi.github.io/onyx/, so set `site` + `base`.
// https://astro.build/config
export default defineConfig({
	site: 'https://j00shi.github.io',
	base: '/onyx',
	integrations: [
		starlight({
			title: 'Onyx Docs',
			social: [{ icon: 'github', label: 'GitHub', href: 'https://github.com/j00shi/onyx' }],
			sidebar: [
				{
					label: 'Start here',
					items: [{ label: 'Introduction', slug: 'start/introduction' }],
				},
				{
					label: 'Astro examples',
					items: [
						{ label: 'Markdown & frontmatter', slug: 'examples/markdown' },
						{ label: 'Starlight components', slug: 'examples/components' },
						{ label: 'Interactive islands', slug: 'examples/islands' },
					],
				},
				{
					// The live app is served at /onyx/app/ by the Pages deploy (not in local dev).
					// Starlight prepends `base`, so write the path without it.
					label: 'Launch the app ↗',
					link: '/app/',
					attrs: { target: '_blank', rel: 'noopener' },
				},
			],
		}),
	],
});
