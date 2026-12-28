export default definePlugin({
    refresh: 60 * 60,

    permissions: { hosts: ['zenquotes.io'] },

    settings: {
        every: {
            label: 'New quote',
            default: 'day',
            options: { day: 'Each day', refresh: 'Each time it fetches new data' },
        },
    },

    async data({ settings: { every } }) {
        const response = await fetch(`https://zenquotes.io/api/${every === 'day' ? 'today' : 'random'}`);
        if (!response.ok) throw new Error(`ZenQuotes answered with status ${response.status}`);

        const [{ q, a }]: { q: string; a: string }[] = await response.json();
        // Its complaints about too many requests look like quotes.
        if (a === 'zenquotes.io') throw new Error(q);

        return { quote: q.trim(), author: a.trim() };
    },

    render: ({ quote, author }, { height }) => (
        <Column padding={height >= 420 ? 40 : 24} gap={12}>
            <Text size="display">“{quote}”</Text>
            <Row justify="between" align="end" gap={16}>
                <Text>{author}</Text>
                {/* ZenQuotes asks for this in return for using it free. */}
                <Text size="detail">zenquotes.io</Text>
            </Row>
        </Column>
    ),
});
