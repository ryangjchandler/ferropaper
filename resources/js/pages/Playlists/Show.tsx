import { Link, router, usePoll } from '@inertiajs/react';
import {
    ArrowLeft,
    ArrowRight,
    CalendarClock,
    Copy,
    Eye,
    EyeOff,
    ImageOff,
    Pencil,
    Plus,
    RefreshCw,
    Trash2,
} from 'lucide-react';
import { useState } from 'react';
import { describePlugin, type PermissionRequest, PermissionPrompt } from '@/plugins';
import { CopyPlaylist, type SavedPlaylist, SavedPlaylists, type Switch, Switches } from '@/savedPlaylists';
import { describeSchedule, type Schedule, ScheduleForm } from '@/schedules';
import type { Problem } from '@/screens';
import {
    Badge,
    buttonStyle,
    card,
    DevicePage,
    formatDuration,
    IconButton,
    inputStyle,
    Menu,
    menuItem,
    muted,
    SettingMenu,
    SettingSwitch,
    TextButton,
} from '@/ui';

interface Item {
    id: number;
    name: string | null;
    layout: string;
    /** The plugin in each part. */
    slots: string[];
    duration: number | null;
    schedule: Schedule | null;
    is_important: boolean;
    is_hidden: boolean;
    absence: 'hidden' | 'out_of_schedule' | 'important_active' | null;
    is_stale: boolean;
    problems: Problem[];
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
    permission_requests: Record<string, PermissionRequest>;
    upcoming: { time: string; item_id: number | null }[];
    next_switch: { time: string; playlist: string } | null;
    saved_playlists: SavedPlaylist[];
    switches: Switch[];
    gap: string | null;
    at: string | null;
    timezone: string;
}

