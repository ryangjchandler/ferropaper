import { Link, router } from '@inertiajs/react';
import { ArrowLeft, ArrowRight, Plus, Settings2, X } from 'lucide-react';
import { useState } from 'react';
import {
    type CatalogueEntry,
    defaultsOf,
    describePlugin,
    PermissionPrompt,
    PluginPicker,
    SettingFields,
    type SettingValues,
} from '@/plugins';
import { type DraftPreview, PreviewPart, useDraftPreview } from '@/screens';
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
    Slideover,
    useUnsavedWarning,
} from '@/ui';

// An interface can't be sent as it is...
type Widget = {
    plugin: string;
    /** Missing when the plugin can't be read. */
    settings: SettingValues | null;
};

type SideName = 'left' | 'right';
type Sides = Record<SideName, Widget[]>;

interface Props extends Sides {
    device: { id: string; name: string };
    shows_status_bar: boolean;
    catalogue: CatalogueEntry[];
}

const maxWidgets = 6;

export default function StatusBar({ device, shows_status_bar, left, right, catalogue }: Props) {
    const [bar, setBar] = useState<Sides>({ left, right });
    const [errors, setErrors] = useState<Record<string, string>>({});
    const [isSaving, setIsSaving] = useState(false);
    /** Which widget is open, or which side is getting a new one. */
    const [editing, setEditing] = useState<{ side: SideName; index: number | null } | null>(null);

    const url = `/devices/${device.id}`;
    const isChanged = JSON.stringify(bar) !== JSON.stringify({ left, right });
    const used = new Set([...bar.left, ...bar.right].map(({ plugin }) => plugin));
    const blocked = catalogue.filter(({ name, permission_request }) => used.has(name) && permission_request);
    const { preview, status } = useDraftPreview(
        `${url}/status-bar/previews`,
        bar,
        blocked.map(({ name }) => name).join(),
    );

    useUnsavedWarning(isChanged && !isSaving, `${url}/status-bar`);

    function change(side: SideName, widgets: Widget[]) {
        setErrors({});
        setBar({ ...bar, [side]: widgets });
    }

    function save() {
        router.put(
            `${url}/status-bar`,
            { ...bar },
            {
                preserveScroll: true,
                preserveState: true,
                onStart: () => setIsSaving(true),
                onSuccess: ({ props }) => {
                    const { left, right } = props as unknown as Props;
                    setBar({ left, right });
                },
                onError: setErrors,
                onFinish: () => setIsSaving(false),
            },
        );
    }

    const open = editing && editing.index !== null ? bar[editing.side][editing.index] : null;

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
                    <BarPreview preview={preview} />
                    {status === 'failed' && (
                        <ErrorText>The preview couldn’t be drawn. It tries again after your next change.</ErrorText>
                    )}
                    <div className="grid gap-6 sm:grid-cols-2">
                        {(['left', 'right'] as const).map((side) => (
                            <Side
                                key={side}
                                side={side}
                                widgets={bar[side]}
                                problems={preview?.problems ?? []}
                                errors={{ ...errors, ...preview?.errors }}
                                catalogue={catalogue}
                                onChange={(widgets) => change(side, widgets)}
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

            {editing && editing.index === null && (
                <Slideover title="Add a widget" onClose={() => setEditing(null)}>
                    <PluginPicker
                        plugins={catalogue.filter(({ is_widget }) => is_widget)}
                        withPictures={false}
                        onChoose={(plugin) => {
                            const widgets = [
                                ...bar[editing.side],
                                { plugin: plugin.name, settings: defaultsOf(plugin) },
                            ];
                            change(editing.side, widgets);
                            setEditing({ side: editing.side, index: widgets.length - 1 });
                        }}
                    />
                </Slideover>
            )}
            {editing && editing.index !== null && open && (
                <WidgetEditor
                    side={editing.side}
                    widget={open}
                    plugin={catalogue.find(({ name }) => name === open.plugin)}
                    preview={preview}
                    errorFor={(name) => {
                        const field = `${editing.side}.${editing.index}.settings.${name}`;

                        return preview?.errors[field] ?? errors[field];
                    }}
                    onChange={(settings) =>
                        change(
                            editing.side,
                            bar[editing.side].map((other) => (other === open ? { ...open, settings } : other)),
                        )
                    }
                    onClose={() => setEditing(null)}
                />
            )}
        </DevicePage>
    );
}

function BarPreview({ preview }: { preview: DraftPreview | null }) {
    return (
        <div className="overflow-hidden rounded-md bg-white ring-1 ring-stone-900/15">
            {preview?.image ? (
                <img src={preview.image} alt="The status bar" className="w-full" />
            ) : (
                <div className="aspect-[800/30] w-full" />
            )}
        </div>
    );
}

function Side({
    side,
    widgets,
    problems,
    errors,
    catalogue,
    onChange,
    onOpen,
}: {
    side: SideName;
    widgets: Widget[];
    problems: DraftPreview['problems'];
    errors: Record<string, string>;
    catalogue: CatalogueEntry[];
    onChange: (widgets: Widget[]) => void;
    /** Without an index, to add one. */
    onOpen: (index: number | null) => void;
}) {
    function move(from: number, to: number) {
        const moved = [...widgets];
        [moved[from], moved[to]] = [moved[to], moved[from]];
        onChange(moved);
    }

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
                        const mistake = Object.keys(errors).find((field) => field.startsWith(`${side}.${index}.`));
                        const problem = mistake
                            ? { message: errors[mistake], is_skip: false }
                            : problems.find(({ plugin }) => plugin === widget.plugin);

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
                                    disabled={index === 0}
                                    onClick={() => move(index, index - 1)}
                                >
                                    <ArrowLeft />
                                </IconButton>
                                <IconButton
                                    label={`Move ${name} right`}
                                    disabled={index === widgets.length - 1}
                                    onClick={() => move(index, index + 1)}
                                >
                                    <ArrowRight />
                                </IconButton>
                                <IconButton
                                    label={`Remove ${name}`}
                                    onClick={() => onChange(widgets.filter((other) => other !== widget))}
                                >
                                    <X />
                                </IconButton>
                            </li>
                        );
                    })}
                </ol>
            )}
            {widgets.length < maxWidgets && (
                <Button type="button" look="secondary" className="self-start" onClick={() => onOpen(null)}>
                    <Plus />
                    Add a widget
                </Button>
            )}
        </section>
    );
}

