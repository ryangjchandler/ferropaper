/** The space a plugin gets on a TRMNL, as a width and height in pixels. */
export const sizes: Readonly<{
    /** A whole screen, 800 × 480. */
    full: [number, number];
    /** Its left or right half, 400 × 480. */
    tall: [number, number];
    /** Its top or bottom half, 800 × 240. */
    wide: [number, number];
    /** A quarter, 400 × 240. */
    quarter: [number, number];
}>;

/** An object or list becomes JSON, and text and bytes are sent as they are. */
// eslint-disable-next-line typescript/no-explicit-any
export type Answer = Response | Uint8Array | string | number | boolean | null | object;
export type Answerer = (request: Request) => Answer | Promise<Answer>;

interface Options {
    /** Values for the plugin's settings. The rest have their defaults. */
    settings?: Record<string, string | number | boolean | string[]>;
    /**
     * What the plugin's requests get back. Without an answer, a request fails.
     *
     * Use an object of addresses, such as `{ 'api.example.com/trains/*': [] }`, where `*` is anything and a query only
     * matters if you write one. Use a function to answer every request yourself, or `live` to send them.
     */
    fetch?: Record<string, Answer | Answerer> | Answerer | 'live';
    /** What the time is, for `date('now')` and `new Date()`. Defaults to the real time. */
    now?: Date | string | number;
    /** Defaults to `UTC`. */
    timezone?: string;
    /** What `data` returned last time. */
    previous?: unknown;
    /** Secrets by name. Any that are left out come from `PLUGIN_` environment variables. */
    secrets?: Record<string, string>;
    /** How many shades the image has. Defaults to 2, for black and white. */
    shades?: 2 | 4 | 16;
}

export interface RenderOptions extends Options {
    /** Defaults to `full`. */
    size?: keyof typeof sizes | readonly [width: number, height: number];
    /** Which page to draw, counting from 1. */
    page?: number;
    /** What was last sent to its webhook: an object, or the bytes of an image. */
    webhook?: object | Uint8Array;
    /** Whether the status bar says when the screen was updated, so that the plugin gets `null`. */
    statusBar?: boolean;
}

export interface WidgetOptions extends Options {
    /** What the device last said about itself. Defaults to 80%, not charging, at -58 dBm. */
    device?: { battery?: number | null; charging?: boolean | null; wifi?: number | null };
}

export interface ConsoleMessage {
    level: 'debug' | 'log' | 'info' | 'warn' | 'error';
    text: string;
}

export interface SentRequest {
    url: string;
    method: 'GET' | 'POST';
    /** With the values of any secrets. */
    headers: Record<string, string>;
    body: string | null;
}

/** What a plugin drew, and what happened while it did. */
export class Screen {
    /** A PNG, or `null` when the plugin skipped its turn. */
    image: Uint8Array | null;
    /** In pixels. A widget is as wide as it needs to be. */
    width: number;
    height: number;
    /** Every line of text on the screen, as it was wrapped and shortened. */
    text: string;
    /** How many pages the plugin has. */
    pages: number;
    /** Why the plugin skipped its turn, or `null`. */
    skipped: string | null;
    /** What its `data` function returned. */
    // eslint-disable-next-line typescript/no-explicit-any
    data: any;
    /** How many seconds it keeps its data. */
    refresh: number;
    console: ConsoleMessage[];
    requests: SentRequest[];
    /** Write the image to a file. */
    save(file: string | URL): Promise<void>;
}

/** Why a plugin couldn't draw anything, as Ferropaper would say it, such as `trains.tsx:8:4: No such station`. */
export class PluginError extends Error {
    console: ConsoleMessage[];
    requests: SentRequest[];
    // eslint-disable-next-line typescript/no-explicit-any
    data: any;
}

export interface LoadedPlugin {
    /** Draw a screen, or part of one. */
    render(options?: RenderOptions): Promise<Screen>;
    /** Draw its widget for the status bar. */
    widget(options?: WidgetOptions): Promise<Screen>;
}

/** Read a plugin's `.tsx` or `.jsx` file. */
export function loadPlugin(file: string | URL): Promise<LoadedPlugin>;
