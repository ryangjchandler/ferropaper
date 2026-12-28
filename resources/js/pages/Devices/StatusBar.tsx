import { Link, router } from '@inertiajs/react';
import { ArrowLeft, ArrowRight, Settings2, X } from 'lucide-react';
import { useState } from 'react';
import { type CatalogueEntry, describePlugin } from '@/plugins';
import { type DraftPreview, useDraftPreview } from '@/screens';
import { type Bar, BarButtons, moveWidget, type SideName, sides, WidgetPanel, type WidgetPlace } from '@/statusBar';
import {
    Button,
    card,
    DevicePage,
    ErrorText,
    IconButton,
    linkStyle,
    muted,
    panel,
    SettingSwitch,
    useUnsavedWarning,
} from '@/ui';

interface Props {
    device: { id: string; name: string };
    shows_status_bar: boolean;
    bar: Bar;
    catalogue: CatalogueEntry[];
}

export default function StatusBar({ device, shows_status_bar, bar: saved, catalogue }: Props) {
    const [bar, setBar] = useState(saved);
    const [errors, setErrors] = useState<Record<string, string>>({});
    const [isSaving, setIsSaving] = useState(false);
    const [editing, setEditing] = useState<WidgetPlace | null>(null);

    const url = `/devices/${device.id}`;
    const isChanged = JSON.stringify(bar) !== JSON.stringify(saved);
    const used = new Set([...bar.left, ...bar.right].map(({ plugin }) => plugin));
    const blocked = catalogue.filter(({ name, permission_request }) => used.has(name) && permission_request);
    const { preview, status } = useDraftPreview(
        `${url}/status-bar/previews`,
        bar,
        blocked.map(({ name }) => name).join(),
    );

    useUnsavedWarning(isChanged && !isSaving, `${url}/status-bar`);

    function change(changed: Bar) {
        setErrors({});
        setBar(changed);
    }

    function save() {
        router.put(
            `${url}/status-bar`,
            { ...bar },
            {
                preserveScroll: true,
                preserveState: true,
                onStart: () => setIsSaving(true),
                onSuccess: ({ props }) => setBar((props as unknown as Props).bar),
                onError: setErrors,
                onFinish: () => setIsSaving(false),
            },
        );
    }

    return (
        <DevicePage title="Status bar" device={device}>
            <div className={card}>
                <SettingSwitch
                    label="Show a status bar"
                    hint="Above every screen, unless a screen says otherwise."
                    url={`${url}/settings`}
                    field="shows_status_bar"
                    value={shows_status_bar}
                />
            </div>

            <section aria-labelledby="widgets" className="flex flex-col gap-4">
                <div className="flex flex-wrap items-center justify-between gap-x-6 gap-y-3">
                    <h2 id="widgets" className="text-base font-medium">
                        Widgets
                    </h2>
                    <div className="flex items-center gap-4">
                        <span role="status" className={muted}>
                            {isSaving ? 'Saving' : isChanged ? 'Not saved yet' : 'Saved'}
                        </span>
                        <Button type="button" onClick={save} disabled={isSaving || !isChanged}>
                            Save
                        </Button>
                    </div>
                </div>
                {errors.left && <ErrorText>{errors.left}</ErrorText>}

                <div className={`flex flex-col gap-6 ${panel}`}>
                    <div className="relative rounded-md bg-white ring-1 ring-stone-900/15">
                        {preview?.image ? (
                            <>
                                <img src={preview.image} alt="The status bar" className="w-full rounded-md" />
                                <BarButtons bar={bar} preview={preview} onSelect={setEditing} />
                            </>
                        ) : (
                            <div className="aspect-[800/30] w-full" />
                        )}
                    </div>
                    {status === 'failed' && (
                        <ErrorText>The preview couldn’t be drawn. It tries again after your next change.</ErrorText>
                    )}
                    <div className="grid gap-6 sm:grid-cols-2">
                        {sides.map((side) => (
                            <Side
                                key={side}
                                side={side}
                                bar={bar}
                                problems={preview?.problems ?? {}}
                                errors={{ ...errors, ...preview?.errors }}
                                catalogue={catalogue}
                                onChange={change}
                                onOpen={(index) => setEditing({ side, index })}
                            />
                        ))}
                    </div>
                </div>
                <p className={`max-w-prose ${muted}`}>
                    While Last updated is here, plugins leave out their own times. To make a widget of your own,{' '}
                    <Link href="/custom-plugins/create" data={{ from: 'battery' }} className={linkStyle}>
                        start from a copy of one
                    </Link>
                    .
                </p>
            </section>

            {editing && (
                <WidgetPanel
                    place={editing}
                    bar={bar}
                    catalogue={catalogue}
                    preview={preview}
                    errors={{ ...errors, ...preview?.errors }}
                    onChange={change}
                    onSelect={setEditing}
                />
            )}
        </DevicePage>
    );
}

