import { router } from '@inertiajs/react';
import { useId, useState } from 'react';
import { Button, durations, ErrorText, Field, inputStyle, muted, Select, Slideover, Switch, TextButton } from '@/ui';

export interface Schedule {
    days: number[];
    hours: { from: string; until: string }[];
    dates: { first: string; last: string; every_year: boolean } | null;
}

interface ScheduledItem {
    id: number;
    title: string;
    duration: number | null;
    schedule: Schedule | null;
    is_important: boolean;
}

export const days = ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun'];
export const dayStyle =
    'cursor-pointer rounded-lg px-3 py-1.5 ring-1 ring-stone-900/20 has-checked:bg-stone-900 has-checked:text-white has-focus-visible:outline-2 has-focus-visible:outline-offset-2 dark:ring-white/20 dark:has-checked:bg-stone-100 dark:has-checked:text-stone-900';

export function describeDays(chosen: number[]): string {
    const sorted = [...chosen].sort((a, b) => a - b);
    const named: Record<string, string> = { '1234567': 'every day', '12345': 'weekdays', '67': 'weekends' };

    return named[sorted.join('')] ?? sorted.map((day) => days[day - 1]).join(', ');
}

export function describeSchedule({ days: chosen, hours, dates }: Schedule): string {
    const times = hours
        .filter(({ from, until }) => from !== until)
        .map(({ from, until }) => `${from.slice(0, 5)} to ${until.slice(0, 5)}`)
        .join(' and ');

    return [describeDays(chosen), times, dates && describeDates(dates)].filter(Boolean).join(', ');
}

export function describeDates({ first, last, every_year }: NonNullable<Schedule['dates']>): string {
    const format = (date: string) =>
        new Date(`${date}T12:00:00Z`).toLocaleDateString('en-GB', {
            day: 'numeric',
            month: 'short',
            year: every_year ? undefined : 'numeric',
        });

    return `${format(first)} to ${format(last)}${every_year ? ' every year' : ''}`;
}

const allDay = { from: '00:00', until: '00:00' };

/** When a screen can show, and for how long. */
export function ScheduleForm({
    item,
    url,
    timezone,
    others,
    onClose,
}: {
    item: ScheduledItem;
    url: string;
    timezone: string;
    /** The other screens that have a schedule, to copy. */
    others: ScheduledItem[];
    onClose: () => void;
}) {
    const id = useId();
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
        <Slideover
            title={`Schedule ${item.title}`}
            onClose={onClose}
            footer={
                <Button form={id} disabled={isSaving} className="ml-auto">
                    Save
                </Button>
            }
        >
            <form
                id={id}
                onSubmit={(event) => {
                    event.preventDefault();
                    save();
                }}
                noValidate
                className="flex flex-col gap-6"
            >
                <Field
                    label="Stays on screen for"
                    hint="The device sleeps this long before it moves on."
                    error={errors.duration}
                >
                    {(props) => (
                        <Select
                            {...props}
                            value={duration ?? ''}
                            onChange={(event) => setDuration(Number(event.target.value) || null)}
                        >
                            <option value="">The device&apos;s refresh rate</option>
                            {durations.map(({ label, value }) => (
                                <option key={value} value={value}>
                                    {label}
                                </option>
                            ))}
                        </Select>
                    )}
                </Field>

                <label className="flex cursor-pointer items-center justify-between gap-6 font-medium">
                    Only show at some times
                    <Switch
                        checked={schedule !== null}
                        onChange={(event) =>
                            setSchedule(
                                event.target.checked
                                    ? { days: [1, 2, 3, 4, 5, 6, 7], hours: [allDay], dates: null }
                                    : null,
                            )
                        }
                    />
                </label>

                {schedule && (
                    <>
                        <Field label="Copy from">
                            {(props) => (
                                <Select
                                    {...props}
                                    value=""
                                    onChange={(event) => {
                                        const copied = others.find(
                                            ({ id }) => String(id) === event.target.value,
                                        )?.schedule;
                                        if (copied) setSchedule(copied);
                                        else change({ days: event.target.value.split('').map(Number) });
                                    }}
                                >
                                    <option value="" disabled>
                                        Choose days or a screen
                                    </option>
                                    <option value="1234567">Every day</option>
                                    <option value="12345">Weekdays</option>
                                    <option value="67">Weekends</option>
                                    {others.map((other) => (
                                        <option key={other.id} value={other.id}>
                                            {other.title}
                                        </option>
                                    ))}
                                </Select>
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
                                                className={`min-w-0 ${inputStyle}`}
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
                                Times are in {timezone}. Two times that match mean the whole day, and an earlier end is
                                the next morning.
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
                                                change({
                                                    dates: { ...schedule.dates, every_year: event.target.checked },
                                                })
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

                        <label className="flex cursor-pointer items-center justify-between gap-6">
                            <span>
                                <span className="font-medium">Important</span>
                                <span className={`block ${muted}`}>
                                    During its times, only this and other important screens show.
                                </span>
                            </span>
                            <Switch checked={isImportant} onChange={(event) => setIsImportant(event.target.checked)} />
                        </label>
                    </>
                )}
            </form>
        </Slideover>
    );
}
