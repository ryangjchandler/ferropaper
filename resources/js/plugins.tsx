import { Form } from '@inertiajs/react';
import { ImageOff, Search, ShieldAlert } from 'lucide-react';
import { useId, useState } from 'react';
import { Badge, Button, ErrorText, Field, inputStyle, muted, Select, Switch } from '@/ui';

export interface PermissionRequest {
    request: string;
    hosts: { host: string; is_new: boolean }[];
    addresses: { setting: string; is_new: boolean }[];
    secrets: { name: string; host: string; is_new: boolean }[];
}

export type SettingValue = string | number | boolean | string[];
export type SettingValues = Record<string, SettingValue>;

export interface Setting {
    name: string;
    label: string;
    default: SettingValue;
    hint: string | null;
    options: { value: string; label: string }[] | null;
    multiline: boolean;
    format: 'date' | 'time' | 'url' | 'timezone' | null;
    /** The values other settings need for this one to show. */
    when: Record<string, string | number | boolean> | null;
}

/** A plugin to choose, and what someone can choose for it. */
export interface CatalogueEntry {
    name: string;
    /** Whether it fills a screen, or part of one. */
    is_screen: boolean;
    /** Whether it has a widget for the status bar. */
    is_widget: boolean;
    settings: Setting[];
    fetches: boolean;
    webhook: 'data' | 'image' | null;
    permission_request: PermissionRequest | null;
}

export function defaultsOf({ settings }: CatalogueEntry): SettingValues {
    return Object.fromEntries(settings.map((setting) => [setting.name, setting.default]));
}

const spellings: Record<string, string> = { github: 'GitHub', rss: 'RSS', wifi: 'Wi-Fi', todo: 'to-do' };

export function describePlugin(name: string): string {
    // An installed plugin is known by its repository, such as `someone/trains`...
    if (name.includes('/')) return name;

    const words = name
        .split('-')
        .map((word) => spellings[word] ?? word)
        .join(' ');

    return words.charAt(0).toUpperCase() + words.slice(1);
}

export function PermissionList({ hosts, addresses, secrets }: PermissionRequest) {
    return (
        <ul className="flex list-disc flex-col gap-1.5 pl-5 wrap-anywhere">
            {hosts.map(({ host, is_new }) => (
                <li key={host}>
                    Contact <strong className="font-medium">{host}</strong>
                    {is_new && <NewBadge />}
                </li>
            ))}
            {addresses.map(({ setting, is_new }) => (
                <li key={setting}>
                    Contact any address you enter as its <strong className="font-medium">{setting}</strong> setting
                    {is_new && <NewBadge />}
                </li>
            ))}
            {secrets.map(({ name, host, is_new }) => (
                <li key={name}>
                    Send your <strong className="font-medium">{name}</strong> secret to{' '}
                    <strong className="font-medium">{host}</strong>
                    {is_new && <NewBadge />}
                </li>
            ))}
        </ul>
    );
}

function NewBadge() {
    return (
        <span className="ml-2">
            <Badge tone="warning">New</Badge>
        </span>
    );
}

export function PermissionPrompt({ plugin, request }: { plugin: string; request: PermissionRequest }) {
    const name = describePlugin(plugin);

    return (
        <Form
            action={`/plugins/${plugin}/approval`}
            method="put"
            options={{ preserveScroll: true, preserveState: true }}
            aria-label={`Permissions for ${name}`}
            className="flex flex-col gap-3 rounded-xl bg-amber-50 p-4 text-amber-950 ring-1 ring-amber-900/20 dark:bg-amber-950/60 dark:text-amber-50 dark:ring-amber-200/20"
        >
            {({ errors, processing }) => (
                <>
                    <div className="flex flex-col gap-1">
                        <h3 className="flex items-center gap-2 font-medium">
                            <ShieldAlert className="size-4 shrink-0" />
                            {name} needs your permission
                        </h3>
                        <p>It doesn’t show anywhere until you allow it to:</p>
                    </div>
                    <PermissionList {...request} />
                    {errors.request && <ErrorText>{errors.request}</ErrorText>}
                    <input type="hidden" name="request" value={request.request} />
                    <Button disabled={processing} className="self-start">
                        Allow
                    </Button>
                </>
            )}
        </Form>
    );
}

