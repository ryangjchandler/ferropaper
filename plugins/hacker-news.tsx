export const refresh = 15 * 60;

export const permissions: Permissions = { hosts: ['hn.algolia.com'] };

interface FrontPage {
    hits: {
        title: string;
        // Missing when the post is a question or discussion.
        url?: string;
        points: number;
        num_comments: number;
    }[];
}

export async function data() {
    const response = await fetch('https://hn.algolia.com/api/v1/search?tags=front_page&hitsPerPage=30');
    if (!response.ok) throw new Error(`Hacker News answered with status ${response.status}`);

    const { hits }: FrontPage = await response.json();

    return {
        updated: date('now', '%H:%M'),
        stories: hits.map(({ title, url, points, num_comments }) => ({
            title,
            site: url?.split('/')[2].replace(/^www\./, '') ?? 'Hacker News',
            points,
            comments: num_comments,
        })),
    };
}

export const render = ({ updated, stories }: DataOf<typeof data>) => (
    <Frame title="Hacker News" note={`Updated ${updated}`}>
        <List>
            {stories.map(({ title, site, points, comments }, index) => (
                <Row gap={12}>
                    <Text size="title" width={24}>
                        {index + 1}
                    </Text>
                    <Column grow={1} gap={2}>
                        <Text>{title}</Text>
                        <Text size="detail">
                            {site}, {points} points, {comments} comments
                        </Text>
                    </Column>
                </Row>
            ))}
        </List>
    </Frame>
);
