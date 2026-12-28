import { Form, router, usePoll } from '@inertiajs/react';
import { useId, useState } from 'react';
import {
    describePlugin,
    type PermissionRequest,
    PermissionPrompt,
    type Setting,
    SettingFields,
    type WebhookAddress,
    WebhookHelp,
} from '@/plugins';
import {
    Badge,
    Button,
    DevicePage,
    ErrorText,
    Field,
    formatDuration,
    inputStyle,
    muted,
    panel,
    pluralize,
    refreshRates,
    SettingMenu,
    SettingSwitch,
    shades,
    TextButton,
    textScales,
} from '@/ui';

interface Schedule {
    days: number[];
    hours: { from: string; until: string }[];
    dates: { first: string; last: string; every_year: boolean } | null;
}

interface Item {
    id: number;
    name: string | null;
    layout: string;
    slots: {
        plugin: string;
        settings: Setting[];
        webhook: WebhookAddress | null;
        fetches: boolean;
        refresh: number | null;
    }[];
    duration: number | null;
    schedule: Schedule | null;
    look: {
        bit_depth: number | null;
        text_scale: string | null;
        is_dark: boolean | null;
        shows_status_bar: boolean | null;
    };
    is_important: boolean;
    is_hidden: boolean;
    absence: 'hidden' | 'out_of_schedule' | 'important_active' | null;
    is_stale: boolean;
    problems: { plugin: string; message: string; is_skip: boolean }[];
    is_last_shown: boolean;
    seconds_since_shown: number | null;
    version: number;
}

interface Props {
    device: { id: string; name: string };
    refresh_rate: number;
    repeats_screen: boolean;
    stale_after_days: number | null;
    other_devices: { id: string; name: string }[];
    items: Item[];
    /** The bits for each pixel that the device can show. */
    bit_depths: number[];
    permission_requests: Record<string, PermissionRequest>;
    upcoming: { time: string; item_id: number | null }[];
    next_switch: { time: string; playlist: string } | null;
    saved_playlists: SavedPlaylist[];
    switches: { id: number; playlist: string; time: string; days: number[]; dates: Schedule['dates'] }[];
    gap: string | null;
    at: string | null;
    plugins: string[];
    timezone: string;
}

interface SavedPlaylist {
    id: number;
    name: string;
    count: number;
    is_showing: boolean;
}

/** Each layout's parts, as left, top, width and height in halves of the screen. */
const layouts: Record<string, { label: string; parts: [number, number, number, number][] }> = {
    full: { label: 'Full screen', parts: [[0, 0, 2, 2]] },
    '1Lx1R': {
        label: 'Left and right',
        parts: [
            [0, 0, 1, 2],
            [1, 0, 1, 2],
        ],
    },
    '1Tx1B': {
        label: 'Top and bottom',
        parts: [
            [0, 0, 2, 1],
            [0, 1, 2, 1],
        ],
    },
    '1Lx2R': {
        label: 'Left, and two on the right',
        parts: [
            [0, 0, 1, 2],
            [1, 0, 1, 1],
            [1, 1, 1, 1],
        ],
    },
    '2Lx1R': {
        label: 'Two on the left, and right',
        parts: [
            [0, 0, 1, 1],
            [0, 1, 1, 1],
            [1, 0, 1, 2],
        ],
    },
    '1Tx2B': {
        label: 'Top, and two at the bottom',
        parts: [
            [0, 0, 2, 1],
            [0, 1, 1, 1],
            [1, 1, 1, 1],
        ],
    },
    '2Tx1B': {
        label: 'Two at the top, and bottom',
        parts: [
            [0, 0, 1, 1],
            [1, 0, 1, 1],
            [0, 1, 2, 1],
        ],
    },
    '2x2': {
        label: 'Quarters',
        parts: [
            [0, 0, 1, 1],
            [1, 0, 1, 1],
            [0, 1, 1, 1],
            [1, 1, 1, 1],
        ],
    },
};

const days = ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun'];
const dayStyle =
    'cursor-pointer rounded-md px-3 py-1.5 ring-1 ring-stone-900/20 has-checked:bg-stone-900 has-checked:text-white has-focus-visible:outline-2 has-focus-visible:outline-offset-2 dark:ring-white/20 dark:has-checked:bg-stone-100 dark:has-checked:text-stone-900';
const durations = refreshRates.filter(({ value }) => value >= 300);

