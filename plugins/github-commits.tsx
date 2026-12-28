export const settings = {
    repository: { label: 'Repository', default: 'laravel/framework', hint: 'A public one, such as laravel/framework.' },
    branch: { label: 'Branch', default: '', optional: true, hint: 'Leave this empty for the default branch.' },
} satisfies Settings;

export const refresh = 15 * 60;

export const permissions: Permissions = { hosts: ['github.com'] };

export async function data({ settings: { repository, branch } }: Screen<typeof settings>) {
    if (!/^[\w.-]+\/[\w.-]+$/.test(repository)) throw new Error('Enter the repository as owner/name');

    const path = branch ? `commits/${branch.split('/').map(encodeURIComponent).join('/')}` : 'commits';
    const response = await fetch(`https://github.com/${repository}/${path}.atom`);
    if (response.status === 404) throw new Error(`GitHub has no public ${repository}${branch && ` with ${branch}`}`);
    if (!response.ok) throw new Error(`GitHub answered with status ${response.status}`);

    const entries = (await response.text()).split('<entry>').slice(1, 13);

    return {
        updated: date('now', '%H:%M'),
        commits: entries.map((entry) => ({
            title: read(entry, 'title'),
            author: read(entry, 'name'),
            when: date(read(entry, 'updated'), '%-d %b, %H:%M'),
        })),
    };
}

/** The text of the first element with this name. */
function read(xml: string, name: string): string {
    const text = xml.match(new RegExp(`<${name}>([^<]*)</${name}>`))?.[1] ?? '';

    return text
        .trim()
        .replaceAll('&lt;', '<')
        .replaceAll('&gt;', '>')
        .replaceAll('&quot;', '"')
        .replaceAll('&#39;', "'")
        .replaceAll('&amp;', '&');
}

export function render(
    { updated, commits }: DataOf<typeof data>,
    { width, height, settings: { repository, branch } }: Screen<typeof settings>,
) {
    const isTall = height >= 420;
    const padding = isTall ? 28 : 20;
    const gap = isTall ? 14 : 10;
    const titleSize = isTall && width >= 600 ? 40 : 28;
    const textWidth = width - 2 * padding;
    // Wide screens have room for each title on one line.
    const lines = width >= 600 || !isTall ? 1 : 2;
    const count = Math.floor((height - 2 * padding - titleSize - 2 - 2 * gap) / (lines * 21 + 26));

    return (
        <Column padding={padding} gap={gap}>
            <Row justify="between" align="center">
                <Text font="serif" size={titleSize} lineHeight={1}>
                    {clip(repository, 1, textWidth - 60, titleSize * 0.85)}
                </Text>
                <Text size={13}>
                    {width >= 600 ? `${branch ? `${branch}, updated` : 'Updated'} ${updated}` : updated}
                </Text>
            </Row>

            <Column height={2} background="black" />

            <Column grow={1} justify={commits.length < count ? 'start' : 'between'} gap={8}>
                {commits.slice(0, count).map(({ title, author, when }) => (
                    <Column gap={2}>
                        <Text size={17} lineHeight={1.2}>
                            {clip(title, lines, textWidth, 17)}
                        </Text>
                        <Text size={13}>{clip(`${author}, ${when}`, 1, textWidth, 13)}</Text>
                    </Column>
                ))}
            </Column>
        </Column>
    );
}

/** As many words as fit on some lines of text this wide, with letters half as wide as they're tall. */
function clip(text: string, lines: number, width: number, size: number): string {
    // A word less on each line, for lines that wrap early.
    const length = Math.floor(lines * (width / (0.5 * size) - (lines > 1 ? 6 : 1)));
    if (text.length <= length) return text;

    const start = text.slice(0, length - 1);
    const end = start.lastIndexOf(' ');

    return `${(end > 0 ? start.slice(0, end) : start).replace(/[,:;.]$/, '')}…`;
}
