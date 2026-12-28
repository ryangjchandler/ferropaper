interface Summary {
    page: { name: string };
    status: { indicator: string; description: string };
    incidents?: { name: string }[];
    components?: { name: string; status: string }[];
}

interface Page {
    name: string;
    isUp: boolean;
    description: string;
}

export default definePlugin({
    refresh: 5 * 60,

    permissions: { addresses: ['pages'] },

    settings: {
        pages: {
            label: 'Status pages',
            default: 'https://www.githubstatus.com\nhttps://status.claude.com\nhttps://status.openai.com',
            hint: 'One address on each line. This works with pages made with Statuspage, and others that copy its API.',
            format: 'url',
            multiline: true,
        },
    },

    async data({ settings: { pages } }) {
        const addresses = pages
            .split('\n')
            .map((address) => address.trim().replace(/\/+$/, ''))
            .filter(Boolean);
        const found = await Promise.all(addresses.map(load));

        return {
            // Problems go first, in case there isn't room for every page.
            pages: [...found.filter(({ isUp }) => !isUp), ...found.filter(({ isUp }) => isUp)],
        };
    },

    render({ pages }, { updated }) {
        const down = pages.filter(({ isUp }) => !isUp).length;

        return (
            <Frame
                title={down === 0 ? 'All up' : `${down} ${down === 1 ? 'problem' : 'problems'}`}
                note={updated && `Updated ${date(updated, '%H:%M')}`}
            >
                <List more>
                    {pages.map(({ name, isUp, description }) => (
                        <Row gap={16} align="center">
                            <Mark isUp={isUp} />
                            <Column grow={1} gap={2}>
                                <Text size="heading">{name}</Text>
                                <Text size="detail">{description}</Text>
                            </Column>
                        </Row>
                    ))}
                </List>
            </Frame>
        );
    },
});

async function load(address: string): Promise<Page> {
    try {
        const response = await fetch(`${address}/api/v2/summary.json`);
        if (!response.ok) throw new Error(`Answered with status ${response.status}`);

        const { page, status, incidents = [], components = [] }: Summary = await response.json();
        const affected = components.filter(({ status }) => status !== 'operational').map(({ name }) => name);

        return {
            name: page.name,
            isUp: status.indicator === 'none',
            description:
                status.indicator === 'none'
                    ? status.description
                    : (incidents[0]?.name ?? (affected.length > 0 ? affected.join(', ') : status.description)),
        };
    } catch (error) {
        // One page that's down shouldn't hide the others.
        return {
            name: address.split('/')[2] ?? address,
            isUp: false,
            description: `Couldn't check: ${error instanceof Error ? error.message : String(error)}`,
        };
    }
}

/** A tick in an outline, or an exclamation mark in a solid circle. */
function Mark({ isUp }: { isUp: boolean }) {
    return (
        <svg width="32" height="32" viewBox="0 0 24 24">
            <g fill="none" stroke-width="2" stroke-linecap="round">
                <circle cx="12" cy="12" r="10.5" stroke="black" fill={isUp ? 'white' : 'black'} stroke-width="1.5" />
                {isUp ? (
                    <path d="M7.5 12.5l3 3l6-7" stroke="black" stroke-linejoin="round" />
                ) : (
                    <path d="M12 6.5v7M12 17.3v.1" stroke="white" stroke-width="2.5" />
                )}
            </g>
        </svg>
    );
}