/** The inputs for a plugin's settings. */
export function SettingFields({
    settings,
    values,
    errorFor,
    onChange,
}: {
    settings: Setting[];
    values: SettingValues;
    errorFor: (name: string) => string | undefined;
    onChange: (values: SettingValues) => void;
}) {
    return settings
        .filter(({ when }) => Object.entries(when ?? {}).every(([name, value]) => values[name] === value))
        .map((setting) => (
            <SettingField
                key={setting.name}
                setting={setting}
                value={values[setting.name]}
                onChange={(value) => onChange({ ...values, [setting.name]: value })}
                error={errorFor(setting.name)}
            />
        ));
}

const inputTypes = { date: 'date', time: 'time', url: 'url', timezone: 'text' };

function SettingField({
    setting: { label, hint, options, multiline, format, default: initial },
    value,
    onChange,
    error,
}: {
    setting: Setting;
    value: SettingValue;
    onChange: (value: SettingValue) => void;
    error?: string;
}) {
    const id = useId();

    if (typeof value === 'boolean') {
        return (
            <div className="flex items-center justify-between gap-6">
                <div className="flex flex-col gap-0.5">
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
                    checked={value}
                    onChange={(event) => onChange(event.target.checked)}
                />
            </div>
        );
    }

    if (Array.isArray(value)) {
        return (
            <fieldset className="flex flex-col gap-1.5">
                <legend className="mb-1.5 font-medium">{label}</legend>
                {options?.map((option) => (
                    <label key={option.value} className="flex cursor-pointer items-center gap-2.5">
                        <input
                            type="checkbox"
                            className="size-4 accent-stone-900 dark:accent-stone-300"
                            checked={value.includes(option.value)}
                            onChange={(event) =>
                                onChange(
                                    event.target.checked
                                        ? [...value, option.value]
                                        : value.filter((other) => other !== option.value),
                                )
                            }
                        />
                        {option.label}
                    </label>
                ))}
                {hint && <p className={muted}>{hint}</p>}
                {error && <ErrorText>{error}</ErrorText>}
            </fieldset>
        );
    }

    return (
        <Field label={label} hint={hint} error={error}>
            {(props) => {
                const shared = { ...props, value, className: `w-full ${inputStyle}` };

                if (options) {
                    return (
                        <Select {...props} value={value} onChange={(event) => onChange(event.target.value)}>
                            {options.map((option) => (
                                <option key={option.value} value={option.value}>
                                    {option.label}
                                </option>
                            ))}
                        </Select>
                    );
                }
                if (multiline) {
                    return <textarea {...shared} rows={6} onChange={(event) => onChange(event.target.value)} />;
                }

                return (
                    <>
                        <input
                            {...shared}
                            // A phone's number keypad can have no minus sign, so ask for text...
                            type={format ? inputTypes[format] : 'text'}
                            list={format === 'timezone' ? `${id}-zones` : undefined}
                            autoComplete="off"
                            onChange={({ target: { value: text } }) =>
                                // Anything that isn't a plain number yet stays as it was typed...
                                onChange(
                                    typeof initial === 'number' && String(Number(text)) === text ? Number(text) : text,
                                )
                            }
                        />
                        {format === 'timezone' && (
                            <datalist id={`${id}-zones`}>
                                {Intl.supportedValuesOf('timeZone').map((zone) => (
                                    <option key={zone} value={zone} />
                                ))}
                            </datalist>
                        )}
                    </>
                );
            }}
        </Field>
    );
}