export default function Show(props: Props) {
    const { device, items, permission_requests, upcoming, next_switch, gap, at, timezone } = props;
    const url = `/devices/${device.id}`;
    const [isAdding, setIsAdding] = useState(false);

    usePoll(5_000);

    return (
        <DevicePage title="Playlist" device={device}>
            {Object.entries(permission_requests).map(([plugin, request]) => (
                <PermissionPrompt key={plugin} plugin={plugin} request={request} />
            ))}

            <section aria-labelledby="ahead" className="flex flex-col gap-3 text-sm">
                <div className="flex flex-wrap items-baseline justify-between gap-x-6 gap-y-2">
                    <h2 id="ahead" className="text-lg font-medium">
                        Coming up
                    </h2>
                    <TimeTravel at={at} timezone={timezone} />
                </div>
                <ComingUp upcoming={upcoming} items={items} />
                {next_switch && (
                    <p className={muted}>
                        {next_switch.playlist} takes over on {next_switch.time}.
                    </p>
                )}
                {gap && (
                    <p className={muted}>
                        Nothing is scheduled from {gap}, so the device will say you&apos;re caught up. To fill the gap,
                        add a screen without a schedule.
                    </p>
                )}
            </section>

            <section aria-labelledby="screens" className="flex flex-col gap-4 text-sm">
                <div className="flex items-baseline justify-between gap-4">
                    <h2 id="screens" className="text-lg font-medium">
                        Screens
                    </h2>
                    <TextButton aria-expanded={isAdding} onClick={() => setIsAdding(!isAdding)}>
                        Add a screen
                    </TextButton>
                </div>

                {isAdding && <AddScreen url={url} plugins={props.plugins} onClose={() => setIsAdding(false)} />}

                {items.length === 0 ? (
                    <p className={muted}>This playlist is empty.</p>
                ) : (
                    <ol className="flex flex-col gap-3">
                        {items.map((item, index) => (
                            <PlaylistItem
                                key={item.id}
                                item={item}
                                index={index}
                                count={items.length}
                                url={`${url}/playlist-items/${item.id}`}
                                timezone={timezone}
                                bitDepths={props.bit_depths}
                                others={items.filter((other) => other.id !== item.id && other.schedule)}
                            />
                        ))}
                    </ol>
                )}

                <SettingSwitch
                    label="Keep showing the same screen"
                    hint="It stays up, with fresh data, until someone presses the device’s button."
                    url={`${url}/settings`}
                    field="repeats_screen"
                    value={props.repeats_screen}
                />
                <div className="flex flex-wrap items-baseline justify-between gap-x-6 gap-y-3">
                    <SettingMenu
                        label="Skip screens that haven't changed for"
                        url={`${url}/smart-skip`}
                        field="stale_after_days"
                        value={props.stale_after_days ?? ''}
                        options={[
                            { label: 'Never skip', value: '' },
                            ...[1, 2, 3, 4, 5, 6, 7].map((count) => ({
                                label: count === 1 ? '1 day' : `${count} days`,
                                value: count,
                            })),
                        ]}
                    />
                    {props.other_devices.length > 0 && items.length > 0 && (
                        <CopyPlaylist url={url} others={props.other_devices} />
                    )}
                </div>
            </section>

            <SavedPlaylists url={url} saved={props.saved_playlists} hasItems={items.length > 0} />
            {(props.saved_playlists.length > 0 || props.switches.length > 0) && (
                <Switches url={url} saved={props.saved_playlists} switches={props.switches} timezone={timezone} />
            )}
        </DevicePage>
    );
}

function titleOf(item: Item): string {
    return item.name ?? item.slots.map(({ plugin }) => describePlugin(plugin)).join(', ');
}

function TimeTravel({ at, timezone }: { at: string | null; timezone: string }) {
    const visit = (value: string) =>
        router.get(window.location.pathname, value ? { at: value } : {}, {
            preserveScroll: true,
            preserveState: true,
            replace: true,
        });

    return (
        <div className="flex flex-wrap items-baseline gap-3">
            <label className="flex items-baseline gap-2">
                <span className={muted}>See it at</span>
                <input
                    type="datetime-local"
                    value={at ?? ''}
                    title={`In ${timezone}`}
                    onChange={(event) => visit(event.target.value)}
                    className="rounded-md bg-white px-2 py-1 ring-1 ring-stone-900/20 dark:bg-stone-900 dark:ring-white/20 dark:scheme-dark"
                />
            </label>
            {at && <TextButton onClick={() => visit('')}>Back to now</TextButton>}
        </div>
    );
}

function ComingUp({ upcoming, items }: { upcoming: Props['upcoming']; items: Item[] }) {
    return (
        // Focusable, so that a keyboard can scroll it...
        <ol tabIndex={0} aria-label="Coming up" className="flex gap-2 overflow-x-auto p-px pb-2">
            {upcoming.map(({ time, item_id }, index) => {
                const item = items.find(({ id }) => id === item_id);

                return (
                    <li
                        key={index}
                        className="flex w-32 shrink-0 flex-col gap-1 rounded-lg bg-white px-3 py-2 ring-1 ring-stone-900/10 dark:bg-stone-900 dark:ring-white/10"
                    >
                        <time className={muted}>{time}</time>
                        <span className="truncate font-medium">{item ? titleOf(item) : 'Caught up'}</span>
                    </li>
                );
            })}
        </ol>
    );
}

