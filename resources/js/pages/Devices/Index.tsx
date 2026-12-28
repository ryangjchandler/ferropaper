import { Link, usePoll } from '@inertiajs/react';
import { DeviceNavigation, formatDuration, muted, Page } from '@/ui';

interface Screen {
    width: number;
    height: number;
}

interface Device {
    friendly_id: string;
    name: string;
    model: string | null;
    width: number | null;
    height: number | null;
    seconds_since_seen: number | null;
    is_overdue: boolean;
    asleep_until: string | null;
    next_check_in: string | null;
    /** The size of its last screen. */
    screen: Screen;
    /** How far it's turned clockwise to fit the panel, in degrees. */
    rotation: number;
    last_screen_url: string | null;
    last_screen_name: string | null;
    battery_voltage: number | null;
    battery_percent: number | null;
    is_charging: boolean | null;
    wifi_signal: number | null;
    firmware_version: string | null;
}

// The models TRMNL's firmware can report...
const modelNames: Record<string, string> = {
    og: 'TRMNL OG',
    og_4clr: 'TRMNL OG BWRY',
    og_gen2: 'TRMNL OG Gen2',
    og_gen2_4clr: 'TRMNL OG Gen2 BWRY',
    x: 'TRMNL X',
    trmnl_frame: 'TRMNL Frame',
    trmnl_steam: 'TRMNL Steam Machine',
    crowpanel42: 'Elecrow CrowPanel 4.2"',
    'gen-2': 'ESP32-C5-DevKitC-1',
    lilygo_t5pro: 'LilyGO T5 E-Paper S3 Pro',
    m5_paper_color: 'M5Stack PaperColor',
    m5_paper_mono: 'M5Stack PaperMono',
    m5_papers3: 'M5Stack PaperS3',
    photo_painter: 'Waveshare PhotoPainter',
    reterminal_e1001: 'Seeed reTerminal E1001',
    reterminal_e1002: 'Seeed reTerminal E1002',
    reterminal_e1003: 'Seeed reTerminal E1003',
    reterminal_e1004: 'Seeed reTerminal E1004',
    seeed_esp32c3: 'Seeed XIAO ESP32-C3',
    seeed_esp32s3: 'Seeed XIAO ESP32-S3',
    seeed_sticky: 'Seeed reTerminal Sticky',
    seeed_sticky_b: 'Seeed reTerminal Sticky',
    sensoria_c5: 'Sensoria C5',
    sensoria_s3: 'Sensoria S3',
    waveshare: 'Waveshare ESP32 Driver',
    waveshare_397: 'Waveshare 3.97"',
    xiao_epaper_3clr: 'TRMNL 7.5" DIY Kit, 3-color',
    xiao_epaper_6clr: 'TRMNL 7.5" DIY Kit, 6-color',
    xiao_epaper_display: 'TRMNL 7.5" DIY Kit',
    xiao_epaper_mini: 'TRMNL 4.26" DIY Kit',
    xiao_epaper_mini_b: 'TRMNL 4.26" DIY Kit',
    xteink_x3: 'Xteink X3',
    xteink_x4: 'Xteink X4',
    zectrix_note4: 'Zectrix Note 4',
    zectrix_note4c: 'Zectrix Note 4C',
};

export default function Index({ devices, server_url }: { devices: Device[]; server_url: string }) {
    usePoll(3_000);

    return (
        <Page title="Devices">
            {devices.length === 0 && <NoDevices serverUrl={server_url} />}
            {devices.map((device) => (
                <DevicePreview key={device.friendly_id} device={device} />
            ))}
        </Page>
    );
}

function DevicePreview({ device }: { device: Device }) {
    const url = `/devices/${device.friendly_id}`;

    return (
        <section aria-labelledby={device.friendly_id} className="flex flex-col gap-4">
            <div className="flex flex-wrap items-center justify-between gap-x-4 gap-y-2">
                <div className="flex flex-col gap-x-4 sm:flex-row sm:items-baseline">
                    <h2 id={device.friendly_id} className="text-lg font-medium">
                        {device.name}
                    </h2>
                    <Hardware device={device} />
                </div>
                <div className="flex items-center gap-5 text-sm">
                    <Battery device={device} />
                    {device.wifi_signal !== null && <WifiSignal signal={device.wifi_signal} />}
                </div>
            </div>

            <LastScreen
                name={device.last_screen_name}
                url={device.last_screen_url}
                mirrorUrl={`${url}/mirror`}
                screen={device.screen}
                rotation={device.rotation}
            />

            <div className="flex flex-wrap items-baseline justify-between gap-x-6 gap-y-2.5 text-sm">
                <p>
                    {describeStatus(device)}{' '}
                    {device.seconds_since_seen !== null && (
                        <Link href={`${url}/timeline`} className="underline underline-offset-4">
                            Why?
                        </Link>
                    )}
                </p>
                <DeviceNavigation url={url} />
            </div>
        </section>
    );
}