/** Where to send a plugin its data, with a command to try it. */
export function WebhookHelp({ kind, url }: { kind: 'data' | 'image'; url: string | null }) {
    const [isCopied, setIsCopied] = useState(false);
    const what = kind === 'image' ? 'a picture' : 'data';

    if (url === null) {
        return (
            <div className="flex flex-col gap-1.5">
                <h3 className="font-medium">Webhook address</h3>
                <p className={muted}>Save this screen to get an address that you can send {what} to.</p>
            </div>
        );
    }

    const command =
        kind === 'image'
            ? `curl -H 'Content-Type: image/png' --data-binary @picture.png ${url}`
            : `curl -H 'Content-Type: application/json' -d '{"merge_variables": {"title": "Hello"}}' ${url}`;

    return (
        <div className="flex flex-col gap-3">
            <Field label="Webhook address" hint={`Send it ${what}, and keep the address to yourself. For example:`}>
                {(props) => (
                    <div className="flex gap-2">
                        <input
                            {...props}
                            readOnly
                            value={url}
                            onFocus={(event) => event.target.select()}
                            className={`min-w-0 grow ${inputStyle}`}
                        />
                        <Button
                            type="button"
                            look="secondary"
                            onClick={async () => {
                                await navigator.clipboard.writeText(url);
                                setIsCopied(true);
                            }}
                        >
                            {isCopied ? 'Copied' : 'Copy'}
                        </Button>
                    </div>
                )}
            </Field>
            <pre className="rounded-lg bg-stone-100 p-3 text-xs wrap-anywhere whitespace-pre-wrap dark:bg-stone-950">
                {command}
            </pre>
        </div>
    );
}

/** What a plugin shows with its default settings. */
export function PluginThumbnail({ name, isBlocked = false }: { name: string; isBlocked?: boolean }) {
    // There's no picture while it has nothing to show...
    const [hasFailed, setHasFailed] = useState(false);

    return (
        <span className="flex aspect-5/3 items-center justify-center overflow-hidden bg-white text-stone-400">
            {isBlocked ? (
                <span className="flex flex-col items-center gap-1.5 text-xs text-stone-500">
                    <ShieldAlert className="size-5" />
                    Asks for permission
                </span>
            ) : hasFailed ? (
                <ImageOff className="size-6" />
            ) : (
                <img
                    src={`/api/previews/${name}`}
                    alt=""
                    loading="lazy"
                    onError={() => setHasFailed(true)}
                    className="h-full w-full object-contain"
                />
            )}
        </span>
    );
}

export function PluginPicker({
    plugins,
    withPictures = true,
    onChoose,
}: {
    plugins: CatalogueEntry[];
    withPictures?: boolean;
    onChoose: (plugin: CatalogueEntry) => void;
}) {
    const [query, setQuery] = useState('');
    const wanted = query.trim().toLowerCase();
    const found = plugins.filter(({ name }) => `${name} ${describePlugin(name)}`.toLowerCase().includes(wanted));

    return (
        <>
            <div className="relative">
                <Search className={`pointer-events-none absolute top-1/2 left-3 size-4 -translate-y-1/2 ${muted}`} />
                <input
                    aria-label="Search plugins"
                    placeholder="Search plugins"
                    autoComplete="off"
                    value={query}
                    onChange={(event) => setQuery(event.target.value)}
                    className={`w-full ${inputStyle} pl-9`}
                />
            </div>
            {found.length === 0 && <p className={muted}>No plugin has that name.</p>}
            <ul className={withPictures ? 'grid grid-cols-2 gap-3' : 'flex flex-col gap-2'}>
                {found.map((plugin) => (
                    <li key={plugin.name}>
                        <button
                            type="button"
                            onClick={() => onChoose(plugin)}
                            className="flex w-full cursor-pointer flex-col overflow-clip rounded-lg text-left ring-1 ring-stone-900/15 hover:ring-2 hover:ring-stone-900 dark:ring-white/20 dark:hover:ring-stone-100"
                        >
                            {withPictures && (
                                <PluginThumbnail name={plugin.name} isBlocked={plugin.permission_request !== null} />
                            )}
                            <span
                                className={`w-full px-3 py-2 font-medium wrap-anywhere ${withPictures ? 'border-t border-stone-900/10 dark:border-white/10' : ''}`}
                            >
                                {describePlugin(plugin.name)}
                            </span>
                        </button>
                    </li>
                ))}
            </ul>
        </>
    );
}
