// Everything Ferropaper gives a plugin. Your editor reads this file, and Ferropaper itself doesn't.

/**
 * What people can choose for each screen, under names the plugin picks. Ferropaper reads this without running the plugin,
 * so write every value out in full.
 */
type Settings = Record<string, TextSetting | NumberSetting | SwitchSetting | ListSetting>;

interface Setting {
    label: string;
    /** Something to say below it. */
    hint?: string;
    /** Only show this setting while others have these values, as in `{ mode: 'custom' }`. */
    when?: Record<string, string | number | boolean>;
}

interface TextSetting extends Setting {
    default: string;
    /** The values to choose from, with a label for each. Leave this out to allow any text. */
    options?: Record<string, string>;
    /** Allow several lines, and up to 10,000 characters instead of 200. */
    multiline?: boolean;
    /** Allow no text at all. */
    optional?: boolean;
    /** `date` is like `2026-12-26`, `time` like `09:30` and `timezone` like `Europe/London`. */
    format?: 'date' | 'time' | 'url' | 'timezone';
}

/** Something that's on or off. */
interface SwitchSetting extends Setting {
    default: boolean;
}

/** Any number of the options. */
interface ListSetting extends Setting {
    default: string[];
    options: Record<string, string>;
}

interface NumberSetting extends Setting {
    default: number;
    min?: number;
    max?: number;
}

/** A plugin's parts, each of which is optional. It needs `render`, `widget` or both to show anything. */
interface Plugin<S extends Settings, D> {
    /** How many seconds to keep its data before fetching it again. Defaults to 300. */
    refresh?: number;
    /** What other software can send it: a JSON object, or an image. */
    webhook?: 'data' | 'image';
    permissions?: Permissions;
    settings?: S;
    /** Fetch what it shows. Put this before `render` and `widget`, so that TypeScript knows what they receive. */
    data?(screen: Screen<S>): D | Promise<D>;
    /** Draw a screen, or part of one. */
    render?(data: D, screen: Screen<S>): Node;
    /** Draw something for the status bar. */
    widget?(data: D, screen: WidgetScreen<S>): Node;
}

/** Describe a plugin. This is what its file exports, with `export default`. */
declare function definePlugin<S extends Settings = Record<never, never>, D = null>(plugin: Plugin<S, D>): Plugin<S, D>;

/** The screen being drawn, passed last to `data` and `render`. */
interface Screen<S extends Settings = Record<never, never>> {
    /** In pixels: 800 for a whole TRMNL screen or 400 for half. */
    width: number;
    /** In pixels: 480 for a whole TRMNL screen or 240 for half. */
    height: number;
    /** An IANA time zone, such as `Europe/London`. */
    timezone: string;
    /** What was chosen for each setting, or its default. */
    settings: { [name in keyof S]: SettingValue<S[name]['default']> };
    /**
     * For a plugin with a `webhook`, what was last sent to it: an object, or an image for `<Image>`. It's `null`
     * until something arrives.
     */
    // eslint-disable-next-line typescript/no-explicit-any
    webhook: any;
    /**
     * When its data was fetched, as a timestamp for `date`. It's `null` when the status bar says so instead, for a plugin
     * without `data`, and in `data` itself.
     */
    updated: string | null;
    /** Only for `data`: what it returned last time, or `null`. */
    // eslint-disable-next-line typescript/no-explicit-any
    previous?: any;
}

/**
 * The status bar, passed last to `widget`. Here `width` is all the space there is, and a widget only takes what it
 * needs.
 */
interface WidgetScreen<S extends Settings = Record<never, never>> extends Screen<S> {
    /** When the oldest data on the screen was fetched, or now if there's none. */
    updated: string;
    /** What the device said when it last checked in. Anything it didn't say is `null`. */
    device: {
        /** A percentage. */
        battery: number | null;
        charging: boolean | null;
        /** The Wi-Fi signal in dBm, such as -58. Closer to zero is stronger. */
        wifi: number | null;
    };
}

type SettingValue<T> = T extends number
    ? number
    : T extends boolean
      ? boolean
      : T extends readonly unknown[]
        ? string[]
        : string;

/** Pixels, or a share of the space available. */
type Length = number | `${number}%`;
type Color = 'black' | 'white';
type Nothing = boolean | null | undefined;