function PlaylistItem({
    item,
    index,
    count,
    url,
    timezone,
    bitDepths,
    others,
}: {
    item: Item;
    index: number;
    count: number;
    url: string;
    timezone: string;
    bitDepths: number[];
    others: Item[];
}) {
    const [editing, setEditing] = useState<'settings' | 'schedule' | 'look' | null>(null);
    const [isRefreshing, setIsRefreshing] = useState(false);
    const title = titleOf(item);
    const options = { preserveScroll: true, preserveState: true };
    const toggle = (form: 'settings' | 'schedule' | 'look') => setEditing(editing === form ? null : form);

    return (
        <li className={`flex flex-col gap-4 ${panel}`}>
            <div className="flex flex-col gap-x-5 gap-y-4 sm:flex-row">
                <Preview url={`${url}/preview?v=${item.version}`} item={item} />

                <div className="flex min-w-0 grow flex-col gap-2">
                    <div className="flex flex-wrap items-center gap-x-3 gap-y-1.5">
                        <h3 className="text-base font-medium wrap-anywhere">{title}</h3>
                        <Status item={item} />
                    </div>
                    <p className={muted}>{describeTiming(item)}</p>
                    {item.problems.map(({ plugin, message, is_skip }, problem) => (
                        <p
                            key={problem}
                            className={`whitespace-pre-wrap wrap-anywhere ${is_skip ? muted : 'text-red-700 dark:text-red-400'}`}
                        >
                            {item.slots.length > 1 && `${describePlugin(plugin)}: `}
                            {message}
                        </p>
                    ))}

                    <div className="mt-auto flex flex-wrap gap-x-5 gap-y-2 pt-1">
                        <TextButton aria-expanded={editing === 'settings'} onClick={() => toggle('settings')}>
                            Settings
                        </TextButton>
                        <TextButton aria-expanded={editing === 'schedule'} onClick={() => toggle('schedule')}>
                            Schedule
                        </TextButton>
                        <TextButton aria-expanded={editing === 'look'} onClick={() => toggle('look')}>
                            Display
                        </TextButton>
                        <TextButton
                            onClick={() => router.put(`${url}/visibility`, { is_hidden: !item.is_hidden }, options)}
                        >
                            {item.is_hidden ? 'Show' : 'Hide'}
                        </TextButton>
                        <TextButton
                            disabled={isRefreshing}
                            onClick={() =>
                                router.post(
                                    `${url}/refreshes`,
                                    {},
                                    {
                                        ...options,
                                        onStart: () => setIsRefreshing(true),
                                        onFinish: () => setIsRefreshing(false),
                                    },
                                )
                            }
                        >
                            Refresh now
                        </TextButton>
                        <TextButton onClick={() => router.post(`${url}/copies`, {}, options)}>Duplicate</TextButton>
                        <TextButton
                            onClick={() => {
                                if (confirm(`Remove ${title} from this playlist?`)) router.delete(url, options);
                            }}
                        >
                            Remove
                        </TextButton>
                    </div>
                </div>

                <div className="flex gap-2 sm:flex-col">
                    {[
                        { label: 'Move up', path: 'M4 10l4-4 4 4', position: index, isDisabled: index === 0 },
                        {
                            label: 'Move down',
                            path: 'M4 6l4 4 4-4',
                            position: index + 2,
                            isDisabled: index === count - 1,
                        },
                    ].map(({ label, path, position, isDisabled }) => (
                        <button
                            key={label}
                            type="button"
                            aria-label={`${label}: ${title}`}
                            title={label}
                            disabled={isDisabled}
                            onClick={() => router.put(`${url}/position`, { position }, options)}
                            className="cursor-pointer rounded-md p-1.5 ring-1 ring-stone-900/20 hover:bg-stone-100 disabled:cursor-default disabled:opacity-30 dark:ring-white/20 dark:hover:bg-stone-800"
                        >
                            <svg
                                viewBox="0 0 16 16"
                                aria-hidden="true"
                                className="size-4"
                                fill="none"
                                stroke="currentColor"
                                strokeWidth="1.5"
                            >
                                <path d={path} />
                            </svg>
                        </button>
                    ))}
                </div>
            </div>

            {editing === 'settings' && <SettingsForm item={item} url={url} onClose={() => setEditing(null)} />}
            {editing === 'look' && (
                <LookForm item={item} url={url} bitDepths={bitDepths} onClose={() => setEditing(null)} />
            )}
            {editing === 'schedule' && (
                <ScheduleForm
                    item={item}
                    url={url}
                    timezone={timezone}
                    others={others}
                    onClose={() => setEditing(null)}
                />
            )}
        </li>
    );
}

function Preview({ url, item }: { url: string; item: Item }) {
    // The image is missing while nothing in the item can be drawn...
    const [failed, setFailed] = useState<string | null>(null);

    return (
        <a
            href={url}
            target="_blank"
            rel="noreferrer"
            className={`flex aspect-5/3 w-full shrink-0 items-center justify-center self-start overflow-hidden rounded-md bg-white ring-1 ring-stone-900/20 sm:w-48 ${item.absence || item.is_stale ? 'opacity-50' : ''}`}
        >
            {failed === url ? (
                <span className="px-3 text-center text-xs text-stone-600">Nothing to preview</span>
            ) : (
                <img
                    src={url}
                    alt={`What ${titleOf(item)} shows now`}
                    loading="lazy"
                    onError={() => setFailed(url)}
                    className="h-full w-full object-contain"
                />
            )}
        </a>
    );
}

function Status({ item }: { item: Item }) {
    const isBroken = item.problems.length === item.slots.length;

    if (item.absence === 'hidden') return <Badge>Hidden</Badge>;
    if (item.absence === 'out_of_schedule') return <Badge>Out of schedule</Badge>;
    if (item.absence === 'important_active') return <Badge>Important active</Badge>;
    if (isBroken && item.problems.every(({ is_skip }) => is_skip)) return <Badge>Skipped</Badge>;
    if (item.problems.some(({ is_skip }) => !is_skip)) return <Badge tone="bad">Has a problem</Badge>;
    if (item.is_stale) return <Badge>Stale</Badge>;
    if (item.is_last_shown) return <Badge tone="good">On the device</Badge>;
    if (item.seconds_since_shown === null) return <Badge tone="warning">Next, as it&apos;s new</Badge>;

    return null;
}

function describeTiming({ duration, schedule, is_important, seconds_since_shown }: Item): string {
    const parts = [];
    if (duration !== null) parts.push(`${formatDuration(duration)} at a time`);
    if (schedule) parts.push(describeSchedule(schedule));
    if (is_important) parts.push('important');
    if (seconds_since_shown !== null) parts.push(`last shown ${formatDuration(seconds_since_shown)} ago`);

    const text = parts.join(', ');

    return text ? text.charAt(0).toUpperCase() + text.slice(1) : 'Shows at any time';
}

