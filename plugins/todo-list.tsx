export const settings = {
    title: { label: 'Title', default: 'To do', optional: true },
    items: {
        label: 'Items',
        default: 'Buy milk\nx Water the plants\nBook the dentist\nCall Sam about Saturday',
        multiline: true,
        optional: true,
        hint: 'One for each line. Start a line with "x " once it’s done.',
    },
    skipWhenDone: { label: 'Skip this screen when everything is done', default: false },
} satisfies Settings;

export function render(_: null, { width, height, settings: { title, items, skipWhenDone } }: Screen<typeof settings>) {
    const list = items
        .split('\n')
        .map((line) => line.trim())
        .filter(Boolean)
        .map((line) => ({ text: line.replace(/^x\s+/i, ''), isDone: /^x\s+/i.test(line) }));
    const done = list.filter(({ isDone }) => isDone).length;

    if (list.length === 0) {
        return (
            <Column padding={24} gap={12} align="center" justify="center">
                <Text font="serif" size={width >= 600 ? 56 : 40} lineHeight={1} align="center">
                    {title || 'To do'}
                </Text>
                <Text size={16} align="center">
                    Add items in this screen's settings, one for each line
                </Text>
            </Column>
        );
    }
    if (done === list.length && skipWhenDone) skip('Everything on the list is done');

    const isWide = width >= 600;
    const isTall = height >= 420;
    const padding = isTall ? 28 : 20;
    // Short lists get bigger text in tall spaces.
    const size = isTall ? (list.length <= 6 ? 28 : 22) : 18;
    const rowHeight = Math.round(size * 1.3) + (isTall ? 14 : 8);
    const heading = title ? (isTall ? 40 : 32) + 2 + 2 * (isTall ? 14 : 10) : 0;
    const rows = Math.max(1, Math.floor((height - 2 * padding - heading + (isTall ? 14 : 8)) / rowHeight));
    // Wide screens take a second column before leaving items out.
    const columns = isWide && list.length > rows ? 2 : 1;
    const gap = 32;
    const columnWidth = (width - 2 * padding - (columns - 1) * gap) / columns;
    const fits = rows * columns;
    const shown = list.length > fits ? list.slice(0, fits - 1) : list;

    return (
        <Column padding={padding} gap={isTall ? 14 : 10}>
            {title !== '' && (
                <>
                    <Row justify="between" align="center">
                        <Text font="serif" size={isTall ? 40 : 32} lineHeight={1}>
                            {title}
                        </Text>
                        <Text size={isTall ? 16 : 14}>{`${done} of ${list.length} done`}</Text>
                    </Row>
                    <Column height={2} background="black" />
                </>
            )}
            <Row gap={gap}>
                {Array.from({ length: columns }, (_, column) => (
                    <Column width={columnWidth} gap={isTall ? 14 : 8}>
                        {shown.slice(column * rows, (column + 1) * rows).map((item) => (
                            <Item {...item} width={columnWidth} size={size} />
                        ))}
                        {column === columns - 1 && shown.length < list.length && (
                            <Text size={size * 0.8}>{`${list.length - shown.length} more`}</Text>
                        )}
                    </Column>
                ))}
            </Row>
        </Column>
    );
}

function Item({ text, isDone, width, size }: { text: string; isDone: boolean; width: number; size: number }) {
    const box = Math.round(size * 0.9);
    const textWidth = width - box - 12;
    const shown = clip(text, 1, textWidth, size);
    const lineHeight = Math.round(size * 1.3);

    return (
        <Row gap={12} align="center">
            <svg width={box} height={box} viewBox="0 0 20 20">
                <rect
                    x="1"
                    y="1"
                    width="18"
                    height="18"
                    fill={isDone ? 'black' : 'white'}
                    stroke="black"
                    stroke-width="2"
                />
                {isDone && <path d="M5 10l3.5 3.5 6.5-7" fill="none" stroke="white" stroke-width="2.5" />}
            </svg>
            {isDone ? (
                // Text can't be struck through, so done items are drawn.
                <svg width={textWidth} height={lineHeight} font-family="Inter" font-weight="500" font-size={size}>
                    <text x="0" y={Math.round(lineHeight * 0.75)}>
                        {shown}
                    </text>
                    <rect
                        y={Math.round(lineHeight * 0.55)}
                        width={Math.min(textWidth, ems(shown) * size * 0.96)}
                        height="2"
                    />
                </svg>
            ) : (
                <Text size={size} lineHeight={1.3}>
                    {shown}
                </Text>
            )}
        </Row>
    );
}

/** As many words of some text as fit on a number of lines, judged by the rough width of each letter. */
function clip(text: string, lines: number, width: number, size: number): string {
    // A little to spare, since these widths are rough.
    const room = (width / size) * 0.96;
    let [line, used] = [1, 0];
    const words = text.split(/\s+/).filter(Boolean);

    for (const [index, word] of words.entries()) {
        const length = ems(word);
        if (used + (used > 0 ? 0.28 : 0) + length <= room) {
            used += (used > 0 ? 0.28 : 0) + length;
        } else if (line < lines && length <= room) {
            [line, used] = [line + 1, length];
        } else {
            // Room for an ellipsis after the last word that fits, or after as much of the next word as fits.
            const kept = words.slice(0, index);
            while (kept.length > 1 && used + 1.2 > room) used -= ems(kept.pop()!) + 0.28;
            if (kept.length === index && used < room / 2) {
                let cut = 0;
                while (cut < word.length && used + 0.28 + ems(word.slice(0, cut + 1)) + 1.2 < room) cut++;
                kept.push(word.slice(0, cut));
            }

            return `${kept.join(' ').replace(/[,:;.]$/, '')}…`;
        }
    }

    return words.join(' ');
}

/** How wide Inter draws some text, in multiples of its size. */
function ems(text: string): number {
    let width = 0;
    for (const letter of text) {
        width += /[iljI.,:;'!|]/.test(letter)
            ? 0.28
            : /[ftr()-]/.test(letter)
              ? 0.38
              : /[mwMW]/.test(letter)
                ? 0.86
                : /[A-Z]/.test(letter)
                  ? 0.7
                  : /\d/.test(letter)
                    ? 0.6
                    : 0.56;
    }

    return width;
}
