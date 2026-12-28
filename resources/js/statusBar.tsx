import { ArrowLeft, ArrowRight, Plus, Trash2 } from 'lucide-react';
import {
    type CatalogueEntry,
    defaultsOf,
    describePlugin,
    PermissionPrompt,
    PluginPicker,
    SettingFields,
    type SettingValues,
} from '@/plugins';
import { type DraftPreview, PreviewPart } from '@/screens';
import { Button, muted, Slideover } from '@/ui';

// An interface can't be sent as it is...
export type Widget = {
    plugin: string;
    /** Missing when the plugin can't be read. */
    settings: SettingValues | null;
};

export type SideName = 'left' | 'right';
export type Bar = Record<SideName, Widget[]>;

/** A widget, or without an index, the space for a new one. */
export interface WidgetPlace {
    side: SideName;
    index: number | null;
}

export const sides: SideName[] = ['left', 'right'];
const maxWidgets = 6;

/** Move a widget one place, over to the other side after the last one. There's nothing if it can't go further. */
export function moveWidget(bar: Bar, side: SideName, index: number, step: -1 | 1): { bar: Bar; index: number } | null {
    const widgets = [...bar[side]];
    const [widget] = widgets.splice(index, 1);
    const to = index + step;

    if (to >= 0 && to <= widgets.length) {
        widgets.splice(to, 0, widget);

        return { bar: { ...bar, [side]: widgets }, index: to };
    }

    const other = step === 1 ? 'right' : 'left';
    if (other === side || bar[other].length >= maxWidgets) return null;
    const others = step === 1 ? [widget, ...bar.right] : [...bar.left, widget];

    return {
        bar: { ...bar, [side]: widgets, [other]: others },
        index: step === 1 ? 0 : others.length - 1,
    };
}

/** Covers the status bar in a preview, to select its widgets and add more. */
export function BarButtons({
    bar,
    preview,
    onSelect,
}: {
    bar: Bar;
    preview: DraftPreview;
    onSelect: (place: WidgetPlace) => void;
}) {
    const placed = sides.flatMap((side) =>
        bar[side].map(({ plugin }, index) => ({
            side,
            index,
            name: describePlugin(plugin),
            area: preview.widgets[`${side}.${index}`],
        })),
    );
    const start = Math.max(1.75, ...placed.map(({ side, area }) => (side === 'left' && area ? area[0] + area[1] : 0)));
    const end = Math.min(98.25, ...placed.map(({ side, area }) => (side === 'right' && area ? area[0] : 100)));
    // A nearly full bar has room for one placeholder, then none...
    const open = sides.filter(
        (side) =>
            bar[side].length < maxWidgets && end - start >= (side === 'left' || bar.left.length >= maxWidgets ? 8 : 16),
    );

    return (
        <div
            role="group"
            aria-label="Status bar"
            style={{ height: `${(preview.bar_height / preview.height) * 100}%` }}
            className="absolute inset-x-0 top-0 z-10"
        >
            {placed.map(
                ({ side, index, name, area }) =>
                    area && (
                        <button
                            key={`${side}.${index}`}
                            type="button"
                            aria-label={name}
                            title={name}
                            onClick={() => onSelect({ side, index })}
                            style={{ left: `${area[0]}%`, width: `${area[1]}%` }}
                            // A phone's preview is too small to hit just the bar...
                            className="absolute top-0 h-full min-h-6 cursor-pointer rounded-sm outline-offset-2 hover:outline-2 hover:outline-stone-900 focus-visible:outline-2 focus-visible:outline-stone-900"
                        />
                    ),
            )}
            <div
                style={{ left: `${start}%`, right: `${100 - end}%` }}
                className="pointer-events-none @container absolute top-0 h-full min-h-6"
            >
                <div className="flex h-full justify-between gap-1 overflow-clip px-[2px] py-[3px] @sm:px-3">
                    {sides.map((side) => (
                        <div key={side} className={`flex min-w-0 gap-1 ${side === 'right' ? 'flex-row-reverse' : ''}`}>
                            {/* These have nothing to show, or aren't drawn yet... */}
                            {placed
                                .filter((widget) => widget.side === side && !widget.area)
                                .map(({ index, name }) => (
                                    <Placeholder key={index} label={name} onClick={() => onSelect({ side, index })}>
                                        <span className="truncate">{name}</span>
                                    </Placeholder>
                                ))}
                            {open.includes(side) && (
                                <Placeholder
                                    label={`Add a widget on the ${side}`}
                                    onClick={() => onSelect({ side, index: null })}
                                >
                                    <Plus className="size-3.5 shrink-0" />
                                    <span className="hidden @sm:inline">Add a widget</span>
                                </Placeholder>
                            )}
                        </div>
                    ))}
                </div>
            </div>
        </div>
    );
}