function describeDays(chosen: number[]): string {
    const sorted = [...chosen].sort((a, b) => a - b);
    const named: Record<string, string> = { '1234567': 'every day', '12345': 'weekdays', '67': 'weekends' };

    return named[sorted.join('')] ?? sorted.map((day) => days[day - 1]).join(', ');
}

function describeSchedule({ days: chosen, hours, dates }: Schedule): string {
    const times = hours
        .filter(({ from, until }) => from !== until)
        .map(({ from, until }) => `${from.slice(0, 5)} to ${until.slice(0, 5)}`)
        .join(' and ');

    return [describeDays(chosen), times, dates && describeDates(dates)].filter(Boolean).join(', ');
}

function describeDates({ first, last, every_year }: NonNullable<Schedule['dates']>): string {
    const format = (date: string) =>
        new Date(`${date}T12:00:00Z`).toLocaleDateString('en-GB', {
            day: 'numeric',
            month: 'short',
            year: every_year ? undefined : 'numeric',
        });

    return `${format(first)} to ${format(last)}${every_year ? ' every year' : ''}`;
}

function AddScreen({ url, plugins, onClose }: { url: string; plugins: string[]; onClose: () => void }) {
    const [layout, setLayout] = useState('full');
    const name = useId();
    const { parts } = layouts[layout];

    return (
        <Form
            action={`${url}/playlist-items`}
            method="post"
            options={{ preserveScroll: true }}
            onSuccess={onClose}
            aria-label="Add a screen"
            className={`flex flex-col gap-5 ${panel}`}
        >
            {({ errors, processing }) => (
                <>
                    <fieldset className="flex flex-col gap-2">
                        <legend className="mb-2 font-medium">Layout</legend>
                        <div className="flex flex-wrap gap-3">
                            {Object.entries(layouts).map(([value, { label, parts }]) => (
                                <label
                                    key={value}
                                    title={label}
                                    className="cursor-pointer rounded-md p-1.5 ring-1 ring-stone-900/20 has-checked:bg-stone-900 has-checked:text-white has-focus-visible:outline-2 has-focus-visible:outline-offset-2 dark:ring-white/20 dark:has-checked:bg-stone-100 dark:has-checked:text-stone-900"
                                >
                                    <input
                                        type="radio"
                                        name="layout"
                                        value={value}
                                        checked={layout === value}
                                        onChange={() => setLayout(value)}
                                        className="sr-only"
                                    />
                                    <span className="sr-only">{label}</span>
                                    <LayoutIcon parts={parts} />
                                </label>
                            ))}
                        </div>
                    </fieldset>
                    <div className="flex flex-wrap gap-4">
                        {parts.map((_, index) => (
                            <Field
                                key={`${name}-${index}`}
                                label={parts.length === 1 ? 'Plugin' : `Plugin ${'ABCD'[index]}`}
                                className="w-full sm:w-56"
                            >
                                {(props) => (
                                    <select {...props} name="plugins[]" className={inputStyle}>
                                        {plugins.map((plugin) => (
                                            <option key={plugin} value={plugin}>
                                                {describePlugin(plugin)}
                                            </option>
                                        ))}
                                    </select>
                                )}
                            </Field>
                        ))}
                    </div>
                    {Object.values(errors)[0] && <ErrorText>{Object.values(errors)[0]}</ErrorText>}
                    <FormButtons label="Add" processing={processing} onClose={onClose} />
                </>
            )}
        </Form>
    );
}

function LayoutIcon({ parts }: { parts: [number, number, number, number][] }) {
    return (
        <svg viewBox="0 0 50 30" aria-hidden="true" className="h-7.5 w-12.5">
            {parts.map(([x, y, width, height], index) => (
                <g key={index}>
                    <rect
                        x={x * 25 + 1}
                        y={y * 15 + 1}
                        width={width * 25 - 2}
                        height={height * 15 - 2}
                        rx="1.5"
                        fill="none"
                        stroke="currentColor"
                    />
                    <text
                        x={(x + width / 2) * 25}
                        y={(y + height / 2) * 15 + 3}
                        textAnchor="middle"
                        fontSize="8"
                        fill="currentColor"
                    >
                        {parts.length > 1 && 'ABCD'[index]}
                    </text>
                </g>
            ))}
        </svg>
    );
}

function FormButtons({ label, processing, onClose }: { label: string; processing: boolean; onClose: () => void }) {
    return (
        <div className="flex flex-wrap items-center gap-x-5 gap-y-3">
            <Button disabled={processing}>{label}</Button>
            <TextButton onClick={onClose}>Cancel</TextButton>
        </div>
    );
}

