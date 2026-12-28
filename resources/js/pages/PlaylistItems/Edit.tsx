import { router } from '@inertiajs/react';
import { LoaderCircle, Pencil, Plus } from 'lucide-react';
import { useState } from 'react';
import {
    type CatalogueEntry,
    defaultsOf,
    describePlugin,
    PermissionPrompt,
    PluginPicker,
    SettingFields,
    type SettingValues,
    WebhookHelp,
} from '@/plugins';
import {
    DeviceFrame,
    type DraftPreview,
    LayoutIcon,
    layouts,
    placeParts,
    PreviewPart,
    type Problem,
    useDraftPreview,
} from '@/screens';
import { type Bar, BarButtons, sides, WidgetPanel, type WidgetPlace } from '@/statusBar';
import {
    BackLink,
    Button,
    durations,
    ErrorText,
    Field,
    inputStyle,
    muted,
    Page,
    panel,
    Select,
    shades,
    Slideover,
    Switch,
    textScales,
    useUnsavedWarning,
} from '@/ui';

interface Slot {
    /** Missing until someone chooses one. */
    plugin: string | null;
    /** What its webhook is known by, once it's saved. */
    key: string | null;
    webhook_url: string | null;
    refresh: number | null;
    /** Missing when the plugin can't be read. */
    settings: SettingValues | null;
}

/** What to do differently from the device. */
interface Look {
    bit_depth: number | null;
    text_scale: string | null;
    is_dark: boolean | null;
    shows_status_bar: boolean | null;
}

interface Draft {
    name: string | null;
    layout: string;
    slots: Slot[];
    look: Look;
}

interface Props {
    device: { id: string; name: string };
    /** The size of its screens. */
    screen: { width: number; height: number };
    /** Missing for a new screen. */
    item: (Draft & { id: number }) | null;
    catalogue: CatalogueEntry[];
    /** The bits for each pixel that the device can show. */
    bit_depths: number[];
    /** Whether its screens have a status bar, unless they say otherwise. */
    shows_status_bar: boolean;
    bar: Bar;
}

const emptySlot: Slot = { plugin: null, key: null, webhook_url: null, refresh: null, settings: null };

function startFrom(item: Props['item']): Draft {
    return {
        name: item?.name ?? '',
        layout: item?.layout ?? 'full',
        // Always four, so that a part comes back when its layout does...
        slots: [0, 1, 2, 3].map((index) => item?.slots[index] ?? emptySlot),
        look: item?.look ?? { bit_depth: null, text_scale: null, is_dark: null, shows_status_bar: null },
    };
}

/** What to send, with only the parts that the layout has. */
function toInput({ name, layout, slots, look }: Draft) {
    return {
        name,
        layout,
        slots: slots
            .slice(0, layouts[layout].parts.length)
            .map(({ plugin, key, refresh, settings }) => ({ plugin, key, refresh, settings })),
        look: { ...look },
    };
}

