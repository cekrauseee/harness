# Harness brand

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/lockup-dark.svg">
  <img src="assets/lockup.svg" alt="Harness">
</picture>

Two panels and a diagonal stitch form the H. The [shared artwork](assets/) uses paths for both the symbol and the lettering. The site build copies these files to `apps/web/dist/brand/`.

## Shared artwork

| Asset | Use |
| --- | --- |
| [Mark](assets/mark.svg) and [dark background variant](assets/mark-dark.svg) | Single-color symbols in ink `#17190f` and paper `#f1e9d8`. |
| [Two-color mark](assets/mark-thread.svg) | Ink panels with a red stitch in `#d5362b`. |
| [Square icon](assets/icon.svg) | A 128 × 128 tile for both themes, the site favicon, [Codex listing and composer](../../plugin.json) and [Anthropic directory](../../.claude-plugin/plugin.json). |
| [Touch icon](assets/icon-180.png) | A 180 × 180 PNG for home screens. |
| [Light](assets/lockup.svg) and [dark](assets/lockup-dark.svg) lockups | The mark and outlined wordmark together. |
| [Wordmark](assets/wordmark.svg) | The outlined name alone. |

## Website

The [site header](../../apps/web/public/index.html) pairs the shared mark with “Harness” set in Schibsted Grotesk. The same sans serif carries headings, body text and controls. DM Mono sets the install commands. Keep the [Schibsted Grotesk](../../apps/web/public/fonts/OFL-schibstedgrotesk.txt) and [DM Mono](../../apps/web/public/fonts/OFL-dmmono.txt) SIL Open Font License files with their fonts.

The [site palette](../../apps/web/public/site.css) uses a light gray ground `#eef0ef`, dark text `#14171a` and red `#e6331f` for the request and step marker. The Codex plugin retains its green accent `#1d5a46`.

See the [website guide](../../apps/web/README.md) for preview and publishing.