function WidgetEditor({
    side,
    widget,
    plugin,
    preview,
    errorFor,
    onChange,
    onClose,
}: {
    side: SideName;
    widget: Widget;
    /** Missing when its file has gone. */
    plugin?: CatalogueEntry;
    preview: DraftPreview | null;
    errorFor: (name: string) => string | undefined;
    onChange: (settings: SettingValues) => void;
    onClose: () => void;
}) {
    return (
        <Slideover
            title={describePlugin(widget.plugin)}
            onClose={onClose}
            footer={
                <Button type="button" className="ml-auto" onClick={onClose}>
                    Done
                </Button>
            }
        >
            {preview?.image && (
                <PreviewPart
                    preview={{ ...preview, image: preview.image }}
                    area={[side === 'left' ? 0 : 50, 0, 50, 100]}
                />
            )}
            {plugin?.permission_request && (
                <PermissionPrompt plugin={plugin.name} request={plugin.permission_request} />
            )}
            {plugin && plugin.settings.length > 0 && widget.settings ? (
                <SettingFields
                    settings={plugin.settings}
                    values={widget.settings}
                    errorFor={errorFor}
                    onChange={onChange}
                />
            ) : (
                <p className={muted}>This widget has no settings.</p>
            )}
        </Slideover>
    );
}
