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
    const Layout = isAbove ? Column : Row;

    return (
        <Layout>
            {!!picture && <Image src={picture} width={image.width} height={image.height} />}
            <Column grow={1} padding={padding} gap={10}>
                {width >= 300 && <Text size="detail">From Wikipedia</Text>}
                <Text size="title">{title}</Text>
                <Text lineHeight={1.35}>{extract}</Text>
            </Column>
        </Layout>
    );
}
