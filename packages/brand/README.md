# Harness brand

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/lockup-dark.svg">
  <img src="assets/lockup.svg" alt="Harness">
</picture>

**Split the work. Keep the thread.** A single stitch joins two panels to form the H.

## Files

The canonical files live in [assets/](assets/). The site build copies them to `apps/web/dist/brand/`.

| File | Use |
| --- | --- |
| [`mark.svg`](assets/mark.svg) | Default mark. Ink on a transparent ground, for light surfaces. |
| [`mark-dark.svg`](assets/mark-dark.svg) | The same mark in paper, for dark surfaces. |
| [`mark-thread.svg`](assets/mark-thread.svg) | Ink panels with a red stitch. Light surfaces, 24 px and up. |
| [`icon.svg`](assets/icon.svg) | Single tile for light and dark surfaces. Used for the site favicon, the [Codex logo and composer icon](../../plugin.json) and the [Claude Code directory icon](../../.claude-plugin/plugin.json). |
| [`icon-180.png`](assets/icon-180.png) | The same icon for iOS home screens. |
| [`lockup.svg`](assets/lockup.svg), [`lockup-dark.svg`](assets/lockup-dark.svg) | Mark and wordmark together. |
| [`wordmark.svg`](assets/wordmark.svg) | Wordmark alone, where the mark already appears nearby. |

Everything is outlined and self-contained. The square marks use a 64 × 64 view box and the icon uses 128 × 128.

## Mark

- Minimum size is 16 px. Below 24 px use one color.
- Leave clear space equal to half the width of one panel.
- Keep the gap around the stitch transparent. It is what makes the H readable.
- Do not rotate, outline, stretch or round the panels. Do not recolor the panels in red, straw or green.
- In the wordmark the H carries the stitch as its crossbar. Do not retype it in a font.
- Write the name as “Harness” in text. This project is not affiliated with Harness Inc.

## Color

| Name | Value | Role |
| --- | --- | --- |
| Paper | `#f1e9d8` | Main ground. Text on ink and green. |
| Ink | `#17190f` | Text, the mark, dark grounds. |
| Thread | `#d5362b` | The thread and nothing else. |
| Green | `#1d5a46` | Fields, confirmations and the Codex plugin accent. |
| Straw | `#dba936` | Selection, one loud section at a time. |
| Thread, for text | `#b3271d` | Small red text or red buttons on paper. |

Reserve red for the thread and its related actions. Thread red has a contrast ratio of 3.96:1 on paper and 3.71:1 on ink. Use it for graphics. For small red text on paper, use `#b3271d`.

## Type

- Use **Brygada 1918** at 500 for tightly set headings and short statements.
- Use **Schibsted Grotesk** at 400 and 600 for body copy and controls.
- Use **DM Mono** for commands, paths and records.

All three are subset in [apps/web/public/fonts/](../../apps/web/public/fonts/) under the SIL Open Font License. Keep the license files with them.

## Artwork

The landscape, the seam and the field map are original and drawn by code from one element, a stitch. Fields are separate pieces of work. The red seam is the only thing that crosses them. Do not add node diagrams, gradients or drop shadows to it.

See the [website guide](../../apps/web/README.md#source-and-artwork) for the generators and their output.
