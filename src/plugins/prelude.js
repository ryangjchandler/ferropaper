// JSX compiles to calls to `h`. Elements become plain objects, which Rust lays out and draws.
globalThis.h = (type, props, ...children) => {
    const flat = children.flat(Infinity).filter((child) => child != null && typeof child !== 'boolean');

    if (typeof type === 'function') return type({ ...props, children: flat });
    if (typeof type !== 'string') throw new TypeError('This component is not defined');

    return { type, props: props ?? {}, children: flat.map((child) => (child.type ? child : String(child))) };
};

globalThis.Fragment = ({ children }) => children;

// Layout components are elements that Rust knows how to place.
globalThis.Row = 'Row';
globalThis.Column = 'Column';
globalThis.Text = 'Text';

globalThis.fetch = async (url, options = {}) => {
    const { method = 'GET', headers = {}, body: content } = options;
    const [status, body] = __fetch(JSON.stringify({ url, method, headers, body: content }));

    return {
        status,
        ok: status >= 200 && status < 300,
        text: async () => body,
        json: async () => JSON.parse(body),
    };
};

globalThis.__data = async ({ data, refresh = 300 }, screen) => {
    if (!Number.isFinite(refresh) || refresh <= 0) throw new TypeError('`refresh` must be a number of seconds');

    return JSON.stringify({ data: data ? ((await data(screen)) ?? null) : null, refresh });
};

globalThis.__render = async ({ render }, screen, data) => {
    if (typeof render !== 'function') throw new TypeError('The plugin must export a `render` function');

    return JSON.stringify([await render(JSON.parse(data), screen)].flat(Infinity).filter((node) => node?.type));
};
