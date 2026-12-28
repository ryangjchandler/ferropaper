interface Poem {
    title: string;
    author: string;
    lines: string[];
}

export default definePlugin({
    refresh: 60 * 60,

    permissions: { hosts: ['poetrydb.org'] },

    settings: {
        every: {
            label: 'New poem',
            default: 'day',
            options: { day: 'Each day', refresh: 'Each time it fetches new data' },
        },
    },

    async data({ width, height, previous, settings: { every } }) {
        const day = date('now', '%F');
        if (every === 'day' && previous?.day === day) return previous as { day: string; poems: Poem[] };

        const count = height >= 420 ? 14 : width >= 600 ? 12 : 6;
        const response = await fetch(`https://poetrydb.org/linecount,random/${count};8`);
        if (!response.ok) throw new Error(`PoetryDB answered with status ${response.status}`);

        // It answers with an object when it finds nothing.
        const poems: Poem[] | { reason: string } = await response.json();
        if (!Array.isArray(poems)) throw new Error('PoetryDB sent no poems');

        return { day, poems: poems.map(({ title, author, lines }) => ({ title, author, lines: lines.map(tidy) })) };
    },

    render({ poems }, { width, height }) {
        const isTall = height >= 420;
        const padding = isTall ? 32 : 20;
        const titleSize = isTall ? 40 : 28;
        const textWidth = width - 2 * padding;
        const space = height - 2 * padding - titleSize - 22 - 2 - 24;

        // The one that can be largest, so that long lines don't have to wrap.
        const { poem, size, columns } = poems
            .map((poem) => ({ poem, ...fit(poem.lines, textWidth, space) }))
            .reduce((best, next) => (next.size > best.size ? next : best));
        const half = Math.ceil(poem.lines.length / 2);
        const parts = columns === 2 ? [poem.lines.slice(0, half), poem.lines.slice(half)] : [poem.lines];

        return (
            <Column padding={padding} gap={12}>
                <Column gap={4}>
                    <Text font="serif" size={titleSize} lineHeight={1}>
                        {clip(poem.title, 1, textWidth, titleSize * 0.85)}
                    </Text>
                    <Text size={14}>{poem.author}</Text>
                </Column>

                <Column height={2} background="black" />

                <Row gap={32} grow={1}>
                    {parts.map((lines) => (
                        <Text size={size} lineHeight={1.35} width={(textWidth - (columns - 1) * 32) / columns}>
                            {lines.join('\n')}
                        </Text>
                    ))}
                </Row>
            </Column>
        );
    },
});

/** The largest size, in pixels, at which these lines fit in one column or two. */
function fit(lines: string[], width: number, height: number): { size: number; columns: number } {
    const longest = Math.max(...lines.map((line) => line.length));

    for (let size = 22; size > 11; size--) {
        for (const columns of width >= 600 ? [1, 2] : [1]) {
            const rows = Math.ceil(lines.length / columns);
            const isWide = longest * 0.53 * size > (width - (columns - 1) * 32) / columns;

            if (!isWide && rows * size * 1.35 <= height) return { size, columns };
        }
    }

    return { size: 11, columns: 1 };
}

/** PoetryDB marks italics with underscores, and types dashes as hyphens. */
function tidy(line: string): string {
    return line
        .trim()
        .replaceAll('_', '')
        .replace(/ ?-- ?/g, '—');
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
