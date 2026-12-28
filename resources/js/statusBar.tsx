import { Link, router } from '@inertiajs/react';
import { useState } from 'react';
import { describePlugin, type PermissionRequest, PermissionPrompt } from '@/plugins';
import { muted, TextButton } from '@/ui';

interface Sides {
    left: string[];
    right: string[];
}

export interface StatusBarProps {
    url: string;
    status_bar: Sides;
    /** The plugins to choose from. */
    widgets: string[];
    permission_requests: Record<string, PermissionRequest>;
    /** Missing until the widgets have run. */
    bar_preview?: { image: string; problems: { plugin: string; message: string; is_skip: boolean }[] };
}

/** Choose what goes in a device's status bar. Each change saves straight away. */
export function StatusBar({ url, status_bar, widgets, permission_requests, bar_preview }: StatusBarProps) {
    // Shows the change while it saves, then whatever the server has...
    const [saving, setSaving] = useState<Sides | null>(null);
    const bar = saving ?? status_bar;
    const unused = widgets.filter((name) => !bar.left.includes(name) && !bar.right.includes(name));
    const problems = bar_preview?.problems.filter(({ plugin }) => !(plugin in permission_requests)) ?? [];

    function save(changes: Partial<Sides>) {
        const next = { ...bar, ...changes };
        setSaving(next);
        router.put(url, next, { preserveScroll: true, preserveState: true, onFinish: () => setSaving(null) });
    }

    return (
        <>
            <div className="min-h-7.5 max-w-full self-start">
                {bar_preview && (
                    <img
                        src={bar_preview.image}
                        alt="The status bar now"
                        className="max-w-full rounded-md ring-1 ring-stone-900/10 dark:ring-white/10"
                    />
                )}
            </div>
            {problems.length > 0 && (
                <ul className="flex flex-col gap-1 wrap-anywhere">
                    {problems.map(({ plugin, message, is_skip }) => (
                        <li key={plugin} className={is_skip ? muted : 'text-red-700 dark:text-red-400'}>
                            {describePlugin(plugin)}: {message}
                        </li>
                    ))}
                </ul>
            )}
            <div className="grid gap-6 sm:grid-cols-2">
                {(['left', 'right'] as const).map((side) => (
                    <Side
                        key={side}
                        side={side}
                        names={bar[side]}
                        unused={unused}
                        isSaving={saving !== null}
                        onChange={(names) => save({ [side]: names })}
                    />
                ))}
            </div>
            {Object.entries(permission_requests).map(([plugin, request]) => (
                <PermissionPrompt key={plugin} plugin={plugin} request={request} />
            ))}
            <p className={`max-w-prose ${muted}`}>
                The time is when the screen was sent, so it’s only as current as the last refresh. To make a widget of
                your own,{' '}
                <Link href="/custom-plugins/create" data={{ from: 'battery' }} className="underline underline-offset-4">
                    start from a copy of one
                </Link>
                .
            </p>
        </>
    );
}

function Side({
    side,
    names,
    unused,
    isSaving,
    onChange,
}: {
    side: 'left' | 'right';
    names: string[];
    unused: string[];
    isSaving: boolean;
    onChange: (names: string[]) => void;
}) {
    const title = side === 'left' ? 'On the left' : 'On the right';

    return (
        <section aria-label={title} className="flex flex-col gap-2">
            <h3 className="font-medium">{title}</h3>
            {names.length === 0 ? (
                <p className={muted}>Nothing yet.</p>
            ) : (
                <ol className="flex flex-col divide-y divide-stone-900/10 dark:divide-white/10">
                    {names.map((name, index) => (
                        <li key={name} className="flex flex-wrap items-baseline justify-between gap-x-4 gap-y-1 py-2">
                            <span className="min-w-0 wrap-anywhere">{describePlugin(name)}</span>
                            <span className="flex gap-4">
                                {index > 0 && (
                                    <TextButton
                                        disabled={isSaving}
                                        onClick={() =>
                                            onChange([
                                                ...names.slice(0, index - 1),
                                                name,
                                                names[index - 1],
                                                ...names.slice(index + 1),
                                            ])
                                        }
                                    >
                                        Move left<span className="sr-only">: {describePlugin(name)}</span>
                                    </TextButton>
                                )}
                                <TextButton
                                    disabled={isSaving}
                                    onClick={() => onChange(names.filter((other) => other !== name))}
                                >
                                    Remove<span className="sr-only"> {describePlugin(name)}</span>
                                </TextButton>
                            </span>
                        </li>
                    ))}
                </ol>
            )}
            {unused.length > 0 && names.length < 6 && (
                <select
                    aria-label={`Add a widget ${title.toLowerCase()}`}
                    value=""
                    disabled={isSaving}
                    onChange={(event) => onChange([...names, event.target.value])}
                    className="cursor-pointer self-start rounded-md bg-white px-2 py-1 ring-1 ring-stone-900/20 dark:bg-stone-900 dark:ring-white/20 dark:scheme-dark"
                >
                    <option value="" disabled>
                        Add a widget
                    </option>
                    {unused.map((name) => (
                        <option key={name} value={name}>
                            {describePlugin(name)}
                        </option>
                    ))}
                </select>
            )}
        </section>
    );
}
