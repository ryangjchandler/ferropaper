import { types } from 'node:util';

/** Turn a test's `fetch` into a function that answers a plugin's requests. */
export function responder(fetch) {
    if (fetch === 'live') return live;
    if (typeof fetch === 'function') return async (request) => read(await fetch(asRequest(request)), request);

    return async (request) => {
        const found = Object.entries(fetch ?? {}).find(([pattern]) => matches(pattern, request.url));
        if (!found) throw new Error(missing(request));
        const answer = typeof found[1] === 'function' ? await found[1](asRequest(request)) : found[1];

        return read(answer, request);
    };
}

async function live({ url, method, headers, body }, signal) {
    let response;
    try {
        response = await globalThis.fetch(url, { method, headers, body, signal, redirect: 'manual' });

        return await read(response);
    } catch (error) {
        // Leaving out the status means that nothing answered.
        return error.name === 'TimeoutError' ? { timed_out: true } : {};
    }
}

/**
 * A pattern is an address, with or without `https://`, where `*` is anything. It matches whatever the query is, unless it has
 * one of its own.
 */
function matches(pattern, url) {
    const withoutScheme = (address) => address.replace(/^https?:\/\//, '');
    const wanted = /^https?:\/\//.test(pattern) ? url : withoutScheme(url);
    const expression = pattern
        .split('*')
        .map((part) => part.replace(/[\\^$.|?+()[\]{}]/g, '\\$&'))
        .join('.*');

    return [wanted, ...(pattern.includes('?') ? [] : [wanted.split('?')[0]])]
        .flatMap((address) => [address, address.replace(/\/$/, '')])
        .some((address) => new RegExp(`^${expression}$`, 's').test(address));
}

function asRequest({ url, method, headers, body }) {
    return new Request(url, { method, headers, body });
}

async function read(answer, request) {
    if (answer === undefined) throw new Error(missing(request));
    if (answer instanceof Response) {
        // A test can answer several requests with the same one...
        const body = new Uint8Array(await answer.clone().arrayBuffer());

        return { status: answer.status, location: answer.headers.get('location'), body };
    }
    if (types.isUint8Array(answer)) return { status: 200, body: answer };

    return { status: 200, body: Buffer.from(typeof answer === 'string' ? answer : JSON.stringify(answer)) };
}

function missing({ method, url }) {
    return `Nothing in \`fetch\` answers ${method} ${url}. Add a response, or use \`fetch: 'live'\` to send it`;
}