function Side({
    side,
    bar,
    problems,
    errors,
    catalogue,
    onChange,
    onOpen,
}: {
    side: SideName;
    bar: Bar;
    problems: DraftPreview['problems'];
    errors: Record<string, string>;
    catalogue: CatalogueEntry[];
    onChange: (bar: Bar) => void;
    onOpen: (index: number) => void;
}) {
    const widgets = bar[side];

    return (
        <section aria-labelledby={side} className="flex min-w-0 flex-col gap-3">
            <h3 id={side} className="font-medium">
                {side === 'left' ? 'On the left' : 'On the right'}
            </h3>
            {widgets.length > 0 && (
                <ol className="flex flex-col gap-2">
                    {widgets.map((widget, index) => {
                        const name = describePlugin(widget.plugin);
                        const isBlocked = catalogue.some(
                            (entry) => entry.name === widget.plugin && entry.permission_request,
                        );
                        const left = moveWidget(bar, side, index, -1);
                        const right = moveWidget(bar, side, index, 1);
                        const mistake = Object.keys(errors).find((field) => field.startsWith(`${side}.${index}.`));
                        const problem = mistake
                            ? { message: errors[mistake], is_skip: false }
                            : problems[`${side}.${index}`];

                        return (
                            <li
                                key={index}
                                className="flex items-center gap-1 rounded-lg py-1 pr-1.5 pl-1 ring-1 ring-stone-900/15 dark:ring-white/20"
                            >
                                <button
                                    type="button"
                                    onClick={() => onOpen(index)}
                                    className="flex min-w-0 grow cursor-pointer items-center gap-2.5 rounded-md px-2 py-1.5 text-left hover:bg-stone-100 dark:hover:bg-stone-800"
                                >
                                    <Settings2 className={`size-4 shrink-0 ${muted}`} />
                                    <span className="flex min-w-0 flex-col wrap-anywhere">
                                        <span className="font-medium">{name}</span>
                                        {isBlocked ? (
                                            <span className="text-amber-800 dark:text-amber-300">
                                                Needs your permission
                                            </span>
                                        ) : (
                                            problem && (
                                                <span
                                                    className={
                                                        problem.is_skip ? muted : 'text-red-700 dark:text-red-400'
                                                    }
                                                >
                                                    {problem.message}
                                                </span>
                                            )
                                        )}
                                    </span>
                                </button>
                                <IconButton
                                    label={`Move ${name} left`}
                                    disabled={!left}
                                    onClick={() => left && onChange(left.bar)}
                                >
                                    <ArrowLeft />
                                </IconButton>
                                <IconButton
                                    label={`Move ${name} right`}
                                    disabled={!right}
                                    onClick={() => right && onChange(right.bar)}
                                >
                                    <ArrowRight />
                                </IconButton>
                                <IconButton
                                    label={`Remove ${name}`}
                                    onClick={() =>
                                        onChange({ ...bar, [side]: widgets.filter((other) => other !== widget) })
                                    }
                                >
                                    <X />
                                </IconButton>
                            </li>
                        );
                    })}
                </ol>
            )}
            {widgets.length === 0 && <p className={muted}>No widgets yet</p>}
        </section>
    );
}
