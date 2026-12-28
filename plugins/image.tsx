const refresh = 15 * 60;

export default definePlugin({
    refresh,

    permissions: { addresses: ['images'] },

    settings: {
        images: {
            label: 'Image addresses',
            default: '',
            multiline: true,
            optional: true,
            format: 'url',
            hint: 'One PNG, JPEG, WebP or GIF address for each line. Each refresh shows the next.',
        },
        fit: { label: 'Fit', default: 'cover', options: { cover: 'Fill the screen', contain: 'Show all of it' } },
        position: {
            label: 'Keep',
            default: 'center',
            options: { top: 'The top', center: 'The middle', bottom: 'The bottom' },
            when: { fit: 'cover' },
        },
        background: { label: 'Background', default: 'white', options: { white: 'White', black: 'Black' } },
        caption: { label: 'Caption', default: '', optional: true },
    },

    async data({ settings: { images } }) {
        const addresses = images
            .split('\n')
            .map((address) => address.trim())
            .filter(Boolean);
        if (addresses.length === 0) return null;

        // Photos are too big to keep for next time, so the time says which comes next.
        const first = Math.floor(Date.now() / (refresh * 1000)) % addresses.length;
        let reason = '';
        for (let offset = 0; offset < addresses.length; offset++) {
            try {
                return await fetchImage(addresses[(first + offset) % addresses.length]);
            } catch (error) {
                reason = error instanceof Error ? error.message : String(error);
            }
        }

        throw new Error(addresses.length === 1 ? reason : `None of the images could be shown. ${reason}`);
    },

    render(image, { width, height, settings: { fit, position, background, caption } }) {
        if (!image) {
            return (
                <Column padding={24} gap={12} align="center" justify="center">
                    <Text font="serif" size={width >= 600 ? 56 : 40} lineHeight={1} align="center">
                        Image
                    </Text>
                    <Text size={16} align="center">
                        Add the address of an image in this screen's settings
                    </Text>
                </Column>
            );
        }

        const bar = caption ? (height >= 420 ? 40 : 30) : 0;

        return (
            <Column background={background as Color}>
                <Image
                    src={image}
                    width={width}
                    height={height - bar}
                    fit={fit as 'cover' | 'contain'}
                    position={position as 'top' | 'center' | 'bottom'}
                    background={background as Color}
                />
                {caption !== '' && (
                    <Row
                        height={bar}
                        padding={height >= 420 ? 10 : 6}
                        align="center"
                        justify="center"
                        background="black"
                    >
                        <Text size={height >= 420 ? 16 : 14} color="white" align="center">
                            {caption}
                        </Text>
                    </Row>
                )}
            </Column>
        );
    },
});