export default function Edit({ device, screen, item, catalogue, bit_depths, shows_status_bar, bar: savedBar }: Props) {
    const [draft, setDraft] = useState(() => startFrom(item));
    const [bar, setBar] = useState(savedBar);
    const [errors, setErrors] = useState<Record<string, string>>({});
    const [isSaving, setIsSaving] = useState(false);
    const [editing, setEditing] = useState<number | null>(null);
    const [editingWidget, setEditingWidget] = useState<WidgetPlace | null>(null);

    const deviceUrl = `/devices/${device.id}`;
    const isBarChanged = JSON.stringify(bar) !== JSON.stringify(savedBar);
    const input = { ...toInput(draft), ...(isBarChanged && { status_bar: bar }) };
    const showsBar = draft.look.shows_status_bar ?? shows_status_bar;
    const shownWidgets = showsBar
        ? sides.flatMap((side) => bar[side].map(({ plugin }, index) => ({ side, index, plugin })))
        : [];
    const slots = input.slots.map((_, index) => draft.slots[index]);
    const isChanged = JSON.stringify(input) !== JSON.stringify(toInput(startFrom(item)));
    const { name: _, ...drawn } = input;
    const blocked = [...slots, ...shownWidgets].filter(({ plugin }) => find(plugin)?.permission_request);
    const generalError = errors.slots ?? errors.left ?? errors['look.bit_depth'];
    const { preview, status } = useDraftPreview(
        `${deviceUrl}/screen-previews`,
        drawn,
        blocked.map(({ plugin }) => plugin).join(),
    );
    const areas = placeParts(draft.layout, preview);
    const path = item ? `${deviceUrl}/playlist-items/${item.id}/edit` : `${deviceUrl}/playlist-items/create`;
    const defaultName = slots
        .map(({ plugin }) => plugin && describePlugin(plugin))
        .filter(Boolean)
        .join(', ');
    const allErrors = { ...errors, ...preview?.errors };
    const barHint = `Every screen on ${device.name} shares this status bar, so changes show on all of them.`;
    const used = [
        ...slots.map(({ plugin }, index) => ({
            place: `slots.${index}`,
            plugin,
            onSelect: () => setEditing(index),
        })),
        ...shownWidgets.map(({ side, index, plugin }) => ({
            place: `${side}.${index}`,
            plugin,
            onSelect: () => setEditingWidget({ side, index }),
        })),
    ];
    // What to fix, by the place it's in...
    const notices = used.flatMap(({ place, plugin, onSelect }) => {
        if (plugin === null) return [];
        const mistakes = Object.keys(allErrors)
            .filter((field) => field.startsWith(`${place}.`))
            .map((field) => {
                const setting = find(plugin)?.settings.find(({ name }) => field.endsWith(`.${name}`));

                return { message: `${setting?.label ?? 'Settings'}: ${allErrors[field]}`, is_skip: false };
            });
        const problem = preview?.problems[place];

        // The last drawing can be from before it moved...
        return [...mistakes, ...(problem?.plugin === plugin ? [problem] : [])].map(({ message, is_skip }) => ({
            plugin,
            message,
            is_skip,
            onSelect,
        }));
    });

    useUnsavedWarning(isChanged && !isSaving, path);

    function find(plugin: string | null) {
        return catalogue.find(({ name }) => name === plugin);
    }

    function change(changes: Partial<Draft>) {
        setErrors({});
        setDraft((current) => ({ ...current, ...changes }));
    }

    function changeSlot(index: number, changes: Partial<Slot>) {
        change({ slots: draft.slots.map((slot, other) => (other === index ? { ...slot, ...changes } : slot)) });
    }

    function swap(from: number, to: number) {
        const swapped = [...draft.slots];
        [swapped[from], swapped[to]] = [swapped[to], swapped[from]];
        change({ slots: swapped });
        setEditing(to);
    }

    function save() {
        const options = {
            preserveScroll: true,
            preserveState: true,
            onStart: () => setIsSaving(true),
            onError: setErrors,
            onFinish: () => setIsSaving(false),
        };

        if (item) {
            router.put(`${deviceUrl}/playlist-items/${item.id}`, input, {
                ...options,
                // New parts have their webhook's address now...
                onSuccess: ({ props }) => {
                    const { item, bar } = props as unknown as Props;
                    setDraft(startFrom(item));
                    setBar(bar);
                },
            });
        } else {
            router.post(`${deviceUrl}/playlist-items`, input, options);
        }
    }

    return (
        <Page title={item ? `Edit ${draft.name || defaultName}` : 'New screen'}>
            <div className="flex flex-col gap-3">
                <BackLink href={`${deviceUrl}/playlist`}>{device.name}</BackLink>
                <div className="flex flex-wrap items-center justify-between gap-x-6 gap-y-3">
                    <h1 className="font-serif text-3xl">{item ? 'Edit screen' : 'New screen'}</h1>
                    <div className="flex items-center gap-4">
                        <span role="status" className={muted}>
                            {isSaving ? 'Saving' : isChanged ? 'Not saved yet' : item && 'Saved'}
                        </span>
                        <Button
                            type="button"
                            onClick={save}
                            disabled={isSaving || !isChanged || slots.some(({ plugin }) => plugin === null)}
                        >
                            {item ? 'Save' : 'Add to playlist'}
                        </Button>
                    </div>
                </div>
                {generalError && <ErrorText>{generalError}</ErrorText>}
            </div>

            <div className="flex flex-wrap items-end justify-between gap-x-8 gap-y-5">
                <fieldset className="flex w-full flex-col gap-2 sm:w-auto">
                    <legend className="float-left font-medium">Layout</legend>
                    <div className="grid grid-cols-4 gap-2 sm:flex">
                        {Object.entries(layouts).map(([value, { label }]) => (
                            <label
                                key={value}
                                title={label}
                                className="cursor-pointer rounded-lg bg-white p-2 text-stone-500 ring-1 ring-stone-900/15 hover:text-stone-900 has-checked:text-stone-900 has-checked:ring-2 has-checked:ring-stone-900 has-focus-visible:outline-2 has-focus-visible:outline-offset-2 dark:bg-stone-900 dark:text-stone-400 dark:ring-white/20 dark:hover:text-stone-100 dark:has-checked:bg-stone-800 dark:has-checked:text-stone-100 dark:has-checked:ring-stone-100"
                            >
                                <input
                                    type="radio"
                                    name="layout"
                                    value={value}
                                    checked={draft.layout === value}
                                    onChange={() => change({ layout: value })}
                                    className="sr-only"
                                />
                                <span className="sr-only">{label}</span>
                                <LayoutIcon layout={value} className="w-full sm:w-12" />
                            </label>
                        ))}
                    </div>
                </fieldset>
                <label className="flex cursor-pointer items-center gap-3 font-medium">
                    Status bar
                    <Switch
                        checked={showsBar}
                        onChange={({ target: { checked } }) =>
                            // Goes back to following the device when they agree...
                            change({
                                look: {
                                    ...draft.look,
                                    shows_status_bar: checked === shows_status_bar ? null : checked,
                                },
                            })
                        }
                    />
                </label>
            </div>

            <section aria-label="Preview" className="flex min-w-0 flex-col gap-4">
                <DeviceFrame width={screen.width} height={screen.height}>
                    {preview?.image && (
                        <img
                            src={preview.image}
                            alt="What the device would show"
                            className="absolute inset-0 h-full w-full"
                        />
                    )}
                    {showsBar && preview && preview.bar_height > 0 && (
                        <BarButtons bar={bar} preview={preview} onSelect={setEditingWidget} />
                    )}
                    {slots.map(({ plugin }, index) => (
                        <PartButton
                            key={index}
                            plugin={plugin}
                            area={areas[index]}
                            isBare={!preview?.image || `slots.${index}` in preview.problems}
                            onClick={() => setEditing(index)}
                        />
                    ))}
                    {status === 'drawing' && (
                        <span className="absolute right-2 bottom-2 rounded-full bg-white p-1.5 shadow-md ring-1 ring-stone-900/10">
                            <LoaderCircle className="size-4 animate-spin motion-reduce:animate-none" />
                            <span className="sr-only">Drawing</span>
                        </span>
                    )}
                </DeviceFrame>
                {showsBar && <p className={`text-center ${muted}`}>{barHint}</p>}
                {status === 'failed' && (
                    <ErrorText>The preview couldn’t be drawn. It tries again after your next change.</ErrorText>
                )}
                <Notices notices={notices} />
            </section>

            <div className={`grid gap-5 sm:grid-cols-2 lg:grid-cols-4 ${panel}`}>
                <Field label="Name" hint="Only you see this, in the playlist." error={errors.name}>
                    {(props) => (
                        <input
                            {...props}
                            value={draft.name ?? ''}
                            placeholder={defaultName}
                            maxLength={60}
                            autoComplete="off"
                            onChange={(event) => change({ name: event.target.value })}
                            className={inputStyle}
                        />
                    )}
                </Field>
                <LookFields
                    look={draft.look}
                    bitDepths={bit_depths}
                    onChange={(changes) => change({ look: { ...draft.look, ...changes } })}
                />
            </div>

            {editingWidget && (
                <WidgetPanel
                    place={editingWidget}
                    bar={bar}
                    catalogue={catalogue}
                    preview={preview}
                    errors={allErrors}
                    hint={barHint}
                    onChange={(changed) => {
                        setErrors({});
                        setBar(changed);
                    }}
                    onSelect={setEditingWidget}
                />
            )}
            {editing !== null && editing < slots.length && (
                <SlotEditor
                    slot={slots[editing]}
                    index={editing}
                    layout={draft.layout}
                    catalogue={catalogue}
                    preview={preview}
                    errors={allErrors}
                    onChange={(changes) => changeSlot(editing, changes)}
                    onMove={(to) => swap(editing, to)}
                    onClose={() => setEditing(null)}
                />
            )}
        </Page>
    );
}

