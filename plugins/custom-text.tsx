export default definePlugin({
    refresh: 15 * 60,

    settings: {
        text: {
            label: 'Text',
            default:
                'Write your own words in this screen’s settings.\n---\nPut a line with only --- between texts, and each refresh shows the next.',
            multiline: true,
            optional: true,
        },
        size: { label: 'Size', default: 'auto', options: { auto: 'As large as fits', fixed: 'Fixed' } },
        fixedSize: { label: 'Size in pixels', default: 48, min: 11, max: 300, when: { size: 'fixed' } },
        align: { label: 'Alignment', default: 'center', options: { start: 'Left', center: 'Centre', end: 'Right' } },
        font: { label: 'Font', default: 'serif', options: { serif: 'Serif', sans: 'Sans-serif', pixel: 'Pixel' } },
    },

    data({ previous }) {
        // Each refresh moves on to the next text.
        return { index: previous ? previous.index + 1 : 0 };
    },

    render({ index }, { width, height, settings: { text, size, fixedSize, align, font } }) {
        const texts = text
            .split(/^\s*---\s*$/m)
            .map((part) => part.trim())
            .filter(Boolean);
        if (texts.length === 0) {
            return (
                <Column padding={24} align="center" justify="center">
                    <Text size={16} align="center">
                        Write some text in this screen's settings
                    </Text>
                </Column>
            );
        }

        const face = font as keyof typeof widths;
        const side = align as 'start' | 'center' | 'end';
        const padding = height >= 420 ? 32 : 20;
        const [room, lineHeight] = [width - 2 * padding, 1.2];
        // Each word's width at a size of 1, measured once.
        const paragraphs = texts[index % texts.length].split('\n').map((paragraph) =>
            paragraph
                .split(/\s+/)
                .filter(Boolean)
                .map((word) => ({ word, width: ems(word) * widths[face] * 1.04 })),
        );
        const space = 0.28 * widths[face];
        const lines = (size: number) => paragraphs.flatMap((words) => wrap(words, room / size, space));
        const fits = (size: number) =>
            lines(size).length * size * lineHeight <= height - 2 * padding &&
            paragraphs.every((words) => words.every((word) => word.width * size <= room));

        // The pixel font is sharpest at multiples of 8.
        const step = face === 'pixel' ? 8 : 1;
        let chosen = fixedSize;
        if (size !== 'fixed') {
            let [low, high] = [1, Math.floor(300 / step)];
            while (low < high) {
                const middle = Math.ceil((low + high) / 2);
                [low, high] = fits(middle * step) ? [middle, high] : [low, middle - 1];
            }
            chosen = Math.max(low * step, face === 'pixel' ? 8 : 11);
        }
        // Too much text for its size stops at the last line that fits, with an ellipsis.
        const fitting = Math.max(1, Math.floor((height - 2 * padding) / (chosen * lineHeight)));
        const all = lines(chosen);
        const visible = all.length > fitting ? [...all.slice(0, fitting - 1), `${all[fitting - 1]}…`] : all;

        return (
            <Column padding={padding} justify="center" align={side}>
                <Text font={face} size={chosen} lineHeight={lineHeight} align={side}>
                    {visible.join('\n')}
                </Text>
            </Column>
        );
    },
});

// How wide each font is, compared with Inter.
const widths = { sans: 1, serif: 0.7, pixel: 0.9 };

/** Words in lines at most so wide, with every width a multiple of the size. */
function wrap(words: { word: string; width: number }[], room: number, space: number): string[] {
    const lines: string[] = [];
    let [line, used] = ['', 0];
    for (const { word, width } of words) {
        if (line && used + space + width > room) {
            lines.push(line);
            [line, used] = ['', 0];
        }
        [line, used] = [line ? `${line} ${word}` : word, used + (line ? space : 0) + width];
    }

    return [...lines, line];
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
