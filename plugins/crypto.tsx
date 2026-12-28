export const settings = {
    coins: { label: 'Coins', default: 'BTC, ETH, SOL, XRP, DOGE, ADA', hint: 'Up to 12 symbols, such as BTC.' },
    currency: {
        label: 'Currency',
        default: 'usd',
        options: { usd: 'US dollar', gbp: 'British pound', eur: 'Euro', jpy: 'Japanese yen', inr: 'Indian rupee' },
    },
} satisfies Settings;

export const refresh = 15 * 60;

export const permissions: Permissions = { hosts: ['api.coingecko.com'] };

interface Coin {
    symbol: string;
    name: string;
    // Missing for coins that aren't traded any more.
    current_price: number | null;
    price_change_percentage_24h: number | null;
    sparkline_in_7d: { price: number[] };
}

export async function data({ settings: { coins, currency } }: Screen<typeof settings>) {
    const wanted = coins
        .toLowerCase()
        .split(/[\s,]+/)
        .filter(Boolean)
        .slice(0, 12);
    if (wanted.length === 0) throw new Error('Enter at least one coin');

    const response = await fetch(
        `https://api.coingecko.com/api/v3/coins/markets?vs_currency=${currency}&symbols=${wanted.map(encodeURIComponent).join(',')}&sparkline=true`,
        { headers: { 'User-Agent': 'Ferropaper (https://github.com/ryangjchandler/ferropaper)' } },
    );
    if (response.status === 429) throw new Error('CoinGecko is limiting requests');
    if (!response.ok) throw new Error(`CoinGecko answered with status ${response.status}`);

    const found: Coin[] = await response.json();
    const items = wanted.map((symbol): Item => {
        const coin = found.find((coin) => coin.symbol === symbol);
        if (!coin || coin.current_price === null) throw new Error(`CoinGecko has no price for ${symbol.toUpperCase()}`);

        const price = coin.current_price;

        return {
            symbol: symbol.toUpperCase(),
            name: coin.name,
            price: money(price, currency.toUpperCase(), price >= 1000 ? 0 : price >= 1 ? 2 : price >= 0.01 ? 4 : 8),
            change: coin.price_change_percentage_24h ?? 0,
            // It has a price for each hour, which is more than a small chart can show.
            history: coin.sparkline_in_7d.price.filter((_, index) => index % 3 === 0),
        };
    });

    return { updated: date('now', '%H:%M'), items };
}

export function render({ updated, items }: DataOf<typeof data>, { width, height }: Screen<typeof settings>) {
    return <Market title="Crypto" note={`CoinGecko, ${updated}`} items={items} width={width} height={height} />;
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
