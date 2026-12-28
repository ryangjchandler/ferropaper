interface Forecast {
    utc_offset_seconds: number;
    daily: { sunrise: string[]; sunset: string[]; daylight_duration: number[] };
}

export default definePlugin({
    refresh: 30 * 60,

    permissions: { hosts: ['api.open-meteo.com'] },

    settings: {
        place: { label: 'Place', default: 'London' },
        latitude: { label: 'Latitude', default: 51.5085, min: -90, max: 90 },
        longitude: { label: 'Longitude', default: -0.1257, min: -180, max: 180 },
    },

    async data({ settings: { latitude, longitude } }) {
        const query = [
            `latitude=${latitude}`,
            `longitude=${longitude}`,
            // Show the times that clocks there show.
            'timezone=auto',
            'past_days=1',
            'forecast_days=1',
            'daily=sunrise,sunset,daylight_duration',
        ];
        const response = await fetch(`https://api.open-meteo.com/v1/forecast?${query.join('&')}`);
        if (!response.ok) throw new Error(`The weather service answered with status ${response.status}`);

        const { daily, utc_offset_seconds }: Forecast = await response.json();
        const [yesterday, today] = daily.daylight_duration;

        return {
            sunrise: daily.sunrise[1].slice(11),
            sunset: daily.sunset[1].slice(11),
            daylight: today,
            change: today - yesterday,
            utcOffset: utc_offset_seconds,
        };
    },

    render({ sunrise, sunset, daylight, change, utcOffset }, { width, height, settings: { place, latitude } }) {
        const now = Date.now();
        const angle = moonAngle(now);
        const minutes = Math.round(daylight / 60);
        const isWide = width >= 600;
        const isTall = height >= 420;
        const padding = isTall ? 32 : 24;
        const time = timeAt(now, utcOffset);

        const footer = (
            <Column gap={12}>
                <Column height={1} background="black" />
                <Row justify="between" align="end" gap={16}>
                    <Text size={isWide ? 20 : 16}>
                        {Math.floor(minutes / 60)} h {minutes % 60} min of daylight, {describeChange(change)}
                    </Text>
                    <Text size={14}>{place}</Text>
                </Row>
            </Column>
        );

        if (isWide && isTall) {
            return (
                <Column padding={padding} justify="between">
                    <Row gap={40}>
                        <Column width={440} gap={16}>
                            <SunPath sunrise={sunrise} sunset={sunset} time={time} width={440} height={220} />
                            <Times sunrise={sunrise} sunset={sunset} size={72} />
                        </Column>
                        <Column grow={1} gap={16} align="center">
                            <Moon angle={angle} isSouthern={latitude < 0} size={196} />
                            <Text font="serif" size={36} lineHeight={1} align="center">
                                {phaseName(angle)}
                            </Text>
                            <Column gap={2}>
                                <Text align="center">Full moon {nextPhase(now, 180)}</Text>
                                <Text align="center">New moon {nextPhase(now, 360)}</Text>
                            </Column>
                        </Column>
                    </Row>
                    {footer}
                </Column>
            );
        }

        const pathWidth = isWide ? 440 : width - 2 * padding;
        const timesSize = isTall ? 56 : 48;
        const hasMoon = !isWide && height >= 360;
        // Flatter than the full-size arc where there's too little height for it and what's below.
        const room = height - 2 * padding - (32 + timesSize) - (hasMoon ? 108 : 0) - (isTall ? 65 : 0);
        const pathHeight = Math.min(220, Math.round(pathWidth / 2), room);
        const sun = (
            <Column width={pathWidth} gap={12}>
                <SunPath sunrise={sunrise} sunset={sunset} time={time} width={pathWidth} height={pathHeight} />
                <Times sunrise={sunrise} sunset={sunset} size={timesSize} />
            </Column>
        );

        if (isWide) {
            return (
                <Row padding={padding} gap={40} align="center">
                    {sun}
                    <Column grow={1} gap={12} align="center">
                        <Moon angle={angle} isSouthern={latitude < 0} size={Math.min(196, height - 2 * padding - 40)} />
                        <Text font="serif" size={28} lineHeight={1} align="center">
                            {phaseName(angle)}
                        </Text>
                    </Column>
                </Row>
            );
        }

        return (
            <Column padding={padding} justify="between">
                {sun}
                {hasMoon && (
                    <Row gap={20} align="center">
                        <Moon angle={angle} isSouthern={latitude < 0} size={96} />
                        <Column gap={4}>
                            <Text font="serif" size={32} lineHeight={1}>
                                {phaseName(angle)}
                            </Text>
                            <Text size={14}>Full moon {nextPhase(now, 180)}</Text>
                        </Column>
                    </Row>
                )}
                {isTall && footer}
            </Column>
        );
    },
});