function SettingsForm({ item, url, onClose }: { item: Item; url: string; onClose: () => void }) {
    return (
        <Form
            action={url}
            method="put"
            options={{ preserveScroll: true }}
            onSuccess={onClose}
            noValidate
            aria-label={`Settings for ${titleOf(item)}`}
            className="flex flex-col gap-5 border-t border-stone-900/10 pt-5 dark:border-white/10"
        >
            {({ errors, processing }) => (
                <>
                    <Field label="Name" hint="Only shown in the playlist." error={errors.name} className="sm:w-72">
                        {(props) => (
                            <input
                                {...props}
                                name="name"
                                defaultValue={item.name ?? ''}
                                placeholder={titleOf({ ...item, name: null })}
                                autoComplete="off"
                                autoFocus
                                className={inputStyle}
                            />
                        )}
                    </Field>
                    {item.slots.map(({ plugin, settings, webhook, fetches, refresh }, index) => (
                        <fieldset key={index} className="flex min-w-0 flex-wrap gap-4">
                            {item.slots.length > 1 && (
                                <legend className="mb-3 font-medium">
                                    {'ABCD'[index]}: {describePlugin(plugin)}
                                </legend>
                            )}
                            {/* Every slot has to be sent, so that the others keep their place. */}
                            <input type="hidden" name={`slots[${index}][plugin]`} value={plugin} />
                            <SettingFields
                                settings={settings}
                                prefix={`slots[${index}][settings]`}
                                errorFor={(name) => errors[`slots.${index}.settings.${name}`]}
                            />
                            {fetches && (
                                <Field
                                    label="Fetch new data"
                                    error={errors[`slots.${index}.refresh`]}
                                    className="w-full sm:w-56"
                                >
                                    {(props) => (
                                        <select
                                            {...props}
                                            name={`slots[${index}][refresh]`}
                                            defaultValue={refresh ?? ''}
                                            className={inputStyle}
                                        >
                                            <option value="">When the plugin says</option>
                                            {durations.map(({ label, value }) => (
                                                <option key={value} value={value}>
                                                    After {label}
                                                </option>
                                            ))}
                                        </select>
                                    )}
                                </Field>
                            )}
                            {webhook && <WebhookHelp {...webhook} />}
                            {settings.length === 0 && !webhook && !fetches && item.slots.length > 1 && (
                                <p className={muted}>This plugin has no settings.</p>
                            )}
                        </fieldset>
                    ))}
                    <FormButtons label="Save" processing={processing} onClose={onClose} />
                </>
            )}
        </Form>
    );
}

function LookForm({
    item: { look, ...item },
    url,
    bitDepths,
    onClose,
}: {
    item: Item;
    url: string;
    bitDepths: number[];
    onClose: () => void;
}) {
    const onOrOff = [
        { label: 'On', value: 'true' },
        { label: 'Off', value: 'false' },
    ];
    const fields = [
        {
            label: 'Shades',
            name: 'bit_depth',
            value: look.bit_depth,
            options: bitDepths.map((value) => ({ label: shades[value], value })),
        },
        { label: 'Size', name: 'text_scale', value: look.text_scale, options: textScales },
        {
            label: 'Dark mode',
            name: 'is_dark',
            value: look.is_dark === null ? null : String(look.is_dark),
            options: onOrOff,
        },
        {
            label: 'Status bar',
            name: 'shows_status_bar',
            value: look.shows_status_bar === null ? null : String(look.shows_status_bar),
            options: onOrOff,
        },
    ];

    return (
        <Form
            action={`${url}/look`}
            method="put"
            options={{ preserveScroll: true }}
            onSuccess={onClose}
            aria-label={`Display for ${titleOf({ look, ...item })}`}
            className="flex flex-col gap-5 border-t border-stone-900/10 pt-5 dark:border-white/10"
        >
            {({ errors, processing }) => (
                <>
                    <div className="flex flex-wrap gap-4">
                        {fields.map(({ label, name, value, options }) => (
                            <Field key={name} label={label} error={errors[name]} className="w-full sm:w-56">
                                {(props) => (
                                    <select {...props} name={name} defaultValue={value ?? ''} className={inputStyle}>
                                        <option value="">Same as the device</option>
                                        {options.map((option) => (
                                            <option key={option.value} value={option.value}>
                                                {option.label}
                                            </option>
                                        ))}
                                    </select>
                                )}
                            </Field>
                        ))}
                    </div>
                    <FormButtons label="Save" processing={processing} onClose={onClose} />
                </>
            )}
        </Form>
    );
}

const allDay = { from: '00:00', until: '00:00' };

