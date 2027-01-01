import { Head, Link, router, usePage } from '@inertiajs/react';
import { ChevronDown, ChevronRight, Ellipsis, LogOut, Settings, UserRound, X } from 'lucide-react';
import { type ComponentProps, type ReactNode, useEffect, useId, useLayoutEffect, useRef, useState } from 'react';

export function Logo({ className }: { className: string }) {
    return (
        <svg viewBox="0 0 32 32" fill="currentColor" aria-hidden="true" className={className}>
            <path
                fillRule="evenodd"
                d="M8.00 2.14L19.50 2.14L19.50 9.80L28.42 9.80L32.00 16.00L24.00 29.86L8.00 29.86L0.00 16.00ZM11.00 16.00a5 5 0 1 0 10 0a5 5 0 1 0 -10 0ZM21.50 2.14L21.50 7.80L27.27 7.80Z"
            />
        </svg>
    );
}

export function Page({ title, children }: { title: string; children: ReactNode }) {
    const path = usePath();
    const links = [
        { label: 'Devices', href: '/', isCurrent: path === '/' || path.startsWith('/devices') },
        {
            label: 'Plugins',
            href: '/plugins',
            isCurrent: path !== '/' && !path.startsWith('/devices') && path !== '/account',
        },
    ];

    return (
        <>
            <Head title={title} />

            <div className="min-h-screen bg-stone-100 text-sm text-stone-900 dark:bg-stone-950 dark:text-stone-100">
                <header className="border-b border-stone-900/10 bg-white dark:border-white/10 dark:bg-stone-900">
                    <div className="mx-auto flex h-14 max-w-6xl items-center gap-6 px-4 sm:px-6">
                        <Link href="/" className="flex items-center gap-2 font-serif text-2xl">
                            <Logo className="size-5" />
                            Ferropaper
                        </Link>
                        <nav aria-label="Main">
                            <ul className="flex gap-1">
                                {links.map(({ label, href, isCurrent }) => (
                                    <li key={href}>
                                        <Link
                                            href={href}
                                            aria-current={isCurrent ? 'true' : undefined}
                                            className="block rounded-lg px-3 py-1.5 font-medium text-stone-600 hover:bg-stone-100 hover:text-stone-900 aria-[current=true]:bg-stone-100 aria-[current=true]:text-stone-900 dark:text-stone-400 dark:hover:bg-stone-800 dark:hover:text-stone-100 dark:aria-[current=true]:bg-stone-800 dark:aria-[current=true]:text-stone-100"
                                        >
                                            {label}
                                        </Link>
                                    </li>
                                ))}
                            </ul>
                        </nav>
                        <div className="ml-auto">
                            <Menu label="Account" icon={<UserRound />}>
                                <Link href="/account" {...menuItem}>
                                    <Settings />
                                    Account
                                </Link>
                                <button type="button" onClick={() => router.post('/logout')} {...menuItem}>
                                    <LogOut />
                                    Sign out
                                </button>
                            </Menu>
                        </div>
                    </div>
                </header>
                <main className="mx-auto flex max-w-6xl flex-col gap-8 px-4 py-8 sm:px-6 sm:py-10">{children}</main>
            </div>
        </>
    );
}

/** For pages that come before someone is signed in, which have only a form. */
export function SignedOutPage({ title, hint, children }: { title: string; hint: ReactNode; children: ReactNode }) {
    return (
        <main className="flex min-h-screen flex-col items-center justify-center gap-8 bg-stone-100 px-4 py-10 text-sm text-stone-900 dark:bg-stone-950 dark:text-stone-100">
            <Head title={title} />

            <h1 className="flex items-center gap-2.5 font-serif text-3xl">
                <Logo className="size-7" />
                Ferropaper
            </h1>
            {children}
            <p className={`max-w-sm text-center text-balance ${muted}`}>{hint}</p>
        </main>
    );
}

/** The path of the page being shown, without its query. */
function usePath(): string {
    return usePage().url.split('?')[0];
}

/** What a page is about, with what someone can do there. */
export function PageHeader({ title, hint, children }: { title: string; hint?: ReactNode; children?: ReactNode }) {
    return (
        <div className="flex flex-wrap items-center justify-between gap-x-6 gap-y-4">
            <div className="flex min-w-0 flex-col gap-1">
                <h1 className="font-serif text-3xl wrap-anywhere">{title}</h1>
                {hint && <p className={`max-w-prose ${muted}`}>{hint}</p>}
            </div>
            {children && <div className="flex flex-wrap items-center gap-2">{children}</div>}
        </div>
    );
}

