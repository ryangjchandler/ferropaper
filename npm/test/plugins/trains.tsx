interface Train {
    time: string;
    to: string;
}

export default definePlugin({
    refresh: 120,

    permissions: { hosts: ['api.example.com'], secrets: { RAIL_KEY: 'api.example.com' } },

    settings: {
        station: { label: 'Station', default: 'Leeds' },
        limit: { label: 'Limit', default: 20, min: 1, max: 50 },
        lines: { label: 'Lines', default: [], options: { north: 'North', south: 'South' } },
    },

    async data({ settings: { station, limit, lines }, previous }) {
        const query = `limit=${limit}&lines=${lines.join('+')}`;
        const response = await fetch(`https://api.example.com/trains/${station}?${query}`, {
            headers: { Authorization: `Bearer ${secret('RAIL_KEY')}` },
        });
        if (!response.ok) throw new Error(`No trains for ${station}: status ${response.status}`);
        const trains: Train[] = await response.json();
        console.log('found', trains.length);
        if (trains.length === 0) skip('No more trains');

        return { trains, before: previous?.trains.length ?? null };
    },

    render: ({ trains, before }, { updated, settings: { station } }) => (
        <Frame title={`Trains from ${station}`} note={updated && date(updated, '%H:%M')}>
            {before !== null && <Text size="detail">{before} before</Text>}
            <List more>
                {trains.map(({ time, to }) => (
                    <Row gap={12}>
                        <Text size="heading">{time}</Text>
                        <Text size="heading">{to}</Text>
                    </Row>
                ))}
            </List>
        </Frame>
    ),

    widget: ({ trains }, { device: { battery } }) => (
        <Text>
            {trains[0].time}, {battery}%
        </Text>
    ),
});