function ScheduleForm({
    item,
    url,
    timezone,
    others,
    onClose,
}: {
    item: Item;
    url: string;
    timezone: string;
    others: Item[];
    onClose: () => void;
}) {
    const [schedule, setSchedule] = useState(item.schedule);
    const [errors, setErrors] = useState<Record<string, string>>({});
    const [duration, setDuration] = useState(item.duration);
    const [isImportant, setIsImportant] = useState(item.is_important);
    const [isSaving, setIsSaving] = useState(false);
    const change = (changes: Partial<Schedule>) => schedule && setSchedule({ ...schedule, ...changes });

    function save() {
        router.put(
            `${url}/schedule`,
            {
                duration,
                is_scheduled: schedule !== null,
                is_important: isImportant,
                days: schedule?.days ?? [],
                hours: schedule?.hours ?? [],
                first_date: schedule?.dates?.first || null,
                last_date: schedule?.dates?.last || null,
                every_year: schedule?.dates?.every_year ?? false,
            },
            {
                preserveScroll: true,
                preserveState: true,
                onStart: () => setIsSaving(true),
                onSuccess: onClose,
                onError: setErrors,
                onFinish: () => setIsSaving(false),
            },
        );
    }

    return (
        <form
            onSubmit={(event) => {
                event.preventDefault();
                save();
            }}
            noValidate
            aria-label={`Schedule for ${titleOf(item)}`}
            className="flex flex-col gap-5 border-t border-stone-900/10 pt-5 dark:border-white/10"
        >
            <Field
                label="Stays on screen for"
                hint="The device sleeps this long before it moves on."
                error={errors.duration}
                className="sm:w-72"
            >
                {(props) => (
                    <select
                        {...props}
                        value={duration ?? ''}
                        onChange={(event) => setDuration(Number(event.target.value) || null)}
                        className={inputStyle}
                    >
                        <option value="">The device&apos;s refresh rate</option>
                        {durations.map(({ label, value }) => (
                            <option key={value} value={value}>
                                {label}
                            </option>
                        ))}
                    </select>
                )}
            </Field>

            <label className="flex items-center gap-2.5 font-medium">
                <input
                    type="checkbox"
                    checked={schedule !== null}
                    onChange={(event) =>
                        setSchedule(
                            event.target.checked ? { days: [1, 2, 3, 4, 5, 6, 7], hours: [allDay], dates: null } : null,
                        )
                    }
                />
                Only show at some times
            </label>

            {schedule && (
                <>
                    <Field label="Copy from" className="sm:w-72">
                        {(props) => (
                            <select
                                {...props}
                                value=""
                                onChange={(event) => {
                                    const copied = others.find(({ id }) => String(id) === event.target.value)?.schedule;
                                    if (copied) setSchedule(copied);
                                    else change({ days: event.target.value.split('').map(Number) });
                                }}
                                className={inputStyle}
                            >
                                <option value="" disabled>
                                    Choose days or a screen
                                </option>
                                <option value="1234567">Every day</option>
                                <option value="12345">Weekdays</option>
                                <option value="67">Weekends</option>
                                {others.map((other) => (
                                    <option key={other.id} value={other.id}>
                                        {titleOf(other)}
                                    </option>
                                ))}
                            </select>
                        )}
                    </Field>

                    <fieldset className="flex flex-col gap-2">
                        <legend className="mb-2 font-medium">Days</legend>
                        <div className="flex flex-wrap gap-2">
                            {days.map((label, index) => {
                                const day = index + 1;
                                const isChosen = schedule.days.includes(day);

                                return (
                                    <label key={day} className={dayStyle}>
                                        <input
                                            type="checkbox"
                                            checked={isChosen}
                                            onChange={() =>
                                                change({
                                                    days: isChosen
                                                        ? schedule.days.filter((other) => other !== day)
                                                        : [...schedule.days, day],
                                                })
                                            }
                                            className="sr-only"
                                        />
                                        {label}
                                    </label>
                                );
                            })}
                        </div>
                        {errors.days && <ErrorText>{errors.days}</ErrorText>}
                    </fieldset>

                    <fieldset className="flex flex-col gap-3">
                        <legend className="mb-2 font-medium">Times</legend>
                        {schedule.hours.map((hours, index) => (
                            <div key={index} className="flex flex-wrap items-center gap-3">
                                {(['from', 'until'] as const).map((side) => (
                                    <label key={side} className="flex items-center gap-2">
                                        {side === 'from' ? 'From' : 'until'}
                                        <input
                                            type="time"
                                            value={hours[side].slice(0, 5)}
                                            onChange={(event) =>
                                                change({
                                                    hours: schedule.hours.map((other, position) =>
                                                        position === index
                                                            ? { ...other, [side]: event.target.value }
                                                            : other,
                                                    ),
                                                })
                                            }
                                            className={inputStyle}
                                        />
                                    </label>
                                ))}
                                {schedule.hours.length > 1 && (
                                    <TextButton
                                        onClick={() =>
                                            change({
                                                hours: schedule.hours.filter((_, position) => position !== index),
                                            })
                                        }
                                    >
                                        Remove
                                    </TextButton>
                                )}
                            </div>
                        ))}
                        {schedule.hours.length < 4 && (
                            <TextButton
                                className="self-start"
                                onClick={() =>
                                    change({ hours: [...schedule.hours, { from: '09:00', until: '17:00' }] })
                                }
                            >
                                And during…
                            </TextButton>
                        )}
                        <p className={muted}>
                            Times are in {timezone}. Two times that match mean the whole day, and an earlier end is the
                            next morning.
                        </p>
                        {Object.entries(errors)
                            .filter(([field]) => field.startsWith('hours'))
                            .map(([field, message]) => (
                                <ErrorText key={field}>{message}</ErrorText>
                            ))}
                    </fieldset>

                    <fieldset className="flex flex-col gap-3">
                        <legend className="mb-2 font-medium">Dates</legend>
                        <div className="flex flex-wrap items-center gap-3">
                            {(['first', 'last'] as const).map((side) => (
                                <label key={side} className="flex items-center gap-2">
                                    {side === 'first' ? 'From' : 'to'}
                                    <input
                                        type="date"
                                        value={schedule.dates?.[side] ?? ''}
                                        onChange={(event) => {
                                            const dates = {
                                                first: '',
                                                last: '',
                                                every_year: false,
                                                ...schedule.dates,
                                                [side]: event.target.value,
                                            };
                                            change({ dates: dates.first || dates.last ? dates : null });
                                        }}
                                        className={inputStyle}
                                    />
                                </label>
                            ))}
                            {schedule.dates && (
                                <label className="flex items-center gap-2">
                                    <input
                                        type="checkbox"
                                        checked={schedule.dates.every_year}
                                        onChange={(event) =>
                                            schedule.dates &&
                                            change({ dates: { ...schedule.dates, every_year: event.target.checked } })
                                        }
                                    />
                                    Every year
                                </label>
                            )}
                        </div>
                        {(errors.first_date || errors.last_date) && (
                            <ErrorText>{errors.first_date ?? errors.last_date}</ErrorText>
                        )}
                    </fieldset>

                    <label className="flex items-start gap-2.5">
                        <input
                            type="checkbox"
                            checked={isImportant}
                            onChange={(event) => setIsImportant(event.target.checked)}
                            className="mt-1"
                        />
                        <span>
                            <span className="font-medium">Important</span>
                            <span className={`block ${muted}`}>
                                During its times, only this and other important screens show.
                            </span>
                        </span>
                    </label>
                </>
            )}

            <FormButtons label="Save" processing={isSaving} onClose={onClose} />
        </form>
    );
}

