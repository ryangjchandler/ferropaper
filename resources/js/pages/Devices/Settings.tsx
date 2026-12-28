import { Form, router } from '@inertiajs/react';
import type { ReactNode } from 'react';
import { StatusBar, type StatusBarProps } from '@/statusBar';
import {
    Button,
    DevicePage,
    Field,
    inputStyle,
    muted,
    panel,
    refreshRates,
    SettingMenu,
    SettingSwitch,
    shades,
    TextButton,
    textScales,
} from '@/ui';

interface Props extends Omit<StatusBarProps, 'url'> {
    device: { id: string; name: string };
    settings: {
        name: string | null;
        refresh_rate: number;
        quiet_hours: { from: string; until: string } | null;
        shows_sleep_screen: boolean;
        shows_low_battery_screen: boolean;
        waits_for_update: boolean;
        special_function: string;
        guest_item_id: number | null;
        guest_minutes: number;
        rotation: number;
        custom_size: [number, number] | null;
        /** What the device says, if it does. */
        reported_size: [number, number] | null;
        bit_depth: number;
        text_scale: string;
        is_dark: boolean;
        is_quick_when_pressed: boolean;
        shows_status_bar: boolean;
        always_refreshes_fully: boolean;
        temperature_profile: string;
        updates_firmware: boolean;
        emails_low_battery: boolean;
        emails_when_offline: boolean;
    };
    /** The bits for each pixel to choose from. */
    bit_depths: number[];
    /** Missing for devices that TRMNL doesn't publish firmware for. */
    firmware: Firmware | null;
    items: { id: number; title: string }[];
    timezone: string;
    /** Whether the server knows where to send emails. */
    can_email: boolean;
}

interface Firmware {
    installed: string | null;
    latest: string | null;
    is_behind: boolean;
    was_offered: boolean;
}

const rotations = [
    { label: 'Landscape', value: 0 },
    { label: 'Portrait, turned left', value: 90 },
    { label: 'Landscape, upside down', value: 180 },
    { label: 'Portrait, turned right', value: 270 },
];

const temperatureProfiles = [
    { label: 'Default', value: 'default' },
    { label: 'A', value: 'a' },
    { label: 'B', value: 'b' },
];

const buttonActions = [
    { label: 'Show the next screen', value: 'none' },
    { label: 'Show the next page', value: 'next_page' },
    { label: 'Turn guest mode on or off', value: 'guest_mode' },
    { label: 'Go back to the previous screen', value: 'rewind' },
    { label: 'Start the playlist again', value: 'restart_playlist' },
    { label: 'Keep or stop keeping one screen', value: 'toggle_hold' },
    { label: 'Sleep for 8 hours', value: 'sleep' },
    { label: 'Show the device’s ID', value: 'identify' },
    { label: 'Add a Wi-Fi network', value: 'add_wifi' },
    { label: 'Email me this screen', value: 'send_to_me' },
];

const guestTimes = [
    { label: '30 minutes', value: 30 },
    { label: '1 hour', value: 60 },
    { label: '2 hours', value: 120 },
    { label: '4 hours', value: 240 },
    { label: '8 hours', value: 480 },
    { label: '24 hours', value: 1_440 },
];

const options = { preserveScroll: true, preserveState: true };

