---
name: writing-ferropaper-plugins
description: Writes, previews and publishes plugins for Ferropaper, the self-hosted TRMNL server. Use when asked to show something on a TRMNL or e-ink screen with Ferropaper, to create or change a Ferropaper plugin, screen or status bar widget, or to port a TRMNL recipe to one. Not for changing the Ferropaper server itself.
---

# Writing Ferropaper Plugins

A plugin is one TypeScript file with a single `export default definePlugin({ ... })`. It looks like React but isn't: there are no hooks, events, CSS, HTML elements or imports. Ferropaper runs it in a small JavaScript engine, lays out what it returns and draws a black and white image.

## Where to work

Work in a checkout of Ferropaper, which has the types, the examples and the preview command. If the plugin belongs in another repository, clone Ferropaper outside it with `git clone --depth 1 https://github.com/ryangjchandler/ferropaper`, write the file in the clone's `plugins/`, and copy it across once it's finished. The clone needs Rust, but no database or `.env`.

Read these before you write anything:

- `plugins/ferropaper.d.ts` has every option, component and global function. Anything that isn't there or in plain JavaScript doesn't exist.
- The "Plugins" section of `README.md` explains settings, permissions, webhooks, pages, widgets and publishing.
- The example closest to the plugin you're writing. In `plugins/`: `weather.tsx` for a forecast and icons, `custom-text.tsx` for a few words, `battery.tsx` for a widget. Ferropaper 0.0.1 came with more, at `https://raw.githubusercontent.com/ryangjchandler/ferropaper/v0.0.1/plugins/<name>.tsx`: `hacker-news` for a list, `stocks` for numbers and charts, `tube-status` for what's up or down and a setting with several choices, `rss` for XML and an address someone enters, `image` for pictures.

## Steps

1. Request the real data with `curl` first, and write the types from the response. Prefer a source that needs no key.
2. Write `plugins/<name>.tsx`. The name is lowercase words with dashes, and it's what people pick the plugin by. The title on the screen comes from `<Frame>`.
3. Check the types. In a checkout with `node_modules`, run `npx vp check --fix plugins/<name>.tsx`, which formats it too, then `npm run types:check`. In a fresh clone, run `npx -y -p typescript@5 tsc --noEmit -p plugins`.
4. Run `cargo run --quiet -- plugin:preview plugins/<name>.tsx`. It prints errors with their line, anything from `console.log`, and the path of an image for each size a plugin can have: 800x480, 400x480, 800x240 and 400x240. Images are named after the file, so choose a folder with `--output` to keep several cases. The first build takes a few minutes.
5. Open all four images and look at them. The types and a clean exit say nothing about the layout. Fix text that is cut short, overlaps or runs off an edge, and large gaps that a better layout would fill. A short list leaving room below it is fine.
6. Preview the cases that break a layout too: the longest text, no results, and each setting that changes what is drawn. For a case the source isn't in right now, copy the plugin to a scratch folder and make the copy's `data` use a saved response instead of `fetch`.

The preview command's options are in `--help`. The ones you need most are `--set name=value` for a setting, `--data` to print what `data` returned, `--page 2`, `--widget`, and `--webhook <file>` for what a webhook was sent. It gives the file every permission it asks for, so read a plugin someone else wrote before you preview it.

## Layout

- Say what text is for with `size="display"`, `title`, `heading`, `body` or `detail`, and let Ferropaper choose the pixels. It wraps and shortens that text to fit. A `size` in pixels turns this off.
- Start with `<Frame title>`, which adds the margin, the title and the page number. Without it, give the outer `<Column>` a `padding` of 24.
- Put repeated items in a `<List>`. It shows as many as fit, and the device's button turns its pages, so pass everything worth reading instead of slicing it to fit one size, with what matters most first. A wide list can use two columns, so each item has to read well at half the width.
- In a `<Row>`, wrap the long part in `<Column grow={1}>`. Otherwise the short part beside it is shortened too.
- Put words in a `<Text>`. A `<Row>` or `<Column>` can't hold a string, so write `{name !== '' && <Text>…</Text>}` and not `{name && …}`, which can leave an empty one.
- Branch on `width` and `height` only to show something different in a small space, as the `stocks` example does. Don't use them to choose text sizes.
- There is only black and white. Show emphasis with size, a border, or white text on a black background, and never with color or opacity.
- Draw icons with `<svg>`. The fonts have no emoji or Chinese, Japanese and Korean characters, and the preview warns about each one that's missing.

## Data

- Fetch in `data`, never in `render`. Return only what `render` needs, as plain JSON: a `Date`, `Map` or function doesn't survive.
- Put `data` before `render` in the object, or TypeScript can't tell what `render` receives.
- Check `response.ok` and throw an `Error` that says what someone could do about it. They see that message, so never put a secret or a full address in it.
- When there's nothing worth a screen, call `skip('No trains today')` and the playlist moves on. Throw only when something is wrong.
- Set `refresh` to how often the source really changes. 15 minutes suits most, and a daily source can wait hours.
- Write `settings`, `permissions` and `webhook` out in full as literal values. Ferropaper reads them without running the file, so a variable or a spread there is an error.
- Handle an empty list from a setting with several choices, since people can choose none.
- List every host in `permissions.hosts`, including those a redirect leads to.
- Put a key or token in `permissions.secrets` and send it in a header with `secret('NAME')`. It can't go in a URL or a body, and a setting isn't private.

## The engine

- `Intl`, `URL`, `URLSearchParams`, `DOMParser`, `crypto` and timers don't exist. `toLocaleString` ignores its locale. Build addresses with `encodeURIComponent`, and format numbers and read XML yourself, as the `stocks` and `rss` examples do.
- Format every date with `date(value, '%-d %b, %H:%M')`, which uses the screen's time zone. It takes `'now'`, `2026-12-26`, or a timestamp with an offset or `Z`, and not a `Date`, so pass `new Date(ms).toISOString()`. The getters on a `Date` are in the server's time zone.
- The plugin's own code can run for one second. All of its requests together can take ten.

## Finishing

Tell the person what the plugin contacts and which secrets it needs, and show them the previews. In Ferropaper they add it to a screen, where a plugin from `plugins/` waits until they select **Allow**. Leave that choice to them. A secret goes in an environment variable named `PLUGIN_` and the secret's name.

To publish it instead, follow "Publishing a plugin" in the README: `plugin.tsx` in a public GitHub repository, with a release. Ask before you create either.
