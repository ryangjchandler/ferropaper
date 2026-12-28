import { Link, usePoll } from '@inertiajs/react';
import { History, Maximize2, MonitorPlay, ScrollText } from 'lucide-react';
import type { ReactNode } from 'react';
import { DeviceFrame } from '@/screens';
import { buttonStyle, card, formatDuration, Menu, menuItem, muted, Page, PageHeader, panel } from '@/ui';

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
            <PageHeader title="Devices" />
            {devices.length === 0 ? (
                <NoDevices serverUrl={server_url} />
            ) : (
                <ul className="grid gap-6 lg:grid-cols-[repeat(auto-fit,minmax(28rem,1fr))]">
                    {devices.map((device) => (
                        <DeviceCard key={device.friendly_id} device={device} />
                    ))}
                </ul>
            )}
        </Page>
    );
}

/** Puts the details beside the screen when there's only one device, and below it otherwise. */
function DeviceCard({ device }: { device: Device }) {
    const url = `/devices/${device.friendly_id}`;
    const { width, height, last_screen_url: screenUrl } = device;
    const model = device.model && (modelNames[device.model] ?? device.model);

    return (
        // Lets the menu reach past its card...
        <li className={`@container ${card} overflow-visible!`}>
            <article aria-labelledby={device.friendly_id} className="flex h-full flex-col @4xl:flex-row">
                <Link
                    href={`${url}/playlist`}
                    aria-label={`Screens on ${device.name}`}
                    className="flex min-w-0 items-center rounded-t-xl bg-stone-200/60 p-4 sm:p-8 @4xl:grow @4xl:rounded-tr-none @4xl:rounded-bl-xl dark:bg-stone-950/60"
                >
                    <LastScreen url={screenUrl} screen={device.screen} rotation={device.rotation} />
                </Link>
                <div className="flex grow flex-col gap-5 p-5 @4xl:w-72 @4xl:shrink-0 @4xl:grow-0">
                    <div className="flex items-start justify-between gap-3">
                        <div className="flex min-w-0 flex-col gap-1">
                            <h2 id={device.friendly_id} className="font-serif text-2xl wrap-anywhere">
                                {device.name}
                            </h2>
                            <Presence device={device} />
                        </div>
                        <Menu label={`More for ${device.name}`}>
                            {device.seconds_since_seen !== null && (
                                <Link href={`${url}/timeline`} {...menuItem}>
                                    <History />
                                    Timeline
                                </Link>
                            )}
                            <Link href={`${url}/logs`} {...menuItem}>
                                <ScrollText />
                                Logs
                            </Link>
                            {screenUrl && (
                                <>
                                    <a href={`${url}/mirror`} target="_blank" rel="noreferrer" {...menuItem}>
                                        <MonitorPlay />
                                        Mirror
                                    </a>
                                    <a href={screenUrl} target="_blank" rel="noreferrer" {...menuItem}>
                                        <Maximize2 />
                                        Open full size
                                    </a>
                                </>
                            )}
                        </Menu>
                    </div>

                    <dl className="flex flex-col gap-2.5">
                        <Detail label="Showing">{device.last_screen_name}</Detail>
                        <Detail label="Next check-in">{device.asleep_until ?? device.next_check_in}</Detail>
                        <Detail label="Battery">
                            {device.battery_percent !== null && <Battery device={device} />}
                        </Detail>
                        <Detail label="Wi-Fi">
                            {device.wifi_signal !== null && <WifiSignal signal={device.wifi_signal} />}
                        </Detail>
                        <Detail label="Model">{model}</Detail>
                        <Detail label="Resolution">{width && height && `${width} × ${height}`}</Detail>
                        <Detail label="Firmware">{device.firmware_version}</Detail>
                    </dl>

                    <div className="mt-auto flex gap-2">
                        <Link href={`${url}/playlist`} className={`grow ${buttonStyle()}`}>
                            Screens
                        </Link>
                        <Link href={`${url}/settings`} className={`grow ${buttonStyle('secondary')}`}>
                            Settings
                        </Link>
                    </div>
                </div>
            </article>
        </li>
    );
}

