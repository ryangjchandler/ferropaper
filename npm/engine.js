import { MessageChannel, Worker } from 'node:worker_threads';

let worker = null;
let running = 0;

/**
 * Run a plugin once. `respond` answers each request with its `status`, `location` and `body`, or with a `problem`.
 */
export async function run({ job, webhook = null, now = null }, respond) {
    worker ??= start();
    const current = worker;
    const { port1: ours, port2: theirs } = new MessageChannel();
    const signal = new Int32Array(new SharedArrayBuffer(4));
    const requests = [];

    // An idle worker mustn't keep a finished test run open...
    if (running++ === 0) current.ref();

    try {
        return await new Promise((resolve, reject) => {
            const fail = (error) => reject(error);
            current.once('error', fail);
            ours.on('message', async ({ request, ...done }) => {
                if (request === undefined) {
                    current.off('error', fail);
                    resolve({ ...done, requests });

                    return;
                }

                const { milliseconds, ...sent } = JSON.parse(request);
                sent.headers = Object.fromEntries(sent.headers);
                requests.push(sent);
                const { body, ...response } = await answer(respond, sent, milliseconds);
                ours.postMessage({ response, body });
                Atomics.store(signal, 0, 1);
                Atomics.notify(signal, 0);
            });
            current.postMessage({ job: JSON.stringify(job), webhook, now, port: theirs, signal }, [theirs]);
        });
    } finally {
        ours.close();
        if (--running === 0) current.unref();
    }
}

function start() {
    const started = new Worker(new URL('./worker.js', import.meta.url));
    started.unref();
    started.once('exit', () => (worker = null));

    return started;
}

/** Plugins have a limited time to wait, whatever is answering. */
async function answer(respond, request, milliseconds) {
    let timer;
    const timeout = new Promise((resolve) => {
        timer = setTimeout(resolve, milliseconds, { timed_out: true });
    });

    try {
        return await Promise.race([respond(request, AbortSignal.timeout(Math.max(1, milliseconds))), timeout]);
    } catch (error) {
        return { problem: error.message };
    } finally {
        clearTimeout(timer);
    }
}
