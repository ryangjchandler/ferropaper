interface Story {
    title: string;
    text: string;
    /** Such as `28 Dec, 09:30`, or empty when the feed doesn't say. */
    published: string;
    image: string | null;
}

export default definePlugin({
    refresh: 30 * 60,

    permissions: { addresses: ['feed'] },

    settings: {
        feed: { label: 'Feed address', default: '', optional: true, format: 'url', hint: 'An RSS or Atom feed.' },
        view: {
            label: 'View',
            default: 'list',
            options: { list: 'Headlines', featured: 'The latest story, with its picture' },
        },
    },

    async data({ settings: { feed, view } }) {
        if (!feed.trim()) return null;

        const response = await fetch(feed.trim());
        if (!response.ok) throw new Error(`The feed answered with status ${response.status}`);

        const xml = await response.text();
        const entries = [...xml.matchAll(/<(item|entry)[\s>][\s\S]*?<\/\1>/gi)].map(([entry]) => entry).slice(0, 12);
        if (entries.length === 0) throw new Error('That address has no RSS or Atom stories');

        const stories: Story[] = [];
        for (const [index, entry] of entries.entries()) {
            const html = decode(
                tag(entry, 'content:encoded') ||
                    tag(entry, 'content') ||
                    tag(entry, 'description') ||
                    tag(entry, 'summary'),
            );
            const image = view === 'featured' && index === 0 ? await picture(entry, html, feed.trim()) : null;
            const time = Date.parse(
                tag(entry, 'pubDate') || tag(entry, 'published') || tag(entry, 'updated') || tag(entry, 'dc:date'),
            );

            stories.push({
                title: plain(tag(entry, 'title')),
                text: plain(html).slice(0, 1200),
                published: Number.isNaN(time) ? '' : date(new Date(time).toISOString(), '%-d %b, %H:%M'),
                image,
            });
        }

        // The feed's own title comes before its first story.
        return { name: plain(tag(xml.slice(0, xml.search(/<(item|entry)[\s>]/i)), 'title')), stories };
    },

    render(feed, { width, height, settings: { view } }) {
        if (!feed) {
            return (
                <Column padding={24} gap={12} align="center" justify="center">
                    <Text font="serif" size={width >= 600 ? 56 : 40} lineHeight={1} align="center">
                        News feed
                    </Text>
                    <Text size={16} align="center">
                        Add the address of an RSS or Atom feed in this screen's settings
                    </Text>
                </Column>
            );
        }

        const { name, stories } = feed;

        if (view === 'featured') {
            const [story] = stories;
            const isWide = width >= 600;
            const isTall = height >= 420;
            // Quarters are too small for a picture to be worth the space.
            const hasImage = story.image !== null && (isWide || isTall);
            const Layout = isWide ? Row : Column;

            return (
                <Layout>
                    {hasImage && (
                        <Image
                            src={story.image}
                            width={isWide ? Math.round(width * (isTall ? 0.45 : 0.36)) : width}
                            height={isWide ? height : Math.round(height * 0.42)}
                        />
                    )}
                    <Column grow={1} padding={isTall ? 28 : 20} gap={isTall ? 14 : 10}>
                        <Text size="detail">{[name, story.published].filter(Boolean).join(', ')}</Text>
                        <Text size="display">{story.title}</Text>
                        {story.text !== '' && <Text grow={1}>{story.text}</Text>}
                    </Column>
                </Layout>
            );
        }

        return (
            <Frame title={name || 'News'}>
                <List>
                    {stories.map(({ title, published, text }) => (
                        <Column gap={2}>
                            <Text>{title}</Text>
                            <Text size="detail">{published || text}</Text>
                        </Column>
                    ))}
                </List>
            </Frame>
        );
    },
});

/** A story's picture, if the feed names one and it can be fetched. Pictures are often on hosts that weren't allowed. */
async function picture(entry: string, html: string, feed: string): Promise<string | null> {
    const candidates = [
        /<media:(?:content|thumbnail)[^>]*\burl="([^"]+)"/i.exec(entry)?.[1],
        /<enclosure[^>]*\burl="([^"]+)"[^>]*type="image/i.exec(entry)?.[1],
        /<enclosure[^>]*type="image[^>]*\burl="([^"]+)"/i.exec(entry)?.[1],
        /<link[^>]*rel="enclosure"[^>]*href="([^"]+\.(?:jpe?g|png|webp|gif)[^"]*)"/i.exec(entry)?.[1],
        /<img[^>]*\bsrc="([^"]+)"/i.exec(html)?.[1],
    ];

    for (const candidate of new Set(candidates.filter((url) => url !== undefined))) {
        const address = decode(candidate);
        const origin = /^https?:\/\/[^/]+/.exec(feed)?.[0] ?? '';
        try {
            return await fetchImage(
                address.startsWith('//') ? `https:${address}` : address.startsWith('/') ? origin + address : address,
            );
        } catch {
            // The next might work, and a story without a picture still works.
        }
    }

    return null;
}

function tag(xml: string, name: string): string {
    const content = new RegExp(`<${name}(?:\\s[^>]*)?>([\\s\\S]*?)</${name}>`, 'i').exec(xml)?.[1] ?? '';

    return content.replace(/^\s*<!\[CDATA\[([\s\S]*?)\]\]>\s*$/, '$1');
}

/** Text without its tags or entities. */
function plain(html: string): string {
    return decode(
        decode(html)
            .replace(/<(script|style)[\s\S]*?<\/\1>/gi, '')
            .replace(/<[^>]*>/g, ' '),
    )
        .replace(/\s+/g, ' ')
        .trim();
}

const entities: Record<string, string> = {
    amp: '&',
    lt: '<',
    gt: '>',
    quot: '"',
    apos: "'",
    nbsp: ' ',
    hellip: '…',
    mdash: '—',
    ndash: '–',
    lsquo: '‘',
    rsquo: '’',
    ldquo: '“',
    rdquo: '”',
    pound: '£',
    euro: '€',
    copy: '©',
    eacute: 'é',
};

function decode(text: string): string {
    return text.replace(/&(#x[\da-f]+|#\d+|[a-z]+);/gi, (entity, name: string) => {
        if (name[0] === '#')
            return String.fromCodePoint(
                Number(name[1] === 'x' || name[1] === 'X' ? `0${name.slice(1)}` : name.slice(1)),
            );

        return entities[name.toLowerCase()] ?? entity;
    });
}
