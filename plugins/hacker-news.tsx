// New posts need a few points, or most would be ones that nobody has looked at.
const lists: Record<string, { title: string; path: string }> = {
    front: { title: 'Hacker News', path: 'search?tags=front_page' },
    new: { title: 'New on Hacker News', path: 'search_by_date?tags=story&numericFilters=points%3E4' },
    ask: { title: 'Ask HN', path: 'search_by_date?tags=ask_hn&numericFilters=points%3E4' },
    show: { title: 'Show HN', path: 'search_by_date?tags=show_hn&numericFilters=points%3E4' },
};

interface Results {
    hits: {
        title: string;
        // Missing when the post is a question or discussion.
        url?: string;
        points: number;
        num_comments: number;
    }[];
}

export default definePlugin({
    refresh: 15 * 60,

    permissions: { hosts: ['hn.algolia.com'] },

    settings: {
        list: {
            label: 'Stories',
            default: 'front',
            options: { front: 'Front page', new: 'New', ask: 'Ask HN', show: 'Show HN' },
        },
    },

    async data({ settings: { list } }) {
        const response = await fetch(`https://hn.algolia.com/api/v1/${lists[list].path}&hitsPerPage=30`);
        if (!response.ok) throw new Error(`Hacker News answered with status ${response.status}`);

        const { hits }: Results = await response.json();

        return {
            stories: hits.map(({ title, url, points, num_comments }) => ({
                title,
                site: url?.split('/')[2].replace(/^www\./, '') ?? 'Hacker News',
                points,
                comments: num_comments,
            })),
        };
    },

    render: ({ stories }, { updated, settings: { list } }) => (
        <Frame title={lists[list].title} note={updated && `Updated ${date(updated, '%H:%M')}`}>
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
    ),
});