/** Anything a component can return or hold. */
type Node = JSX.Element | string | number | Nothing | readonly Node[];
type LayoutChildren = JSX.Element | Nothing | readonly LayoutChildren[];
type TextChildren = string | number | Nothing | readonly TextChildren[];

interface BoxProps {
    width?: Length;
    height?: Length;
    /** This component's share of the space left over, compared with others that grow. */
    grow?: number;
    padding?: number;
    /** Space between children. */
    gap?: number;
    /** Where children sit across the row or column. Defaults to `stretch`. */
    align?: 'start' | 'center' | 'end' | 'stretch';
    /** Where children sit along the row or column. Defaults to `start`. */
    justify?: 'start' | 'center' | 'end' | 'between';
    background?: Color;
    /** The width of a black border. */
    border?: number;
    children?: LayoutChildren;
}

interface TextProps {
    width?: Length;
    /** This component's share of the space left over, compared with others that grow. */
    grow?: number;
    /** Defaults to `serif` for `display` and `title`, and `sans` for the rest. */
    font?: 'sans' | 'serif' | 'pixel';
    /**
     * What the text is for, which defaults to `body`. Ferropaper chooses a size, wraps it and shortens it to fit.
     * `display` is as large as its space allows, and `detail` stays on one line.
     *
     * A number of pixels turns that off, so the text can overflow. It's at least 11, or 8 for the `pixel` font.
     */
    size?: 'display' | 'title' | 'heading' | 'body' | 'detail' | number;
    /** A multiple of the size. */
    lineHeight?: number;
    align?: 'start' | 'center' | 'end';
    color?: Color;
    /** Draw a line through it. */
    strike?: boolean;
    children?: TextChildren;
}

/** Lays its children out from left to right. */
declare function Row(props: BoxProps): JSX.Element;
/** Lays its children out from top to bottom. */
declare function Column(props: BoxProps): JSX.Element;
/** Text that fits its container. */
declare function Text(props: TextProps): JSX.Element;

/** A whole screen with a title, a note beside it when there's room, and which page it's on when there are several. */
declare function Frame(props: { title: string; note?: string | null; children?: LayoutChildren }): JSX.Element;

/**
 * As many of its children as fit, in the order they're given. A wide list uses two columns when one isn't enough. It
 * takes the space that's left. With `more`, it ends by saying how many didn't fit, such as `3 more`. The device's button can
 * show the rest, a page at a time.
 */
declare function List(props: { more?: boolean; children?: LayoutChildren }): JSX.Element;

/** A line through some values, which takes the space that's left. */
declare function Chart(props: { values: readonly number[] }): JSX.Element;

/** An image from `fetchImage` or a webhook. Black and white screens dither it. */
declare function Image(props: {
    src: string | null | undefined;
    /** In pixels. */
    width: number;
    /** In pixels. */
    height: number;
    /** `cover` fills the box and crops the rest, `contain` shows all of it and `fill` stretches it. Defaults to `cover`. */
    fit?: 'cover' | 'contain' | 'fill';
    /** Which part to keep when it's cropped. Defaults to `center`. */
    position?: 'top' | 'center' | 'bottom';
    /** Shows around an image that doesn't fill the box. Defaults to `white`. */
    background?: Color;
}): JSX.Element;

/**
 * Format a date or time in the screen's time zone.
 *
 * @param value `now`, a date such as `2026-12-26`, or a timestamp such as `2026-12-26T09:30:00Z`
 * @param pattern strftime codes, such as `%H:%M`
 */
declare function date(value: string, pattern: string): string;

/**
 * Say how many pages there are, in `render`, and get the one to draw, counting from 1. The device's button turns the
 * page. A `<List>` has pages without this.
 */
declare function pages(count: number): number;

/** Let the playlist move on to the next screen, from `data` or `render`. The playlist page shows the reason. */
declare function skip(reason?: string): never;

interface FetchResponse {
    status: number;
    /** Whether the status is between 200 and 299. */
    ok: boolean;
    text(): Promise<string>;
    // eslint-disable-next-line typescript/no-explicit-any
    json(): Promise<any>;
}

interface FetchOptions {
    /** Defaults to `GET`. */
    method?: 'GET' | 'POST';
    headers?: Record<string, string>;
    body?: string;
}