/** Covers one part of the preview, to select it. */
function PartButton({
    plugin,
    area: [left, top, width, height],
    isBare,
    onClick,
}: {
    plugin: string | null;
    area: [number, number, number, number];
    /** Whether there's no drawing behind it yet. */
    isBare: boolean;
    onClick: () => void;
}) {
    return (
        <button
            type="button"
            onClick={onClick}
            style={{ left: `${left}%`, top: `${top}%`, width: `${width}%`, height: `${height}%` }}
            className="group absolute flex cursor-pointer items-center justify-center p-1.5"
        >
            <span
                className={`flex h-full w-full items-center justify-center rounded-md ring-stone-900 group-hover:ring-2 group-focus-visible:ring-2 ${plugin ? '' : 'bg-stone-50 outline-2 -outline-offset-2 outline-stone-400 outline-dashed'}`}
            >
                {plugin === null ? (
                    <span className="flex items-center gap-1.5 px-2 text-center font-medium">
                        <Plus className="size-4 shrink-0" />
                        Choose a plugin
                    </span>
                ) : (
                    <span
                        className={`flex items-center gap-1.5 rounded-lg px-3 py-1.5 font-medium ${isBare ? 'text-stone-600' : 'bg-stone-900 text-white opacity-0 shadow-md group-hover:opacity-100 group-focus-visible:opacity-100'}`}
                    >
                        <Pencil className="size-3.5 shrink-0" />
                        {describePlugin(plugin)}
                    </span>
                )}
            </span>
        </button>
    );
}

