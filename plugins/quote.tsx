export const refresh = 60 * 60;

export const permissions: Permissions = { hosts: ['zenquotes.io'] };

export async function data() {
    const response = await fetch('https://zenquotes.io/api/today');
    if (!response.ok) throw new Error(`ZenQuotes answered with status ${response.status}`);

    const [{ q, a }]: { q: string; a: string }[] = await response.json();
    // Its complaints about too many requests look like quotes.
    if (a === 'zenquotes.io') throw new Error(q);

    return { quote: q.trim(), author: a.trim() };
}

export function render({ quote, author }: DataOf<typeof data>, { width, height }: Screen) {
    const isTall = height >= 420;
    const padding = isTall ? 40 : 24;
    const text = `“${quote}”`;
    const size = largest(text, width - 2 * padding, height - 2 * padding - 50);

    return (
        <Column padding={padding} justify="between">
            <Column grow={1} justify="center">
                <Text font="serif" size={size} lineHeight={1.1}>
                    {text}
                </Text>
            </Column>
            <Row justify="between" align="end">
                <Text size={isTall && width >= 600 ? 20 : 16}>{author}</Text>
                {/* ZenQuotes asks for this in return for using it free. */}
                <Text size={12}>zenquotes.io</Text>
            </Row>
        </Column>
    );
}

/** The largest size, in pixels, at which this text fits. */
function largest(text: string, width: number, height: number): number {
    for (let size = 80; size > 18; size -= 2) {
        // Serif letters are about 0.4 as wide as they're tall, and lines wrap a few letters early.
        const lines = Math.ceil(text.length / Math.max(1, width / (0.4 * size) - 4));
        const longest = Math.max(...text.split(' ').map((word) => word.length));

        if (lines * size * 1.1 <= height && longest * 0.5 * size <= width) return size;
    }

    return 18;
}
