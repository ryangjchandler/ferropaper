// Runs the engine away from the main thread. The engine can't pause, so this waits here for the main thread to answer each
// of its requests.
import { getRandomValues } from 'node:crypto';
import { readFile } from 'node:fs/promises';
import { parentPort, receiveMessageOnPort } from 'node:worker_threads';

const [JOB, WEBHOOK, RESPONSE, RESPONSE_BODY] = [0, 1, 2, 3];
const [RESULT, PICTURE] = [0, 1];
const engine = readFile(new URL('./engine.wasm', import.meta.url)).then((bytes) => WebAssembly.compile(bytes));

class Exit extends Error {}

parentPort.on('message', async ({ job, webhook, now, port, signal }) => {
    const inputs = [];
    const outputs = [];
    inputs[JOB] = Buffer.from(job);
    inputs[WEBHOOK] = webhook;
    let problem = null;
    let log = '';
    let memory;
    const bytes = (pointer, length) => new Uint8Array(memory.buffer, pointer, length);

    try {
        const { exports } = await WebAssembly.instantiate(await engine, {
            ferropaper: {
                length: (input) => inputs[input]?.length ?? -1,
                read: (input, into) => bytes(into, inputs[input].length).set(inputs[input]),
                write: (output, from, length) => (outputs[output] = bytes(from, length).slice()),
                send(from, length) {
                    port.postMessage({ request: Buffer.from(bytes(from, length)).toString() });
                    Atomics.wait(signal, 0, 0);
                    Atomics.store(signal, 0, 0);
                    const { response, body } = receiveMessageOnPort(port).message;
                    inputs[RESPONSE] = Buffer.from(JSON.stringify(response));
                    inputs[RESPONSE_BODY] = body ?? new Uint8Array();
                },
            },
            wasi_snapshot_preview1: system({ memory: () => memory, now, write: (text) => (log += text) }),
        });
        memory = exports.memory;
        exports._start();
    } catch (error) {
        if (!(error instanceof Exit)) problem = [error.message, log.trim()].filter(Boolean).join('\n');
    }

    port.postMessage({
        result: outputs[RESULT] ? JSON.parse(Buffer.from(outputs[RESULT]).toString()) : null,
        picture: outputs[PICTURE] ?? null,
        problem,
    });
    port.close();
});

/** The few parts of WASI that the engine uses. It gets a clock and random numbers, and no files or environment. */
function system({ memory, now, write }) {
    const [SUCCESS, BAD_DESCRIPTOR, NO_ENTRY] = [0, 8, 44];
    const view = () => new DataView(memory().buffer);
    const refuse = () => BAD_DESCRIPTOR;
    const none = (count, size) => {
        view().setUint32(count, 0, true);
        view().setUint32(size, 0, true);

        return SUCCESS;
    };

    return {
        clock_time_get(clock, _precision, into) {
            // Only the date can be set. The engine times plugins with the other clock.
            const time = clock === 0 ? BigInt(Math.round(now ?? Date.now())) * 1_000_000n : process.hrtime.bigint();
            view().setBigUint64(into, time, true);

            return SUCCESS;
        },
        random_get(into, length) {
            getRandomValues(new Uint8Array(memory().buffer, into, length));

            return SUCCESS;
        },
        fd_write(_descriptor, list, count, written) {
            let total = 0;
            for (let index = 0; index < count; index++) {
                const from = view().getUint32(list + index * 8, true);
                const length = view().getUint32(list + index * 8 + 4, true);
                write(Buffer.from(memory().buffer, from, length).toString());
                total += length;
            }
            view().setUint32(written, total, true);

            return SUCCESS;
        },
        proc_exit(code) {
            throw new Exit(`The engine stopped with status ${code}`);
        },
        environ_sizes_get: none,
        environ_get: () => SUCCESS,
        path_open: () => NO_ENTRY,
        path_filestat_get: () => NO_ENTRY,
        fd_prestat_get: refuse,
        fd_prestat_dir_name: refuse,
        fd_fdstat_get: refuse,
        fd_filestat_get: refuse,
        fd_read: refuse,
        fd_readdir: refuse,
        fd_seek: refuse,
        fd_close: refuse,
    };
}