export default function Show(props: Props) {
    const { device, items, permission_requests, timezone } = props;
    const url = `/devices/${device.id}`;
    const [scheduling, setScheduling] = useState<number | null>(null);
    const scheduled = items.find(({ id }) => id === scheduling);
    const newScreenUrl = `${url}/playlist-items/create`;

    usePoll(5_000);

    return (
        <DevicePage title="Screens" device={device}>
            {Object.entries(permission_requests).map(([plugin, request]) => (
                <PermissionPrompt key={plugin} plugin={plugin} request={request} />
            ))}

            <section aria-labelledby="screens" className="flex flex-col gap-4">
                <div className="flex flex-wrap items-center justify-between gap-x-6 gap-y-3">
                    <div className="flex flex-col gap-0.5">
                        <h2 id="screens" className="text-base font-medium">
                            Playlist
                        </h2>
                        <p className={muted}>The device moves on to the next one each time it checks in.</p>
                    </div>
                    <Link href={newScreenUrl} className={buttonStyle()}>
                        <Plus />
                        New screen
                    </Link>
                </div>

                {items.length === 0 ? (
                    <Link
                        href={newScreenUrl}
                        className={`flex flex-col items-center gap-2 rounded-xl border-2 border-dashed border-stone-300 px-6 py-16 hover:border-stone-400 dark:border-stone-700 dark:hover:border-stone-600 ${muted}`}
                    >
                        <Plus className="size-6" />
                        This playlist is empty. Add its first screen.
                    </Link>
                ) : (
                    <ol className="grid gap-5 sm:grid-cols-2 lg:grid-cols-3">
                        {items.map((item, index) => (
                            <PlaylistItem
                                key={item.id}
                                item={item}
                                index={index}
                                count={items.length}
                                url={`${url}/playlist-items/${item.id}`}
                                onSchedule={() => setScheduling(item.id)}
                            />
                        ))}
                    </ol>
                )}
            </section>

            <ComingUp {...props} />

            <section aria-labelledby="playback" className="flex flex-col gap-3">
                <h2 id="playback" className="text-base font-medium">
                    Moving on
                </h2>
                <div className={`divide-y divide-stone-900/10 dark:divide-white/10 ${card}`}>
                    <SettingSwitch
                        label="Keep showing the same screen"
                        hint="It stays up, with fresh data, until someone presses the device’s button."
                        url={`${url}/settings`}
                        field="repeats_screen"
                        value={props.repeats_screen}
                    />
                    <SettingMenu
                        label="Skip screens that haven’t changed"
                        url={`${url}/smart-skip`}
                        field="stale_after_days"
                        value={props.stale_after_days ?? ''}
                        options={[
                            { label: 'Never', value: '' },
                            ...[1, 2, 3, 4, 5, 6, 7].map((count) => ({
                                label: count === 1 ? 'For 1 day' : `For ${count} days`,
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

            {scheduled && (
                <ScheduleForm
                    item={{ ...scheduled, title: titleOf(scheduled) }}
                    url={`${url}/playlist-items/${scheduled.id}`}
                    timezone={timezone}
                    others={items
                        .filter(({ id, schedule }) => id !== scheduled.id && schedule)
                        .map((item) => ({ ...item, title: titleOf(item) }))}
                    onClose={() => setScheduling(null)}
                />
            )}
        </DevicePage>
    );
}

function titleOf({ name, slots }: Item): string {
    return name ?? slots.map(describePlugin).join(', ');
}

function ComingUp({ upcoming, items, next_switch, gap, at, timezone }: Props) {
    const visit = (value: string) =>
        router.get(window.location.pathname, value ? { at: value } : {}, {
            preserveScroll: true,
            preserveState: true,
            replace: true,
        });

    return (
        <section aria-labelledby="ahead" className="flex flex-col gap-3">
            <div className="flex flex-wrap items-center justify-between gap-x-6 gap-y-2">
                <h2 id="ahead" className="text-base font-medium">
                    Coming up
                </h2>
                <div className="flex flex-wrap items-center gap-3">
                    {at && <TextButton onClick={() => visit('')}>Back to now</TextButton>}
                    <label className="flex items-center gap-2">
                        <span className={muted}>See it at</span>
                        <input
                            type="datetime-local"
                            value={at ?? ''}
                            title={`In ${timezone}`}
                            onChange={(event) => visit(event.target.value)}
                            className={`min-w-0 ${inputStyle}`}
                        />
                    </label>
                </div>
            </div>
            {/* Focusable, so that a keyboard can scroll it... */}
            <ol tabIndex={0} aria-labelledby="ahead" className={`flex overflow-x-auto ${card}`}>
                {upcoming.map(({ time, item_id }, index) => {
                    const item = items.find(({ id }) => id === item_id);

                    return (
                        <li
                            key={index}
                            className="flex w-40 shrink-0 flex-col gap-0.5 border-r border-stone-900/10 px-4 py-3 last:border-r-0 dark:border-white/10"
                        >
                            <time className={muted}>{time}</time>
                            <span className="truncate font-medium">{item ? titleOf(item) : 'Caught up'}</span>
                        </li>
                    );
                })}
            </ol>
            {next_switch && (
                <p className={muted}>
                    {next_switch.playlist} takes over on {next_switch.time}.
                </p>
            )}
            {gap && (
                <p className={muted}>
                    Nothing is scheduled from {gap}, so the device will say you&apos;re caught up. To fill the gap, add
                    a screen without a schedule.
                </p>
            )}
        </section>
    );
}

function PlaylistItem({
    item,
    index,
    count,
    url,
    onSchedule,
}: {
    item: Item;
    index: number;
    count: number;
    url: string;
    onSchedule: () => void;
}) {
    const [isRefreshing, setIsRefreshing] = useState(false);
    const title = titleOf(item);
    const options = { preserveScroll: true, preserveState: true };
    const move = (position: number) => router.put(`${url}/position`, { position }, options);

    return (
        // Lets the menu reach past its card...
        <li className={`flex flex-col ${card} overflow-visible!`}>
            <Link
                href={`${url}/edit`}
                aria-label={`Edit ${title}`}
                className="group relative block overflow-hidden rounded-t-xl border-b border-stone-900/10 dark:border-white/10"
            >
                <Preview
                    url={`${url}/preview?v=${item.version}`}
                    title={title}
                    isFaded={item.absence !== null || item.is_stale}
                />
                <span className="absolute inset-0 flex items-center justify-center bg-stone-950/0 group-hover:bg-stone-950/10 group-focus-visible:bg-stone-950/10">
                    <span className="flex items-center gap-1.5 rounded-lg bg-stone-900 px-3 py-1.5 font-medium text-white opacity-0 shadow-md group-hover:opacity-100 group-focus-visible:opacity-100">
                        <Pencil className="size-3.5" />
                        Edit
                    </span>
                </span>
            </Link>
            <div className="flex grow flex-col gap-1.5 p-4 pt-3">
                <div className="flex items-start justify-between gap-2">
                    <h3 className="min-w-0 pt-1.5 font-medium wrap-anywhere">
                        <span className={`mr-2 ${muted}`}>{index + 1}</span>
                        {title}
                    </h3>
                    <div className="-mr-2 flex shrink-0">
                        <IconButton label={`Move ${title} earlier`} disabled={index === 0} onClick={() => move(index)}>
                            <ArrowLeft />
                        </IconButton>
                        <IconButton
                            label={`Move ${title} later`}
                            disabled={index === count - 1}
                            onClick={() => move(index + 2)}
                        >
                            <ArrowRight />
                        </IconButton>
                        <Menu label={`More for ${title}`}>
                            <Link href={`${url}/edit`} {...menuItem}>
                                <Pencil />
                                Edit
                            </Link>
                            <button type="button" onClick={onSchedule} {...menuItem}>
                                <CalendarClock />
                                Schedule
                            </button>
                            <button
                                type="button"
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
                                {...menuItem}
                            >
                                <RefreshCw />
                                Fetch new data
                            </button>
                            <button
                                type="button"
                                onClick={() => router.post(`${url}/copies`, {}, options)}
                                {...menuItem}
                            >
                                <Copy />
                                Duplicate
                            </button>
                            <button
                                type="button"
                                onClick={() => router.put(`${url}/visibility`, { is_hidden: !item.is_hidden }, options)}
                                {...menuItem}
                            >
                                {item.is_hidden ? <Eye /> : <EyeOff />}
                                {item.is_hidden ? 'Show' : 'Hide'}
                            </button>
                            <button
                                type="button"
                                onClick={() => {
                                    if (confirm(`Remove ${title} from this playlist?`)) router.delete(url, options);
                                }}
                                {...menuItem}
                            >
                                <Trash2 />
                                Remove
                            </button>
                        </Menu>
                    </div>
                </div>
                <div className="flex flex-wrap items-center gap-x-2.5 gap-y-1.5">
                    {isRefreshing ? <Badge>Fetching</Badge> : <Status item={item} />}
                    <span className={muted}>{describeTiming(item)}</span>
                </div>
                {item.problems.map(({ plugin, message, is_skip }, problem) => (
                    <p
                        key={problem}
                        className={`line-clamp-3 wrap-anywhere ${is_skip ? muted : 'text-red-700 dark:text-red-400'}`}
                    >
                        {item.slots.length > 1 && `${describePlugin(plugin)}: `}
                        {message}
                    </p>
                ))}
            </div>
        </li>
    );
}

function Preview({ url, title, isFaded }: { url: string; title: string; isFaded: boolean }) {
    // The image is missing while nothing in the item can be drawn...
    const [failed, setFailed] = useState<string | null>(null);

    return (
        <span
            className={`flex aspect-5/3 items-center justify-center bg-white text-stone-500 ${isFaded ? 'opacity-50' : ''}`}
        >
            {failed === url ? (
                <span className="flex flex-col items-center gap-2">
                    <ImageOff className="size-6" />
                    Nothing to preview
                </span>
            ) : (
                <img
                    src={url}
                    alt={`What ${title} shows now`}
                    loading="lazy"
                    onError={() => setFailed(url)}
                    className="h-full w-full object-contain"
                />
            )}
        </span>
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