function Detail({ label, children }: { label: string; children: ReactNode }) {
    if (!children) return null;

    return (
        <div className="flex justify-between gap-4">
            <dt className={`shrink-0 ${muted}`}>{label}</dt>
            <dd className="min-w-0 text-right wrap-anywhere">{children}</dd>
        </div>
    );
}

/** Whether the device is there. */
function Presence({ device }: { device: Device }) {
    const [color, status] =
        device.seconds_since_seen === null
            ? ['bg-stone-400', 'Hasn’t asked for a screen yet']
            : device.is_overdue
              ? ['bg-red-600', `May be offline, seen ${formatDuration(device.seconds_since_seen)} ago`]
              : device.asleep_until !== null
                ? ['bg-sky-600', `Asleep until ${device.asleep_until}`]
                : ['bg-emerald-600', `Seen ${formatDuration(device.seconds_since_seen)} ago`];

    return (
        <p className={`flex items-center gap-2 ${muted}`}>
            <span className={`size-2 shrink-0 rounded-full ${color}`} />
            {status}
        </p>
    );
}

function Battery({ device }: { device: Device }) {
    const percent = device.battery_percent ?? 0;
    const isLow = percent <= 15 && !device.is_charging;
    const voltage = device.battery_voltage === null ? '' : ` (${device.battery_voltage.toFixed(2)} V)`;

    return (
        <div
            title={`About ${percent}%${voltage}`}
            className={`flex items-center justify-end gap-2 ${isLow ? 'text-red-700 dark:text-red-400' : ''}`}
        >
            <svg viewBox="0 0 28 14" aria-hidden="true" className="h-3.5 w-7">
                <rect x="0.75" y="0.75" width="23.5" height="12.5" rx="3.25" fill="none" stroke="currentColor" />
                <path d="M26 4.5v5a2.5 2.5 0 0 0 0-5z" fill="currentColor" />
                <rect x="2.5" y="2.5" width={Math.max(1, percent * 0.2)} height="9" rx="1.5" fill="currentColor" />
            </svg>
            {percent}%{device.is_charging && ', charging'}
        </div>
    );
}

function WifiSignal({ signal }: { signal: number }) {
    const [level, strength] =
        signal >= -60 ? [3, 'Strong'] : signal >= -70 ? [2, 'Good'] : signal >= -80 ? [1, 'Fair'] : [0, 'Weak'];

    return (
        <div title={`${signal} dBm`} className="flex items-center justify-end gap-2">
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
            {strength}
        </div>
    );
}

function LastScreen({ url, screen, rotation }: { url: string | null; screen: Screen; rotation: number }) {
    const isSideways = rotation % 180 !== 0;

    return (
        <DeviceFrame {...screen}>
            <div className="@container-size flex h-full w-full items-center justify-center">
                {url ? (
                    <img
                        src={url}
                        alt="The last screen this device was sent"
                        // Turned back the way someone looking at the device sees it...
                        style={{ rotate: `${-rotation}deg` }}
                        className={`max-w-none shrink-0 ${isSideways ? 'h-[100cqw] w-[100cqh]' : 'h-[100cqh] w-[100cqw]'}`}
                    />
                ) : (
                    <p className="px-4 text-center text-stone-600">Nothing sent yet</p>
                )}
            </div>
        </DeviceFrame>
    );
}

function NoDevices({ serverUrl }: { serverUrl: string }) {
    return (
        <section className={`flex flex-col gap-2 ${panel}`}>
            <h2 className="text-base font-medium">Connect your first device</h2>
            <p className={`max-w-prose ${muted}`}>
                In your TRMNL&apos;s Wi-Fi setup page, open Advanced Settings, then Server, and enter{' '}
                <span className="font-medium text-stone-900 dark:text-stone-100">{serverUrl.replace(/\/$/, '')}</span>.
                Its screen appears here once it connects.
            </p>
        </section>
    );
}
