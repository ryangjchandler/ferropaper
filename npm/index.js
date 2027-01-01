import { readFile, writeFile } from 'node:fs/promises';
import { basename } from 'node:path';
import { fileURLToPath } from 'node:url';
import { types } from 'node:util';
import { run } from './engine.js';
import { responder } from './responses.js';

/** The space a plugin gets on a TRMNL: a whole screen, its left or right half, its top or bottom half, or a quarter. */
export const sizes = Object.freeze({ full: [800, 480], tall: [400, 480], wide: [800, 240], quarter: [400, 240] });

const WIDGET_SIZE = [772, 28];
const DEVICE = { battery: 80, charging: false, wifi: -58 };
const BIT_DEPTHS = { 2: 1, 4: 2, 16: 4 };

/** Why a plugin couldn't draw anything, as Ferropaper would say it. */
export class PluginError extends Error {
    name = 'PluginError';

    constructor(message, { console, requests, data }) {
        super(message);
        Object.assign(this, { console, requests, data });
    }
}

/** What a plugin drew, and what happened while it did. */
export class Screen {
    constructor(details) {
        Object.assign(this, details);
    }

    async save(file) {
        if (!this.image) throw new Error(`There's nothing to save, because it was skipped: ${this.skipped}`);

        await writeFile(file, this.image);
    }
}

export async function loadPlugin(file) {
    // Test environments such as jsdom have a `URL` and `Uint8Array` of their own, so `instanceof` would miss those...
    const address = file?.href ?? String(file);
    const path = address.startsWith('file:') ? fileURLToPath(address) : address;
    if (!/\.[jt]sx$/.test(path)) throw new TypeError(`A plugin's file ends in .tsx or .jsx, unlike ${path}`);
    const plugin = { filename: basename(path), source: await readFile(path, 'utf8') };

    return {
        render: ({ size = 'full', ...options } = {}) => draw(plugin, { ...options, size, isWidget: false }),
        widget: (options = {}) => draw(plugin, { ...options, size: WIDGET_SIZE, isWidget: true }),
    };
}

async function draw(plugin, options) {
    const {
        size,
        isWidget,
        page = 1,
        settings = {},
        fetch,
        webhook,
        now,
        timezone = 'UTC',
        previous = null,
        secrets = {},
        device = {},
        shades = 2,
        statusBar = false,
    } = options;
    const [width, height] = typeof size === 'string' ? (sizes[size] ?? []) : size;
    const isLength = (length) => Number.isInteger(length) && length > 0 && length <= 4096;
    if (!isLength(width) || !isLength(height)) {
        throw new TypeError(`\`size\` must be ${Object.keys(sizes).join(', ')}, or a width and height in pixels`);
    }
    if (!(shades in BIT_DEPTHS)) throw new TypeError('`shades` must be 2, 4 or 16');
    if (!Number.isInteger(page) || page < 1) throw new TypeError('`page` counts from 1');
    const time = now === undefined ? null : new Date(now).getTime();
    if (Number.isNaN(time)) throw new TypeError('`now` must be a date');

    const job = {
        ...plugin,
        width,
        height,
        page,
        is_widget: isWidget,
        timezone,
        settings,
        secrets: { ...environmentSecrets(), ...secrets },
        previous,
        device: { ...DEVICE, ...device },
        bar_says_updated: statusBar,
        bit_depth: BIT_DEPTHS[shades],
    };
    const sent = types.isUint8Array(webhook) || webhook === undefined ? webhook : Buffer.from(JSON.stringify(webhook));
    const { result, picture, problem, requests } = await run({ job, webhook: sent, now: time }, responder(fetch));
    if (!result) throw new Error(`Ferropaper's engine stopped while it ran ${plugin.filename}: ${problem}`);

    const details = { console: result.messages, requests, data: result.data };
    if (result.problem) throw new PluginError(result.problem, details);

    return new Screen({
        ...details,
        image: picture && Buffer.from(picture),
        width: result.width ?? 0,
        height: picture ? height : 0,
        text: words(result.elements ?? ''),
        pages: result.pages ?? 0,
        skipped: result.skipped ?? null,
        refresh: result.refresh,
    });
}

/** The same variables that Ferropaper reads secrets from. */
function environmentSecrets() {
    return Object.fromEntries(
        Object.entries(process.env)
            .filter(([name]) => name.startsWith('PLUGIN_'))
            .map(([name, value]) => [name.slice('PLUGIN_'.length), value]),
    );
}

/** Every line of text in some SVG, from the first drawn to the last. */
function words(elements) {
    const entities = { '&lt;': '<', '&gt;': '>', '&quot;': '"', '&amp;': '&' };

    return [...elements.matchAll(/<text\b[^>]*>(.*?)<\/text>/gs)]
        .map(([, line]) => line.replace(/<[^>]*>/g, '').replace(/&(?:lt|gt|quot|amp);/g, (entity) => entities[entity]))
        .join('\n');
}
