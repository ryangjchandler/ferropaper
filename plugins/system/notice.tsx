export default definePlugin({
    settings: {
        title: { label: 'Title', default: '' },
        message: { label: 'Message', default: '' },
    },

    render(_, { width, settings: { title, message } }) {
        const logo = width >= 700 ? 72 : 48;

        return (
            <Column padding={32} gap={16} align="center" justify="center">
                <svg width={logo} height={logo} viewBox="0 0 32 32">
                    <path
                        fill-rule="evenodd"
                        d="M8.00 2.14L19.50 2.14L19.50 9.80L28.42 9.80L32.00 16.00L24.00 29.86L8.00 29.86L0.00 16.00ZM11.00 16.00a5 5 0 1 0 10 0a5 5 0 1 0 -10 0ZM21.50 2.14L21.50 7.80L27.27 7.80Z"
                    />
                </svg>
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
