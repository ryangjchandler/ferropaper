// Only these Wikipedias have this feed.
export const settings = {
    language: {
        label: 'Language',
        default: 'en',
        options: {
            en: 'English',
            fr: 'French',
            de: 'German',
            it: 'Italian',
            pt: 'Portuguese',
            es: 'Spanish',
            sv: 'Swedish',
        },
    },
} satisfies Settings;

const count = 4;

export const refresh = 60 * 60;

export const permissions: Permissions = { hosts: ['api.wikimedia.org'] };

interface Feed {
    selected: { year: number; text: string }[];
}

export async function data({ settings: { language } }: Screen<typeof settings>) {
    const response = await fetch(
        `https://api.wikimedia.org/feed/v1/wikipedia/${language}/onthisday/selected/${date('now', '%m/%d')}`,
        { headers: { 'User-Agent': 'Ferropaper (https://github.com/ryangjchandler/ferropaper)' } },
    );
    if (!response.ok) throw new Error(`Wikipedia answered with status ${response.status}`);

    const { selected }: Feed = await response.json();
    const events = selected
        .map(({ year, text }) => ({ year, text: text.replace(/ \([^)]*pictured[^)]*\)/g, '').replaceAll(' ,', ',') }))
        .sort((a, b) => a.year - b.year);

    // Spread the choice from the oldest to the newest...
    const step = Math.max(1, (events.length - 1) / (count - 1));

    return {
        today: date('now', '%-d %B'),
        events: events.filter((_, index) => index === Math.round(Math.round(index / step) * step)).slice(0, count),
    };
}

export function render({ today, events }: DataOf<typeof data>, { width, height }: Screen<typeof settings>) {
    const isWide = width >= 600;
    const isTall = height >= 420;
    const padding = isTall ? 28 : 20;
    // Too narrow for the year beside the text, so it goes above.
    const isNarrow = width < 300;
    const lines = isWide ? (isTall ? 4 : 2) : 5;
    // How many events fit below the heading. Wide ones have fewer lines, and most don't fill them.
    const shown = Math.min(count, Math.floor((height - 2 * padding - 54) / (isWide ? 72 : isNarrow ? 150 : 110)));
    const year = isWide ? { size: isTall ? 48 : 40, width: 104, gap: 20 } : { size: 36, width: 80, gap: 16 };
    const textWidth = isNarrow ? width - 2 * padding : width - 2 * padding - year.width - year.gap;
    const textSize = isWide ? 18 : 16;
    const Event = isNarrow ? Column : Row;
    const titleSize = isWide && isTall ? 40 : 32;

    return (
        <Column padding={padding} gap={isTall ? 14 : 10}>
            <Row justify="between" align="center">
                <Text font="serif" size={titleSize} lineHeight={1}>
                    On this day
                </Text>
                {!isNarrow && (
                    <Text font="serif" size={titleSize} lineHeight={1}>
                        {today}
                    </Text>
                )}
            </Row>

            <Column height={2} background="black" />

            <Column grow={1} justify="between">
                {spread(events, shown).map(({ year: when, text }) => (
                    <Event gap={isNarrow ? 4 : year.gap}>
                        <Text font="serif" size={year.size} lineHeight={1} width={isNarrow ? undefined : year.width}>
                            {when < 0 ? `${-when} BC` : when}
                        </Text>
                        <Text size={textSize} lineHeight={1.3} grow={1}>
                            {clip(text, lines, textWidth, textSize)}
                        </Text>
                    </Event>
                ))}
            </Column>
        </Column>
    );
}

/** A number of the items, from the first to the last. */
function spread<T>(items: T[], count: number): T[] {
    if (count === 1 || items.length <= count) return items.slice(0, count);

    return Array.from({ length: count }, (_, index) => items[Math.round((index * (items.length - 1)) / (count - 1))]);
}

/** As many words as fit on some lines of text this wide, with letters half as wide as they're tall. */
function clip(text: string, lines: number, width: number, size: number): string {
    // A word less on each line, for lines that wrap early.
    const length = Math.floor(lines * (width / (0.5 * size) - 6));
    if (text.length <= length) return text;

    const start = text.slice(0, length - 1);
    const end = start.lastIndexOf(' ');

    return `${(end > 0 ? start.slice(0, end) : start).replace(/[,:;.]$/, '')}…`;
}
