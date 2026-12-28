export const settings = {
    feed: { label: 'Feed address', default: '', optional: true, format: 'url', hint: 'An RSS or Atom feed.' },
    view: {
        label: 'View',
        default: 'list',
        options: { list: 'Headlines', featured: 'The latest story, with its picture' },
    },
} satisfies Settings;

export const refresh = 30 * 60;

export const permissions: Permissions = { addresses: ['feed'] };

interface Story {
    title: string;
    text: string;
    /** Such as `28 Dec, 09:30`, or empty when the feed doesn't say. */
    published: string;
    image: string | null;
}

export async function data({ settings: { feed, view } }: Screen<typeof settings>) {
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
            text: clip(plain(html), 1, 600 * 9, 16),
            published: Number.isNaN(time) ? '' : date(new Date(time).toISOString(), '%-d %b, %H:%M'),
            image,
        });
    }

    // The feed's own title comes before its first story.
    return { name: plain(tag(xml.slice(0, xml.search(/<(item|entry)[\s>]/i)), 'title')), stories };
}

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

export function render(feed: DataOf<typeof data>, { width, height, settings: { view } }: Screen<typeof settings>) {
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

    const isWide = width >= 600;
    const isTall = height >= 420;
    const padding = isTall ? 28 : 20;
    const { name, stories } = feed;

    if (view === 'featured') {
        const [story] = stories;
        // Quarters are too small for a picture to be worth the space.
        const hasImage = story.image !== null && (isWide || isTall);
        const isSide = hasImage && isWide;
        const imageWidth = isSide ? Math.round(width * (isTall ? 0.45 : 0.36)) : width;
        const imageHeight = isSide ? height : Math.round(height * 0.42);
        const textWidth = (isSide ? width - imageWidth : width) - 2 * padding;
        const textHeight = (isSide || !hasImage ? height : height - imageHeight) - 2 * padding;
        const titleSize = isWide && isTall ? (hasImage ? 40 : 52) : isTall ? 30 : 26;
        const titleLines = Math.min(4, Math.max(1, Math.floor((textHeight * 0.55) / (titleSize * 1.1))));
        const title = clip(story.title, titleLines, textWidth, titleSize, 0.7);
        const titleHeight = Math.ceil(ems(title, 0.7) / (textWidth / titleSize)) * titleSize * 1.1;
        const textSize = isWide && isTall && !hasImage ? 18 : 16;
        const textLines = Math.floor((textHeight - titleHeight - 2 * 18 - 16) / (textSize * 1.4));

        const words = (
            <Column grow={1} padding={padding} gap={isTall ? 14 : 10}>
                <Text size={13}>{[name, story.published].filter(Boolean).join(', ')}</Text>
                <Text font="serif" size={titleSize} lineHeight={1.1}>
                    {title}
                </Text>
                {textLines > 0 && story.text !== '' && (
                    <Text size={textSize} lineHeight={1.4}>
                        {clip(story.text, textLines, textWidth, textSize)}
                    </Text>
                )}
            </Column>
        );
        const image = hasImage && <Image src={story.image} width={imageWidth} height={imageHeight} />;

        return isSide ? (
            <Row>
                {image}
                {words}
            </Row>
        ) : (
            <Column>
                {image}
                {words}
            </Column>
        );
    }

    const titleLines = isTall ? 2 : 1;
    const rowHeight = titleLines * 17 * 1.2 + 13 * 1.25 + 2 + (isTall ? 12 : 8);
    const count = Math.max(1, Math.floor((height - 2 * padding - (isTall ? 56 : 46) + (isTall ? 12 : 8)) / rowHeight));
    const textWidth = width - 2 * padding;

    return (
        <Column padding={padding} gap={isTall ? 14 : 10}>
            <Text font="serif" size={isTall ? 40 : 32} lineHeight={1}>
                {clip(name || 'News', 1, textWidth, isTall ? 40 : 32, 0.7)}
            </Text>
            <Column height={2} background="black" />
            <Column gap={isTall ? 12 : 8}>
                {stories.slice(0, count).map(({ title, published, text }) => (
                    <Column gap={2}>
                        <Text size={17} lineHeight={1.2}>
                            {clip(title, titleLines, textWidth, 17)}
                        </Text>
                        <Text size={13}>{clip(published || text || ' ', 1, textWidth, 13)}</Text>
                    </Column>
                ))}
            </Column>
        </Column>
    );
}

/** As many words of some text as fit on a number of lines, judged by the rough width of each letter. */
function clip(text: string, lines: number, width: number, size: number, scale = 1): string {
    // A little to spare, since these widths are rough.
    const room = (width / size) * 0.96;
    let [line, used] = [1, 0];
    const words = text.split(/\s+/).filter(Boolean);

    for (const [index, word] of words.entries()) {
        const length = ems(word, scale);
        if (used + (used > 0 ? 0.28 * scale : 0) + length <= room) {
            used += (used > 0 ? 0.28 * scale : 0) + length;
        } else if (line < lines && length <= room) {
            [line, used] = [line + 1, length];
        } else {
            // Room for an ellipsis after the last word that fits, or after as much of the next word as fits.
            const kept = words.slice(0, index);
            while (kept.length > 1 && used + 1.2 > room) used -= ems(kept.pop()!, scale) + 0.28 * scale;
            if (kept.length === index && used < room / 2) {
                let cut = 0;
                while (cut < word.length && used + 0.28 + ems(word.slice(0, cut + 1), scale) + 1.2 < room) cut++;
                kept.push(word.slice(0, cut));
            }

            return `${kept.join(' ').replace(/[,:;.]$/, '')}…`;
        }
    }

    return words.join(' ');
}

/** How wide Inter draws some text, in multiples of its size, or another font that's `scale` times as wide. */
function ems(text: string, scale = 1): number {
    let width = 0;
    for (const letter of text) {
        width += /[iljI.,:;'!|]/.test(letter)
            ? 0.28
            : /[ftr()-]/.test(letter)
              ? 0.38
              : /[mwMW]/.test(letter)
                ? 0.86
                : /[A-Z]/.test(letter)
                  ? 0.7
                  : /\d/.test(letter)
                    ? 0.6
                    : 0.56;
    }

    return width * scale;
}
