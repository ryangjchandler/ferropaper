interface Holiday {
    title: string;
    date: string;
}

export default definePlugin({
    refresh: 6 * 60 * 60,

    permissions: { hosts: ['www.gov.uk'] },

    settings: {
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
    },

    async data({ settings: { bankHolidays } }): Promise<Holiday[]> {
        if (bankHolidays === 'none') return [];

        try {
            const response = await fetch('https://www.gov.uk/bank-holidays.json');
            const { events }: { events: Holiday[] } = (await response.json())[bankHolidays];

            return events.map(({ title, date }) => ({ title, date }));
        } catch {
            // A calendar without holidays is better than yesterday's calendar.
            return [];
        }
    },

    render(holidays: Holiday[], { width, height }) {
        const today = date('now', '%Y-%m-%d');
        const [year, month, day] = today.split('-').map(Number);
        const next = holidays.find((holiday) => holiday.date >= today);
        const daysLeft = Math.round((Date.UTC(year, 11, 31) - Date.UTC(year, month - 1, day)) / dayLength);
        const isWide = width >= 600;
        const isTall = height >= 420;
        const isNarrow = width < 300;
        // Upright spaces are too narrow for today's date beside the month, so it goes above.
        const isStacked = width < height;

        const panel = isTall
            ? { width: 260, padding: 28, name: 44, day: 230, month: 36 }
            : isWide
              ? { width: 190, padding: 20, name: 28, day: 120, month: 24 }
              : { width: 124, padding: 14, name: 20, day: 84, month: 18 };
        const progress = `Week ${date(today, '%-V')}, ${daysLeft} ${daysLeft === 1 ? 'day' : 'days'} left`;
        const grid = (
            <Month
                weeks={weeksOf(year, month)}
                today={today}
                holidays={holidays}
                next={isTall ? next : undefined}
                isSmall={!isTall || isNarrow}
                width={isStacked ? width : width - panel.width}
            />
        );

        if (isStacked) {
            return (
                <Column>
                    <Row padding={isNarrow ? 14 : 20} justify="between" align="end" background="black">
                        <Text font="serif" size={isNarrow ? 84 : 120} lineHeight={0.8} color="white">
                            {day}
                        </Text>
                        <Column gap={6}>
                            <Text font="serif" size={isNarrow ? 24 : 36} lineHeight={1} align="end" color="white">
                                {date(today, '%A')}
                            </Text>
                            <Text font="serif" size={isNarrow ? 18 : 28} lineHeight={1} align="end" color="white">
                                {date(today, isNarrow ? '%B' : '%B %Y')}
                            </Text>
                            {!isNarrow && (
                                <Text size={13} align="end" color="white">
                                    {progress}
                                </Text>
                            )}
                        </Column>
                    </Row>
                    {grid}
                </Column>
            );
        }

        return (
            <Row>
                <Column width={panel.width} padding={panel.padding} justify="between" background="black">
                    <Text font="serif" size={panel.name} lineHeight={1} color="white">
                        {date(today, '%A')}
                    </Text>
                    <Text font="serif" size={panel.day} lineHeight={0.8} color="white">
                        {day}
                    </Text>
                    <Column gap={6}>
                        <Text font="serif" size={panel.month} lineHeight={1} color="white">
                            {date(today, '%B %Y')}
                        </Text>
                        {isWide && (
                            <Text size={isTall ? 15 : 13} color="white">
                                {progress}
                            </Text>
                        )}
                    </Column>
                </Column>
                {grid}
            </Row>
        );
    },
});

const dayLength = 24 * 60 * 60 * 1000;

interface MonthProps {
    weeks: (string | null)[][];
    today: string;
    holidays: Holiday[];
    next?: Holiday;
    isSmall: boolean;
    width: number;
}

function Month({ weeks, today, holidays, next, isSmall, width }: MonthProps) {
    const padding = isSmall ? 14 : 24;
    const gap = isSmall ? 3 : 5;
    const dayWidth = Math.floor((width - 2 * padding - 6 * gap) / 7);

    return (
        <Column grow={1} padding={padding} gap={isSmall ? 6 : 12}>
            <Row gap={gap}>
                {['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun'].map((name) => (
                    <Text width={dayWidth} size={isSmall ? 12 : 14} align="center">
                        {name}
                    </Text>
                ))}
            </Row>
            <Column height={1} background="black" />
            <Column grow={1} gap={gap}>
                {weeks.map((week) => (
                    <Row grow={1} gap={gap}>
                        {week.map((date) => (
                            <Day
                                date={date}
                                width={dayWidth}
                                size={isSmall ? 16 : 24}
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
    );
}

interface DayProps {
    date: string | null;
    width: number;
    size: number;
    isToday: boolean;
    isHoliday: boolean;
}

function Day({ date, width, size, isToday, isHoliday }: DayProps) {
    return (
        <Column
            width={width}
            align="center"
            justify="center"
            background={isToday ? 'black' : undefined}
            border={isHoliday ? 2 : 0}
        >
            {date !== null && (
                <Text size={size} lineHeight={1} color={isToday ? 'white' : 'black'}>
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
