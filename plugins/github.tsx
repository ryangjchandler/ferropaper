interface Day {
    date: string;
    /** From 0 for nothing to 4 for the busiest days, as GitHub shades them. */
    level: number;
    count: number;
}

// GitHub's names for its shades, from lightest to darkest.
const levels = ['NONE', 'FIRST_QUARTILE', 'SECOND_QUARTILE', 'THIRD_QUARTILE', 'FOURTH_QUARTILE'];

const query = `query ($user: String!) {
    user(login: $user) {
        contributionsCollection {
            contributionCalendar {
                weeks { contributionDays { date contributionCount contributionLevel } }
            }
        }
    }
}`;

interface Contributions {
    data?: {
        user: {
            contributionsCollection: {
                contributionCalendar: {
                    weeks: {
                        contributionDays: { date: string; contributionCount: number; contributionLevel: string }[];
                    }[];
                };
            };
        } | null;
    };
    errors?: { message: string }[];
}

export default definePlugin({
    refresh: 30 * 60,

    permissions: {
        hosts: ['api.github.com'],
        secrets: { GITHUB_TOKEN: 'api.github.com' },
    },

    settings: {
        user: { label: 'GitHub username', default: 'ryangjchandler' },
    },

    async data({ settings: { user } }) {
        const response = await fetch('https://api.github.com/graphql', {
            method: 'POST',
            headers: { Authorization: `Bearer ${secret('GITHUB_TOKEN')}`, 'Content-Type': 'application/json' },
            body: JSON.stringify({ query, variables: { user } }),
        });
        if (response.status === 401) throw new Error('GitHub rejected the token. It may have expired');
        if (!response.ok) throw new Error(`GitHub answered with status ${response.status}`);

        const { data, errors }: Contributions = await response.json();
        if (!data?.user) throw new Error(errors?.[0]?.message ?? 'GitHub sent no contributions');

        const days: Day[] = data.user.contributionsCollection.contributionCalendar.weeks
            .flatMap(({ contributionDays }) => contributionDays)
            .map(({ date, contributionCount, contributionLevel }) => ({
                date,
                count: contributionCount,
                level: levels.indexOf(contributionLevel),
            }));

        return days;
    },

    render(days, { width, height, updated, settings: { user } }) {
        const total = days.reduce((sum, { count }) => sum + count, 0);
        const busiest = days.reduce((best, day) => (day.count > best.count ? day : best));
        const lastWeek = days.slice(-7).reduce((sum, { count }) => sum + count, 0);
        const isWide = width >= 600;
        const isTall = height >= 420;

        if (isWide && isTall) {
            return (
                <Column padding={32} justify="between">
                    <Row justify="between" align="end">
                        <Row gap={20} align="end">
                            <Text font="serif" size={140} lineHeight={0.8}>
                                {total.toLocaleString('en')}
                            </Text>
                            <Text size={20}>{'contributions in\nthe last year'}</Text>
                        </Row>
                        <Column gap={4}>
                            <Text size={24} align="end">
                                {user}
                            </Text>
                            {updated !== null && (
                                <Text size={14} align="end">
                                    Updated {date(updated, '%H:%M')}
                                </Text>
                            )}
                        </Column>
                    </Row>

                    <Graph days={days} width={width - 64} />

                    <Row gap={24}>
                        <Stat label="Last 7 days" value={lastWeek} />
                        <Stat label="Current streak" value={plural(streak(days), 'day')} />
                        <Stat label={`Busiest day, ${date(busiest.date, '%-d %B')}`} value={busiest.count} />
                    </Row>
                </Column>
            );
        }

        if (isWide) {
            return (
                <Row padding={24} gap={32} align="center">
                    <Column width={260} gap={12}>
                        <Text font="serif" size={96} lineHeight={0.8}>
                            {total.toLocaleString('en')}
                        </Text>
                        <Text size={16}>{'contributions in\nthe last year'}</Text>
                        <Text size={13}>{user}</Text>
                    </Column>
                    <Graph days={days} width={width - 48 - 260 - 32} />
                </Row>
            );
        }

        const padding = isTall ? 24 : 20;

        return (
            <Column padding={padding} justify="between">
                <Column gap={8}>
                    <Text font="serif" size={isTall ? 96 : 64} lineHeight={0.8}>
                        {total.toLocaleString('en')}
                    </Text>
                    <Text size={14}>contributions in the last year</Text>
                </Column>

                <Graph days={days} width={width - 2 * padding} />

                {height >= 360 && (
                    <Row gap={24}>
                        <Stat label="Last 7 days" value={lastWeek} size={width < 300 ? 32 : 48} />
                        <Stat label="Current streak" value={plural(streak(days), 'day')} size={width < 300 ? 32 : 48} />
                    </Row>
                )}
            </Column>
        );
    },
});

function Stat({ label, value, size = 48 }: { label: string; value: string | number; size?: number }) {
    return (
        <Column grow={1} gap={4}>
            <Column height={1} background="black" />
            <Text size={14}>{label}</Text>
            <Text font="serif" size={size} lineHeight={1}>
                {value}
            </Text>
        </Column>
    );
}

// How wide each level's square is, in pixels.
const sizes = [2, 5, 7, 9, 12];

function Graph({ days: all, width }: { days: Day[]; width: number }) {
    // Each column is a week that starts on a Sunday, with room for the biggest square, so narrow graphs show
    // only recent weeks.
    const weeks = Math.floor(width / (sizes[4] + 1));
    const days = all.slice(-((weeks - 1) * 7 + new Date(all[all.length - 1].date).getUTCDay() + 1));
    const offset = new Date(days[0].date).getUTCDay();
    const columns = Math.ceil((offset + days.length) / 7);
    const step = width / columns;

    return (
        <svg width={width} height={Math.ceil(20 + step * 7)} font-family="Inter" font-weight="500" font-size="13">
            {days.map(({ date: day, level }, index) => {
                const x = Math.round(Math.floor((index + offset) / 7) * step);
                const y = Math.round(20 + ((index + offset) % 7) * step);
                const inset = Math.floor((step - sizes[level]) / 2);
                // The last columns have no room for a label.
                const startsMonth = day.endsWith('-01') && x < width - 2 * step;

                return (
                    <>
                        {startsMonth && (
                            <text x={x} y="12">
                                {date(day, '%b')}
                            </text>
                        )}
                        <rect x={x + inset} y={y + inset} width={sizes[level]} height={sizes[level]} />
                    </>
                );
            })}
        </svg>
    );
}

/** Days in a row with a contribution. Today doesn't end a streak until it's over. */
function streak(days: Day[]): number {
    const latest = days.at(-1)?.count ? days : days.slice(0, -1);

    return latest.length - 1 - latest.findLastIndex(({ count }) => count === 0);
}

function plural(count: number, unit: string): string {
    return `${count} ${unit}${count === 1 ? '' : 's'}`;
}
