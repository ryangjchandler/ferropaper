// JSX compiles to calls to `h`. Elements become plain objects, which Rust lays out and draws.
globalThis.h = (type, props, ...children) => {
    const flat = children.flat(Infinity).filter((child) => child != null && typeof child !== 'boolean');

    if (typeof type === 'function') return type({ ...props, children: flat });
    if (typeof type !== 'string') throw new TypeError('This component is not defined');

    return { type, props: props ?? {}, children: flat.map((child) => (child.type ? child : String(child))) };
};

globalThis.Fragment = ({ children }) => children;

// Only TypeScript needs this, to work out each function's types from the rest.
globalThis.definePlugin = (plugin) => plugin;

// Layout components are elements that Rust knows how to place.
globalThis.Row = 'Row';
globalThis.Column = 'Column';
globalThis.Text = 'Text';
globalThis.Frame = 'Frame';
globalThis.List = 'List';
globalThis.Chart = 'Chart';

// An image that fills a box, cropped from its middle or whole.
globalThis.Image = ({ src, width, height, fit = 'cover', position = 'center', background = 'white' }) => {
    if (!(width > 0 && height > 0)) throw new TypeError('<Image> needs a `width` and `height` in pixels');
    const y = { top: 'YMin', center: 'YMid', bottom: 'YMax' }[position];
    const preserveAspectRatio = { cover: `xMid${y} slice`, contain: `xMid${y} meet`, fill: 'none' }[fit];

    return h(
        'svg',
        { width, height },
        h('rect', { width, height, fill: background }),
        src && h('image', { href: src, width, height, preserveAspectRatio }),
    );
};

const describeValue = (value) => {
    if (typeof value === 'string') return value;
    if (value instanceof Error) return `${value.name}: ${value.message}`;

    try {
        return JSON.stringify(value) ?? String(value);
    } catch {
        return String(value);
    }
};

globalThis.console = Object.fromEntries(
    ['debug', 'log', 'info', 'warn', 'error'].map((level) => [
        level,
        (...values) => __log(level, values.map(describeValue).join(' ')),
    ]),
);

const describeRequest = (url, { method = 'GET', headers = {}, body } = {}) =>
    JSON.stringify({ url, method, headers, body });

globalThis.fetchImage = async (url, options) => __fetchImage(describeRequest(url, options));

globalThis.fetch = async (url, options) => {
    const [status, body] = __fetch(describeRequest(url, options));

    return {
        status,
        ok: status >= 200 && status < 300,
        text: async () => body,
        json: async () => JSON.parse(body),
    };
};

class Skip {
    constructor(reason) {
        this.__skip = String(reason);
    }
}

globalThis.skip = (reason = 'It has nothing to show') => {
    throw new Skip(reason);
};

let page = 1;
let pageCount = 1;

globalThis.pages = (count) => {
    if (!(Number.isInteger(count) && count >= 1)) throw new TypeError('`pages` needs how many there are');
    pageCount = Math.max(pageCount, count);

    return Math.min(page, count);
};

// `data` can skip too, so what it stores says so until it runs again.
const orSkip = async (run) => {
    try {
        return await run();
    } catch (error) {
        if (error instanceof Skip) return error;
        throw error;
    }
};

globalThis.__data = async ({ data, refresh = 300 }, screen, previous) => {
    if (!Number.isFinite(refresh) || refresh <= 0) throw new TypeError('`refresh` must be a number of seconds');

    return JSON.stringify({
        data: data
            ? ((await orSkip(() =>
                  data({ ...screen, device: undefined, updated: null, previous: JSON.parse(previous) }),
              )) ?? null)
            : null,
        refresh,
        has_data: data !== undefined,
    });
};

globalThis.__render = async ({ render }, screen, data) => {
    if (typeof render !== 'function') throw new TypeError('The plugin needs a `render` function');

    const { data: stored, page: wanted, updated } = JSON.parse(data);
    page = wanted;
    const drawn = await orSkip(() => (stored?.__skip ? skip(stored.__skip) : render(stored, { ...screen, updated })));
    if (drawn instanceof Skip) return JSON.stringify({ skip: drawn.__skip });

    return JSON.stringify({ nodes: [drawn].flat(Infinity).filter((node) => node?.type), pages: pageCount });
};

globalThis.__widget = async ({ widget }, screen, data) => {
    if (typeof widget !== 'function') throw new TypeError('The plugin needs a `widget` function');

    const { data: stored, updated } = JSON.parse(data);
    const drawn = await orSkip(() => (stored?.__skip ? skip(stored.__skip) : widget(stored, { ...screen, updated })));
    if (drawn instanceof Skip) return JSON.stringify({ skip: drawn.__skip });

    const nodes = [drawn]
        .flat(Infinity)
        .filter((node) => node != null && typeof node !== 'boolean' && node !== '')
        .map((node) => (node.type ? node : h(Text, null, node)));

    return JSON.stringify(nodes.length === 0 ? { skip: 'It has nothing to show' } : { nodes, pages: 1 });
};
