import { Head, Link, router } from '@inertiajs/react';
import { type ComponentProps, type ReactNode, useId, useState } from 'react';

export function Page({ title, children }: { title: string; children: ReactNode }) {
    return (
        <>
            <Head title={title} />

            <div className="min-h-screen bg-stone-100 px-6 py-10 text-stone-900 sm:py-16 dark:bg-stone-950 dark:text-stone-100">
                <main className="mx-auto flex max-w-5xl flex-col gap-10">
                    <header className="flex flex-wrap items-baseline justify-between gap-x-8 gap-y-3">
                        <Link href="/" className="font-serif text-4xl">
                            Ferropaper
                        </Link>
                        <Navigation
                            label="Main"
                            links={[
                                { label: 'Devices', href: '/' },
                                { label: 'Plugins', href: '/plugins' },
                            ]}
                        />
                    </header>
                    {children}
                </main>
            </div>
        </>
    );
}

export function DevicePage({
    title,
    device,
    children,
}: {
    title: string;
    device: { id: string; name: string };
    children: ReactNode;
}) {
    const url = `/devices/${device.id}`;

    return (
        <Page title={`${title}, ${device.name}`}>
            <div className="flex flex-wrap items-baseline justify-between gap-x-8 gap-y-3">
                <h1 className="text-xl font-medium">{device.name}</h1>
                <DeviceNavigation url={url} />
            </div>
            {children}
        </Page>
    );
}

export function DeviceNavigation({ url }: { url: string }) {
    return (
        <Navigation
            label="Device"
            links={[
                { label: 'Playlist', href: `${url}/playlist` },
                { label: 'Settings', href: `${url}/settings` },
                { label: 'Timeline', href: `${url}/timeline` },
                { label: 'Logs', href: `${url}/logs` },
            ]}
        />
    );
}

function Navigation({ label, links }: { label: string; links: { label: string; href: string }[] }) {
    const path = typeof window === 'undefined' ? '' : window.location.pathname;

    return (
        <nav aria-label={label}>
            <ul className="flex flex-wrap gap-x-5 gap-y-2 text-sm">
                {links.map(({ label, href }) => (
                    <li key={href}>
                        <Link
                            href={href}
                            aria-current={path === href ? 'page' : undefined}
                            className="underline-offset-4 hover:underline aria-[current=page]:underline"
                        >
                            {label}
                        </Link>
                    </li>
                ))}
            </ul>
        </nav>
    );
}

export const panel = 'rounded-xl bg-white p-5 shadow-sm ring-1 ring-stone-900/10 dark:bg-stone-900 dark:ring-white/10';
export const muted = 'text-stone-600 dark:text-stone-400';
export const inputStyle =
    'rounded-lg bg-white px-3 py-2 text-base ring-1 ring-stone-900/20 dark:bg-stone-950 dark:ring-white/20 dark:scheme-dark';

export function Button({ className = '', ...props }: ComponentProps<'button'>) {
    return (
        <button
            type="submit"
            className={`cursor-pointer rounded-lg bg-stone-900 px-4 py-2 text-sm font-medium text-white hover:bg-stone-700 disabled:cursor-default disabled:opacity-60 dark:bg-stone-100 dark:text-stone-900 dark:hover:bg-white ${className}`}
            {...props}
        />
    );
}

export function TextButton({ className = '', ...props }: ComponentProps<'button'>) {
    return (
        <button
            type="button"
            className={`cursor-pointer underline underline-offset-4 disabled:cursor-default disabled:opacity-40 ${className}`}
            {...props}
        />
    );
}

