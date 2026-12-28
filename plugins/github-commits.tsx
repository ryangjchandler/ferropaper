export default definePlugin({
    refresh: 15 * 60,

    permissions: { hosts: ['github.com'] },

    settings: {
        repository: {
            label: 'Repository',
            default: 'laravel/framework',
            hint: 'A public one, such as laravel/framework.',
        },
        branch: { label: 'Branch', default: '', optional: true, hint: 'Leave this empty for the default branch.' },
    },

    async data({ settings: { repository, branch } }) {
        if (!/^[\w.-]+\/[\w.-]+$/.test(repository)) throw new Error('Enter the repository as owner/name');

        const path = branch ? `commits/${branch.split('/').map(encodeURIComponent).join('/')}` : 'commits';
        const response = await fetch(`https://github.com/${repository}/${path}.atom`);
        if (response.status === 404)
            throw new Error(`GitHub has no public ${repository}${branch && ` with ${branch}`}`);
        if (!response.ok) throw new Error(`GitHub answered with status ${response.status}`);

        const entries = (await response.text()).split('<entry>').slice(1, 13);

        return {
            commits: entries.map((entry) => ({
                title: read(entry, 'title'),
                author: read(entry, 'name'),
                when: date(read(entry, 'updated'), '%-d %b, %H:%M'),
            })),
        };
    },

    render: ({ commits }, { updated, settings: { repository, branch } }) => (
        <Frame
            title={repository}
            note={[branch, updated && `updated ${date(updated, '%H:%M')}`]
                .filter(Boolean)
                .join(', ')
                .replace(/^updated/, 'Updated')}
        >
            <List>
                {commits.map(({ title, author, when }) => (
                    <Column gap={2}>
                        <Text>{title}</Text>
                        <Text size="detail">
                            {author}, {when}
                        </Text>
                    </Column>
                ))}
            </List>
        </Frame>
    ),
});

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
