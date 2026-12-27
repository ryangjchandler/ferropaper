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

export function render({ today, events }: DataOf<typeof data>) {
    return (
        <Column padding={28} gap={14}>
            <Row justify="between" align="center">
                <Text font="serif" size={40} lineHeight={1}>
                    On this day
                </Text>
                <Text font="serif" size={40} lineHeight={1}>
                    {today}
                </Text>
            </Row>

            <Column height={2} background="black" />

            <Column grow={1} justify="between">
                {events.map(({ year, text }) => (
                    <Row gap={20}>
                        <Text font="serif" size={48} lineHeight={1} width={104}>
                            {year < 0 ? `${-year} BC` : year}
                        </Text>
                        <Text size={18} lineHeight={1.3} grow={1}>
                            {text}
                        </Text>
                    </Row>
                ))}
            </Column>
        </Column>
    );
}