export function Field({
    label,
    error,
    hint,
    children,
    className = '',
}: {
    label: string;
    error?: string;
    hint?: ReactNode;
    children: (props: { id: string; 'aria-invalid': boolean; 'aria-describedby'?: string }) => ReactNode;
    className?: string;
}) {
    const id = useId();
    const describedBy = [error && `${id}-error`, hint && `${id}-hint`].filter(Boolean).join(' ') || undefined;

    return (
        <div className={`flex flex-col gap-1.5 ${className}`}>
            <label htmlFor={id} className="font-medium">
                {label}
            </label>
            {children({ id, 'aria-invalid': error !== undefined, 'aria-describedby': describedBy })}
            {hint && (
                <p id={`${id}-hint`} className={muted}>
                    {hint}
                </p>
            )}
            {error && <ErrorText id={`${id}-error`}>{error}</ErrorText>}
        </div>
    );
}

export function ErrorText({ id, children }: { id?: string; children: ReactNode }) {
    return (
        <p id={id} role="alert" className="text-red-700 dark:text-red-400">
            {children}
        </p>
    );
}

export function Badge({
    tone = 'plain',
    children,
}: {
    tone?: 'plain' | 'good' | 'warning' | 'bad';
    children: ReactNode;
}) {
    const colors = {
        plain: 'bg-stone-200 text-stone-800 dark:bg-stone-800 dark:text-stone-200',
        good: 'bg-emerald-100 text-emerald-900 dark:bg-emerald-900 dark:text-emerald-100',
        warning: 'bg-amber-100 text-amber-900 dark:bg-amber-900 dark:text-amber-100',
        bad: 'bg-red-100 text-red-900 dark:bg-red-900 dark:text-red-100',
    };

    return (
        <span className={`rounded-md px-1.5 py-0.5 text-xs font-medium whitespace-nowrap ${colors[tone]}`}>
            {children}
        </span>
    );
}

/** A menu that saves as soon as something is chosen. */
export function SettingMenu<Value extends string | number>({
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
            // An empty choice clears the setting...
            { [field]: choice === '' ? null : choice },
            { preserveScroll: true, preserveState: true, onFinish: () => setSaving(null) },
        );
    }

    return (
        <label className="flex flex-wrap items-baseline gap-x-2 gap-y-1.5">
            <span className={muted}>{label}</span>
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

/** A checkbox that saves as soon as it changes. */
export function SettingSwitch({
    label,
    hint,
    url,
    field,
    value,
}: {
    label: string;
    hint?: ReactNode;
    url: string;
    field: string;
    value: boolean;
}) {
    const [saving, setSaving] = useState<boolean | null>(null);

    function save(choice: boolean) {
        setSaving(choice);
        router.put(
            url,
            { [field]: choice },
            { preserveScroll: true, preserveState: true, onFinish: () => setSaving(null) },
        );
    }

    return (
        <label className="flex max-w-prose cursor-pointer items-start gap-2.5">
            <input
                type="checkbox"
                checked={saving ?? value}
                onChange={(event) => save(event.target.checked)}
                className="mt-1"
            />
            <span>
                <span className="font-medium">{label}</span>
                {hint && <span className={`block ${muted}`}>{hint}</span>}
            </span>
        </label>
    );
}

/** The grays a panel shows, by the bits for each pixel. */
export const shades: Record<number, string> = { 1: 'Black and white', 2: '4 grays', 4: '16 grays' };

export const textScales = [
    { label: 'Small', value: 'small' },
    { label: 'Regular', value: 'regular' },
    { label: 'Large', value: 'large' },
    { label: 'Extra large', value: 'extra_large' },
];

export const refreshRates = [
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

/** In whole units, rounded down. */
export function formatDuration(seconds: number): string {
    const minutes = Math.floor(seconds / 60);
    const hours = Math.floor(minutes / 60);
    const days = Math.floor(hours / 24);

    if (days > 0) return pluralize(days, 'day');
    if (hours > 0) return pluralize(hours, 'hour');
    if (minutes > 0) return pluralize(minutes, 'minute');

    return 'less than a minute';
}

export function pluralize(count: number, unit: string): string {
    return `${count} ${unit}${count === 1 ? '' : 's'}`;
}
