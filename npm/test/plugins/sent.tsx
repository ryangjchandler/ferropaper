export default definePlugin({
    webhook: 'data',

    render(_, { webhook, width }) {
        if (width === 400) while (true);

        return (
            <Text>
                {webhook?.title ?? 'Waiting'} on {new Date().toISOString()}
            </Text>
        );
    },
});
