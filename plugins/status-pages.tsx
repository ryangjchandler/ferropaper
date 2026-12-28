export const settings = {
    pages: {
        label: 'Status pages',
        default: 'https://www.githubstatus.com\nhttps://status.claude.com\nhttps://status.openai.com',
        hint: 'One address on each line. This works with pages made with Statuspage, and others that copy its API.',
        format: 'url',
        multiline: true,
    },
} satisfies Settings;

export const refresh = 5 * 60;

export const permissions: Permissions = { addresses: ['pages'] };

interface Summary {
    page: { name: string };
    status: { indicator: string; description: string };
    incidents?: { name: string }[];
    components?: { name: string; status: string }[];
}

interface Page {
    name: string;
    isUp: boolean;
    description: string;
}

export async function data({ settings: { pages } }: Screen<typeof settings>) {
    const addresses = pages
        .split('\n')
        .map((address) => address.trim().replace(/\/+$/, ''))
        .filter(Boolean);
    const found = await Promise.all(addresses.map(load));

    return {
        updated: date('now', '%H:%M'),
        // Problems go first, in case there isn't room for every page.
        pages: [...found.filter(({ isUp }) => !isUp), ...found.filter(({ isUp }) => isUp)],
    };
}

async function load(address: string): Promise<Page> {
    try {
        const response = await fetch(`${address}/api/v2/summary.json`);
        if (!response.ok) throw new Error(`Answered with status ${response.status}`);

        const { page, status, incidents = [], components = [] }: Summary = await response.json();
        const affected = components.filter(({ status }) => status !== 'operational').map(({ name }) => name);

        return {
            name: page.name,
            isUp: status.indicator === 'none',
            description:
                status.indicator === 'none'
                    ? status.description
                    : (incidents[0]?.name ?? (affected.length > 0 ? affected.join(', ') : status.description)),
        };
    } catch (error) {
        // One page that's down shouldn't hide the others.
        return {
            name: address.split('/')[2] ?? address,
            isUp: false,
            description: `Couldn't check: ${error instanceof Error ? error.message : String(error)}`,
        };
    }
}

export function render({ updated, pages }: DataOf<typeof data>, { width, height }: Screen<typeof settings>) {
    const isTall = height >= 420;
    const padding = isTall ? 28 : 20;
    const gap = isTall ? 14 : 10;
    const titleSize = isTall ? 40 : 32;
    const space = height - 2 * padding - titleSize - 2 - 2 * gap;
    const columns = width >= 600 && pages.length > Math.floor(space / 46) ? 2 : 1;
    const rows = Math.min(Math.ceil(pages.length / columns), Math.floor(space / 46));
    const rowHeight = Math.min(96, Math.floor(space / rows));
    const isLarge = rowHeight >= 72;
    const cellWidth = (width - 2 * padding - (columns - 1) * 32) / columns;
    const textWidth = cellWidth - (isLarge ? 56 : 40);
    const down = pages.filter(({ isUp }) => !isUp).length;

    return (
        <Column padding={padding} gap={gap}>
            <Row justify="between" align="center">
                <Text font="serif" size={titleSize} lineHeight={1}>
                    {down === 0 ? 'All up' : `${down} ${down === 1 ? 'problem' : 'problems'}`}
                </Text>
                <Text size={13}>{updated}</Text>
            </Row>

            <Column height={2} background="black" />

            <Column grow={1}>
                {Array.from({ length: rows }, (_, row) => (
                    <Row gap={32} height={rowHeight} align="center">
                        {pages.slice(row * columns, (row + 1) * columns).map(({ name, isUp, description }) => (
                            <Row width={cellWidth} gap={isLarge ? 20 : 12} align="center">
                                <Mark isUp={isUp} size={isLarge ? 36 : 28} />
                                <Column grow={1} gap={2}>
                                    <Text size={isLarge ? 24 : 17} lineHeight={1.2}>
                                        {clip(name, 1, textWidth, isLarge ? 24 : 17)}
                                    </Text>
                                    <Text size={isLarge ? 16 : 13}>
                                        {clip(description, 1, textWidth, isLarge ? 16 : 13)}
                                    </Text>
                                </Column>
                            </Row>
                        ))}
                    </Row>
                ))}
            </Column>
        </Column>
    );
}

/** A tick in an outline, or an exclamation mark in a solid circle. */
function Mark({ isUp, size }: { isUp: boolean; size: number }) {
    return (
        <svg width={size} height={size}>
            <g transform={`scale(${size / 24})`} fill="none" stroke-width="2" stroke-linecap="round">
                <circle cx="12" cy="12" r="10.5" stroke="black" fill={isUp ? 'white' : 'black'} stroke-width="1.5" />
                {isUp ? (
                    <path d="M7.5 12.5l3 3l6-7" stroke="black" stroke-linejoin="round" />
                ) : (
                    <path d="M12 6.5v7M12 17.3v.1" stroke="white" stroke-width="2.5" />
                )}
            </g>
        </svg>
    );
}

/** As many words as fit on some lines of text this wide, with letters half as wide as they're tall. */
function clip(text: string, lines: number, width: number, size: number): string {
    // A word less on each line, for lines that wrap early.
    const length = Math.floor(lines * (width / (0.5 * size) - (lines > 1 ? 6 : 1)));
    if (text.length <= length) return text;

    const start = text.slice(0, length - 1);
    const end = start.lastIndexOf(' ');

    return `${(end > 0 ? start.slice(0, end) : start).replace(/[,:;.]$/, '')}…`;
}
