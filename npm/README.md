# @ferropaper/testing

Test and preview [Ferropaper](https://github.com/ryangjchandler/ferropaper) plugins for TRMNL screens. This runs the same engine as the server, compiled to WebAssembly, so what a test sees is what a device gets. You don't need Rust or a server.

```shell
npm install --save-dev @ferropaper/testing
```

It needs Node.js 22 or later.

## Preview a plugin

```shell
npx @ferropaper/testing preview plugin.tsx
```

This fetches live data, saves an image for each size a TRMNL screen can give a plugin, and prints errors and anything written with `console.log`. Use `--set` to try a setting, as in `--set city=Leeds`, and `--help` for the rest. It allows everything the file asks for, so only run it on a plugin you wrote or have read.

## Test a plugin

Use any test runner, such as Vitest, Mocha, AVA or Bun's. This is Node's own:

```js
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { loadPlugin } from '@ferropaper/testing';

const plugin = await loadPlugin('plugin.tsx');

test('shows the next train', async () => {
    const screen = await plugin.render({
        size: 'quarter',
        settings: { station: 'Leeds' },
        fetch: { 'api.example.com/trains/*': [{ time: '09:15', to: 'York' }] },
        now: '2027-01-01T09:00:00Z',
    });

    assert.match(screen.text, /York/);
});

test('says when the trains are unavailable', async () => {
    await assert.rejects(plugin.render({ fetch: () => new Response('', { status: 503 }) }), /status 503/);
});
```

Jest only loads ES modules, like this package, when you run it with `NODE_OPTIONS=--experimental-vm-modules`.

`render` takes these, and all of them are optional:

- `size` is `full`, `tall`, `wide`, `quarter` or a width and height such as `[1872, 1404]`.
- `settings` has values for the plugin's settings. The rest have their defaults.
- `fetch` says what requests get back, by address. `*` is anything, and a query only matters if you write one. Answer with an object, text, bytes or a `Response`, or use a function to answer every request. Anything without an answer fails, so a test never uses the network by accident. To use it on purpose, write `fetch: 'live'`.
- `now` sets the time, and `timezone` defaults to `UTC`.
- `page` is which page to draw.
- `webhook` is what was last sent to the plugin: an object, or the bytes of an image.
- `previous` is what `data` returned last time.
- `secrets` has the values of its secrets. Any you leave out come from `PLUGIN_` environment variables.
- `shades` is 2, 4 or 16, and defaults to 2 for black and white.
- `statusBar` is whether a status bar says when the screen was updated.

You get back a screen:

- `text` has every line of text, as it was wrapped and shortened. Text that didn't fit ends in `…`.
- `image` is a PNG, and `save(file)` writes it to a file.
- `pages` is how many pages there are.
- `skipped` is why the plugin skipped its turn, or `null`.
- `data`, `console` and `requests` are what it fetched, logged and sent.

When a plugin fails, `render` throws a `PluginError` with the message Ferropaper would show.

To test a status bar widget, call `plugin.widget()`. It takes the same options apart from `size`, `page`, `webhook` and `statusBar`, and a `device` with its `battery`, `charging` and `wifi`.

## Check types

Extend the included `tsconfig.json`, which knows everything Ferropaper gives a plugin, then run `npx tsc`:

```json
{
    "extends": "@ferropaper/testing/tsconfig.json",
    "include": ["plugin.tsx"]
}
```

Include only plugins, because your tests run somewhere with different globals.

## Work on this package

`npm run build` compiles the engine. It needs Rust with the `wasm32-wasip1` target. Then run `npm test`.

To publish a release, change `version` in `package.json` and push to `main`. Do this after changing the engine or the plugin types too, so that tests keep matching the server.

## License

MIT. The engine includes the fonts Inter, Instrument Serif and Tiny5, whose licenses are in `fonts/`.
