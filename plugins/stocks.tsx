export const settings = {
    symbols: {
        label: 'Symbols',
        default: 'AAPL, MSFT, GOOGL, AMZN, NVDA, TSLA',
        hint: 'Up to 12, as Yahoo Finance writes them, such as AAPL, VOD.L, ^FTSE or EURUSD=X.',
    },
} satisfies Settings;

export const refresh = 15 * 60;

export const permissions: Permissions = { hosts: ['query1.finance.yahoo.com'] };

interface Quote {
    chart: {
        result:
            | {
                  meta: {
                      symbol: string;
                      shortName?: string;
                      longName?: string;
                      currency?: string;
                      regularMarketPrice: number;
                      regularMarketChangePercent?: number;
                      priceHint?: number;
                  };
                  // Without any closing prices, `close` is missing. Days without trading are `null`.
                  indicators: { quote: { close?: (number | null)[] }[] };
              }[]
            | null;
    };
}

export async function data({ settings: { symbols } }: Screen<typeof settings>) {
    const wanted = symbols
        .split(/[\s,]+/)
        .filter(Boolean)
        .slice(0, 12);
    if (wanted.length === 0) throw new Error('Enter at least one symbol');

    return { updated: date('now', '%H:%M'), items: await Promise.all(wanted.map(load)) };
}

async function load(symbol: string): Promise<Item> {
    const response = await fetch(
        `https://query1.finance.yahoo.com/v8/finance/chart/${encodeURIComponent(symbol)}?range=1mo&interval=1d`,
        { headers: { 'User-Agent': 'Ferropaper (https://github.com/ryangjchandler/ferropaper)' } },
    );
    if (response.status === 404) throw new Error(`Yahoo Finance has no symbol ${symbol}`);
    if (!response.ok) throw new Error(`Yahoo Finance answered with status ${response.status}`);

    const { chart }: Quote = await response.json();
    const result = chart.result?.[0];
    if (!result) throw new Error(`Yahoo Finance sent nothing for ${symbol}`);

    const { meta, indicators } = result;
    const history = (indicators.quote[0]?.close ?? []).filter((close) => close !== null);
    const previous = history.at(-2) ?? meta.regularMarketPrice;

    return {
        symbol: meta.symbol,
        name: meta.shortName ?? meta.longName ?? '',
        price: money(meta.regularMarketPrice, meta.currency ?? '', meta.priceHint ?? 2).trim(),
        change: meta.regularMarketChangePercent ?? (meta.regularMarketPrice / previous - 1) * 100,
        history,
    };
}

export function render({ updated, items }: DataOf<typeof data>, { width, height }: Screen<typeof settings>) {
    return (
        <Market title="Stocks" note={`Past month, updated ${updated}`} items={items} width={width} height={height} />
    );
}

interface Item {
    symbol: string;
    name: string;
    price: string;
    /** In percent. */
    change: number;
    history: number[];
}

/** Each item in a grid, with a chart below when there's room and beside it when there isn't. */
function Market({
    title,
    note,
    items,
    width,
    height,
}: {
    title: string;
    note: string;
    items: Item[];
    width: number;
    height: number;
}) {
    const isTall = height >= 420;
    const padding = isTall ? 28 : 20;
    const gap = isTall ? 14 : 10;
    const titleSize = isTall ? 40 : 32;
    const columns = width >= 600 && items.length > 1 ? 2 : 1;
    const cellWidth = (width - 2 * padding - (columns - 1) * 40) / columns;
    const space = height - 2 * padding - titleSize - 2 - 2 * gap;
    const rows = Math.min(Math.ceil(items.length / columns), Math.floor(space / 46));
    const cellHeight = Math.floor(space / rows);
    const shown = items.slice(0, rows * columns);

    return (
        <Column padding={padding} gap={gap}>
            <Row justify="between" align="center">
                <Text font="serif" size={titleSize} lineHeight={1}>
                    {title}
                </Text>
                {width >= 300 && <Text size={13}>{note}</Text>}
            </Row>

            <Column height={2} background="black" />

            <Column grow={1}>
                {Array.from({ length: rows }, (_, row) => (
                    <Row gap={40} height={cellHeight}>
                        {shown.slice(row * columns, (row + 1) * columns).map((item) => (
                            <Cell item={item} width={cellWidth} height={cellHeight} />
                        ))}
                    </Row>
                ))}
            </Column>
        </Column>
    );
}

function Cell({ item, width, height }: { item: Item; width: number; height: number }) {
    const { symbol, name, price, change, history } = item;
    const isStacked = height >= 96;
    const room = width - (isStacked ? 20 : 90);
    // Long prices get smaller, with serif letters about 0.45 as wide as they're tall.
    const size = Math.min(
        height >= 180 ? 48 : isStacked ? 32 : 24,
        Math.floor(room / (0.45 * (symbol.length + price.length))),
    );
    const nameWidth = isStacked ? width - 90 : 110;
    const chartWidth = isStacked ? width : width - 230;

    return (
        <Column width={width} height={height} gap={8} justify={isStacked ? 'start' : 'center'}>
            <Row justify="between" align="center">
                <Column width={nameWidth}>
                    <Text font="serif" size={size} lineHeight={1}>
                        {symbol}
                    </Text>
                    <Text size={13}>
                        {/* Capitals are wider. */}
                        {clip(name, 1, nameWidth, /[a-z]/.test(name) ? 13 : 17)}
                    </Text>
                </Column>
                {!isStacked && chartWidth >= 60 && <Chart values={history} width={chartWidth} height={32} />}
                <Column align="end">
                    <Text font="serif" size={size} lineHeight={1}>
                        {price}
                    </Text>
                    <Row gap={5} align="center">
                        <svg width="9" height="8">
                            {Math.abs(change) >= 0.005 && (
                                <polygon points={change > 0 ? '0,8 9,8 4.5,0' : '0,0 9,0 4.5,8'} />
                            )}
                        </svg>
                        <Text size={13}>{Math.abs(change).toFixed(2)}%</Text>
                    </Row>
                </Column>
            </Row>
            {isStacked && <Chart values={history} width={width} height={height - size - 40} />}
        </Column>
    );
}

function Chart({ values, width, height }: { values: number[]; width: number; height: number }) {
    const low = Math.min(...values);
    const range = Math.max(...values) - low || 1;
    const points = values.map((value, index) => {
        const x = (index / Math.max(1, values.length - 1)) * (width - 2) + 1;
        const y = height - 2 - ((value - low) / range) * (height - 4);

        return `${x.toFixed(1)},${y.toFixed(1)}`;
    });

    return (
        <svg width={Math.floor(width)} height={Math.floor(height)}>
            <polyline points={points.join(' ')} fill="none" stroke="black" stroke-width="2" stroke-linejoin="round" />
        </svg>
    );
}

const signs: Record<string, string> = { USD: '$', EUR: '€', GBP: '£', JPY: '¥', INR: '₹' };

/** Such as `$1,234.50`, or `1,234.50 CHF` for a currency without a sign here. */
function money(value: number, currency: string, decimals: number): string {
    const [whole, fraction] = value.toFixed(decimals).split('.');
    const amount = whole.replace(/\B(?=(\d{3})+$)/g, ',') + (fraction ? `.${fraction}` : '');

    return signs[currency] ? signs[currency] + amount : `${amount} ${currency}`;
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
