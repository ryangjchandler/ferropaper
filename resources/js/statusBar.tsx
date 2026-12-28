import { Form, Link, router } from '@inertiajs/react';
import { type ComponentProps, useState } from 'react';
import { describePlugin, type PermissionRequest, PermissionPrompt, type Setting, SettingFields } from '@/plugins';
import { Button, muted, TextButton } from '@/ui';

interface Widget {
    plugin: string;
    /** Missing for one that's being added, or whose plugin can't be read. */
    settings: Setting[] | null;
}

type SideName = 'left' | 'right';
type Sides = Record<SideName, Widget[]>;

/** What to send for a widget that keeps its settings. */
function toInput({ plugin, settings }: Widget) {
    return { plugin, settings: settings && Object.fromEntries(settings.map(({ name, value }) => [name, value])) };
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
    const problems = bar_preview?.problems.filter(({ plugin }) => !(plugin in permission_requests)) ?? [];

    function save(changes: Partial<Sides>) {
        const next = { ...bar, ...changes };
        setSaving(next);
        router.put(
            url,
            { left: next.left.map(toInput), right: next.right.map(toInput) },
            { preserveScroll: true, preserveState: true, onFinish: () => setSaving(null) },
        );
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
                    {problems.map(({ plugin, message, is_skip }, index) => (
                        <li key={index} className={is_skip ? muted : 'text-red-700 dark:text-red-400'}>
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
                        url={url}
                        bar={bar}
                        choices={widgets}
                        isSaving={saving !== null}
                        onChange={(changed) => save({ [side]: changed })}
                    />
                ))}
            </div>
            {Object.entries(permission_requests).map(([plugin, request]) => (
                <PermissionPrompt key={plugin} plugin={plugin} request={request} />
            ))}
            <p className={`max-w-prose ${muted}`}>
                While Last updated is here, plugins leave out their own times. To make a widget of your own,{' '}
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
    url,
    bar,
    choices,
    isSaving,
    onChange,
}: {
    side: SideName;
    url: string;
    bar: Sides;
    choices: string[];
    isSaving: boolean;
    onChange: (widgets: Widget[]) => void;
}) {
    const [editing, setEditing] = useState<number | null>(null);
    const title = side === 'left' ? 'On the left' : 'On the right';
    const widgets = bar[side];

    function change(changed: Widget[]) {
        // The one being edited might not be in the same place...
        setEditing(null);
        onChange(changed);
    }

    return (
        <section aria-label={title} className="flex min-w-0 flex-col gap-2">
            <h3 className="font-medium">{title}</h3>
            {widgets.length === 0 ? (
                <p className={muted}>Nothing yet.</p>
            ) : (
                <ol className="flex flex-col divide-y divide-stone-900/10 dark:divide-white/10">
                    {widgets.map((widget, index) => {
                        const name = describePlugin(widget.plugin);
                        const isEditing = editing === index;

                        return (
                            <li key={index} className="flex flex-col gap-4 py-2">
                                <div className="flex flex-wrap items-baseline justify-between gap-x-4 gap-y-1">
                                    <span className="min-w-0 wrap-anywhere">{name}</span>
                                    <span className="flex gap-4">
                                        {!!widget.settings?.length && (
                                            <TextButton
                                                aria-expanded={isEditing}
                                                disabled={isSaving}
                                                onClick={() => setEditing(isEditing ? null : index)}
                                            >
                                                Settings<span className="sr-only"> for {name}</span>
                                            </TextButton>
                                        )}
                                        {index > 0 && (
                                            <TextButton
                                                disabled={isSaving}
                                                onClick={() =>
                                                    change([
                                                        ...widgets.slice(0, index - 1),
                                                        widget,
                                                        widgets[index - 1],
                                                        ...widgets.slice(index + 1),
                                                    ])
                                                }
                                            >
                                                Move left<span className="sr-only">: {name}</span>
                                            </TextButton>
                                        )}
                                        <TextButton
                                            disabled={isSaving}
                                            onClick={() => change(widgets.filter((other) => other !== widget))}
                                        >
                                            Remove<span className="sr-only"> {name}</span>
                                        </TextButton>
                                    </span>
                                </div>
                                {isEditing && widget.settings && (
                                    <SettingsForm
                                        name={name}
                                        settings={widget.settings}
                                        path={`${side}.${index}`}
                                        url={url}
                                        withSettings={(settings) => ({
                                            left: bar.left.map(toInput),
                                            right: bar.right.map(toInput),
                                            [side]: widgets.map((other) =>
                                                other === widget ? { plugin: widget.plugin, settings } : toInput(other),
                                            ),
                                        })}
                                        onClose={() => setEditing(null)}
                                    />
                                )}
                            </li>
                        );
                    })}
                </ol>
            )}
            {widgets.length < 6 && (
                <select
                    aria-label={`Add a widget ${title.toLowerCase()}`}
                    value=""
                    disabled={isSaving}
                    onChange={(event) => change([...widgets, { plugin: event.target.value, settings: null }])}
                    className="cursor-pointer self-start rounded-md bg-white px-2 py-1 ring-1 ring-stone-900/20 dark:bg-stone-900 dark:ring-white/20 dark:scheme-dark"
                >
                    <option value="" disabled>
                        Add a widget
                    </option>
                    {choices.map((name) => (
                        <option key={name} value={name}>
                            {describePlugin(name)}
                        </option>
                    ))}
                </select>
            )}
        </section>
    );
}

type FormValues = ReturnType<NonNullable<ComponentProps<typeof Form>['transform']>>;

function SettingsForm({
    name,
    settings,
    path,
    url,
    withSettings,
    onClose,
}: {
    name: string;
    settings: Setting[];
    /** Where the widget is, as errors say it. */
    path: string;
    url: string;
    /** The whole status bar, with these as the widget's settings. */
    withSettings: (settings: FormValues[string]) => FormValues;
    onClose: () => void;
}) {
    return (
        <Form
            action={url}
            method="put"
            transform={(data) => withSettings(data.settings ?? {})}
            options={{ preserveScroll: true }}
            onSuccess={onClose}
            noValidate
            aria-label={`Settings for ${name}`}
            className="flex flex-col gap-4 pb-2"
        >
            {({ errors, processing }) => (
                <>
                    <SettingFields
                        settings={settings}
                        prefix="settings"
                        errorFor={(setting) => errors[`${path}.settings.${setting}`]}
                    />
                    <div className="flex flex-wrap items-center gap-x-5 gap-y-3">
                        <Button disabled={processing}>Save</Button>
                        <TextButton onClick={onClose}>Cancel</TextButton>
                    </div>
                </>
            )}
        </Form>
    );
}
