export default definePlugin({
    widget: (_, { updated }) => `Last updated ${date(updated, '%H:%M')}`,
});
