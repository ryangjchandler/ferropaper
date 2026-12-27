export const settings = {
    bankHolidays: {
        label: 'Bank holidays',
        default: 'england-and-wales',
        options: {
            'england-and-wales': 'England and Wales',
            scotland: 'Scotland',
            'northern-ireland': 'Northern Ireland',
            none: 'None',
        },
    },
} satisfies Settings;

export const refresh = 6 * 60 * 60;

export const permissions: Permissions = { hosts: ['www.gov.uk'] };

interface Holiday {
    title: string;
    date: string;
}

export async function data({ settings: { bankHolidays } }: Screen<typeof settings>): Promise<Holiday[]> {
    if (bankHolidays === 'none') return [];

    try {
        const response = await fetch('https://www.gov.uk/bank-holidays.json');
        const { events }: { events: Holiday[] } = (await response.json())[bankHolidays];

        return events.map(({ title, date }) => ({ title, date }));
    } catch {
        // A calendar without holidays is better than yesterday's calendar.
        return [];
    }
}

// Seven of these and the gaps between them fill the space beside today's date.
const dayWidth = 66;
const dayGap = 5;

const dayLength = 24 * 60 * 60 * 1000;

export function render(holidays: Holiday[]) {
    const today = date('now', '%Y-%m-%d');
    const [year, month, day] = today.split('-').map(Number);
    const next = holidays.find((holiday) => holiday.date >= today);
    const daysLeft = Math.round((Date.UTC(year, 11, 31) - Date.UTC(year, month - 1, day)) / dayLength);

    return (
        <Row>
            <Column width={260} padding={28} justify="between" background="black">
                <Text font="serif" size={44} lineHeight={1} color="white">
                    {date(today, '%A')}
                </Text>
                <Text font="serif" size={230} lineHeight={0.8} color="white">
                    {day}
                </Text>
                <Column gap={6}>
                    <Text font="serif" size={36} lineHeight={1} color="white">
                        {date(today, '%B %Y')}
                    </Text>
                    <Text size={15} color="white">
                        Week {date(today, '%-V')}, {daysLeft} {daysLeft === 1 ? 'day' : 'days'} left
                    </Text>
                </Column>
            </Column>

            <Column grow={1} padding={24} gap={12}>
                <Row gap={dayGap}>
                    {['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun'].map((name) => (
                        <Text width={dayWidth} size={14} align="center">
                            {name}
                        </Text>
                    ))}
                </Row>
                <Column height={1} background="black" />
                <Column grow={1} gap={dayGap}>
                    {weeksOf(year, month).map((week) => (
                        <Row grow={1} gap={dayGap}>
                            {week.map((date) => (
                                <Day
                                    date={date}
                                    isToday={date === today}
                                    isHoliday={holidays.some((holiday) => holiday.date === date)}
                                />
                            ))}
                        </Row>
                    ))}
                </Column>
                {next && (
                    <Text size={15} align="center">
                        {next.date === today ? 'Today' : date(next.date, '%A %-d %B')}: {next.title}
                    </Text>
                )}
            </Column>
        </Row>
    );
}

function Day({ date, isToday, isHoliday }: { date: string | null; isToday: boolean; isHoliday: boolean }) {
    return (
        <Column
            width={dayWidth}
            align="center"
            justify="center"
            background={isToday ? 'black' : undefined}
            border={isHoliday ? 2 : 0}
        >
            {date !== null && (
                <Text size={24} lineHeight={1} color={isToday ? 'white' : 'black'}>
                    {Number(date.slice(8))}
                </Text>
            )}
        </Column>
    );
}

/** A month's dates in weeks that start on a Monday, with `null` for days in other months. */
function weeksOf(year: number, month: number): (string | null)[][] {
    const before = (new Date(Date.UTC(year, month - 1, 1)).getUTCDay() + 6) % 7;
    const length = new Date(Date.UTC(year, month, 0)).getUTCDate();

    return Array.from({ length: Math.ceil((before + length) / 7) }, (_, week) =>
        Array.from({ length: 7 }, (_, weekday) => {
            const day = week * 7 + weekday - before + 1;
            if (day < 1 || day > length) return null;

            return new Date(Date.UTC(year, month - 1, day)).toISOString().slice(0, 10);
        }),
    );
}
