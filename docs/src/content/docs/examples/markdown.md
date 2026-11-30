---
title: Markdown & frontmatter
description: The plain-text building blocks every page is made of.
---

Astro renders standard Markdown, so most of this will feel familiar. This page is a
quick tour of the basics.

## Headings build the page outline

The `##` and `###` headings on a page automatically become the "On this page" table
of contents on the right.

## Text formatting

You get **bold**, _italic_, `inline code`, ~~strikethrough~~, and [links](https://astro.build).

> Blockquotes are handy for callouts or citations.

## Lists

- Unordered items
- Nested too
  - like this
1. Ordered steps
2. In sequence

## Tables

| Feature     | Markdown | MDX |
| ----------- | :------: | :-: |
| Headings    |    ✅    | ✅  |
| Components  |    ❌    | ✅  |
| Frontmatter |    ✅    | ✅  |

## Code blocks

Fenced code blocks are syntax-highlighted and get a copy button automatically:

```rust
fn main() {
    println!("Hello from a highlighted code block");
}
```

## Frontmatter

The YAML block at the very top of this file sets the page `title` and `description`.
Starlight reads those to build the `<title>` tag, the heading, and social previews.
