export const settings = {
    place: { label: 'Place', default: 'London' },
    latitude: { label: 'Latitude', default: 51.5085, min: -90, max: 90 },
    longitude: { label: 'Longitude', default: -0.1257, min: -180, max: 180 },
} satisfies Settings;

export const refresh = 15 * 60;

export const permissions: Permissions = { hosts: ['api.open-meteo.com'] };

interface Forecast {
    current: {
        temperature_2m: number;
        apparent_temperature: number;
        weather_code: number;
        wind_speed_10m: number;
    };
    daily: {
        time: string[];
        weather_code: number[];
        temperature_2m_max: number[];
        temperature_2m_min: number[];
        precipitation_probability_max: (number | null)[];
    };
}

type Weather = DataOf<typeof data>;

export async function data({ settings: { latitude, longitude } }: Screen<typeof settings>) {
    const query = [
        `latitude=${latitude}`,
        `longitude=${longitude}`,
        // Days start and end where the weather is.
        'timezone=auto',
        'forecast_days=5',
        'current=temperature_2m,apparent_temperature,weather_code,wind_speed_10m',
        'daily=weather_code,temperature_2m_max,temperature_2m_min,precipitation_probability_max',
    ];
    const response = await fetch(`https://api.open-meteo.com/v1/forecast?${query.join('&')}`);
    if (!response.ok) throw new Error(`The weather service answered with status ${response.status}`);

    const { current, daily }: Forecast = await response.json();

    return {
        updated: date('now', '%H:%M'),
        temperature: Math.round(current.temperature_2m),
        feelsLike: Math.round(current.apparent_temperature),
        wind: Math.round(current.wind_speed_10m),
        conditions: describe(current.weather_code),
        days: daily.time.map((day, index) => ({
            name: index === 0 ? 'Today' : date(day, '%A'),
            conditions: describe(daily.weather_code[index]),
            high: Math.round(daily.temperature_2m_max[index]),
            low: Math.round(daily.temperature_2m_min[index]),
            rain: daily.precipitation_probability_max[index] ?? 0,
        })),
    };
}

export function render(
    { updated, temperature, feelsLike, wind, conditions, days }: Weather,
    { settings: { place } }: Screen<typeof settings>,
) {
    return (
        <Column padding={32} justify="between">
            <Row justify="between" align="center">
                <Text font="serif" size={220} lineHeight={0.8}>
                    {temperature}°
                </Text>
                <Row gap={24} align="center">
                    <Column gap={4}>
                        <Text size={36} align="end">
                            {conditions.name}
                        </Text>
                        <Text size={20} align="end">
                            Feels like {feelsLike}°
                        </Text>
                        <Text size={20} align="end">
                            Wind {wind} km/h
                        </Text>
                    </Column>
                    <Icon name={conditions.icon} size={128} />
                </Row>
            </Row>

            <Column height={1} background="black" />

            <Row gap={24}>
                {days.map((day) => (
                    <Day {...day} />
                ))}
            </Row>

            <Row justify="between">
                <Text size={12}>{place}</Text>
                <Text size={12}>Updated {updated}</Text>
            </Row>
        </Column>
    );
}

function Day({ name, conditions, high, low, rain }: Weather['days'][number]) {
    return (
        <Column grow={1} gap={6}>
            <Row justify="between" align="center">
                <Text>{name}</Text>
                <Icon name={conditions.icon} size={36} />
            </Row>
            <Text font="serif" size={40} lineHeight={1}>
                {high}° {low}°
            </Text>
            <Text size={14}>{rain}% rain</Text>
            <Column height={9} border={1}>
                <Column height={7} width={`${rain}%`} background="black" />
            </Column>
        </Column>
    );
}

// Codes are listed at https://open-meteo.com/en/docs. Each row covers every code up to its number.
const conditionsByCode: [number, string, IconName][] = [
    [0, 'Clear', 'sun'],
    [2, 'Partly cloudy', 'partly'],
    [3, 'Cloudy', 'cloud'],
    [48, 'Fog', 'fog'],
    [57, 'Drizzle', 'rain'],
    [67, 'Rain', 'rain'],
    [77, 'Snow', 'snow'],
    [82, 'Showers', 'rain'],
    [86, 'Snow showers', 'snow'],
    [99, 'Thunder', 'thunder'],
];

function describe(code: number) {
    const conditions = conditionsByCode.find(([highest]) => code <= highest);
    if (!conditions) throw new Error(`Unknown weather code ${code}`);

    const [, name, icon] = conditions;

    return { name, icon };
}

const cloud = 'M14 32h22a8 8 0 0 0 1-16 12 12 0 0 0-23-2 9 9 0 0 0 0 18z';

type IconName = keyof typeof icons;

const icons = {
    sun: <Sun x={24} y={24} />,
    partly: (
        <>
            <Sun x={32} y={17} rays={[-45, 0, 45, 90]} />
            <path d={cloud} transform="translate(0 9)" fill="white" />
        </>
    ),
    cloud: <path d={cloud} transform="translate(0 3)" />,
    fog: (
        <>
            <path d={cloud} />
            <path d="M8 38h32M14 44h22" />
        </>
    ),
    rain: (
        <>
            <path d={cloud} />
            <path d="M16 37l-3 7M26 37l-3 7M36 37l-3 7" />
        </>
    ),
    snow: (
        <>
            <path d={cloud} />
            <path d="M14 38v6M11 41h6M25 38v6M22 41h6M36 38v6M33 41h6" />
        </>
    ),
    thunder: (
        <>
            <path d={cloud} />
            <path d="M27 34l-6 6h6l-5 6" />
        </>
    ),
};

function Icon({ name, size }: { name: IconName; size: number }) {
    return (
        <svg width={size} height={size} viewBox="0 0 48 48">
            <g fill="none" stroke="black" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round">
                {icons[name]}
            </g>
        </svg>
    );
}

function Sun({ x, y, rays = [0, 45, 90, 135, 180, 225, 270, 315] }: { x: number; y: number; rays?: number[] }) {
    return (
        <g transform={`translate(${x} ${y})`}>
            <circle r="7" />
            {rays.map((angle) => (
                <path d="M0 -11v-4" transform={`rotate(${angle})`} />
            ))}
        </g>
    );
}
