export default definePlugin({
    settings: {
        title: { label: 'Title', default: '' },
        message: { label: 'Message', default: '' },
    },

    render(_, { width, settings: { title, message } }) {
        return (
            <Column padding={32} gap={16} align="center" justify="center">
                <Text font="serif" size={width >= 700 ? 88 : 56} lineHeight={1} align="center">
                    {title}
                </Text>
                <Text size={20} align="center">
                    {message}
                </Text>
            </Column>
        );
    },
});