function Notices({ notices }: { notices: (Problem & { onSelect: () => void })[] }) {
    if (notices.length === 0) return null;

    return (
        <ul className="flex flex-col gap-2">
            {notices.map(({ plugin, message, is_skip, onSelect }, position) => (
                <li key={position}>
                    <button
                        type="button"
                        onClick={onSelect}
                        className={`w-full cursor-pointer rounded-lg px-4 py-3 text-left wrap-anywhere ring-1 ${
                            is_skip
                                ? 'bg-white ring-stone-900/10 dark:bg-stone-900 dark:ring-white/10'
                                : 'bg-red-50 text-red-900 ring-red-900/15 dark:bg-red-950 dark:text-red-100 dark:ring-red-100/20'
                        }`}
                    >
                        <strong className="font-medium">{describePlugin(plugin)}</strong>
                        <span className="block whitespace-pre-wrap">{message}</span>
                    </button>
                </li>
            ))}
        </ul>
    );
}

function LookFields({
    look,
    bitDepths,
    onChange,
}: {
    look: Look;
    bitDepths: number[];
    onChange: (changes: Partial<Look>) => void;
}) {
    const fields: {
        label: string;
        name: keyof Look;
        options: { label: string; value: string | number | boolean }[];
    }[] = [
        { label: 'Size', name: 'text_scale', options: textScales },
        {
            label: 'Shades',
            name: 'bit_depth',
            options: bitDepths.map((value) => ({ label: shades[value], value })),
        },
        {
            label: 'Dark mode',
            name: 'is_dark',
            options: [
                { label: 'On', value: true },
                { label: 'Off', value: false },
            ],
        },
    ];

    return fields.map(({ label, name, options }) => (
        <Field key={name} label={label}>
            {(props) => (
                <Select
                    {...props}
                    value={options.findIndex(({ value }) => value === look[name])}
                    onChange={(event) => onChange({ [name]: options[Number(event.target.value)]?.value ?? null })}
                >
                    <option value={-1}>Same as the device</option>
                    {options.map(({ label }, index) => (
                        <option key={label} value={index}>
                            {label}
                        </option>
                    ))}
                </Select>
            )}
        </Field>
    ));
}

