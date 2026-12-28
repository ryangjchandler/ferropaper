const dayLength = 24 * 60 * 60 * 1000;

export default definePlugin({
    settings: {
        start: {
            label: 'Year starts in',
            default: '1',
            options: {
                '1': 'January',
                '2': 'February',
                '3': 'March',
                '4': 'April',
                '5': 'May',
                '6': 'June',
                '7': 'July',
                '8': 'August',
                '9': 'September',
                '10': 'October',
                '11': 'November',
                '12': 'December',
            },
            hint: 'Such as September for a school year.',
        },
    },

    render(_, { width, height, settings: { start } }) {
        const today = date('now', '%Y-%m-%d');
        const month = Number(start) - 1;
        const first = Number(today.slice(0, 4)) - (Number(today.slice(5, 7)) - 1 < month ? 1 : 0);
        const year = month === 0 ? first : `${first}/${String(first + 1).slice(2)}`;
        const length = (Date.UTC(first + 1, month, 1) - Date.UTC(first, month, 1)) / dayLength;
        const gone = Math.round((Date.parse(`${today}T00:00:00Z`) - Date.UTC(first, month, 1)) / dayLength);
        const left = `${length - gone - 1} ${length - gone - 1 === 1 ? 'day' : 'days'} left`;
        const percent = `${Math.floor((gone / length) * 100)}%`;
        const isTall = height >= 420;
        const padding = isTall ? 32 : 20;
        // A short, wide space has the numbers beside the dots, and others have them above.
        const isBeside = width > 2.5 * height;
        const side = isBeside ? 180 : 0;
        const top = isBeside ? 0 : isTall ? 84 : 44;

        const dots = (
            <Dots
                length={length}
                gone={gone}
                width={width - 2 * padding - (side ? side + 32 : 0)}
                height={height - 2 * padding - (top ? top + 16 : 0)}
            />
        );

        if (isBeside) {
            return (
                <Row padding={padding} gap={32} align="center">
                    <Column width={side} gap={6}>
                        <Text font="serif" size={36} lineHeight={1}>
                            {year}
                        </Text>
                        <Text font="serif" size={80} lineHeight={0.9}>
                            {percent}
                        </Text>
                        <Text size={15}>{left}</Text>
                    </Column>
                    {dots}
                </Row>
            );
        }

        return (
            <Column padding={padding} gap={16}>
                <Row justify="between" align="end">
                    <Row gap={16} align="end">
                        <Text font="serif" size={isTall ? 84 : 44} lineHeight={0.8}>
                            {percent}
                        </Text>
                        <Text size={isTall ? 18 : 14}>{left}</Text>
                    </Row>
                    <Text font="serif" size={isTall ? 48 : 32} lineHeight={0.8}>
                        {year}
                    </Text>
                </Row>
                <Row justify="center">{dots}</Row>
            </Column>
        );
    },
});

/** A dot for each day, filled in once it's gone, with a ring around today, as large as the space allows. */
function Dots({ length, gone, width, height }: { length: number; gone: number; width: number; height: number }) {
    let [columns, cell] = [1, 0];
    for (let count = 1; count <= length; count++) {
        const size = Math.min(width / count, height / Math.ceil(length / count));
        if (size > cell) [columns, cell] = [count, size];
    }
    cell = Math.floor(cell);

    return (
        <svg width={columns * cell} height={Math.ceil(length / columns) * cell}>
            {Array.from({ length }, (_, day) => {
                const [x, y] = [((day % columns) + 0.5) * cell, (Math.floor(day / columns) + 0.5) * cell];

                return day < gone ? (
                    <circle cx={x} cy={y} r={cell * 0.36} />
                ) : day === gone ? (
                    <>
                        <circle cx={x} cy={y} r={cell * 0.46} fill="none" stroke="black" stroke-width="1.5" />
                        <circle cx={x} cy={y} r={cell * 0.24} />
                    </>
                ) : (
                    <circle cx={x} cy={y} r={cell * 0.3} fill="none" stroke="black" stroke-width="1" />
                );
            })}
        </svg>
    );
}
