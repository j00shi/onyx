---
title: Introduction
description: How this example docs site is organized.
---

Welcome! This site is a **scaffold** to show how Astro and [Starlight](https://starlight.astro.build)
work. The content is deliberately generic — none of it documents Onyx itself yet.

## How pages are authored

Every page under `src/content/docs/` becomes a route. Write them in Markdown (`.md`)
or MDX (`.mdx`, Markdown + components). Page metadata lives in the frontmatter block
at the top:

```yaml
---
title: Introduction
description: How this example docs site is organized.
---
```

## Where to go next

- **Markdown & frontmatter** — the plain-text basics.
- **Starlight components** — richer building blocks like tabs and asides.
- **Interactive islands** — adding client-side behavior.

Edit `astro.config.mjs` to change the title, sidebar, or theme.