function SlotEditor({
    slot,
    index,
    layout,
    catalogue,
    preview,
    errors,
    onChange,
    onMove,
    onClose,
}: {
    slot: Slot;
    index: number;
    layout: string;
    catalogue: CatalogueEntry[];
    preview: DraftPreview | null;
    errors: Record<string, string>;
    onChange: (changes: Partial<Slot>) => void;
    onMove: (to: number) => void;
    onClose: () => void;
}) {
    const [isChoosing, setIsChoosing] = useState(slot.plugin === null);
    const plugin = catalogue.find(({ name }) => name === slot.plugin);
    const { parts } = layouts[layout];
    const problem = preview?.problems[`slots.${index}`];

    if (isChoosing || slot.plugin === null) {
        return (
            <Slideover
                title="Choose a plugin"
                onClose={onClose}
                footer={
                    slot.plugin !== null && (
                        <Button type="button" look="secondary" onClick={() => setIsChoosing(false)}>
                            Keep {describePlugin(slot.plugin)}
                        </Button>
                    )
                }
            >
                <PluginPicker
                    plugins={catalogue.filter(({ is_screen }) => is_screen)}
                    onChoose={(chosen) => {
                        if (chosen.name !== slot.plugin) {
                            onChange({ ...emptySlot, plugin: chosen.name, settings: defaultsOf(chosen) });
                        }
                        setIsChoosing(false);
                    }}
                />
            </Slideover>
        );
    }

    const hasOptions = plugin && (plugin.settings.length > 0 || plugin.fetches || plugin.webhook);

    return (
        <Slideover
            title={describePlugin(slot.plugin)}
            onClose={onClose}
            footer={
                <>
                    <Button type="button" look="secondary" onClick={() => setIsChoosing(true)}>
                        Change plugin
                    </Button>
                    <Button type="button" onClick={onClose}>
                        Done
                    </Button>
                </>
            }
        >
            {preview?.image && !problem && !plugin?.permission_request && (
                <PreviewPart preview={{ ...preview, image: preview.image }} area={placeParts(layout, preview)[index]} />
            )}
            {plugin?.permission_request && (
                <PermissionPrompt plugin={plugin.name} request={plugin.permission_request} />
            )}
            {!plugin?.permission_request && problem && (
                <p
                    className={`wrap-anywhere whitespace-pre-wrap ${problem.is_skip ? muted : 'text-red-700 dark:text-red-400'}`}
                >
                    {problem.message}
                </p>
            )}

            {plugin && slot.settings && (
                <SettingFields
                    settings={plugin.settings}
                    values={slot.settings}
                    errorFor={(name) => errors[`slots.${index}.settings.${name}`]}
                    onChange={(settings) => onChange({ settings })}
                />
            )}
            {plugin?.webhook && <WebhookHelp kind={plugin.webhook} url={slot.webhook_url} />}
            {plugin?.fetches && (
                <Field label="Fetch new data">
                    {(props) => (
                        <Select
                            {...props}
                            value={slot.refresh ?? ''}
                            onChange={(event) => onChange({ refresh: Number(event.target.value) || null })}
                        >
                            <option value="">When the plugin says</option>
                            {durations.map(({ label, value }) => (
                                <option key={value} value={value}>
                                    After {label}
                                </option>
                            ))}
                        </Select>
                    )}
                </Field>
            )}
            {!hasOptions && <p className={muted}>This plugin has no settings.</p>}

            {parts.length > 1 && (
                <div role="group" aria-labelledby="position" className="flex flex-col gap-2">
                    <h3 id="position" className="font-medium">
                        Position
                    </h3>
                    <div className="flex gap-2">
                        {parts.map((_, place) => (
                            <button
                                key={place}
                                type="button"
                                aria-label={`Position ${place + 1}`}
                                aria-pressed={place === index}
                                onClick={() => place !== index && onMove(place)}
                                className="cursor-pointer rounded-lg p-2 text-stone-500 ring-1 ring-stone-900/15 hover:text-stone-900 aria-pressed:text-stone-900 aria-pressed:ring-2 aria-pressed:ring-stone-900 dark:text-stone-400 dark:ring-white/20 dark:hover:text-stone-100 dark:aria-pressed:text-stone-100 dark:aria-pressed:ring-stone-100"
                            >
                                <LayoutIcon layout={layout} part={place} className="w-12" />
                            </button>
                        ))}
                    </div>
                    <p className={muted}>Swaps with whatever is there.</p>
                </div>
            )}
        </Slideover>
    );
}
