import { Head, usePoll } from '@inertiajs/react';

interface Screen {
    url: string;
    width: number;
    height: number;
}

interface Device {
    friendly_id: string;
    model: string | null;
    width: number | null;
    height: number | null;
    seconds_since_seen: number | null;
    has_current_screen: boolean;
}

interface Props {
    devices: Device[];
    screen: Screen;
    refresh_rate: number;
    server_url: string;
}

export default function Index({ devices, screen, refresh_rate, server_url }: Props) {
    usePoll(10_000);

    return (
        <>
            <Head title="Devices" />

            <div className="min-h-screen bg-stone-100 px-6 py-10 text-stone-900 sm:py-16 dark:bg-stone-950 dark:text-stone-100">
                <main className="mx-auto flex max-w-3xl flex-col gap-12">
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

            <div className="rounded-2xl bg-white p-4 pb-8 shadow-sm ring-1 ring-stone-900/10 sm:p-6 sm:pb-12">
                <img
                    src={screen.url}
                    width={screen.width}
                    height={screen.height}
                    alt={`The screen ${device.friendly_id} should be showing`}
                    className="h-auto w-full ring-1 ring-stone-900/20"
                />
            </div>

            <div className="flex flex-wrap items-baseline justify-between gap-x-4 gap-y-2 text-sm">
                <p>{describeStatus(device, refreshRate)}</p>
                <a href={screen.url} target="_blank" rel="noreferrer" className="underline underline-offset-4">
                    Open full size
                </a>
            </div>

            {!fitsPanel && (
                <p className="text-sm text-red-700 dark:text-red-400">
                    This screen is {screen.width} × {screen.height}, so it won&apos;t match this device&apos;s panel.
                </p>
            )}
        </section>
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
        return `Last checked in ${seen} ago, so it may be offline or showing an old screen.`;
    }

    if (!device.has_current_screen) {
        return 'Still has an older screen. It gets this one at its next check-in.';
    }

    return `Sent to the device ${seen} ago.`;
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
