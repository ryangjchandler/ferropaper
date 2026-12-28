import { Form, router } from '@inertiajs/react';
import { Plus } from 'lucide-react';
import { useId, useState } from 'react';
import { days, dayStyle, describeDates, describeDays, type Schedule } from '@/schedules';
import {
    Badge,
    Button,
    card,
    ErrorText,
    Field,
    inputStyle,
    muted,
    pluralize,
    row,
    Select,
    Slideover,
    TextButton,
} from '@/ui';

export interface SavedPlaylist {
    id: number;
    name: string;
    count: number;
    /** Whether the device is showing it. */
    is_showing: boolean;
}

/** A time when a device changes to a saved playlist. */
export interface Switch {
    id: number;
    playlist: string;
    time: string;
    days: number[];
    dates: Schedule['dates'];
}

const options = { preserveScroll: true, preserveState: true };
const list = `divide-y divide-stone-900/10 dark:divide-white/10 ${card}`;

export function CopyPlaylist({ url, others }: { url: string; others: { id: string; name: string }[] }) {
    const [copied, setCopied] = useState<string | null>(null);
    const id = useId();

    return (
        <Form
            action={`${url}/playlist/copies`}
            method="post"
            options={options}
            onSuccess={() => setCopied('Copied')}
            className={row}
        >
            {({ processing }) => (
                <>
                    <label htmlFor={id} className="font-medium">
                        Copy these screens to another device
                    </label>
                    <div className="flex w-full items-center gap-2 sm:w-auto">
                        <Select id={id} name="to" onChange={() => setCopied(null)} className="grow sm:w-56">
                            {others.map(({ id, name }) => (
                                <option key={id} value={id}>
                                    {name}
                                </option>
                            ))}
                        </Select>
                        <Button look="secondary" disabled={processing}>
                            {copied ?? 'Copy'}
                        </Button>
                    </div>
                </>
            )}
        </Form>
    );
}

