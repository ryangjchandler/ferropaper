// Puts together what the package needs from the rest of the repository.
import { execFileSync } from 'node:child_process';
import { copyFileSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';

const npm = new URL('../', import.meta.url);
const root = new URL('../', npm);

execFileSync(
    'cargo',
    ['build', '--locked', '--profile', 'wasm', '-p', 'ferropaper-wasm', '--target', 'wasm32-wasip1'],
    {
        cwd: root,
        stdio: 'inherit',
    },
);
const { target_directory: target } = JSON.parse(
    execFileSync('cargo', ['metadata', '--format-version', '1', '--no-deps'], { cwd: root, encoding: 'utf8' }),
);
copyFileSync(`${target}/wasm32-wasip1/wasm/ferropaper-wasm.wasm`, new URL('engine.wasm', npm));
copyFileSync(new URL('plugins/ferropaper.d.ts', root), new URL('ferropaper.d.ts', npm));
copyFileSync(new URL('LICENSE.md', root), new URL('LICENSE.md', npm));

// The same options as Ferropaper's own plugins, for whichever files someone includes.
const { compilerOptions } = JSON.parse(readFileSync(new URL('plugins/tsconfig.json', root), 'utf8'));
writeFileSync(
    new URL('tsconfig.json', npm),
    `${JSON.stringify({ compilerOptions, files: ['./ferropaper.d.ts'] }, null, 4)}\n`,
);

// The engine contains the fonts, and their licenses have to come with them.
mkdirSync(new URL('fonts/', npm), { recursive: true });
for (const name of readdirSync(new URL('engine/fonts/', root)).filter((name) => name.endsWith('.txt'))) {
    copyFileSync(new URL(`engine/fonts/${name}`, root), new URL(`fonts/${name}`, npm));
}