function CopyPlaylist({ url, others }: { url: string; others: Props['other_devices'] }) {
    const [copied, setCopied] = useState<string | null>(null);

    return (
        <Form
            action={`${url}/playlist/copies`}
            method="post"
            options={{ preserveScroll: true, preserveState: true }}
            onSuccess={() => setCopied('Copied')}
            className="flex flex-wrap items-baseline gap-3"
        >
            {({ processing }) => (
                <>
                    <label className="flex items-baseline gap-2">
                        <span className={muted}>Copy these screens to</span>
                        <select
                            name="to"
                            onChange={() => setCopied(null)}
                            className="rounded-md bg-white px-2 py-1 ring-1 ring-stone-900/20 dark:bg-stone-900 dark:ring-white/20 dark:scheme-dark"
                        >
                            {others.map(({ id, name }) => (
                                <option key={id} value={id}>
                                    {name}
                                </option>
                            ))}
                        </select>
                    </label>
                    <TextButton type="submit" disabled={processing}>
                        Copy
                    </TextButton>
                    <span role="status">{copied}</span>
                </>
            )}
        </Form>
    );
}

function SavedPlaylists({ url, saved, hasItems }: { url: string; saved: SavedPlaylist[]; hasItems: boolean }) {
    const [restoring, setRestoring] = useState<number | null>(null);
    const showing = saved.find(({ is_showing }) => is_showing);
    const options = { preserveScroll: true, preserveState: true };

    return (
        <section aria-labelledby="saved" className="flex flex-col gap-4 text-sm">
            <div className="flex flex-col gap-1">
                <h2 id="saved" className="text-lg font-medium">
                    Saved playlists
                </h2>
                <p className={`max-w-prose ${muted}`}>
                    {showing
                        ? `This device is showing ${showing.name}. What you change above is saved to it when the device shows another one.`
                        : 'Save these screens to bring them back later, or to change between playlists at set times.'}
                </p>
            </div>
            {saved.length > 0 && (
                <ul className="flex flex-col divide-y divide-stone-900/10 dark:divide-white/10">
                    {saved.map(({ id, name, count, is_showing }) => (
                        <li key={id} className="flex flex-col gap-4 py-3">
                            <div className="flex flex-wrap items-baseline justify-between gap-x-4 gap-y-2">
                                <div className="flex min-w-0 flex-wrap items-baseline gap-x-3 gap-y-1">
                                    <span className="font-medium wrap-anywhere">{name}</span>
                                    <span className={muted}>{pluralize(count, 'screen')}</span>
                                    {is_showing && <Badge tone="good">Showing</Badge>}
                                </div>
                                <div className="flex gap-5">
                                    {is_showing ? (
                                        <TextButton
                                            onClick={() => router.post(`${url}/saved-playlists`, { name }, options)}
                                        >
                                            Save changes now
                                        </TextButton>
                                    ) : (
                                        <TextButton
                                            aria-expanded={restoring === id}
                                            onClick={() => setRestoring(restoring === id ? null : id)}
                                        >
                                            Show<span className="sr-only"> {name}</span>
                                        </TextButton>
                                    )}
                                    <TextButton
                                        onClick={() => {
                                            if (
                                                confirm(
                                                    `Delete ${name}? Screens that are in a playlist now stay there.`,
                                                )
                                            ) {
                                                router.delete(`/saved-playlists/${id}`, options);
                                            }
                                        }}
                                    >
                                        Delete<span className="sr-only"> {name}</span>
                                    </TextButton>
                                </div>
                            </div>
                            {restoring === id && (
                                <Form
                                    action={`${url}/playlist/restorations`}
                                    method="post"
                                    options={options}
                                    onSuccess={() => setRestoring(null)}
                                    aria-label={`Show ${name}`}
                                    className={`flex flex-col gap-4 ${panel}`}
                                >
                                    {({ errors, processing }) => (
                                        <>
                                            <input type="hidden" name="saved_playlist_id" value={id} />
                                            {showing || !hasItems ? (
                                                <p>
                                                    {name} replaces the screens above
                                                    {showing && `, which are saved to ${showing.name} first`}.
                                                </p>
                                            ) : (
                                                <Field
                                                    label="Save the screens above as"
                                                    hint={`${name} replaces them. Leave this empty to throw them away.`}
                                                    error={errors.save_as}
                                                    className="sm:w-80"
                                                >
                                                    {(props) => (
                                                        <input
                                                            {...props}
                                                            name="save_as"
                                                            defaultValue="Previous screens"
                                                            autoComplete="off"
                                                            className={inputStyle}
                                                        />
                                                    )}
                                                </Field>
                                            )}
                                            <FormButtons
                                                label={`Show ${name}`}
                                                processing={processing}
                                                onClose={() => setRestoring(null)}
                                            />
                                        </>
                                    )}
                                </Form>
                            )}
                        </li>
                    ))}
                </ul>
            )}
            {hasItems && (
                <Form action={`${url}/saved-playlists`} method="post" options={options} resetOnSuccess>
                    {({ errors, processing }) => (
                        <Field
                            label="Save these screens as"
                            hint="A name that’s already used replaces what was saved."
                            error={errors.name}
                        >
                            {(props) => (
                                <div className="flex flex-wrap gap-3">
                                    <input
                                        {...props}
                                        name="name"
                                        required
                                        placeholder="Weekend"
                                        autoComplete="off"
                                        className={`min-w-0 sm:w-72 ${inputStyle}`}
                                    />
                                    <Button disabled={processing}>Save</Button>
                                </div>
                            )}
                        </Field>
                    )}
                </Form>
            )}
        </section>
    );
}

