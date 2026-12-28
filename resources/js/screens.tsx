import { http } from '@inertiajs/react';
import { type CSSProperties, type ReactNode, useEffect, useRef, useState } from 'react';

type Area = [left: number, top: number, width: number, height: number];

/** Each layout's parts, in halves of the screen. */
export const layouts: Record<string, { label: string; parts: Area[] }> = {
    full: { label: 'Full screen', parts: [[0, 0, 2, 2]] },
    '1Lx1R': {
        label: 'Left and right',
        parts: [
            [0, 0, 1, 2],
            [1, 0, 1, 2],
        ],
    },
    '1Tx1B': {
        label: 'Top and bottom',
        parts: [
            [0, 0, 2, 1],
            [0, 1, 2, 1],
        ],
    },
    '1Lx2R': {
        label: 'Left, and two on the right',
        parts: [
            [0, 0, 1, 2],
            [1, 0, 1, 1],
            [1, 1, 1, 1],
        ],
    },
    '2Lx1R': {
        label: 'Two on the left, and right',
        parts: [
            [0, 0, 1, 1],
            [0, 1, 1, 1],
            [1, 0, 1, 2],
        ],
    },
    '1Tx2B': {
        label: 'Top, and two at the bottom',
        parts: [
            [0, 0, 2, 1],
            [0, 1, 1, 1],
            [1, 1, 1, 1],
        ],
    },
    '2Tx1B': {
        label: 'Two at the top, and bottom',
        parts: [
            [0, 0, 1, 1],
            [1, 0, 1, 1],
            [0, 1, 2, 1],
        ],
    },
    '2x2': {
        label: 'Quarters',
        parts: [
            [0, 0, 1, 1],
            [1, 0, 1, 1],
            [0, 1, 1, 1],
            [1, 1, 1, 1],
        ],
    },
};

/** A layout in miniature, with one part filled in if it's the one that matters. */
export function LayoutIcon({ layout, part, className = '' }: { layout: string; part?: number; className?: string }) {
    return (
        <svg viewBox="0 0 50 30" aria-hidden="true" className={className}>
            {layouts[layout].parts.map(([x, y, width, height], index) => (
                <rect
                    key={index}
                    x={x * 25 + 1.5}
                    y={y * 15 + 1.5}
                    width={width * 25 - 3}
                    height={height * 15 - 3}
                    rx="2"
                    fill={index === part ? 'currentColor' : 'none'}
                    stroke="currentColor"
                    strokeWidth="1.5"
                />
            ))}
        </svg>
    );
}

/** The front of a device, around its screen. */
export function DeviceFrame({
    width,
    height,
    children,
}: {
    /** The screen's size, as someone looking at the device sees it. */
    width: number;
    height: number;
    children: ReactNode;
}) {
    return (
        <div
            style={{ '--ratio': width / height } as CSSProperties}
            // A tall one stays short enough to see all of it...
            className="mx-auto w-full max-w-[max(18rem,75vh*var(--ratio))] rounded-xl bg-white p-2.5 pb-5 shadow-md ring-1 ring-stone-900/10 sm:rounded-2xl sm:p-4 sm:pb-8"
        >
            <div
                style={{ aspectRatio: `${width} / ${height}` }}
                className="relative overflow-hidden bg-white text-stone-900 ring-1 ring-stone-900/15"
            >
                {children}
            </div>
        </div>
    );
}

export interface Problem {
    plugin: string;
    message: string;
    is_skip: boolean;
}

export interface DraftPreview {
    /** Missing when there's nothing to show. */
    image: string | null;
    /** In the image's pixels. */
    width: number;
    height: number;
    /** How much of the top is the status bar. */
    bar_height: number;
    /** The left edge and the width of each widget in it, in percent, by its place, such as `left.0`. */
    widgets: Record<string, [left: number, width: number]>;
    /** By place too, where the first part of a screen is `slots.0`. */
    problems: Record<string, Problem>;
    /** What's wrong with its settings. It's drawn with their defaults instead. */
    errors: Record<string, string>;
}

/** Draws something that isn't saved, again whenever it changes. The last drawing stays until the next one is ready. */
export function useDraftPreview(url: string, draft: object, permissions: string) {
    const [preview, setPreview] = useState<DraftPreview | null>(null);
    const [status, setStatus] = useState<'drawing' | 'ready' | 'failed'>('drawing');
    const isFirst = useRef(true);
    const body = JSON.stringify(draft);

    useEffect(() => {
        const controller = new AbortController();
        // Waits for a pause in the typing...
        const timer = setTimeout(
            () => {
                setStatus('drawing');
                http.getClient()
                    .request({
                        method: 'post',
                        url,
                        data: body,
                        headers: { Accept: 'application/json', 'Content-Type': 'application/json' },
                        signal: controller.signal,
                    })
                    .then(({ status, data }) => {
                        if (status !== 200) throw new Error(`The preview failed with ${status}`);
                        setPreview(JSON.parse(data));
                        setStatus('ready');
                    })
                    .catch(() => {
                        if (!controller.signal.aborted) setStatus('failed');
                    });
            },
            isFirst.current ? 0 : 300,
        );
        isFirst.current = false;

        return () => {
            clearTimeout(timer);
            controller.abort();
        };
        // Allowing a plugin changes what it draws too.
    }, [url, body, permissions]);

    return { preview, status };
}

/** Where each part of a layout is in a preview, in percent. */
export function placeParts(layout: string, preview: DraftPreview | null): Area[] {
    const bar = preview ? (preview.bar_height / preview.height) * 100 : 0;
    const half = (100 - bar) / 2;

    return layouts[layout].parts.map(([x, y, width, height]) => [x * 50, bar + y * half, width * 50, height * half]);
}

/** One part of a preview, as large as fits. */
export function PreviewPart({
    preview,
    area: [left, top, width, height],
}: {
    preview: DraftPreview & { image: string };
    area: Area;
}) {
    const ratio = (width * preview.width) / (height * preview.height);

    return (
        <div
            style={{ aspectRatio: ratio, width: `min(100%, ${18 * ratio}rem)` }}
            className="relative mx-auto shrink-0 overflow-hidden rounded-md bg-white ring-1 ring-stone-900/15"
        >
            <img
                src={preview.image}
                alt="What this part shows"
                style={{
                    width: `${10_000 / width}%`,
                    left: `${(-left / width) * 100}%`,
                    top: `${(-top / height) * 100}%`,
                }}
                className="absolute max-w-none"
            />
        </div>
    );
}
