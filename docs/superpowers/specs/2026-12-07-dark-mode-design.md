# Dark mode

## Why

Admins work in the panel for long stretches, often in dark-themed setups, and a white-only panel is the most-asked-for
gap. Nova ships a theme switcher; Pulsar should match.

## What

- A theme button sits in the header, just left of the account menu, like Nova's. Its icon shows the current choice:
  a monitor for **System**, a moon for **Dark**, a sun for **Light**. Clicking it opens a small menu with Light, Dark and
  System, the current one checked.
- **System** is the default and follows the operating system live (`prefers-color-scheme` change events).
- The choice is saved in the browser (`localStorage`, key `pulsar:theme`), not on the user's account.
- The theme is applied by toggling the `dark` class on `<html>`. A small inline script in the `<head>` of both
  `pulsar-go/views/app.html` and `pulsar-rust/resources/views/app.html` sets it before first paint, so pages never
  flash white. The login page uses the same shell, so it follows too.

## Approaches

- **Saved in the browser (chosen).** UI-only plus one inline script per backend; no protocol, database or API change.
  Someone switching computers picks again.
- **Saved on the user's account.** Follows the user everywhere, but needs a column, a save endpoint and protocol
  changes in both backends. Several times the work for little gain in an admin panel.

## Constraints

- The existing `.dark` palette in `pulsar-ui/src/app.css` stays; it may be tuned where contrast is poor.
- Laravel Cloud look holds in both themes: monochrome, hairlines, colour only for status.
- Both backends get the identical inline script. No protocol change, so no conformance scenario.

## Left to the builder

- Sweep hard-coded colours (amber confirm border in the AI panel, `neutral-*`, `zinc-*`, chart and status dots) and give
  them dark variants or theme tokens.
- Check by eye in both themes: tables, metric charts, badges, popovers, dialogs, the sticky form footer, login.
- Add a rule to `AGENTS.md`: new UI must work in both themes. Mention the switcher in both packages' guides.
