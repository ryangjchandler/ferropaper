export default definePlugin({
    settings: {
        label: { label: 'Label', default: 'Last updated', optional: true },
        clock: {
            label: 'Times',
            default: '24',
            options: { '24': '24-hour, like 14:30', '12': '12-hour, like 2:30 pm' },
        },
    },

    widget: (_, { updated, settings: { label, clock } }) =>
        `${label} ${date(updated, clock === '12' ? '%-I:%M %P' : '%H:%M')}`.trim(),
});
