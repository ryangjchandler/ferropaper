import { Head, usePoll } from '@inertiajs/react';

interface Screen {
    plugin: string;
    next_url: string | null;
    error: string | null;
    width: number;
    height: number;
}

interface Device {
    friendly_id: string;
    model: string | null;
    width: number | null;
    height: number | null;
    seconds_since_seen: number | null;
    last_screen_url: string | null;
    battery_voltage: number | null;
    battery_percent: number | null;
    is_charging: boolean | null;
    wifi_signal: number | null;
    firmware_version: string | null;
}

interface Props {
    devices: Device[];
    screen: Screen;
    refresh_rate: number;
    server_url: string;
}

export default function Index({ devices, screen, refresh_rate, server_url }: Props) {
    usePoll(3_000);

    return (
        <>
            <Head title="Devices" />

            <div className="min-h-screen bg-stone-100 px-6 py-10 text-stone-900 sm:py-16 dark:bg-stone-950 dark:text-stone-100">
                <main className="mx-auto flex max-w-5xl flex-col gap-12">
                    <h1 className="font-serif text-4xl">Ferropaper</h1>

                    {devices.length === 0 && <NoDevices serverUrl={server_url} />}

                    {devices.map((device) => (
                        <DevicePreview
                            key={device.friendly_id}
                            device={device}
                            screen={screen}
                            refreshRate={refresh_rate}
                        />
                    ))}
                </main>
            </div>
        </>
    );
}

function DevicePreview({ device, screen, refreshRate }: { device: Device; screen: Screen; refreshRate: number }) {
    const fitsPanel = device.width === null || (device.width === screen.width && device.height === screen.height);

    return (
        <section aria-labelledby={device.friendly_id} className="flex flex-col gap-4">
            <div className="flex flex-wrap items-baseline justify-between gap-x-4 gap-y-1">
                <h2 id={device.friendly_id} className="text-lg font-medium">
                    {device.friendly_id}
                </h2>
                {device.model && (
                    <p className="text-sm text-stone-500 dark:text-stone-400">
                        {device.model}
                        {device.width && device.height && `, ${device.width} × ${device.height}`}
                    </p>
                )}
            </div>

            <div className="grid gap-6 md:grid-cols-2">
                <Preview label="Last sent" url={device.last_screen_url} screen={screen} />
                <Preview label="If it checked in now" url={screen.next_url} screen={screen} />
            </div>

            {screen.error && (
                <div role="alert" className="flex flex-col gap-1 text-sm text-red-700 dark:text-red-400">
                    <p>
                        The {screen.plugin} plugin has a problem. Devices keep their last screen until it works again.
                    </p>
                    <pre className="font-mono whitespace-pre-wrap">{screen.error}</pre>
                </div>
            )}

            <p className="text-sm">{describeStatus(device, refreshRate)}</p>

            <Readings device={device} />

            {!fitsPanel && (
                <p className="text-sm text-red-700 dark:text-red-400">
                    This screen is {screen.width} × {screen.height}, so it won&apos;t match this device&apos;s panel.
                </p>
            )}
        </section>
    );
}

function Readings({ device }: { device: Device }) {
    const readings = [
        { label: 'Battery', value: describeBattery(device) },
        { label: 'Wi-Fi', value: device.wifi_signal && describeSignal(device.wifi_signal) },
        { label: 'Firmware', value: device.firmware_version },
    ].filter(({ value }) => value);

    if (readings.length === 0) return null;

    return (
        <dl className="flex flex-wrap gap-x-10 gap-y-4 text-sm">
            {readings.map(({ label, value }) => (
                <div key={label} className="flex flex-col gap-1">
                    <dt className="text-stone-600 dark:text-stone-400">{label}</dt>
                    <dd>{value}</dd>
                </div>
            ))}
        </dl>
    );
}

function Preview({ label, url, screen }: { label: string; url: string | null; screen: Screen }) {
    return (
        <figure className="flex flex-col gap-2">
            <figcaption className="flex items-baseline justify-between gap-4 text-sm">
                <span className="text-stone-600 dark:text-stone-400">{label}</span>
                {url && (
                    <a href={url} target="_blank" rel="noreferrer" className="underline underline-offset-4">
                        Open full size
                    </a>
                )}
            </figcaption>
            <div className="rounded-xl bg-white p-3 pb-6 shadow-sm ring-1 ring-stone-900/10">
                <div
                    className="flex items-center justify-center ring-1 ring-stone-900/20"
                    style={{ aspectRatio: `${screen.width} / ${screen.height}` }}
                >
                    {url ? (
                        <img
                            src={url}
                            width={screen.width}
                            height={screen.height}
                            alt={label}
                            className="h-auto w-full"
                        />
                    ) : (
                        <p className="px-4 text-center text-sm text-stone-600">No preview available</p>
                    )}
                </div>
            </div>
        </figure>
    );
}

function NoDevices({ serverUrl }: { serverUrl: string }) {
    return (
        <section className="flex flex-col gap-2">
            <h2 className="text-lg font-medium">No devices yet</h2>
            <p className="max-w-prose text-stone-600 dark:text-stone-400">
                In your TRMNL&apos;s Wi-Fi setup page, open Advanced Settings, then Server, and enter{' '}
                <span className="font-medium text-stone-900 dark:text-stone-100">{serverUrl.replace(/\/$/, '')}</span>.
                Its screen appears here once it connects.
            </p>
        </section>
    );
}

function describeStatus(device: Device, refreshRate: number): string {
    if (device.seconds_since_seen === null) {
        return 'Registered, but it hasn’t asked for a screen yet.';
    }

    const seen = formatDuration(device.seconds_since_seen);

    if (device.seconds_since_seen > refreshRate * 2) {
        return `Last checked in ${seen} ago, so it may be offline.`;
    }

    return `Checked in ${seen} ago.`;
}

function describeBattery(device: Device): string | null {
    if (device.battery_percent === null) return null;

    const voltage = device.battery_voltage === null ? '' : ` (${device.battery_voltage.toFixed(2)} V)`;
    const charging = device.is_charging ? ', charging' : '';

    return `About ${device.battery_percent}%${voltage}${charging}`;
}

function describeSignal(signal: number): string {
    const strength = signal >= -60 ? 'Strong' : signal >= -70 ? 'Good' : signal >= -80 ? 'Fair' : 'Weak';

    return `${strength} (${signal} dBm)`;
}

function formatDuration(seconds: number): string {
    const minutes = Math.floor(seconds / 60);
    const hours = Math.floor(minutes / 60);
    const days = Math.floor(hours / 24);

    if (days > 0) return pluralize(days, 'day');
    if (hours > 0) return pluralize(hours, 'hour');
    if (minutes > 0) return pluralize(minutes, 'minute');

    return 'less than a minute';
}

function pluralize(count: number, unit: string): string {
    return `${count} ${unit}${count === 1 ? '' : 's'}`;
}
