import { Form, Head, Link, router, usePoll } from '@inertiajs/react';
import { useId, useRef, useState } from 'react';
import { describePlugin, PermissionList, type PermissionRequest } from '@/plugins';

interface Screen {
    width: number;
    height: number;
}

interface Setting {
    name: string;
    label: string;
    value: string | number;
    options: { value: string; label: string }[] | null;
}

interface Device {
    friendly_id: string;
    model: string | null;
    width: number | null;
    height: number | null;
    seconds_since_seen: number | null;
    is_overdue: boolean;
    plugin: string;
    plugin_error: string | null;
    settings: Setting[];
    refresh_rate: number;
    quiet_hours: { from: string; until: string } | null;
    asleep_until: string | null;
    next_check_in: string | null;
    last_screen_url: string | null;
    battery_voltage: number | null;
    battery_percent: number | null;
    is_charging: boolean | null;
    wifi_signal: number | null;
    firmware_version: string | null;
}

interface Approval {
    plugin: string;
    permissions: { hosts: string[]; secrets: Record<string, string> };
}

interface InstalledPlugin {
    name: string;
    version: string;
    commit: string;
}

interface Props {
    devices: Device[];
    permission_requests: Record<string, PermissionRequest>;
    approvals: Approval[];
    installed: InstalledPlugin[];
    screen: Screen;
    plugins: string[];
    timezone: string;
    server_url: string;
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

export default function Index({
    devices,
    permission_requests,
    approvals,
    installed,
    screen,
    plugins,
    timezone,
    server_url,
}: Props) {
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
                            permissionRequest={permission_requests[device.plugin]}
                            screen={screen}
                            plugins={plugins}
                            timezone={timezone}
                        />
                    ))}

                    <InstalledPlugins installed={installed} />

                    {approvals.length > 0 && <Approvals approvals={approvals} />}
                </main>
            </div>
        </>
    );
}

function DevicePreview({
    device,
    permissionRequest,
    screen,
    plugins,
    timezone,
}: {
    device: Device;
    permissionRequest?: PermissionRequest;
    screen: Screen;
    plugins: string[];
    timezone: string;
}) {
    const fitsPanel = device.width === null || (device.width === screen.width && device.height === screen.height);

    return (
        <section aria-labelledby={device.friendly_id} className="flex flex-col gap-4">
            <div className="flex flex-wrap items-center justify-between gap-x-4 gap-y-2">
                <div className="flex flex-col gap-x-4 sm:flex-row sm:items-baseline">
                    <h2 id={device.friendly_id} className="text-lg font-medium">
                        {device.friendly_id}
                    </h2>
                    <Hardware device={device} />
                </div>
                <div className="flex items-center gap-5 text-sm">
                    <Battery device={device} />
                    {device.wifi_signal !== null && <WifiSignal signal={device.wifi_signal} />}
                </div>
            </div>

            <LastScreen url={device.last_screen_url} screen={screen} />

            {permissionRequest && <PermissionPrompt plugin={device.plugin} request={permissionRequest} />}

            {device.plugin_error && (
                <div role="alert" className="flex flex-col gap-1 text-sm text-red-700 dark:text-red-400">
                    <p>
                        The {device.plugin} plugin has a problem. This device keeps its last screen until it works
                        again.
                    </p>
                    <pre className="font-mono whitespace-pre-wrap">{device.plugin_error}</pre>
                </div>
            )}

            <Controls device={device} plugins={plugins} timezone={timezone} />

            {!fitsPanel && (
                <p className="text-sm text-red-700 dark:text-red-400">
                    This screen is {screen.width} × {screen.height}, so it won&apos;t match this device&apos;s panel.
                </p>
            )}
        </section>
    );
}

