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
    const response = await fetch('https://hn.algolia.com/api/v1/search?tags=front_page&hitsPerPage=6');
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

export function render({ updated, stories }: DataOf<typeof data>) {
    return (
        <Column padding={28} gap={14}>
            <Row justify="between" align="center">
                <Text font="serif" size={40} lineHeight={1}>
                    Hacker News
                </Text>
                <Text size={14}>Updated {updated}</Text>
            </Row>

            <Column height={2} background="black" />

            <Column grow={1} justify="between">
                {stories.map(({ title, site, points, comments }, index) => (
                    <Row gap={12}>
                        <Text font="serif" size={40} lineHeight={1} width={28}>
                            {index + 1}
                        </Text>
                        <Column grow={1} gap={2}>
                            <Text size={17} lineHeight={1.2}>
                                {title}
                            </Text>
                            <Text size={13}>
                                {site}, {points} points, {comments} comments
                            </Text>
                        </Column>
                    </Row>
                ))}
            </Column>
        </Column>
    );
}
