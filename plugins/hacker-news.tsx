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

export function render({ updated, stories }: DataOf<typeof data>, { width, height }: Screen) {
    const isWide = width >= 600;
    const isTall = height >= 420;
    const padding = isTall ? 28 : 20;
    // Titles that run on longer than this would push the stories below off the screen.
    const titleLines = isTall || !isWide ? 2 : 1;
    // Each story takes its lines of title and one of details, below a heading.
    const count = Math.min(6, Math.floor((height - 2 * padding - (isTall ? 70 : 54)) / (titleLines * 20 + 19)));
    const textWidth = width - 2 * padding - (isTall ? 40 : 30);

    return (
        <Column padding={padding} gap={isTall ? 14 : 10}>
            <Row justify="between" align="center">
                <Text font="serif" size={isTall ? 40 : 32} lineHeight={1}>
                    Hacker News
                </Text>
                {width >= 300 && <Text size={isTall ? 14 : 13}>Updated {updated}</Text>}
            </Row>

            <Column height={2} background="black" />

            <Column grow={1} justify="between">
                {stories.slice(0, count).map(({ title, site, points, comments }, index) => (
                    <Row gap={isTall ? 12 : 10}>
                        <Text font="serif" size={isTall ? 40 : 32} lineHeight={1} width={isTall ? 28 : 20}>
                            {index + 1}
                        </Text>
                        <Column grow={1} gap={2}>
                            <Text size={17} lineHeight={1.2}>
                                {clip(title, titleLines, textWidth, 17)}
                            </Text>
                            <Text size={13}>
                                {clip(`${site}, ${points} points, ${comments} comments`, 1, textWidth, 13)}
                            </Text>
                        </Column>
                    </Row>
                ))}
            </Column>
        </Column>
    );
}

/** As many words as fit on some lines of text this wide, with letters half as wide as they're tall. */
function clip(text: string, lines: number, width: number, size: number): string {
    // A word less on each line, for lines that wrap early.
    const length = Math.floor(lines * (width / (0.5 * size) - 6));
    if (text.length <= length) return text;

    const start = text.slice(0, length - 1);
    const end = start.lastIndexOf(' ');

    return `${(end > 0 ? start.slice(0, end) : start).replace(/[,:;.]$/, '')}…`;
}