function Switches({
    url,
    saved,
    switches,
    timezone,
}: {
    url: string;
    saved: SavedPlaylist[];
    switches: Props['switches'];
    timezone: string;
}) {
    const [isAdding, setIsAdding] = useState(false);
    const [hasDates, setHasDates] = useState(false);
    const options = { preserveScroll: true, preserveState: true };

    return (
        <section aria-labelledby="switches" className="flex flex-col gap-4 text-sm">
            <div className="flex items-baseline justify-between gap-4">
                <h2 id="switches" className="text-lg font-medium">
                    Change at set times
                </h2>
                <TextButton aria-expanded={isAdding} onClick={() => setIsAdding(!isAdding)}>
                    Add a time
                </TextButton>
            </div>
            <p className={`max-w-prose ${muted}`}>
                The device shows a saved playlist from each time until the next one, starting when it checks in. Weekly
                times wait while a playlist with dates is showing, then carry on.
            </p>
            {isAdding && (
                <Form
                    action={`${url}/playlist-switches`}
                    method="post"
                    options={options}
                    onSuccess={() => setIsAdding(false)}
                    aria-label="Add a time"
                    className={`flex flex-col gap-5 ${panel}`}
                >
                    {({ errors, processing }) => (
                        <>
                            <div className="flex flex-wrap gap-4">
                                <Field label="Show" error={errors.saved_playlist_id} className="w-full sm:w-56">
                                    {(props) => (
                                        <select {...props} name="saved_playlist_id" className={inputStyle}>
                                            {saved.map(({ id, name }) => (
                                                <option key={id} value={id}>
                                                    {name}
                                                </option>
                                            ))}
                                        </select>
                                    )}
                                </Field>
                                <Field label="From" hint={`In ${timezone}.`} error={errors.time}>
                                    {(props) => (
                                        <input
                                            {...props}
                                            name="time"
                                            type="time"
                                            required
                                            defaultValue="18:00"
                                            className={`self-start ${inputStyle}`}
                                        />
                                    )}
                                </Field>
                            </div>
                            <Field label="When">
                                {(props) => (
                                    <select
                                        {...props}
                                        name="has_dates"
                                        value={String(hasDates)}
                                        onChange={(event) => setHasDates(event.target.value === 'true')}
                                        className={`self-start ${inputStyle}`}
                                    >
                                        <option value="false">Every week</option>
                                        <option value="true">Between two dates</option>
                                    </select>
                                )}
                            </Field>
                            {hasDates ? (
                                <div className="flex flex-col gap-3">
                                    <div className="flex flex-wrap gap-4">
                                        <Field label="First day" error={errors.first_date}>
                                            {(props) => (
                                                <input
                                                    {...props}
                                                    name="first_date"
                                                    type="date"
                                                    required
                                                    className={`self-start ${inputStyle}`}
                                                />
                                            )}
                                        </Field>
                                        <Field
                                            label="Last day"
                                            hint="It ends at the same time of day."
                                            error={errors.last_date}
                                        >
                                            {(props) => (
                                                <input
                                                    {...props}
                                                    name="last_date"
                                                    type="date"
                                                    required
                                                    className={`self-start ${inputStyle}`}
                                                />
                                            )}
                                        </Field>
                                    </div>
                                    <label className="flex items-center gap-2 self-start">
                                        <input type="checkbox" name="every_year" value="true" defaultChecked />
                                        Every year
                                    </label>
                                </div>
                            ) : (
                                <fieldset className="flex flex-col gap-2">
                                    <legend className="mb-2 font-medium">Days</legend>
                                    <div className="flex flex-wrap gap-2">
                                        {days.map((label, index) => (
                                            <label key={label} className={dayStyle}>
                                                <input
                                                    type="checkbox"
                                                    name="days[]"
                                                    value={index + 1}
                                                    defaultChecked
                                                    className="sr-only"
                                                />
                                                {label}
                                            </label>
                                        ))}
                                    </div>
                                    {errors.days && <ErrorText>{errors.days}</ErrorText>}
                                </fieldset>
                            )}
                            <FormButtons label="Add" processing={processing} onClose={() => setIsAdding(false)} />
                        </>
                    )}
                </Form>
            )}
            {switches.length > 0 && (
                <ul className="flex flex-col divide-y divide-stone-900/10 dark:divide-white/10">
                    {switches.map(({ id, playlist, time, days: chosen, dates }) => (
                        <li key={id} className="flex flex-wrap items-baseline justify-between gap-x-4 gap-y-2 py-3">
                            <span className="min-w-0 wrap-anywhere">
                                <span className="font-medium">{playlist}</span>{' '}
                                <span className={muted}>
                                    from {time}, {dates ? describeDates(dates) : describeDays(chosen)}
                                </span>
                            </span>
                            <TextButton onClick={() => router.delete(`${url}/playlist-switches/${id}`, options)}>
                                Remove
                                <span className="sr-only">
                                    {' '}
                                    {playlist} from {time}
                                </span>
                            </TextButton>
                        </li>
                    ))}
                </ul>
            )}
        </section>
    );
}
