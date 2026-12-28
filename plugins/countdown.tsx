const dayLength = 24 * 60 * 60 * 1000;

export default definePlugin({
    settings: {
        title: { label: 'Title', default: 'New Year', optional: true },
        date: {
            label: 'Date',
            default: '2027-01-01',
            format: 'date',
            hint: 'After this date, it counts the days since.',
        },
        start: {
            label: 'Progress from',
            default: '',
            optional: true,
            format: 'date',
            hint: 'Shows how much of the wait has passed since this date.',
        },
    },

    render(_, { width, height, settings: { title, date: target, start } }) {
        const today = date('now', '%Y-%m-%d');
        const days = daysBetween(today, target);
        const count = Math.abs(days);
        const label = `${count === 1 ? 'day' : 'days'} ${days < 0 ? 'since' : 'until'}${title ? ` ${title}` : ''}`;
        const progress =
            start && days > 0 && start < target
                ? Math.min(1, Math.max(0, daysBetween(start, today) / daysBetween(start, target)))
                : null;
        // A short, wide space has room for the words beside the number rather than under it.
        const isBeside = width > 2.2 * height;
        const isLarge = width >= 600 && height >= 420;
        const padding = height >= 420 ? 32 : 20;
        const number = days === 0 ? 'Today' : count.toLocaleString('en');
        // This serif's digits are a little under half as wide as they're tall.
        const room = isBeside ? width * 0.45 : width - 2 * padding;
        const size = Math.floor(
            Math.min(isBeside ? height - 2 * padding : height * 0.5, room / (0.42 * number.length + 0.1), 300),
        );

        const words = (
            <Column gap={isLarge ? 12 : 8} align={isBeside ? 'start' : 'center'}>
                <Text font="serif" size={isLarge ? 48 : 28} lineHeight={1.1} align={isBeside ? 'start' : 'center'}>
                    {days === 0 ? title || 'The day is here' : label}
                </Text>
                <Text size={isLarge ? 18 : 14} align={isBeside ? 'start' : 'center'}>
                    {date(target, '%A %-d %B %Y')}
                </Text>
                {progress !== null && (
                    <Column gap={6} width={isBeside ? width * 0.4 : Math.min(width - 2 * padding, 480)}>
                        <Column height={12} border={2}>
                            <Column height={8} width={`${Math.round(progress * 100)}%`} background="black" />
                        </Column>
                        <Text size={13} align={isBeside ? 'start' : 'center'}>
                            {`${Math.floor(progress * 100)}% of the way from ${date(start, '%-d %B')}`}
                        </Text>
                    </Column>
                )}
            </Column>
        );

        if (isBeside) {
            return (
                <Row padding={padding} gap={32} align="center" justify="center">
                    <Text font="serif" size={size} lineHeight={0.85}>
                        {number}
                    </Text>
                    {words}
                </Row>
            );
        }

        return (
            <Column padding={padding} gap={isLarge ? 20 : 10} align="center" justify="center">
                <Text font="serif" size={size} lineHeight={0.85} align="center">
                    {number}
                </Text>
                {words}
            </Column>
        );
    },
});

function daysBetween(first: string, last: string): number {
    return Math.round((Date.parse(`${last}T00:00:00Z`) - Date.parse(`${first}T00:00:00Z`)) / dayLength);
}