function PermissionPrompt({ plugin, request }: { plugin: string; request: PermissionRequest }) {
    const name = describePlugin(plugin);

    return (
        <Form
            action={`/plugins/${plugin}/approval`}
            method="put"
            options={{ preserveScroll: true }}
            aria-label={`Permissions for ${name}`}
            className="flex flex-col gap-4 rounded-xl bg-white p-5 text-sm shadow-sm ring-1 ring-stone-900/10 dark:bg-stone-900 dark:ring-white/10"
        >
            {({ errors, processing }) => (
                <>
                    <div className="flex flex-col gap-1">
                        <h3 className="text-base font-medium">{name} needs your permission</h3>
                        <p className="max-w-prose text-stone-600 dark:text-stone-400">
                            This device keeps its last screen until you allow the plugin to:
                        </p>
                    </div>
                    <PermissionList {...request} />
                    {errors.request && (
                        <p role="alert" className="text-red-700 dark:text-red-400">
                            {errors.request}
                        </p>
                    )}
                    <input type="hidden" name="request" value={request.request} />
                    <button
                        type="submit"
                        disabled={processing}
                        className="cursor-pointer self-start rounded-lg bg-stone-900 px-4 py-2 font-medium text-white hover:bg-stone-700 disabled:opacity-60 dark:bg-stone-100 dark:text-stone-900 dark:hover:bg-white"
                    >
                        Allow
                    </button>
                </>
            )}
        </Form>
    );
}

function InstalledPlugins({ installed }: { installed: InstalledPlugin[] }) {
    function remove(name: string) {
        if (confirm(`Remove ${name}? This also removes its settings, and devices showing it go back to the default.`)) {
            router.delete(`/installed-plugins/${name}`, { preserveScroll: true });
        }
    }

    return (
        <section aria-labelledby="installed" className="flex flex-col gap-3">
            <div className="flex items-baseline justify-between gap-4">
                <h2 id="installed" className="text-lg font-medium">
                    Installed plugins
                </h2>
                <Link href="/installed-plugins/create" className="text-sm underline underline-offset-4">
                    Install a plugin
                </Link>
            </div>
            {installed.length === 0 ? (
                <p className="text-sm text-stone-600 dark:text-stone-400">
                    Plugins you install from GitHub appear here.
                </p>
            ) : (
                <ul className="flex flex-col divide-y divide-stone-900/10 text-sm dark:divide-white/10">
                    {installed.map(({ name, version, commit }) => (
                        <li key={name} className="flex flex-wrap items-baseline justify-between gap-x-4 gap-y-2 py-3">
                            <div className="flex min-w-0 flex-col gap-1 wrap-anywhere">
                                <span className="font-medium">{name}</span>
                                <span className="text-stone-600 dark:text-stone-400">
                                    {version} · Commit {commit.slice(0, 7)}
                                </span>
                            </div>
                            <div className="flex gap-5">
                                <Link
                                    href="/installed-plugins/create"
                                    data={{ source: name }}
                                    className="underline underline-offset-4"
                                >
                                    Check for updates<span className="sr-only"> to {name}</span>
                                </Link>
                                <button
                                    type="button"
                                    onClick={() => remove(name)}
                                    className="cursor-pointer underline underline-offset-4"
                                >
                                    Remove<span className="sr-only"> {name}</span>
                                </button>
                            </div>
                        </li>
                    ))}
                </ul>
            )}
        </section>
    );
}

function Approvals({ approvals }: { approvals: Approval[] }) {
    return (
        <section aria-labelledby="approvals" className="flex flex-col gap-3">
            <h2 id="approvals" className="text-lg font-medium">
                Allowed plugins
            </h2>
            <ul className="flex flex-col divide-y divide-stone-900/10 text-sm dark:divide-white/10">
                {approvals.map(({ plugin, permissions }) => (
                    <li key={plugin} className="flex items-baseline justify-between gap-4 py-3">
                        <div className="flex min-w-0 flex-col gap-1 wrap-anywhere">
                            <span className="font-medium">{describePlugin(plugin)}</span>
                            <span className="text-stone-600 dark:text-stone-400">
                                {describePermissions(permissions)}
                            </span>
                        </div>
                        <button
                            type="button"
                            onClick={() => router.delete(`/plugins/${plugin}/approval`, { preserveScroll: true })}
                            className="cursor-pointer underline underline-offset-4"
                        >
                            Remove<span className="sr-only"> permission for {describePlugin(plugin)}</span>
                        </button>
                    </li>
                ))}
            </ul>
        </section>
    );
}

