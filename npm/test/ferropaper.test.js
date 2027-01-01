import assert from 'node:assert/strict';
import { execFile } from 'node:child_process';
import { mkdtemp, readFile, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { runInNewContext } from 'node:vm';
import { PluginError, loadPlugin, sizes } from '../index.js';

const file = (name) => new URL(`plugins/${name}`, import.meta.url);
const trains = await loadPlugin(file('trains.tsx'));
const list = (count) =>
    Array.from({ length: count }, (_, index) => ({ time: `09:${index + 10}`, to: 'York & <Hull>' }));
const options = (count, more = {}) => ({
    fetch: { 'api.example.com/trains/*': list(count) },
    secrets: { RAIL_KEY: 'test' },
    ...more,
});

/** The width, height and bit depth in a PNG's header. */
const header = (png) => [png.readUInt32BE(16), png.readUInt32BE(20), png[24]];

test('a plugin is drawn from saved responses', async () => {
    const screen = await trains.render(
        options(2, {
            now: '2027-07-01T08:05:00Z',
            timezone: 'Europe/London',
            settings: { station: 'Skipton', limit: 5, lines: ['north', 'south'] },
        }),
    );

    assert.equal(screen.text, 'Trains from Skipton\n09:05\n09:10\nYork & <Hull>\n09:11\nYork & <Hull>');
    assert.deepEqual(header(screen.image), [800, 480, 1]);
    assert.deepEqual(screen.data, { trains: list(2), before: null });
    assert.deepEqual(screen.console, [{ level: 'log', text: 'found 2' }]);
    assert.equal(screen.refresh, 120);
    assert.equal(screen.requests.length, 1);
    assert.equal(screen.requests[0].url, 'https://api.example.com/trains/Skipton?limit=5&lines=north+south');
    assert.equal(screen.requests[0].headers.Authorization, 'Bearer test');
});

test('each size, page and number of shades is drawn', async () => {
    for (const [name, [width, height]] of Object.entries(sizes)) {
        const screen = await trains.render(options(30, { size: name, shades: 4 }));
        assert.deepEqual(header(screen.image), [width, height, 2]);
        assert.ok(screen.pages > 1, name);
    }

    const second = await trains.render(options(30, { page: 2 }));
    assert.match(second.text, new RegExp(`^2/${second.pages}$`, 'm'));
    assert.doesNotMatch(second.text, /09:10/);
});

test('a plugin can skip its turn, and compare with last time', async () => {
    const skipped = await trains.render(options(0));
    assert.equal(skipped.skipped, 'No more trains');
    assert.equal(skipped.image, null);

    const compared = await trains.render(options(1, { previous: { trains: list(3) } }));
    assert.match(compared.text, /^3 before$/m);
});

test('a widget is told about the device', async () => {
    const widget = await trains.widget(options(1, { device: { battery: 15 } }));

    assert.equal(widget.text, '09:10, 15%');
    assert.equal(widget.height, 28);
    assert.ok(widget.width > 50 && widget.width < 200);
});

test('a problem says what Ferropaper would, with the line', async () => {
    const error = await trains
        .render(options(0, { fetch: () => new Response('', { status: 503 }) }))
        .then(assert.fail, (error) => error);
    assert.ok(error instanceof PluginError);
    assert.match(error.message, /^trains\.tsx:\d+:\d+: No trains for Leeds: status 503$/);
    assert.equal(error.requests.length, 1);

    await assert.rejects(trains.render(options(1, { settings: { limit: 51 } })), /limit: Enter 50 or less\./);
    await assert.rejects(trains.render(options(1, { settings: { town: 'York' } })), /no setting named town/);
    await assert.rejects(trains.render(options(1, { secrets: {} })), /PLUGIN_RAIL_KEY/);
});

test('nothing is sent unless a test asks for it', async () => {
    await assert.rejects(
        trains.render(options(1, { fetch: { 'api.example.com/buses': [] } })),
        /Nothing in `fetch` answers GET https:\/\/api\.example\.com\/trains\/Leeds/,
    );
});

test('values from another realm work, as in jsdom', async () => {
    const bytes = runInNewContext('Uint8Array.from(bytes)', { bytes: [...Buffer.from(JSON.stringify(list(1)))] });
    assert.ok(!(bytes instanceof Uint8Array));
    const plugin = await loadPlugin({ href: file('trains.tsx').href });

    assert.match((await plugin.render(options(1, { fetch: { '*': bytes } }))).text, /^09:10$/m);
});

test('redirects follow the permissions', async () => {
    const redirect = (to) => ({
        'api.example.com/trains/Leeds': new Response(null, { status: 302, headers: { location: to } }),
        'api.example.com/moved': list(1),
        'elsewhere.example/*': list(1),
    });

    const screen = await trains.render(options(1, { fetch: redirect('/moved') }));
    assert.equal(screen.requests.length, 2);
    await assert.rejects(
        trains.render(options(1, { fetch: redirect('https://elsewhere.example/trains') })),
        /isn't allowed to contact elsewhere\.example/,
    );
});

test('a webhook and the time can be set, and a runaway plugin is stopped', async () => {
    const sent = await loadPlugin(file('sent.tsx'));
    const [screen, stopped] = await Promise.allSettled([
        sent.render({ webhook: { title: 'Hello' }, now: '2027-01-02T03:04:05Z' }),
        sent.render({ size: 'quarter' }),
    ]);

    assert.equal(screen.value.text, 'Hello on 2027-01-02T03:04:05.000Z');
    assert.match(stopped.reason.message, /ran for more than 1 second/);
    assert.match((await sent.render()).text, /^Waiting/);
});

test('the command saves images', async () => {
    const folder = await mkdtemp(join(tmpdir(), 'ferropaper-'));
    const run = (...options) =>
        new Promise((resolve) => {
            const command = [fileURLToPath(new URL('../cli.js', import.meta.url)), ...options];
            execFile(process.execPath, command, (error, stdout, stderr) =>
                resolve({ status: error?.code ?? 0, stdout, stderr }),
            );
        });

    try {
        const plugin = fileURLToPath(file('sent.tsx'));
        const drawn = await run('preview', plugin, '--size', 'full', '--size', '1872x1404', '--output', folder);
        assert.equal(drawn.stderr, '');
        assert.equal(drawn.status, 0);
        assert.deepEqual(header(await readFile(join(folder, 'sent-1872x1404.png'))), [1872, 1404, 1]);

        const failed = await run('preview', plugin, '--size', 'tall', '--output', folder);
        assert.equal(failed.status, 1);
        assert.match(failed.stderr, /^400x480: sent\.tsx: The plugin ran/);
        assert.equal((await run('preview', plugin, '--set', 'nothing')).status, 1);
    } finally {
        await rm(folder, { recursive: true });
    }
});
