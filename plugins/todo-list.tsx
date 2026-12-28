export default definePlugin({
    settings: {
        title: { label: 'Title', default: 'To do', optional: true },
        items: {
            label: 'Items',
            default: 'Buy milk\nx Water the plants\nBook the dentist\nCall Sam about Saturday',
            multiline: true,
            optional: true,
            hint: 'One for each line. Start a line with "x " once it’s done.',
        },
        skipWhenDone: { label: 'Skip this screen when everything is done', default: false },
    },

    render(_, { width, settings: { title, items, skipWhenDone } }) {
        const list = items
            .split('\n')
            .map((line) => line.trim())
            .filter(Boolean)
            .map((line) => ({ text: line.replace(/^x\s+/i, ''), isDone: /^x\s+/i.test(line) }));
        const done = list.filter(({ isDone }) => isDone).length;

        if (list.length === 0) {
            return (
                <Column padding={24} gap={12} align="center" justify="center">
                    <Text font="serif" size={width >= 600 ? 56 : 40} lineHeight={1} align="center">
                        {title || 'To do'}
                    </Text>
                    <Text size={16} align="center">
                        Add items in this screen's settings, one for each line
                    </Text>
                </Column>
            );
        }
        if (done === list.length && skipWhenDone) skip('Everything on the list is done');

        const rows = (
            <List more>
                {list.map(({ text, isDone }) => (
                    <Row gap={12} align="center">
                        <Box isDone={isDone} />
                        <Column grow={1}>
                            <Text size="heading" strike={isDone}>
                                {text}
                            </Text>
                        </Column>
                    </Row>
                ))}
            </List>
        );

        return title ? (
            <Frame title={title} note={`${done} of ${list.length} done`}>
                {rows}
            </Frame>
        ) : (
            <Column padding={24}>{rows}</Column>
        );
    },
});

function Box({ isDone }: { isDone: boolean }) {
    return (
        <svg width="22" height="22" viewBox="0 0 20 20">
            <rect
                x="1"
                y="1"
                width="18"
                height="18"
                fill={isDone ? 'black' : 'white'}
                stroke="black"
                stroke-width="2"
            />
            {isDone && <path d="M5 10l3.5 3.5 6.5-7" fill="none" stroke="white" stroke-width="2.5" />}
        </svg>
    );
}
