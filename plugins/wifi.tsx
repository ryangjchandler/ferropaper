export default definePlugin({
    settings: {
        show: {
            label: 'Show',
            default: 'bars',
            options: { bars: 'Bars', strength: 'Signal in dBm', both: 'Both' },
        },
    },

    widget(_, { device: { wifi }, settings: { show } }) {
        if (wifi === null) return null;

        // The same steps as Ferropaper's home page.
        const bars = [-Infinity, -80, -70, -60].filter((least) => wifi >= least).length;

        return (
            <>
                {show !== 'strength' && (
                    <svg width={18} height={14}>
                        {[1, 2, 3, 4].map((bar) => {
                            const height = bar * 3 + 2;

                            // A missing bar leaves its foot, so that the strength is clear without counting.
                            return (
                                <rect
                                    x={(bar - 1) * 5}
                                    y={14 - (bar <= bars ? height : 2)}
                                    width={3}
                                    height={bar <= bars ? height : 2}
                                />
                            );
                        })}
                    </svg>
                )}
                {show !== 'bars' && <Text>{wifi} dBm</Text>}
            </>
        );
    },
});