export function BackLink({ href, children }: { href: string; children: ReactNode }) {
    return (
        <Link href={href} className={`flex items-center gap-1 self-start hover:underline ${muted}`}>
            <ChevronRight className="size-4 rotate-180" />
            {children}
        </Link>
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
    const path = usePath();
    const links = [
        { label: 'Screens', page: 'playlist' },
        { label: 'Status bar', page: 'status-bar' },
        { label: 'Settings', page: 'settings' },
        { label: 'Timeline', page: 'timeline' },
        { label: 'Logs', page: 'logs' },
    ].map(({ label, page }) => ({ label, href: `/devices/${device.id}/${page}` }));

    return (
        <Page title={`${title}, ${device.name}`}>
            <div className="flex flex-col gap-4">
                <h1 className="font-serif text-3xl wrap-anywhere">{device.name}</h1>
                <nav aria-label="Device" className="border-b border-stone-900/10 dark:border-white/10">
                    <ul className="-mb-px flex gap-5 overflow-x-auto">
                        {links.map(({ label, href }) => (
                            <li key={href} className="shrink-0">
                                <Link
                                    href={href}
                                    aria-current={path === href ? 'page' : undefined}
                                    className="block border-b-2 border-transparent py-2.5 font-medium text-stone-600 -outline-offset-2 hover:text-stone-900 aria-[current=page]:border-current aria-[current=page]:text-stone-900 dark:text-stone-400 dark:hover:text-stone-100 dark:aria-[current=page]:text-stone-100"
                                >
                                    {label}
                                </Link>
                            </li>
                        ))}
                    </ul>
                </nav>
            </div>
            {children}
        </Page>
    );
}

const surface = 'rounded-xl bg-white shadow-xs ring-1 ring-stone-900/10 dark:bg-stone-900 dark:ring-white/10';
export const panel = `p-5 ${surface}`;
export const card = `overflow-clip ${surface}`;
export const muted = 'text-stone-600 dark:text-stone-400';
export const linkStyle = 'cursor-pointer underline underline-offset-4';
// A phone zooms in on smaller text when someone starts typing...
export const inputStyle =
    'rounded-lg bg-white px-3 py-2 text-base ring-1 ring-stone-900/20 aria-invalid:ring-red-600 sm:text-sm dark:bg-stone-950 dark:ring-white/20 dark:scheme-dark';

const buttonStyles = {
    primary: 'bg-stone-900 text-white hover:bg-stone-700 dark:bg-stone-100 dark:text-stone-900 dark:hover:bg-white',
    secondary:
        'bg-white ring-1 ring-stone-900/15 hover:bg-stone-50 dark:bg-stone-900 dark:ring-white/20 dark:hover:bg-stone-800',
    danger: 'bg-white text-red-700 ring-1 ring-red-700/30 hover:bg-red-50 dark:bg-stone-900 dark:text-red-400 dark:ring-red-400/40 dark:hover:bg-red-950',
};

/** For anything that looks like a button, such as a link. */
export function buttonStyle(look: keyof typeof buttonStyles = 'primary'): string {
    return `inline-flex cursor-pointer items-center justify-center gap-2 rounded-lg px-3.5 py-2 text-sm font-medium whitespace-nowrap disabled:cursor-default disabled:opacity-50 [&_svg]:size-4 [&_svg]:shrink-0 ${buttonStyles[look]}`;
}

export function Button({
    look,
    className = '',
    ...props
}: ComponentProps<'button'> & { look?: keyof typeof buttonStyles }) {
    return <button type="submit" className={`${buttonStyle(look)} ${className}`} {...props} />;
}

export function TextButton({ className = '', ...props }: ComponentProps<'button'>) {
    return (
        <button
            type="button"
            className={`${linkStyle} disabled:cursor-default disabled:opacity-40 ${className}`}
            {...props}
        />
    );
}

export function IconButton({
    label,
    className = '',
    ...props
}: Omit<ComponentProps<'button'>, 'aria-label'> & { label: string }) {
    return (
        <button
            type="button"
            aria-label={label}
            title={label}
            className={`flex size-8 shrink-0 cursor-pointer items-center justify-center rounded-lg text-stone-600 hover:bg-stone-900/5 hover:text-stone-900 disabled:cursor-default disabled:opacity-30 dark:text-stone-400 dark:hover:bg-white/10 dark:hover:text-stone-100 [&_svg]:size-4 ${className}`}
            {...props}
        />
    );
}

/** Actions behind a button, which has three dots unless there's a better icon. */
export function Menu({
    label,
    icon = <Ellipsis />,
    children,
}: {
    label: string;
    icon?: ReactNode;
    children: ReactNode;
}) {
    const [isOpen, setIsOpen] = useState(false);
    const [side, setSide] = useState('right-0');
    const container = useRef<HTMLDivElement>(null);
    const items = () => [...(container.current?.querySelectorAll<HTMLElement>('[role=menuitem]') ?? [])];

    useEffect(() => {
        if (!isOpen) return;

        container.current?.querySelector<HTMLElement>('[role=menuitem]')?.focus();
        const close = (event: PointerEvent) => {
            if (!container.current?.contains(event.target as Node)) setIsOpen(false);
        };
        document.addEventListener('pointerdown', close);

        return () => document.removeEventListener('pointerdown', close);
    }, [isOpen]);

    function move(event: React.KeyboardEvent) {
        const choices = items();
        const index = choices.indexOf(document.activeElement as HTMLElement);
        const steps: Record<string, number> = { ArrowDown: index + 1, ArrowUp: index - 1, Home: 0, End: -1 };

        if (event.key in steps) {
            event.preventDefault();
            choices.at(steps[event.key] % choices.length)?.focus();
        } else if (event.key === 'Escape' || event.key === 'Tab') {
            setIsOpen(false);
            container.current?.querySelector('button')?.focus();
        }
    }

    return (
        <div ref={container} className="relative">
            <IconButton
                label={label}
                aria-haspopup="menu"
                aria-expanded={isOpen}
                onClick={({ currentTarget }) => {
                    // Opens to the right when there's no room on the left...
                    setSide(currentTarget.getBoundingClientRect().right < 220 ? 'left-0' : 'right-0');
                    setIsOpen(!isOpen);
                }}
            >
                {icon}
            </IconButton>
            {isOpen && (
                <div
                    role="menu"
                    aria-label={label}
                    tabIndex={-1}
                    onClick={() => setIsOpen(false)}
                    onKeyDown={move}
                    className={`absolute top-full ${side} z-20 mt-1 flex w-52 flex-col rounded-xl bg-white p-1 shadow-lg ring-1 ring-stone-900/10 dark:bg-stone-800 dark:ring-white/15`}
                >
                    {children}
                </div>
            )}
        </div>
    );
}

/** For each thing in a menu, whether it's a button or a link. */
export const menuItem = {
    role: 'menuitem',
    tabIndex: -1,
    className:
        'flex w-full cursor-pointer items-center gap-2.5 rounded-lg px-2.5 py-2 text-left hover:bg-stone-100 focus:bg-stone-100 focus:outline-none disabled:cursor-default disabled:opacity-40 dark:hover:bg-stone-700 dark:focus:bg-stone-700 [&_svg]:size-4 [&_svg]:shrink-0 [&_svg]:opacity-70',
};

/** A panel that slides in from the side, over the page. */
export function Slideover({
    title,
    onClose,
    footer,
    children,
}: {
    title: string;
    onClose: () => void;
    footer?: ReactNode;
    children: ReactNode;
}) {
    const dialog = useRef<HTMLDialogElement>(null);
    const id = useId();

    // Closing it before it goes gives the focus back to what opened it...
    useLayoutEffect(() => {
        const element = dialog.current;
        element?.showModal();

        return () => element?.close();
    }, []);

    return (
        <dialog
            ref={dialog}
            aria-labelledby={id}
            onCancel={(event) => {
                event.preventDefault();
                onClose();
            }}
            onClick={(event) => {
                if (event.target === event.currentTarget) onClose();
            }}
            className="fixed inset-y-0 right-0 left-auto m-0 h-dvh max-h-none w-full max-w-md translate-x-0 bg-white text-sm text-stone-900 shadow-2xl transition-transform duration-200 ease-out backdrop:bg-stone-950/15 motion-reduce:transition-none dark:bg-stone-900 dark:text-stone-100 starting:translate-x-full"
        >
            <div className="flex h-full flex-col">
                <div className="flex items-center justify-between gap-4 border-b border-stone-900/10 py-3 pr-3 pl-5 dark:border-white/10">
                    <h2 id={id} className="min-w-0 text-base font-medium wrap-anywhere">
                        {title}
                    </h2>
                    <IconButton label="Close" onClick={onClose}>
                        <X />
                    </IconButton>
                </div>
                <div className="flex min-h-0 grow flex-col gap-6 overflow-y-auto p-5">{children}</div>
                {footer && (
                    <div className="flex items-center justify-between gap-3 border-t border-stone-900/10 px-5 py-3 dark:border-white/10">
                        {footer}
                    </div>
                )}
            </div>
        </dialog>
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

export function Select({ className = '', ...props }: ComponentProps<'select'>) {
    return (
        <span className={`relative flex min-w-0 ${className}`}>
            <select
                className={`w-full min-w-0 cursor-pointer appearance-none truncate disabled:cursor-default disabled:opacity-60 ${inputStyle} pr-9`}
                {...props}
            />
            <ChevronDown className={`pointer-events-none absolute top-1/2 right-3 size-4 -translate-y-1/2 ${muted}`} />
        </span>
    );
}

export function Switch({ className = '', ...props }: Omit<ComponentProps<'input'>, 'type'>) {
    return (
        <input
            type="checkbox"
            role="switch"
            className={`relative h-6 w-10 shrink-0 cursor-pointer appearance-none rounded-full bg-stone-300 transition-colors before:absolute before:top-0.5 before:left-0.5 before:size-5 before:rounded-full before:bg-white before:shadow-sm before:transition-transform checked:bg-stone-900 checked:before:translate-x-4 dark:bg-stone-700 dark:checked:bg-emerald-600 ${className}`}
            {...props}
        />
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

/** A titled group of rows. */
export function Rows({ title, hint, children }: { title: string; hint?: ReactNode; children: ReactNode }) {
    const id = useId();

    return (
        <section aria-labelledby={id} className="grid gap-x-10 gap-y-3 lg:grid-cols-[16rem_minmax(0,1fr)]">
            <div className="flex flex-col gap-1">
                <h2 id={id} className="text-base font-medium">
                    {title}
                </h2>
                {hint && <p className={`max-w-prose ${muted}`}>{hint}</p>}
            </div>
            <div className={`divide-y divide-stone-900/10 dark:divide-white/10 ${card}`}>{children}</div>
        </section>
    );
}

export const row = 'flex flex-wrap items-center justify-between gap-x-6 gap-y-3 px-5 py-4';

/** A menu that saves as soon as something is chosen. */
export function SettingMenu<Value extends string | number>({
    label,
    hint,
    url,
    field,
    value,
    options,
}: {
    label: string;
    hint?: ReactNode;
    url: string;
    field: string;
    value: Value;
    options: { label: string; value: Value }[];
}) {
    // Shows the choice while it saves, then whatever the server has...
    const [saving, setSaving] = useState<Value | null>(null);
    const id = useId();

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
        <div className={row}>
            <div className="flex max-w-prose min-w-0 flex-1 basis-64 flex-col gap-0.5">
                <label htmlFor={id} className="font-medium">
                    {label}
                </label>
                {hint && (
                    <p id={`${id}-hint`} className={muted}>
                        {hint}
                    </p>
                )}
            </div>
            <Select
                id={id}
                aria-describedby={hint ? `${id}-hint` : undefined}
                value={saving ?? value}
                onChange={(event) => save(options[event.target.selectedIndex].value)}
                className="w-full sm:w-56"
            >
                {options.map((option) => (
                    <option key={option.value} value={option.value}>
                        {option.label}
                    </option>
                ))}
            </Select>
        </div>
    );
}

/** A switch that saves as soon as it changes. */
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
    const id = useId();

    function save(choice: boolean) {
        setSaving(choice);
        router.put(
            url,
            { [field]: choice },
            { preserveScroll: true, preserveState: true, onFinish: () => setSaving(null) },
        );
    }

    return (
        <div className="flex items-center justify-between gap-6 px-5 py-4">
            <div className="flex max-w-prose min-w-0 flex-col gap-0.5">
                <label htmlFor={id} className="cursor-pointer font-medium">
                    {label}
                </label>
                {hint && (
                    <p id={`${id}-hint`} className={muted}>
                        {hint}
                    </p>
                )}
            </div>
            <Switch
                id={id}
                aria-describedby={hint ? `${id}-hint` : undefined}
                checked={saving ?? value}
                onChange={(event) => save(event.target.checked)}
            />
        </div>
    );
}

/** Ask before leaving the page at `path` with changes that aren't saved. */
export function useUnsavedWarning(isChanged: boolean, path: string) {
    useEffect(() => {
        if (!isChanged) return;

        const warn = (event: BeforeUnloadEvent) => event.preventDefault();
        window.addEventListener('beforeunload', warn);
        const stop = router.on('before', ({ detail: { visit } }) => {
            const isLeaving = visit.method === 'get' && !visit.prefetch && visit.url.pathname !== path;

            return !isLeaving || confirm('Leave without saving your changes?');
        });

        return () => {
            window.removeEventListener('beforeunload', warn);
            stop();
        };
    }, [isChanged, path]);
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

/** How long a screen can stay up, or a plugin can keep its data. */
export const durations = refreshRates.filter(({ value }) => value >= 300);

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