export function SavedPlaylists({ url, saved, hasItems }: { url: string; saved: SavedPlaylist[]; hasItems: boolean }) {
    const [isSaving, setIsSaving] = useState(false);
    const [restoring, setRestoring] = useState<SavedPlaylist | null>(null);
    const showing = saved.find(({ is_showing }) => is_showing);

    return (
        <section aria-labelledby="saved" className="flex flex-col gap-3">
            <div className="flex flex-wrap items-center justify-between gap-x-6 gap-y-3">
                <div className="flex flex-col gap-0.5">
                    <h2 id="saved" className="text-base font-medium">
                        Saved playlists
                    </h2>
                    <p className={`max-w-prose ${muted}`}>
                        {showing
                            ? `This device is showing ${showing.name}. What you change is saved to it when the device shows another one.`
                            : 'Save these screens to bring them back later, or to change between playlists at set times.'}
                    </p>
                </div>
                {hasItems && (
                    <Button type="button" look="secondary" onClick={() => setIsSaving(true)}>
                        Save these screens
                    </Button>
                )}
            </div>
            {saved.length > 0 && (
                <ul className={list}>
                    {saved.map((playlist) => (
                        <li key={playlist.id} className={row}>
                            <div className="flex min-w-0 flex-wrap items-center gap-x-3 gap-y-1">
                                <span className="font-medium wrap-anywhere">{playlist.name}</span>
                                <span className={muted}>{pluralize(playlist.count, 'screen')}</span>
                                {playlist.is_showing && <Badge tone="good">Showing</Badge>}
                            </div>
                            <div className="flex items-center gap-5">
                                {playlist.is_showing ? (
                                    <TextButton
                                        onClick={() =>
                                            router.post(`${url}/saved-playlists`, { name: playlist.name }, options)
                                        }
                                    >
                                        Save changes now
                                    </TextButton>
                                ) : (
                                    <TextButton onClick={() => setRestoring(playlist)}>
                                        Show<span className="sr-only"> {playlist.name}</span>
                                    </TextButton>
                                )}
                                <TextButton
                                    onClick={() => {
                                        if (
                                            confirm(
                                                `Delete ${playlist.name}? Screens that are in a playlist now stay there.`,
                                            )
                                        ) {
                                            router.delete(`/saved-playlists/${playlist.id}`, options);
                                        }
                                    }}
                                >
                                    Delete<span className="sr-only"> {playlist.name}</span>
                                </TextButton>
                            </div>
                        </li>
                    ))}
                </ul>
            )}

            {isSaving && (
                <Slideover title="Save these screens" onClose={() => setIsSaving(false)}>
                    <Form
                        action={`${url}/saved-playlists`}
                        method="post"
                        options={options}
                        onSuccess={() => setIsSaving(false)}
                        className="flex flex-col gap-6"
                    >
                        {({ errors, processing }) => (
                            <>
                                <Field
                                    label="Name"
                                    hint="A name that’s already used replaces what was saved."
                                    error={errors.name}
                                >
                                    {(props) => (
                                        <input
                                            {...props}
                                            name="name"
                                            required
                                            placeholder="Weekend"
                                            autoComplete="off"
                                            className={inputStyle}
                                        />
                                    )}
                                </Field>
                                <Button disabled={processing} className="self-start">
                                    Save
                                </Button>
                            </>
                        )}
                    </Form>
                </Slideover>
            )}

            {restoring && (
                <Slideover title={`Show ${restoring.name}`} onClose={() => setRestoring(null)}>
                    <Form
                        action={`${url}/playlist/restorations`}
                        method="post"
                        options={options}
                        onSuccess={() => setRestoring(null)}
                        className="flex flex-col gap-6"
                    >
                        {({ errors, processing }) => (
                            <>
                                <input type="hidden" name="saved_playlist_id" value={restoring.id} />
                                {showing || !hasItems ? (
                                    <p>
                                        {restoring.name} replaces the screens in this playlist
                                        {showing && `, which are saved to ${showing.name} first`}.
                                    </p>
                                ) : (
                                    <Field
                                        label="Save the current screens as"
                                        hint={`${restoring.name} replaces them. Leave this empty to throw them away.`}
                                        error={errors.save_as}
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
                                <Button disabled={processing} className="self-start">
                                    Show {restoring.name}
                                </Button>
                            </>
                        )}
                    </Form>
                </Slideover>
            )}
        </section>
    );
}

export function Switches({
    url,
    saved,
    switches,
    timezone,
}: {
    url: string;
    saved: SavedPlaylist[];
    switches: Switch[];
    timezone: string;
}) {
    const [isAdding, setIsAdding] = useState(false);

    return (
        <section aria-labelledby="switches" className="flex flex-col gap-3">
            <div className="flex flex-wrap items-center justify-between gap-x-6 gap-y-3">
                <div className="flex flex-col gap-0.5">
                    <h2 id="switches" className="text-base font-medium">
                        Change at set times
                    </h2>
                    <p className={`max-w-prose ${muted}`}>
                        The device shows a saved playlist from each time until the next one, starting when it checks in.
                        Weekly times wait while a playlist with dates is showing, then carry on.
                    </p>
                </div>
                <Button type="button" look="secondary" onClick={() => setIsAdding(true)}>
                    <Plus />
                    Add a time
                </Button>
            </div>
            {switches.length > 0 && (
                <ul className={list}>
                    {switches.map(({ id, playlist, time, days: chosen, dates }) => (
                        <li key={id} className={row}>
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
            {isAdding && <AddSwitch url={url} saved={saved} timezone={timezone} onClose={() => setIsAdding(false)} />}
        </section>
    );
}

function AddSwitch({
    url,
    saved,
    timezone,
    onClose,
}: {
    url: string;
    saved: SavedPlaylist[];
    timezone: string;
    onClose: () => void;
}) {
    const [hasDates, setHasDates] = useState(false);

    return (
        <Slideover title="Add a time" onClose={onClose}>
            <Form
                action={`${url}/playlist-switches`}
                method="post"
                options={options}
                onSuccess={onClose}
                className="flex flex-col gap-6"
            >
                {({ errors, processing }) => (
                    <>
                        <Field label="Show" error={errors.saved_playlist_id}>
                            {(props) => (
                                <Select {...props} name="saved_playlist_id">
                                    {saved.map(({ id, name }) => (
                                        <option key={id} value={id}>
                                            {name}
                                        </option>
                                    ))}
                                </Select>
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
                        <Field label="When">
                            {(props) => (
                                <Select
                                    {...props}
                                    name="has_dates"
                                    value={String(hasDates)}
                                    onChange={(event) => setHasDates(event.target.value === 'true')}
                                >
                                    <option value="false">Every week</option>
                                    <option value="true">Between two dates</option>
                                </Select>
                            )}
                        </Field>
                        {hasDates ? (
                            <>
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
                                <label className="flex cursor-pointer items-center gap-2 self-start">
                                    <input
                                        type="checkbox"
                                        name="every_year"
                                        value="true"
                                        defaultChecked
                                        className="size-4 accent-stone-900 dark:accent-stone-300"
                                    />
                                    Every year
                                </label>
                            </>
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
                        <Button disabled={processing} className="self-start">
                            Add
                        </Button>
                    </>
                )}
            </Form>
        </Slideover>
    );
}
