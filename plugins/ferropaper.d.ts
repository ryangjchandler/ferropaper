// Everything Ferropaper gives a plugin. Your editor reads this file, and Ferropaper itself doesn't.

/**
 * What people can choose for each screen, in an export named `settings`, under names the plugin picks. Ferropaper reads
 * this without running the plugin, so write every value out in full.
 */
type Settings = Record<string, TextSetting | NumberSetting>;

interface TextSetting {
    label: string;
    default: string;
    /** The values to choose from, with a label for each. Leave this out to allow any text. */
    options?: Record<string, string>;
}

interface NumberSetting {
    label: string;
    default: number;
    min?: number;
    max?: number;
}

/** The screen being drawn, passed last to `data` and `render`. With settings, it's `Screen<typeof settings>`. */
interface Screen<S extends Settings = Record<never, never>> {
    /** In pixels: 800 for a whole TRMNL screen or 400 for half. */
    width: number;
    /** In pixels: 480 for a whole TRMNL screen or 240 for half. */
    height: number;
    /** An IANA time zone, such as `Europe/London`. */
    timezone: string;
    /** What was chosen for each setting, or its default. */
    settings: { [name in keyof S]: S[name]['default'] extends number ? number : string };
}

/** What `render` receives from a plugin's `data` function: `DataOf<typeof data>`. */
type DataOf<T extends (screen: never) => unknown> = Awaited<ReturnType<T>>;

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
    /** Defaults to `sans`. The `pixel` font is sharpest at multiples of 8. */
    font?: 'sans' | 'serif' | 'pixel';
    /** In pixels. Defaults to 16. */
    size?: number;
    /** A multiple of `size`. Defaults to 1.25. */
    lineHeight?: number;
    align?: 'start' | 'center' | 'end';
    color?: Color;
    children?: TextChildren;
}

/** Lays its children out from left to right. */
declare function Row(props: BoxProps): JSX.Element;
/** Lays its children out from top to bottom. */
declare function Column(props: BoxProps): JSX.Element;
/** Text that wraps to fit its container. */
declare function Text(props: TextProps): JSX.Element;

/**
 * Format a date or time in the screen's time zone.
 *
 * @param value `now`, a date such as `2026-12-26`, or a timestamp such as `2026-12-26T09:30:00Z`
 * @param pattern strftime codes, such as `%H:%M`
 */
declare function date(value: string, pattern: string): string;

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
 * What a plugin asks to do, in an export named `permissions`. Someone allows it before the plugin runs,
 * and again when it asks for more. Ferropaper reads this without running the plugin, so write every value out in full.
 */
interface Permissions {
    /** Hosts to contact, such as `api.example.com`, or `192.168.1.10:8123` with an unusual port. */
    hosts?: string[];
    /** Each secret's name, and the one host in `hosts` that it may be sent to. */
    secrets?: Record<string, string>;
}

/** Send a request to one of the hosts in this plugin's `permissions`. */
declare function fetch(url: string, options?: FetchOptions): Promise<FetchResponse>;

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
