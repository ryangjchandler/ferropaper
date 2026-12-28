// Few Wikipedias share their featured article this way.
export const settings = {
    language: { label: 'Language', default: 'en', options: { en: 'English', de: 'German', sv: 'Swedish' } },
} satisfies Settings;

export const refresh = 60 * 60;

export const permissions: Permissions = {
    hosts: ['api.wikimedia.org', 'upload.wikimedia.org', 'thumb.wikimedia.org'],
};

const headers = { 'User-Agent': 'Ferropaper (https://github.com/ryangjchandler/ferropaper)' };

interface Feed {
    tfa?: { titles: { normalized: string }; extract: string; thumbnail?: { source: string } };
}

export async function data({ settings: { language } }: Screen<typeof settings>) {
    const response = await fetch(
        `https://api.wikimedia.org/feed/v1/wikipedia/${language}/featured/${date('now', '%Y/%m/%d')}`,
        { headers },
    );
    if (!response.ok) throw new Error(`Wikipedia answered with status ${response.status}`);

    const { tfa }: Feed = await response.json();
    if (!tfa) return null;

    return {
        title: tfa.titles.normalized,
        extract: tfa.extract.trim(),
        // The article is still worth reading without its picture.
        picture: tfa.thumbnail && (await fetchImage(tfa.thumbnail.source, { headers }).catch(() => undefined)),
    };
}

export function render(article: DataOf<typeof data>, { width, height }: Screen<typeof settings>) {
    if (!article) skip('Wikipedia has no featured article today');

    const { title, extract, picture } = article;
    const isTall = height >= 420;
    const isAbove = width < 600 && isTall;
    const padding = isTall ? 28 : 20;
    const image = !picture
        ? { width: 0, height: 0 }
        : isAbove
          ? { width, height: Math.floor(height * 0.4) }
          : { width: Math.floor(width * (width >= 600 ? 0.42 : 0.32)), height };
    const textWidth = width - (isAbove ? 0 : image.width) - 2 * padding;
    const space = height - (isAbove ? image.height : 0) - 2 * padding;

    const titleSize = isTall && !isAbove ? 48 : width >= 600 ? 40 : 28;
    // Serif letters are about 0.4 as wide as they're tall.
    const titleLines = Math.min(3, Math.ceil((title.length + 2) / (textWidth / (0.42 * titleSize))));
    const textSize = isTall && !isAbove ? 18 : width >= 600 ? 16 : 14;
    const lines = Math.floor((space - titleLines * titleSize - 13 * 1.25 - 20) / (textSize * 1.35));

    const Layout = isAbove ? Column : Row;

    return (
        <Layout>
            {!!picture && <Image src={picture} width={image.width} height={image.height} />}
            <Column grow={1} padding={padding} gap={10}>
                {width >= 300 && <Text size={13}>From Wikipedia</Text>}
                <Text font="serif" size={titleSize} lineHeight={1}>
                    {clip(title, titleLines, textWidth, titleSize * 0.8)}
                </Text>
                <Text size={textSize} lineHeight={1.35}>
                    {clip(extract, lines, textWidth, textSize)}
                </Text>
            </Column>
        </Layout>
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
