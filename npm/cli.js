#!/usr/bin/env node
import { mkdir, readFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { basename, join } from 'node:path';
import { parseArgs } from 'node:util';
import { PluginError, loadPlugin, sizes } from './index.js';

const HELP = `Draw a Ferropaper plugin with live data, and save an image for each size a TRMNL has.

It can contact every host the file asks for, and use secrets in PLUGIN_ environment variables.

Usage: npx @ferropaper/testing preview <file> [options]

  --size <size>        Only draw full, tall, wide, quarter or a size such as 1872x1404. Can be repeated
  --widget             Draw its status bar widget instead
  --page <number>      Which page to draw
  --set <name=value>   Choose a setting. Put commas between the values of a list. Can be repeated
  --webhook <file>     What its webhook was sent: the JSON inside merge_variables, or an image
  --shades <number>    2, 4 or 16. The default is 2, for black and white
  --timezone <name>    The default is this computer's
  --data               Print what its data function returned
  --output <folder>    Where to save images. The default is a temporary folder
  --help               Show this`;

class UsageError extends Error {}

function readOptions() {
    try {
        return parseArgs({
            allowPositionals: true,
            options: {
                size: { type: 'string', multiple: true },
                widget: { type: 'boolean' },
                page: { type: 'string' },
                set: { type: 'string', multiple: true },
                webhook: { type: 'string' },
                shades: { type: 'string' },
                timezone: { type: 'string' },
                data: { type: 'boolean' },
                output: { type: 'string' },
                help: { type: 'boolean' },
            },
        });
    } catch (error) {
        throw new UsageError(error.message);
    }
}

function readSize(text) {
    const [, width, height] = /^(\d+)x(\d+)$/.exec(text) ?? [];
    if (!(text in sizes) && !width) throw new UsageError(`--size can't be ${text}. Write it like full or 800x480`);

    return sizes[text] ?? [Number(width), Number(height)];
}

function readChoice(text) {
    const end = text.indexOf('=');
    if (end < 1) throw new UsageError(`--set can't be ${text}. Write it like city=Leeds`);

    return [text.slice(0, end), text.slice(end + 1)];
}

async function main() {
    const { values, positionals } = readOptions();
    const [command, file, ...rest] = positionals;
    if (values.help || command === undefined) {
        console.log(HELP);

        return;
    }
    if (command !== 'preview') throw new UsageError(`There's no command named ${command}`);
    if (!file || rest.length > 0) throw new UsageError('Give the file of one plugin');
    if (values.widget && (values.size || values.page)) throw new UsageError("A widget doesn't have sizes or pages");

    const plugin = await loadPlugin(file);
    const options = {
        fetch: 'live',
        settings: Object.fromEntries((values.set ?? []).map(readChoice)),
        timezone: values.timezone ?? Intl.DateTimeFormat().resolvedOptions().timeZone,
        shades: Number(values.shades ?? 2),
        // The engine reads this as whichever kind the plugin takes.
        webhook: values.webhook && new Uint8Array(await readFile(values.webhook)),
    };
    const output = values.output ?? join(tmpdir(), 'ferropaper');
    await mkdir(output, { recursive: true });

    const name = basename(file).replace(/\.[jt]sx$/, '');
    const runs = values.widget
        ? [['widget', () => plugin.widget(options)]]
        : (values.size?.map(readSize) ?? Object.values(sizes)).map((size) => [
              size.join('x'),
              () => plugin.render({ ...options, size, page: Number(values.page ?? 1) }),
          ]);

    for (const [index, [label, draw]] of runs.entries()) {
        let screen;
        try {
            screen = await draw();
            const path = join(output, `${name}-${label}.png`);
            if (screen.image) await screen.save(path);
            const pages = screen.pages > 1 ? ` (${screen.pages} pages)` : '';
            console.log(`${label}: ${screen.image ? path + pages : `skipped: ${screen.skipped}`}`);
        } catch (error) {
            if (!(error instanceof PluginError)) throw error;
            console.error(`${label}: ${error.message}`);
            process.exitCode = 1;
            screen = error;
        }
        for (const { level, text } of screen.console) console.log(`  console.${level}: ${text}`);
        if (values.data && index === 0) console.log(JSON.stringify(screen.data, null, 2));
    }
}

try {
    await main();
} catch (error) {
    console.error(
        error instanceof UsageError ? `${error.message}. Use --help to see what you can write` : error.message,
    );
    process.exitCode = 1;
}
