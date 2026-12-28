export default definePlugin({
    webhook: 'image',

    settings: {
        fit: { label: 'Fit', default: 'cover', options: { cover: 'Fill the screen', contain: 'Show all of it' } },
        position: {
            label: 'Keep',
            default: 'center',
            options: { top: 'The top', center: 'The middle', bottom: 'The bottom' },
            when: { fit: 'cover' },
        },
        background: { label: 'Background', default: 'white', options: { white: 'White', black: 'Black' } },
    },

    render(_, { width, height, webhook: image, settings: { fit, position, background } }) {
        if (!image) {
            return (
                <Column padding={24} gap={12} align="center" justify="center">
                    <Text font="serif" size={width >= 600 ? 56 : 40} lineHeight={1} align="center">
                        Waiting for an image
                    </Text>
                    <Text size={16} align="center">
                        Open this screen's settings for the address to send a PNG, JPEG, WebP or GIF to
                    </Text>
                </Column>
            );
        }

        return (
            <Image
                src={image}
                width={width}
                height={height}
                fit={fit as 'cover' | 'contain'}
                position={position as 'top' | 'center' | 'bottom'}
                background={background as Color}
            />
        );
    },
});