export default function Settings({
    device,
    settings,
    bit_depths,
    firmware,
    items,
    timezone,
    can_email,
    ...statusBar
}: Props) {
    const url = `/devices/${device.id}`;
    const settingsUrl = `${url}/settings`;

    return (
        <DevicePage title="Settings" device={device}>
            <p className={`text-sm ${muted}`}>Changes reach the device the next time it checks in.</p>

            <Section title="Name">
                <Form action={`${url}/name`} method="put" options={options} className="flex flex-col gap-4">
                    {({ errors, processing, recentlySuccessful }) => (
                        <>
                            <Field label="Name" error={errors.name} className="sm:w-72">
                                {(props) => (
                                    <input
                                        {...props}
                                        name="name"
                                        defaultValue={settings.name ?? ''}
                                        placeholder={device.id}
                                        autoComplete="off"
                                        className={inputStyle}
                                    />
                                )}
                            </Field>
                            <Save processing={processing} isSaved={recentlySuccessful} />
                        </>
                    )}
                </Form>
            </Section>

            <Section title="Display">
                <div className="flex flex-wrap gap-x-6 gap-y-3">
                    <SettingMenu
                        label="Hangs in"
                        url={settingsUrl}
                        field="rotation"
                        value={settings.rotation}
                        options={rotations}
                    />
                    <SettingMenu
                        label="Shades"
                        url={settingsUrl}
                        field="bit_depth"
                        value={settings.bit_depth}
                        options={bit_depths.map((value) => ({ label: shades[value], value }))}
                    />
                    <SettingMenu
                        label="Size"
                        url={settingsUrl}
                        field="text_scale"
                        value={settings.text_scale}
                        options={textScales}
                    />
                </div>
                {settings.bit_depth > 1 && (
                    <>
                        <p className={`max-w-prose ${muted}`}>
                            Grays look smoother, but the panel flashes each time it shows them.
                        </p>
                        <SettingSwitch
                            label="Black and white after a button press"
                            hint="Shows what you asked for sooner. The next scheduled refresh brings the grays back."
                            url={settingsUrl}
                            field="is_quick_when_pressed"
                            value={settings.is_quick_when_pressed}
                        />
                    </>
                )}
                <SettingSwitch
                    label="Dark mode"
                    hint="Swap black and white."
                    url={settingsUrl}
                    field="is_dark"
                    value={settings.is_dark}
                />
                <details>
                    <summary className="cursor-pointer font-medium">If the panel looks wrong</summary>
                    <div className="flex flex-col gap-4 pt-4">
                        <SettingSwitch
                            label="Always refresh fully"
                            hint="The panel flashes for every screen, which clears leftovers of the last one. Some panels show nothing without it."
                            url={settingsUrl}
                            field="always_refreshes_fully"
                            value={settings.always_refreshes_fully}
                        />
                        <SettingMenu
                            label="Temperature profile"
                            url={settingsUrl}
                            field="temperature_profile"
                            value={settings.temperature_profile}
                            options={temperatureProfiles}
                        />
                        <p className={`max-w-prose ${muted}`}>
                            If blacks look washed out, try another profile. It takes two refreshes to show.
                        </p>
                        <PanelSize
                            url={`${url}/size`}
                            custom={settings.custom_size}
                            reported={settings.reported_size}
                        />
                    </div>
                </details>
            </Section>

            <Section title="Status bar">
                <SettingSwitch
                    label="Show a status bar"
                    hint="A screen can do something else: select Display on it in the playlist."
                    url={settingsUrl}
                    field="shows_status_bar"
                    value={settings.shows_status_bar}
                />
                <StatusBar url={`${url}/status-bar`} {...statusBar} />
            </Section>

            <Section title="Refresh rate">
                <SettingMenu
                    label="Check in every"
                    url={`${url}/refresh-rate`}
                    field="refresh_rate"
                    value={settings.refresh_rate}
                    options={refreshRates}
                />
                <p className={`max-w-prose ${muted}`}>
                    Each check-in moves the playlist on to its next screen, unless a screen has its own time. Checking
                    in less often makes the battery last longer.
                </p>
                <SettingSwitch
                    label="Wait for new data"
                    hint="When only one screen can show, sleep until its plugin has something new, for up to 2 hours."
                    url={settingsUrl}
                    field="waits_for_update"
                    value={settings.waits_for_update}
                />
            </Section>

            <Section title="Quiet hours">
                <QuietHours url={`${url}/quiet-hours`} hours={settings.quiet_hours} timezone={timezone} />
                {settings.quiet_hours && (
                    <SettingSwitch
                        label="Show a sleep screen"
                        hint="Otherwise the next screen in the playlist stays up until the device wakes."
                        url={settingsUrl}
                        field="shows_sleep_screen"
                        value={settings.shows_sleep_screen}
                    />
                )}
            </Section>

            <Section title="Button">
                <SettingMenu
                    label="Double-click or hold for a second to"
                    url={settingsUrl}
                    field="special_function"
                    value={settings.special_function}
                    options={buttonActions.filter(
                        ({ value }) => can_email || value !== 'send_to_me' || value === settings.special_function,
                    )}
                />
                {settings.special_function === 'next_page' && (
                    <p className={`max-w-prose ${muted}`}>
                        Lists that don’t fit show their next items, then start again. On a split screen, every part
                        turns together, and shorter ones stay on their last page.
                    </p>
                )}
                {settings.special_function === 'guest_mode' && (
                    <>
                        <div className="flex flex-wrap gap-x-6 gap-y-3">
                            <SettingMenu
                                label="Show guests"
                                url={settingsUrl}
                                field="guest_item_id"
                                value={settings.guest_item_id ?? ''}
                                options={[
                                    ...(settings.guest_item_id === null
                                        ? [{ label: 'The device’s ID', value: '' as const }]
                                        : []),
                                    ...items.map(({ id, title }) => ({ label: title, value: id })),
                                ]}
                            />
                            <SettingMenu
                                label="For"
                                url={settingsUrl}
                                field="guest_minutes"
                                value={settings.guest_minutes}
                                options={guestTimes}
                            />
                        </div>
                        <p className={`max-w-prose ${muted}`}>
                            Everything else in the playlist stays off the screen for that long. Use the button the same
                            way again to end it early.
                        </p>
                    </>
                )}
                <p className={`max-w-prose ${muted}`}>
                    A single click always asks for the next screen. The device learns a new action when it next checks
                    in.
                </p>
            </Section>

            <Section title="Battery">
                <SettingSwitch
                    label="Show a low battery screen"
                    hint="It replaces the playlist once the battery is nearly empty: below 7% on a TRMNL OG, 3% on a TRMNL X and 10% on others."
                    url={settingsUrl}
                    field="shows_low_battery_screen"
                    value={settings.shows_low_battery_screen}
                />
            </Section>

            <Section title="Emails">
                {can_email ? (
                    <>
                        <SettingSwitch
                            label="When the battery is low"
                            hint="Below 15%, then again after 1, 2 and 4 days and so on until it’s charged."
                            url={settingsUrl}
                            field="emails_low_battery"
                            value={settings.emails_low_battery}
                        />
                        <SettingSwitch
                            label="When it stops checking in"
                            hint="Once it’s a day late."
                            url={settingsUrl}
                            field="emails_when_offline"
                            value={settings.emails_when_offline}
                        />
                    </>
                ) : (
                    <p className={`max-w-prose ${muted}`}>
                        Ferropaper can email you when the battery is low or the device stops checking in. To turn this
                        on, set <code>ALERT_EMAIL</code> on the server.
                    </p>
                )}
            </Section>

            {firmware && (
                <Section title="Firmware">
                    <SettingSwitch
                        label="Update automatically"
                        hint="The device installs new firmware from TRMNL when it checks in, unless its battery is nearly empty."
                        url={settingsUrl}
                        field="updates_firmware"
                        value={settings.updates_firmware}
                    />
                    <p className={`max-w-prose ${muted}`}>{describeFirmware(firmware, settings.updates_firmware)}</p>
                </Section>
            )}

            <Section title="Remove this device">
                <p className={`max-w-prose ${muted}`}>
                    This deletes its settings, playlist and history. To connect it again afterwards, hold its button for
                    15 seconds to reset it, then set it up like a new one.
                </p>
                <TextButton
                    className="self-start text-red-700 dark:text-red-400"
                    onClick={() => {
                        if (confirm(`Remove ${device.name} and its playlist?`)) router.delete(url);
                    }}
                >
                    Remove {device.name}
                </TextButton>
            </Section>
        </DevicePage>
    );
}