function Hardware({ device }: { device: Device }) {
    const details = [
        { key: 'model', value: device.model && (modelNames[device.model] ?? device.model) },
        { key: 'resolution', value: device.width && device.height && `${device.width} × ${device.height}` },
        { key: 'firmware', value: device.firmware_version && `Firmware ${device.firmware_version}` },
    ].filter(({ value }) => value);

    if (details.length === 0) return null;

    return (
        <ul className="flex text-sm text-stone-600 dark:text-stone-400">
            {details.map(({ key, value }) => (
                <li
                    key={key}
                    className={`not-first:before:mx-2 not-first:before:content-['·'] ${key === 'firmware' ? 'max-sm:hidden' : ''}`}
                >
                    {value}
                </li>
            ))}
        </ul>
    );
}

function Battery({ device }: { device: Device }) {
    if (device.battery_percent === null) return null;

    const percent = device.battery_percent;
    const isLow = percent <= 15 && !device.is_charging;
    const voltage = device.battery_voltage === null ? '' : ` (${device.battery_voltage.toFixed(2)} V)`;

    return (
        <div
            title={`About ${percent}%${voltage}`}
            className={`flex items-center gap-2 ${isLow ? 'text-red-700 dark:text-red-400' : ''}`}
        >
            <svg viewBox="0 0 28 14" aria-hidden="true" className="h-3.5 w-7">
                <rect x="0.75" y="0.75" width="23.5" height="12.5" rx="3.25" fill="none" stroke="currentColor" />
                <path d="M26 4.5v5a2.5 2.5 0 0 0 0-5z" fill="currentColor" />
                <rect x="2.5" y="2.5" width={Math.max(1, percent * 0.2)} height="9" rx="1.5" fill="currentColor" />
            </svg>
            <span>
                <span className="sr-only">Battery </span>
                {percent}%{device.is_charging && ', charging'}
            </span>
        </div>
    );
}

function WifiSignal({ signal }: { signal: number }) {
    const [level, strength] =
        signal >= -60 ? [3, 'Strong'] : signal >= -70 ? [2, 'Good'] : signal >= -80 ? [1, 'Fair'] : [0, 'Weak'];

    return (
        <div title={`${signal} dBm`} className="flex items-center gap-2">
            <svg viewBox="0 -1 20 17" aria-hidden="true" className="h-4.25 w-5">
                <circle cx="10" cy="13.5" r="1.75" fill="currentColor" />
                <g fill="none" stroke="currentColor" strokeWidth="1.75" strokeLinecap="round">
                    {['M7 10a4.25 4.25 0 0 1 6 0', 'M4.25 7a8.15 8.15 0 0 1 11.5 0', 'M1.5 4a12 12 0 0 1 17 0'].map(
                        (arc, index) => (
                            <path key={arc} d={arc} opacity={index < level ? 1 : 0.25} />
                        ),
                    )}
                </g>
            </svg>
            <span>
                <span className="sr-only">Wi-Fi </span>
                {strength}
            </span>
        </div>
    );
}

function LastScreen({
    name,
    url,
    mirrorUrl,
    screen,
    rotation,
}: {
    name: string | null;
    url: string | null;
    mirrorUrl: string;
    screen: Screen;
    rotation: number;
}) {
    const isSideways = rotation % 180 !== 0;

    return (
        <figure className="flex flex-col gap-2">
            <figcaption className="flex items-baseline justify-between gap-4 text-sm">
                <span className={muted}>Last sent{name && `: ${name}`}</span>
                {url && (
                    <span className="flex gap-5">
                        <a href={mirrorUrl} target="_blank" rel="noreferrer" className="underline underline-offset-4">
                            Mirror
                        </a>
                        <a href={url} target="_blank" rel="noreferrer" className="underline underline-offset-4">
                            Open full size
                        </a>
                    </span>
                )}
            </figcaption>
            <div
                className={`rounded-xl bg-white p-3 pb-6 shadow-sm ring-1 ring-stone-900/10 sm:rounded-2xl sm:p-5 sm:pb-10 ${isSideways ? 'w-full max-w-lg self-center' : ''}`}
            >
                <div
                    className="@container-size flex items-center justify-center overflow-hidden ring-1 ring-stone-900/20"
                    style={{ aspectRatio: `${screen.width} / ${screen.height}` }}
                >
                    {url ? (
                        <img
                            src={url}
                            alt="The last screen this device was sent"
                            // Turned back the way someone looking at the device sees it...
                            style={{ rotate: `${-rotation}deg` }}
                            className={`max-w-none shrink-0 ${isSideways ? 'h-[100cqw] w-[100cqh]' : 'h-[100cqh] w-[100cqw]'}`}
                        />
                    ) : (
                        <p className="px-4 text-center text-sm text-stone-600">Nothing sent yet</p>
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

function describeStatus(device: Device): string {
    if (device.seconds_since_seen === null) {
        return 'Registered, but it hasn’t asked for a screen yet.';
    }

    const seen = formatDuration(device.seconds_since_seen);

    if (device.asleep_until !== null) {
        return `Asleep until ${device.asleep_until}. Checked in ${seen} ago.`;
    }

    if (device.is_overdue) {
        return `Last checked in ${seen} ago, so it may be offline.`;
    }

    if (device.next_check_in !== null) {
        return `Checked in ${seen} ago. Next due at ${device.next_check_in}.`;
    }

    return `Checked in ${seen} ago.`;
}
