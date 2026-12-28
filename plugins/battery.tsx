export default definePlugin({
    widget(_, { device: { battery, charging } }) {
        if (battery === null) return null;

        return (
            <>
                {charging && (
                    <svg width={8} height={14}>
                        <path d="M5 0 0 8h3l-1 6 6-8H5z" />
                    </svg>
                )}
                <svg width={25} height={12}>
                    <rect x={1} y={1} width={20} height={10} fill="none" stroke="black" stroke-width={2} />
                    <rect x={22} y={4} width={3} height={4} />
                    <rect x={3} y={3} width={Math.round((16 * battery) / 100)} height={6} />
                </svg>
                <Text>{battery}%</Text>
            </>
        );
    },
});