function PanelSize({
    url,
    custom,
    reported,
}: {
    url: string;
    custom: [number, number] | null;
    reported: [number, number] | null;
}) {
    return (
        <Form action={url} method="put" options={options} className="flex flex-col gap-4">
            {({ errors, processing, recentlySuccessful }) => (
                <>
                    <div className="flex flex-wrap gap-4">
                        {(['Width', 'Height'] as const).map((label, index) => (
                            <Field
                                key={label}
                                label={label}
                                error={errors[`custom_${label.toLowerCase()}`]}
                                className="w-28"
                            >
                                {(props) => (
                                    <input
                                        {...props}
                                        name={`custom_${label.toLowerCase()}`}
                                        inputMode="numeric"
                                        defaultValue={custom?.[index] ?? ''}
                                        placeholder={String((reported ?? [800, 480])[index])}
                                        autoComplete="off"
                                        className={`w-full ${inputStyle}`}
                                    />
                                )}
                            </Field>
                        ))}
                    </div>
                    <p className={`max-w-prose ${muted}`}>
                        In pixels, before it’s turned. Leave these empty to use{' '}
                        {reported
                            ? 'the size the device reports'
                            : 'the size of a TRMNL OG, as this device reports none'}
                        .
                    </p>
                    <Save processing={processing} isSaved={recentlySuccessful} />
                </>
            )}
        </Form>
    );
}