function describePermissions({ hosts, secrets }: Approval['permissions']): string {
    const contacts = `Contacts ${hosts.join(', ')}.`;
    const sends = Object.entries(secrets).map(([secret, host]) => `Sends ${secret} to ${host}.`);

    return [contacts, ...sends].join(' ');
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

function LastScreen({ url, screen }: { url: string | null; screen: Screen }) {
    return (
        <figure className="flex flex-col gap-2">
            <figcaption className="flex items-baseline justify-between gap-4 text-sm">
                <span className="text-stone-600 dark:text-stone-400">Last sent</span>
                {url && (
                    <a href={url} target="_blank" rel="noreferrer" className="underline underline-offset-4">
                        Open full size
                    </a>
                )}
            </figcaption>
            <div className="rounded-xl bg-white p-3 pb-6 shadow-sm ring-1 ring-stone-900/10 sm:rounded-2xl sm:p-5 sm:pb-10">
                <div
                    className="flex items-center justify-center ring-1 ring-stone-900/20"
                    style={{ aspectRatio: `${screen.width} / ${screen.height}` }}
                >
                    {url ? (
                        <img
                            src={url}
                            width={screen.width}
                            height={screen.height}
                            alt="The last screen this device was sent"
                            className="h-auto w-full"
                        />
                    ) : (
                        <p className="px-4 text-center text-sm text-stone-600">Nothing sent yet</p>
                    )}
                </div>
            </div>
        </figure>
    );
}

function Controls({ device, plugins, timezone }: { device: Device; plugins: string[]; timezone: string }) {
    // Which form is open. The plugin's belongs to one plugin, so it closes when the device shows another...
    const [editing, setEditing] = useState<string | null>(null);
    const quietHoursToggle = useRef<HTMLButtonElement>(null);
    const pluginToggle = useRef<HTMLButtonElement>(null);
    const url = `/devices/${device.friendly_id}/quiet-hours`;
    const formId = `${device.friendly_id}-quiet-hours`;
    const pluginFormId = `${device.friendly_id}-${device.plugin}-settings`;
    const quietHours = device.quiet_hours;
    // A device can still have a plugin whose file is gone...
    const choices = plugins.includes(device.plugin) ? plugins : [device.plugin, ...plugins];

    function close() {
        setEditing(null);
        quietHoursToggle.current?.focus();
    }

    function closePlugin() {
        setEditing(null);
        pluginToggle.current?.focus();
    }

    function toggle(form: string) {
        setEditing(editing === form ? null : form);
    }

    function turnOff() {
        router.delete(url, { preserveScroll: true, onSuccess: close });
    }

    return (
        <div className="flex flex-col gap-4 text-sm">
            <div className="flex flex-wrap items-baseline justify-between gap-x-4 gap-y-2.5">
                <p>{describeStatus(device)}</p>
                <div className="flex flex-wrap items-baseline gap-x-6 gap-y-2.5">
                    <div className="flex items-baseline gap-3">
                        <SettingMenu
                            label="Show"
                            url={`/devices/${device.friendly_id}/plugin`}
                            field="plugin"
                            value={device.plugin}
                            options={choices.map((name) => ({ label: describePlugin(name), value: name }))}
                        />
                        {device.settings.length > 0 && (
                            <button
                                ref={pluginToggle}
                                type="button"
                                aria-expanded={editing === pluginFormId}
                                aria-controls={pluginFormId}
                                onClick={() => toggle(pluginFormId)}
                                className="cursor-pointer underline underline-offset-4"
                            >
                                <span className="sr-only">{describePlugin(device.plugin)} </span>Settings
                            </button>
                        )}
                    </div>
                    <SettingMenu
                        label="Refresh every"
                        url={`/devices/${device.friendly_id}/refresh-rate`}
                        field="refresh_rate"
                        value={device.refresh_rate}
                        options={refreshRates}
                    />
                    <p className="flex items-baseline gap-3">
                        {quietHours && (
                            <span className="text-stone-600 dark:text-stone-400">
                                Quiet from {quietHours.from} to {quietHours.until}
                            </span>
                        )}
                        <button
                            ref={quietHoursToggle}
                            type="button"
                            aria-expanded={editing === formId}
                            aria-controls={formId}
                            onClick={() => toggle(formId)}
                            className="cursor-pointer underline underline-offset-4"
                        >
                            {quietHours ? (
                                <>
                                    Change<span className="sr-only"> quiet hours</span>
                                </>
                            ) : (
                                'Set quiet hours'
                            )}
                        </button>
                    </p>
                </div>
            </div>

            {editing === pluginFormId && <PluginSettings id={pluginFormId} device={device} onClose={closePlugin} />}

            {editing === formId && (
                <Form
                    id={formId}
                    action={url}
                    method="put"
                    options={{ preserveScroll: true }}
                    onSuccess={close}
                    aria-label={`Quiet hours for ${device.friendly_id}`}
                    className="flex flex-col gap-4 rounded-xl bg-white p-5 shadow-sm ring-1 ring-stone-900/10 dark:bg-stone-900 dark:ring-white/10"
                >
                    {({ errors }) => (
                        <>
                            <p className="max-w-prose text-stone-600 dark:text-stone-400">
                                The device sleeps and keeps its last screen between these times, to save battery.
                                Changes apply the next time it checks in.
                            </p>
                            <div className="flex flex-wrap gap-4">
                                <TimeField
                                    name="quiet_from"
                                    label="From"
                                    defaultValue={quietHours?.from ?? '23:00'}
                                    error={errors.quiet_from}
                                    autoFocus
                                />
                                <TimeField
                                    name="quiet_until"
                                    label="Until"
                                    defaultValue={quietHours?.until ?? '07:00'}
                                    error={errors.quiet_until}
                                />
                            </div>
                            <p className="text-stone-600 dark:text-stone-400">Times are in {timezone}.</p>
                            <div className="flex flex-wrap items-center gap-x-5 gap-y-3">
                                <button
                                    type="submit"
                                    className="cursor-pointer rounded-lg bg-stone-900 px-4 py-2 font-medium text-white hover:bg-stone-700 dark:bg-stone-100 dark:text-stone-900 dark:hover:bg-white"
                                >
                                    Save
                                </button>
                                <button
                                    type="button"
                                    onClick={close}
                                    className="cursor-pointer underline underline-offset-4"
                                >
                                    Cancel
                                </button>
                                {quietHours && (
                                    <button
                                        type="button"
                                        onClick={turnOff}
                                        className="cursor-pointer underline underline-offset-4 sm:ml-auto"
                                    >
                                        Turn off quiet hours
                                    </button>
                                )}
                            </div>
                        </>
                    )}
                </Form>
            )}
        </div>
    );
}

function PluginSettings({ id, device, onClose }: { id: string; device: Device; onClose: () => void }) {
    const name = describePlugin(device.plugin);

    return (
        <Form
            id={id}
            action={`/devices/${device.friendly_id}/settings/${device.plugin}`}
            method="put"
            options={{ preserveScroll: true }}
            onSuccess={onClose}
            noValidate
            aria-label={`${name} settings for ${device.friendly_id}`}
            className="flex flex-col gap-4 rounded-xl bg-white p-5 shadow-sm ring-1 ring-stone-900/10 dark:bg-stone-900 dark:ring-white/10"
        >
            {({ errors, processing }) => (
                <>
                    <p className="max-w-prose text-stone-600 dark:text-stone-400">
                        {name} uses these on this device only. Changes apply the next time it checks in.
                    </p>
                    <div className="flex flex-wrap gap-4">
                        {device.settings.map((setting, index) => (
                            <SettingField
                                key={setting.name}
                                setting={setting}
                                error={errors[`settings.${setting.name}`]}
                                autoFocus={index === 0}
                            />
                        ))}
                    </div>
                    <div className="flex flex-wrap items-center gap-x-5 gap-y-3">
                        <button
                            type="submit"
                            disabled={processing}
                            className="cursor-pointer rounded-lg bg-stone-900 px-4 py-2 font-medium text-white hover:bg-stone-700 disabled:opacity-60 dark:bg-stone-100 dark:text-stone-900 dark:hover:bg-white"
                        >
                            Save
                        </button>
                        <button type="button" onClick={onClose} className="cursor-pointer underline underline-offset-4">
                            Cancel
                        </button>
                    </div>
                </>
            )}
        </Form>
    );
}

function SettingField({ setting, error, autoFocus }: { setting: Setting; error?: string; autoFocus: boolean }) {
    const id = useId();
    const props = {
        id,
        name: `settings[${setting.name}]`,
        defaultValue: setting.value,
        autoFocus,
        'aria-invalid': error !== undefined,
        'aria-describedby': error && `${id}-error`,
        className:
            'w-full rounded-lg bg-white px-3 py-2 text-base ring-1 ring-stone-900/20 dark:bg-stone-950 dark:ring-white/20 dark:scheme-dark',
    };

    return (
        <div className="flex w-full flex-col gap-1.5 sm:w-56">
            <label htmlFor={id} className="font-medium">
                {setting.label}
            </label>
            {setting.options ? (
                <select {...props}>
                    {setting.options.map(({ value, label }) => (
                        <option key={value} value={value}>
                            {label}
                        </option>
                    ))}
                </select>
            ) : (
                // A phone's number keypad can have no minus sign, so ask for text...
                <input {...props} type="text" autoComplete="off" />
            )}
            {error && (
                <p id={`${id}-error`} className="text-red-700 dark:text-red-400">
                    {error}
                </p>
            )}
        </div>
    );
}

const refreshRates = [
    { label: '1 minute', value: 60 },
    { label: '5 minutes', value: 300 },
    { label: '10 minutes', value: 600 },
    { label: '15 minutes', value: 900 },
    { label: '30 minutes', value: 1_800 },
    { label: '1 hour', value: 3_600 },
    { label: '2 hours', value: 7_200 },
    { label: '6 hours', value: 21_600 },
    { label: '12 hours', value: 43_200 },
    { label: '24 hours', value: 86_400 },
];

function SettingMenu<Value extends string | number>({
    label,
    url,
    field,
    value,
    options,
}: {
    label: string;
    url: string;
    field: string;
    value: Value;
    options: { label: string; value: Value }[];
}) {
    // Shows the choice while it saves, then whatever the server has...
    const [saving, setSaving] = useState<Value | null>(null);

    function save(choice: Value) {
        setSaving(choice);
        router.put(
            url,
            { [field]: choice },
            { preserveScroll: true, preserveState: true, onFinish: () => setSaving(null) },
        );
    }

    return (
        <label className="flex items-baseline gap-2">
            <span className="text-stone-600 dark:text-stone-400">{label}</span>
            <select
                value={saving ?? value}
                onChange={(event) => save(options[event.target.selectedIndex].value)}
                className="max-w-56 cursor-pointer rounded-md bg-white px-2 py-1 ring-1 ring-stone-900/20 dark:bg-stone-900 dark:ring-white/20 dark:scheme-dark"
            >
                {options.map((option) => (
                    <option key={option.value} value={option.value}>
                        {option.label}
                    </option>
                ))}
            </select>
        </label>
    );
}

function TimeField({
    name,
    label,
    defaultValue,
    error,
    autoFocus,
}: {
    name: string;
    label: string;
    defaultValue: string;
    error?: string;
    autoFocus?: boolean;
}) {
    const id = useId();

    return (
        <div className="flex flex-col gap-1.5">
            <label htmlFor={id} className="font-medium">
                {label}
            </label>
            <input
                id={id}
                name={name}
                type="time"
                required
                defaultValue={defaultValue}
                autoFocus={autoFocus}
                aria-invalid={error !== undefined}
                aria-describedby={error && `${id}-error`}
                className="self-start rounded-lg bg-white px-3 py-2 text-base ring-1 ring-stone-900/20 dark:bg-stone-950 dark:ring-white/20 dark:scheme-dark"
            />
            {error && (
                <p id={`${id}-error`} className="text-red-700 dark:text-red-400">
                    {error}
                </p>
            )}
        </div>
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
