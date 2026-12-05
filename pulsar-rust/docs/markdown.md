# Markdown

`Field::markdown("Notes", Car::notes)` stores Markdown in a column. Admins edit the source in a textarea. The detail
page shows the rendered HTML when the panel has a renderer, and the plain source otherwise.

## Rendering with laravel-markdown

Turn on the `spatie-markdown` feature and call `.markdown()` on the provider:

```toml
panel = { version = "...", features = ["spatie-markdown"] }
```

```rust
panel::PanelServiceProvider::new()
    .resource::<CarsResource>()
    .markdown()
```

It renders with [laravel-markdown](https://crates.io/crates/spatie-laravel-markdown)'s safe defaults: raw HTML in the
source is escaped and unsafe links such as `javascript:` never reach the page.

## Your own renderer

`.markdown_renderer(|source: String| async move { ... })` installs any async function returning
`laravel::Result<String>`. Whatever it returns is inserted into the detail page as HTML, so it must sanitise its
output.