function Times({ sunrise, sunset, size }: { sunrise: string; sunset: string; size: number }) {
    return (
        <Row justify="between">
            <Column>
                <Text size={16}>Sunrise</Text>
                <Text font="serif" size={size} lineHeight={1}>
                    {sunrise}
                </Text>
            </Column>
            <Column>
                <Text size={16} align="end">
                    Sunset
                </Text>
                <Text font="serif" size={size} lineHeight={1}>
                    {sunset}
                </Text>
            </Column>
        </Row>
    );
}

function describeChange(seconds: number): string {
    const size = Math.abs(Math.round(seconds));
    const length = size < 60 ? `${size} sec` : `${Math.floor(size / 60)} min ${size % 60} sec`;

    return `${length} ${seconds < 0 ? 'less' : 'more'} than yesterday`;
}

/** The time on clocks that are this many seconds ahead of UTC, such as `09:30`. */
function timeAt(now: number, utcOffset: number): string {
    return new Date(now + utcOffset * 1000).toISOString().slice(11, 16);
}

interface SunPathProps {
    sunrise: string;
    sunset: string;
    time: string;
    width: number;
    height: number;
}

function SunPath({ sunrise, sunset, time, width, height }: SunPathProps) {
    const [rises, sets, now] = [sunrise, sunset, time].map((clock) => {
        const [hours, minutes] = clock.split(':').map(Number);

        return hours * 60 + minutes;
    });
    // How far the sun is through the day, as an angle around the arc.
    const angle = Math.PI * (1 - (now - rises) / (sets - rises));
    const isUp = now >= rises && now <= sets;
    // Room around the arc for the sun at either end and at the top.
    const [across, up, ground] = [width / 2 - 20, height - 50, height - 20];

    return (
        <svg width={width} height={height} fill="none" stroke="black" stroke-width="2">
            <path
                d={`M20 ${ground}a${across} ${up} 0 0 1 ${2 * across} 0`}
                stroke-dasharray="2 8"
                stroke-linecap="round"
            />
            <path d={`M0 ${ground}h${width}`} />
            {isUp && (
                <g transform={`translate(${width / 2 + across * Math.cos(angle)} ${ground - up * Math.sin(angle)})`}>
                    <circle r="19" fill="white" stroke="none" />
                    <circle r="13" fill="black" />
                </g>
            )}
        </svg>
    );
}

function Moon({ angle, isSouthern, size }: { angle: number; isSouthern: boolean; size: number }) {
    const radius = 90;
    const bulge = Math.cos((angle * Math.PI) / 180) * radius;
    // The dark side is on the left while the moon grows, and the other way round south of the equator.
    const isFlipped = angle > 180 !== isSouthern;

    return (
        <svg width={size} height={size} viewBox="-98 -98 196 196">
            <circle r={radius} fill="white" stroke="black" stroke-width="2" />
            <path
                d={`M0 ${-radius}A${radius} ${radius} 0 0 0 0 ${radius}A${Math.abs(bulge)} ${radius} 0 0 ${bulge > 0 ? 0 : 1} 0 ${-radius}`}
                transform={isFlipped ? 'scale(-1 1)' : null}
            />
        </svg>
    );
}

/** How far the moon is ahead of the sun in degrees: 0 when new, 180 when full. */
function moonAngle(time: number): number {
    // The largest terms from Jean Meeus's Astronomical Algorithms, which are right to within an hour or so.
    const centuries = (time - Date.UTC(2000, 0, 1, 12)) / (36_525 * 24 * 60 * 60 * 1000);
    const elongation = 297.8502 + 445_267.1115 * centuries;
    const sun = 357.5291 + 35_999.0503 * centuries;
    const moon = 134.9634 + 477_198.8676 * centuries;
    const sin = (degrees: number) => Math.sin((degrees * Math.PI) / 180);

    const angle =
        elongation +
        6.289 * sin(moon) -
        2.1 * sin(sun) +
        1.274 * sin(2 * elongation - moon) +
        0.658 * sin(2 * elongation) +
        0.214 * sin(2 * moon);

    return ((angle % 360) + 360) % 360;
}

function phaseName(angle: number): string {
    const names = ['New moon', 'First quarter', 'Full moon', 'Last quarter'];
    const between = ['Waxing crescent', 'Waxing gibbous', 'Waning gibbous', 'Waning crescent'];
    const quarter = Math.round(angle / 90);

    // The moon moves about 12 degrees a day, so each of these lasts a day.
    return Math.abs(angle - quarter * 90) < 6 ? names[quarter % 4] : between[Math.floor(angle / 90)];
}

/** The date the moon next reaches an angle. */
function nextPhase(now: number, target: number): string {
    const hour = 60 * 60 * 1000;
    const remaining = (time: number) => (target - moonAngle(time) + 360) % 360;
    let time = now;

    // The distance left jumps from nothing to a full circle as the moon passes the target...
    while (remaining(time + hour) < remaining(time)) time += hour;

    return date(new Date(time).toISOString(), '%-d %B');
}
