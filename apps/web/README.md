# Harness website

The site walks through a checkout failure. Readers can change what the team knows at the start, explore each assignment on the map and look up the skills used along the way.

## Local preview

Follow the [workspace setup](../../CONTRIBUTING.md#workspace-tasks), then run `pnpm dev` from the repository root. Open `apps/web/dist/index.html` directly in a browser. The watcher rebuilds the page when the source, artwork generators or shared marks change. Reload after each build. No web server is required.

## Source and artwork

Edit [page content](public/index.html), [styles](public/site.css) and [interactions](public/site.js) in `public/`. Keep shared marks in the [brand package](../../packages/brand/README.md). The build copies them into `dist/brand/`.

The [artwork generators](art/) draw the landscapes and seam in `dist/assets/` and insert the interactive field map into `dist/index.html`. Screens up to 700 px wide use a separate landscape composition. Each build replaces `dist/`, so make changes in the sources.

## Check and publish

Run `pnpm check:web` and `pnpm build:web` from the repository root. Check the built page on narrow and wide screens.

- Try each starting condition. Follow the map and the previous and next links. Verify that the team and skipped assignments agree.
- Use the keyboard to open records, select skills and follow links back to the example. Check reduced motion and confirm the notes, definitions and commands remain readable without JavaScript.
- Compare each copied command pair with the [installation guide](../../docs/installation.md#marketplace-commands). Check links, fonts, artwork and the browser console.

Publish the entire contents of `apps/web/dist/` as the static document root, preserving relative asset paths. The deployed site needs no application server, database or local Harness installation.