function describeFirmware({ installed, latest, is_behind, was_offered }: Firmware, updates: boolean): string {
    const version = installed ? `It has version ${installed}.` : 'It hasn’t said which version it has.';

    if (!updates) return version;
    if (latest === null) return `${version} TRMNL’s list of versions can’t be reached right now.`;
    if (!is_behind) return `${version} That’s the latest.`;
    if (was_offered)
        return `${version} It was offered ${latest} but hasn’t installed it, so it’s offered again each day.`;

    return `${version} It’s offered ${latest} the next time it checks in.`;
}

function Section({ title, children }: { title: string; children: ReactNode }) {
    return (
        <section aria-label={title} className="flex flex-col gap-3 text-sm">
            <h2 className="text-lg font-medium">{title}</h2>
            <div className={`flex flex-col gap-4 ${panel}`}>{children}</div>
        </section>
    );
}

function Save({ processing, isSaved, children }: { processing: boolean; isSaved: boolean; children?: ReactNode }) {
    return (
        <div className="flex flex-wrap items-center gap-x-5 gap-y-3">
            <Button disabled={processing}>Save</Button>
            {children}
            <span role="status" className={muted}>
                {isSaved && 'Saved'}
            </span>
        </div>
    );
}

function QuietHours({
    url,
    hours,
    timezone,
}: {
    url: string;
    hours: Props['settings']['quiet_hours'];
    timezone: string;
}) {
    return (
        // Starts over when the hours are turned off...
        <Form key={hours ? 'on' : 'off'} action={url} method="put" options={options} className="flex flex-col gap-4">
            {({ errors, processing, recentlySuccessful }) => (
                <>
                    <p className={`max-w-prose ${muted}`}>
                        The device sleeps between these times, to save battery. Times are in {timezone}.
                    </p>
                    <div className="flex flex-wrap gap-4">
                        <Field label="From" error={errors.quiet_from}>
                            {(props) => (
                                <input
                                    {...props}
                                    name="quiet_from"
                                    type="time"
                                    required
                                    defaultValue={hours?.from ?? '23:00'}
                                    className={`self-start ${inputStyle}`}
                                />
                            )}
                        </Field>
                        <Field label="Until" error={errors.quiet_until}>
                            {(props) => (
                                <input
                                    {...props}
                                    name="quiet_until"
                                    type="time"
                                    required
                                    defaultValue={hours?.until ?? '07:00'}
                                    className={`self-start ${inputStyle}`}
                                />
                            )}
                        </Field>
                    </div>
                    <div className="flex flex-wrap items-center gap-x-5 gap-y-3">
                        <Button disabled={processing}>{hours ? 'Save' : 'Turn on'}</Button>
                        {hours && (
                            <TextButton onClick={() => router.delete(url, options)}>Turn off quiet hours</TextButton>
                        )}
                        <span role="status" className={muted}>
                            {recentlySuccessful && 'Saved'}
                        </span>
                    </div>
                </>
            )}
        </Form>
    );
}
