# Harness website

The static site follows one request through Ask, Split, Debate, Check and Keep. The teams and model choices are examples. The page runs locally without calling Harness or a model.

## Preview and publish

Follow the [workspace setup](../../CONTRIBUTING.md#workspace-tasks). Run `pnpm dev` from the repository root, open `apps/web/dist/index.html` in a browser and reload after each rebuild.

Edit the [HTML](public/index.html), [CSS](public/site.css) and [renderers and controls](public/site.js) in `public/`. The build copies [shared artwork](../../packages/brand/README.md) into `dist/brand/` and replaces `dist/` on each build.

Run `pnpm build:web` and `pnpm check:web` from the root. Publish the contents of `apps/web/dist/` together, keeping relative paths intact. The host only needs to serve static files.

## Interaction checks

- Start at **Split**. Select a step, drag the scale or swipe across the strands. Tab to the radio group and use arrow keys. Each selection has a text description independent of the canvas.
- Follow **Skip to content** with the keyboard. Open **Skills** and check focus on the heading. Use Escape or **Close** to return.
- Switch install tabs with Left, Right, Home and End. Compare each copied pair with the [marketplace commands](../../docs/installation.md#marketplace-commands). Check that copy feedback is announced and the text stays selectable.

## Layout and motion

Wide screens place the strands above the introduction and controls. Narrow screens stack the introduction, strands and controls. Short, wide screens put the strands beside the text. Resize through a nearly square window and zoom in. Check that notes stay clear of the artwork, controls remain reachable and commands wrap.

Pointer movement parts the strands. Scrolling turns them slightly. After a few idle seconds, the strands settle and the animation loop stops. It also pauses offscreen or in a hidden tab. Reduced motion switches steps immediately.

## Fallback checks

- Disable WebGL 2 and reload. Canvas 2D should draw a simpler version of the same five steps.
- Disable both renderers or simulate a lost graphics context. Check that the [static illustration](public/form.svg) appears and step descriptions still respond to selection.
- Block `site.js` and reload. All five notes, both command pairs and the skill list should remain readable.
