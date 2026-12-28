interface Coin {
    symbol: string;
    name: string;
    // Missing for coins that aren't traded any more.
    current_price: number | null;
    price_change_percentage_24h: number | null;
    sparkline_in_7d: { price: number[] };
}

export default definePlugin({
    refresh: 15 * 60,

    permissions: { hosts: ['api.coingecko.com'] },

    settings: {
        coins: { label: 'Coins', default: 'BTC, ETH, SOL, XRP, DOGE, ADA', hint: 'Up to 12 symbols, such as BTC.' },
        currency: {
            label: 'Currency',
            default: 'usd',
            options: { usd: 'US dollar', gbp: 'British pound', eur: 'Euro', jpy: 'Japanese yen', inr: 'Indian rupee' },
        },
    },

    async data({ settings: { coins, currency } }) {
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
            if (!coin || coin.current_price === null)
                throw new Error(`CoinGecko has no price for ${symbol.toUpperCase()}`);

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

        return items;
    },

    render(items, { width, height, updated }) {
        // A few get a chart each below their prices. More fit with it in between.
        const isLarge = width >= 600 && height >= 420 && items.length <= 6;

        return (
            <Frame title="Crypto" note={`Past week, CoinGecko${updated ? `, ${date(updated, '%H:%M')}` : ''}`}>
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
