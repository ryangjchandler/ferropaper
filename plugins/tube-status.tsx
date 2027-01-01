interface LineStatus {
    statusSeverity: number;
    statusSeverityDescription: string;
    reason?: string | null;
}

interface Line {
    id: string;
    name: string;
    lineStatuses: LineStatus[];
}

type State = 'good' | 'closed' | 'problem';

// TfL's severities: 10 is Good Service, 18 No Issues and 20 Service Closed, which is the normal end of the day.
function stateOf(severity: number): State {
    if (severity === 10 || severity === 18) return 'good';
    if (severity === 20) return 'closed';
    return 'problem';
}

function sentence(text: string) {
    return text.charAt(0) + text.slice(1).toLowerCase();
}

export default definePlugin({
    refresh: 5 * 60,

    permissions: { hosts: ['api.tfl.gov.uk'] },

    settings: {
        lines: {
            label: 'Lines',
            hint: 'Choose only the lines you use, so that they fit on one page.',
            default: [
                'bakerloo',
                'central',
                'circle',
                'district',
                'hammersmith-city',
                'jubilee',
                'metropolitan',
                'northern',
                'piccadilly',
                'victoria',
                'waterloo-city',
            ],
            options: {
                bakerloo: 'Bakerloo',
                central: 'Central',
                circle: 'Circle',
                district: 'District',
                'hammersmith-city': 'Hammersmith & City',
                jubilee: 'Jubilee',
                metropolitan: 'Metropolitan',
                northern: 'Northern',
                piccadilly: 'Piccadilly',
                victoria: 'Victoria',
                'waterloo-city': 'Waterloo & City',
            },
        },
    },

    async data({ settings: { lines } }) {
        if (lines.length === 0) throw new Error('Choose at least one line in the settings');

        const response = await fetch('https://api.tfl.gov.uk/Line/Mode/tube/Status');
        if (!response.ok) throw new Error(`TfL answered with status ${response.status}. Try again in a few minutes.`);

        const found: Line[] = await response.json();
        const chosen = found
            .filter(({ id }) => lines.includes(id))
            .map(({ name, lineStatuses }) => {
                const states = lineStatuses.map(({ statusSeverity }) => stateOf(statusSeverity));
                const state =
                    (['problem', 'closed', 'good'] as State[]).find((each) => states.includes(each)) ?? 'good';
                const worst = lineStatuses.filter(({ statusSeverity }) => stateOf(statusSeverity) === state);
                // Each reason starts with the line's name, which the screen already shows.
                const prefix = new RegExp(`^\\s*${name.replace(/&/g, '(&|and)')} line\\s*:\\s*`, 'i');
                // Later reasons are usually the line's regular timetable, which isn't news.
                const first = worst.find(({ reason }) => reason?.trim());
                const reason = (first?.reason ?? '').replace(prefix, '').trim();
                const status =
                    [
                        ...new Set(worst.map(({ statusSeverityDescription }) => sentence(statusSeverityDescription))),
                    ].join(', ') || 'Good service';

                return {
                    name,
                    state,
                    // Some reasons start with the status, as in "Minor delays due to…".
                    details: reason.toLowerCase().startsWith(status.toLowerCase())
                        ? reason
                        : [status, reason.charAt(0).toUpperCase() + reason.slice(1)].filter(Boolean).join('. '),
                };
            });

        const order: State[] = ['problem', 'good', 'closed'];

        // Problems go first, in case there isn't room for every line.
        return { lines: order.flatMap((state) => chosen.filter((line) => line.state === state)) };
    },

    render({ lines }, { updated }) {
        const count = lines.filter(({ state }) => state === 'problem').length;
        const isClosed = lines.every(({ state }) => state === 'closed');

        return (
            <Frame
                title={
                    count === 0
                        ? `Tube: ${isClosed ? 'closed' : 'good service'}`
                        : `Tube: ${count} ${count === 1 ? 'line' : 'lines'} with problems`
                }
                note={updated && `Updated ${date(updated, '%H:%M')}`}
            >
                <List more>
                    {lines.map(({ name, state, details }) => (
                        <Row gap={16} align={state === 'good' ? 'center' : 'start'}>
                            <Mark state={state} />
                            <Column grow={1} gap={2}>
                                <Text size="heading">{name}</Text>
                                {state !== 'good' && <Text>{details}</Text>}
                            </Column>
                        </Row>
                    ))}
                </List>
            </Frame>
        );
    },
});

/** A tick in an outline, an exclamation mark in a solid circle, or a dash for a line that has stopped for the night. */
function Mark({ state }: { state: State }) {
    return (
        <svg width="32" height="32" viewBox="0 0 24 24">
            <g fill="none" stroke-width="2" stroke-linecap="round">
                <circle
                    cx="12"
                    cy="12"
                    r="10.5"
                    stroke="black"
                    fill={state === 'problem' ? 'black' : 'white'}
                    stroke-width="1.5"
                />
                {state === 'good' && <path d="M7.5 12.5l3 3l6-7" stroke="black" stroke-linejoin="round" />}
                {state === 'problem' && <path d="M12 6.5v7M12 17.3v.1" stroke="white" stroke-width="2.5" />}
                {state === 'closed' && <path d="M7.5 12h9" stroke="black" />}
            </g>
        </svg>
    );
}