/**
 * What a plugin asks to do. Someone allows it before the plugin runs,
 * and again when it asks for more. Ferropaper reads this without running the plugin, so write every value out in full.
 */
interface Permissions {
    /** Hosts to contact, such as `api.example.com`, or `192.168.1.10:8123` with an unusual port. */
    hosts?: string[];
    /**
     * Names of settings with addresses to contact, such as a feed's. Each needs `format: 'url'`, and holds one address
     * for each line. Where those redirect to is allowed too, except for your own network.
     */
    addresses?: string[];
    /** Each secret's name, and the one host in `hosts` that it may be sent to. */
    secrets?: Record<string, string>;
}

/** Send a request to one of the hosts in this plugin's `permissions`. */
declare function fetch(url: string, options?: FetchOptions): Promise<FetchResponse>;

/** Fetch a PNG, JPEG, WebP or GIF for `<Image>`, from one of the hosts in this plugin's `permissions`. */
declare function fetchImage(url: string, options?: FetchOptions): Promise<string>;

/**
 * A stand-in for a secret, to put in a header. Ferropaper swaps in the real value as it sends the request, so a plugin
 * never sees it.
 *
 * @param name a name from this plugin's `permissions`, whose value is in the `PLUGIN_<name>` environment variable
 */
declare function secret(name: string): string;

// JSX compiles to calls to these.
declare function h(type: unknown, props: unknown, ...children: Node[]): JSX.Element;
declare function Fragment(props: { children?: Node }): Node;

declare namespace JSX {
    interface Element {
        type: string;
        props: Record<string, unknown>;
        children: (Element | string)[];
    }

    // eslint-disable-next-line typescript/no-explicit-any
    type ElementType = keyof IntrinsicElements | ((props: any) => Node);

    interface ElementChildrenAttribute {
        children: unknown;
    }

    interface IntrinsicAttributes {
        key?: string | number;
    }

    type Attribute = string | number | false | null;

    // SVG's own names, so `stroke-width` rather than `strokeWidth`. TypeScript allows any name with a hyphen.
    type SvgAttributes = {
        [
            name in
                | ('id' | 'class' | 'style' | 'transform' | 'href' | 'viewBox' | 'preserveAspectRatio')
                | ('x' | 'y' | 'width' | 'height' | 'cx' | 'cy' | 'r' | 'rx' | 'ry' | 'x1' | 'y1' | 'x2' | 'y2')
                | ('d' | 'points' | 'pathLength' | 'fill' | 'stroke' | 'opacity' | 'color' | 'mask')
                | ('display' | 'visibility' | 'overflow')
                | ('dx' | 'dy' | 'rotate' | 'textLength' | 'lengthAdjust' | 'startOffset')
                | ('fx' | 'fy' | 'fr' | 'offset' | 'gradientUnits' | 'gradientTransform' | 'spreadMethod')
                | ('patternUnits' | 'patternContentUnits' | 'patternTransform')
                | ('clipPathUnits' | 'maskUnits' | 'maskContentUnits')
                | ('markerWidth' | 'markerHeight' | 'markerUnits' | 'refX' | 'refY' | 'orient')
        ]?: Attribute;
    };

    interface SvgProps extends SvgAttributes, IntrinsicAttributes {
        children?: Node;
    }

    type SvgElements = {
        [
            name in
                | ('g' | 'defs' | 'use' | 'symbol' | 'switch' | 'style' | 'title' | 'desc' | 'image')
                | ('path' | 'rect' | 'circle' | 'ellipse' | 'line' | 'polyline' | 'polygon')
                | ('text' | 'tspan' | 'textPath')
                | ('linearGradient' | 'radialGradient' | 'stop' | 'pattern' | 'clipPath' | 'mask' | 'marker')
        ]: SvgProps;
    };

    interface IntrinsicElements extends SvgElements {
        /** A drawing. Layout needs its size in pixels. */
        svg: SvgProps & { width: number | `${number}`; height: number | `${number}` };
    }
}

/** Shows in the browser's plugin editor, and nowhere else. */
declare const console: Record<'debug' | 'log' | 'info' | 'warn' | 'error', (...values: unknown[]) => void>;