function Placeholder({ label, onClick, children }: { label: string; onClick: () => void; children: React.ReactNode }) {
    return (
        <button
            type="button"
            aria-label={label}
            title={label}
            onClick={onClick}
            className="pointer-events-auto flex h-full min-w-6 cursor-pointer items-center justify-center gap-1 rounded-sm bg-stone-50 px-1 text-xs leading-none font-medium whitespace-nowrap text-stone-900 outline-1 -outline-offset-1 outline-stone-500 outline-dashed hover:bg-stone-200 focus-visible:outline-2 focus-visible:outline-stone-900 focus-visible:outline-solid @sm:px-2"
        >
            {children}
        </button>
    );
}

/** Chooses a new widget, or changes one that's there. */
export function WidgetPanel({
    place: { side, index },
    bar,
    catalogue,
    preview,
    errors,
    hint,
    onChange,
    onSelect,
}: {
    place: WidgetPlace;
    bar: Bar;
    catalogue: CatalogueEntry[];
    preview: DraftPreview | null;
    errors: Record<string, string>;
    hint?: string;
    onChange: (bar: Bar) => void;
    /** Without a place, to close it. */
    onSelect: (place: WidgetPlace | null) => void;
}) {
    const close = () => onSelect(null);
    const widget = index === null ? null : bar[side][index];

    if (index === null || !widget) {
        return (
            <Slideover title="Add a widget" onClose={close}>
                <PluginPicker
                    plugins={catalogue.filter(({ is_widget }) => is_widget)}
                    withPictures={false}
                    onChoose={(plugin) => {
                        const added = { plugin: plugin.name, settings: defaultsOf(plugin) };
                        // New ones go where the placeholder is, next to the middle...
                        const widgets = side === 'left' ? [...bar.left, added] : [added, ...bar.right];
                        onChange({ ...bar, [side]: widgets });
                        onSelect({ side, index: side === 'left' ? widgets.length - 1 : 0 });
                    }}
                />
            </Slideover>
        );
    }

    const plugin = catalogue.find(({ name }) => name === widget.plugin);
    const problem = preview?.problems[`${side}.${index}`];
    const change = (widgets: Widget[]) => onChange({ ...bar, [side]: widgets });

    return (
        <Slideover
            title={describePlugin(widget.plugin)}
            onClose={close}
            footer={
                <>
                    <Button
                        type="button"
                        look="danger"
                        onClick={() => {
                            change(bar[side].filter((other) => other !== widget));
                            close();
                        }}
                    >
                        <Trash2 />
                        Remove
                    </Button>
                    <Button type="button" onClick={close}>
                        Done
                    </Button>
                </>
            }
        >
            {preview?.image && preview.bar_height > 0 && (
                <PreviewPart
                    preview={{ ...preview, image: preview.image }}
                    area={[side === 'left' ? 0 : 50, 0, 50, (preview.bar_height / preview.height) * 100]}
                />
            )}
            {plugin?.permission_request ? (
                <PermissionPrompt plugin={plugin.name} request={plugin.permission_request} />
            ) : (
                problem && (
                    <p
                        className={`wrap-anywhere whitespace-pre-wrap ${problem.is_skip ? muted : 'text-red-700 dark:text-red-400'}`}
                    >
                        {problem.message}
                    </p>
                )
            )}
            {plugin && plugin.settings.length > 0 && widget.settings ? (
                <SettingFields
                    settings={plugin.settings}
                    values={widget.settings}
                    errorFor={(name) => errors[`${side}.${index}.settings.${name}`]}
                    onChange={(settings) =>
                        change(bar[side].map((other) => (other === widget ? { ...widget, settings } : other)))
                    }
                />
            ) : (
                <p className={muted}>This widget has no settings.</p>
            )}
            <div role="group" aria-labelledby="widget-position" className="flex flex-col gap-2">
                <h3 id="widget-position" className="font-medium">
                    Position
                </h3>
                <div className="flex gap-2">
                    {([-1, 1] as const).map((step) => {
                        const moved = moveWidget(bar, side, index, step);
                        const isCrossing = moved && moved.bar[side].length !== bar[side].length;

                        return (
                            <Button
                                key={step}
                                type="button"
                                look="secondary"
                                disabled={!moved}
                                onClick={() => {
                                    if (!moved) return;
                                    onChange(moved.bar);
                                    onSelect({
                                        side: isCrossing ? (step === 1 ? 'right' : 'left') : side,
                                        index: moved.index,
                                    });
                                }}
                            >
                                {step === -1 && <ArrowLeft />}
                                {step === -1 ? 'Move left' : 'Move right'}
                                {step === 1 && <ArrowRight />}
                            </Button>
                        );
                    })}
                </div>
            </div>
            {hint && <p className={muted}>{hint}</p>}
        </Slideover>
    );
}
