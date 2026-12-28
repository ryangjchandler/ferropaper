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

export default definePlugin({
    refresh: 15 * 60,

    permissions: { hosts: ['query1.finance.yahoo.com'] },

    settings: {
        symbols: {
            label: 'Symbols',
            default: 'AAPL, MSFT, GOOGL, AMZN, NVDA, TSLA',
            hint: 'Up to 12, as Yahoo Finance writes them, such as AAPL, VOD.L, ^FTSE or EURUSD=X.',
        },
    },

    async data({ settings: { symbols } }) {
        const wanted = symbols
            .split(/[\s,]+/)
            .filter(Boolean)
            .slice(0, 12);
        if (wanted.length === 0) throw new Error('Enter at least one symbol');

        return Promise.all(wanted.map(load));
    },

    render(items, { width, height, updated }) {
        // A few get a chart each below their prices. More fit with it in between.
        const isLarge = width >= 600 && height >= 420 && items.length <= 6;

        return (
            <Frame title="Stocks" note={`Past month${updated ? `, updated ${date(updated, '%H:%M')}` : ''}`}>
                <List>
                    {items.map(({ symbol, name, price, change, history }) => (
                        <Column gap={8}>
                            <Row gap={16} align="center">
                                <Column width={isLarge ? undefined : 104} grow={isLarge ? 1 : undefined}>
                                    <Text font="serif" size="heading">
                                        {symbol}
                                    </Text>
                                    <Text size="detail">{name}</Text>
                                </Column>
                                {!isLarge && <Chart values={history} />}
                                <Column align="end">
                                    <Text font="serif" size="heading">
                                        {price}
                                    </Text>
                                    <Change percent={change} />
                                </Column>
                            </Row>
                            {isLarge && <Chart values={history} />}
                        </Column>
                    ))}
                </List>
            </Frame>
        );
    },
});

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

interface Item {
    symbol: string;
    name: string;
    price: string;
    /** In percent. */
    change: number;
    history: number[];
}

function Change({ percent }: { percent: number }) {
    return (
        <Row gap={5} align="center">
            <svg width="9" height="8">
                {Math.abs(percent) >= 0.005 && <polygon points={percent > 0 ? '0,8 9,8 4.5,0' : '0,0 9,0 4.5,8'} />}
            </svg>
            <Text size="detail">{Math.abs(percent).toFixed(2)}%</Text>
        </Row>
    );
}

const signs: Record<string, string> = { USD: '$', EUR: '€', GBP: '£', JPY: '¥', INR: '₹' };

/** Such as `$1,234.50`, or `1,234.50 CHF` for a currency without a sign here. */
function money(value: number, currency: string, decimals: number): string {
    const [whole, fraction] = value.toFixed(decimals).split('.');
    const amount = whole.replace(/\B(?=(\d{3})+$)/g, ',') + (fraction ? `.${fraction}` : '');

    return signs[currency] ? signs[currency] + amount : `${amount} ${currency}`;
}
