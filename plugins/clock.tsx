export default definePlugin({
    settings: {
        clock: {
            label: 'Times',
            default: '24',
            options: { '24': '24-hour, like 14:30', '12': '12-hour, like 2:30' },
        },
        showDate: { label: 'Show the date', default: true },
    },

    render(_, { width, height, settings: { clock, showDate } }) {
        // A short, wide space has room for the date beside the time rather than under it.
        const isBeside = showDate && width > 2.5 * height;
        // The time in this serif is almost twice as wide as its size.
        const size = Math.floor(
            Math.min(300, isBeside || !showDate ? height : height / 1.6, width / (isBeside ? 3.6 : 2.2)),
        );

        return (
            <Row align="center" justify="center" gap={Math.round(size / 6)}>
                <Column align="center" justify="center">
                    <Text font="serif" size={size} lineHeight={0.8}>
                        {date('now', clock === '12' ? '%-I:%M' : '%H:%M')}
                    </Text>
                    {showDate && !isBeside && (
                        <Text font="serif" size={Math.round((size * 64) / 300)}>
                            {date('now', '%A %-d %B')}
                        </Text>
                    )}
                </Column>
                {isBeside && (
                    <Text font="serif" size={Math.round(size / 4)} lineHeight={1.1}>
                        {date('now', '%A\n%-d %B')}
                    </Text>
                )}
            </Row>
        );
    },
});
