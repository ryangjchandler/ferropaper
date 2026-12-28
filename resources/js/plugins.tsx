import { Form } from '@inertiajs/react';
import { useId, useState } from 'react';
import { Button, ErrorText, Field, inputStyle, muted, panel, TextButton } from '@/ui';

export interface PermissionRequest {
    request: string;
    hosts: { host: string; is_new: boolean }[];
    addresses: { setting: string; is_new: boolean }[];
    secrets: { name: string; host: string; is_new: boolean }[];
}

export interface Setting {
    name: string;
    label: string;
    value: string | number | boolean | string[];
    hint: string | null;
    options: { value: string; label: string }[] | null;
    multiline: boolean;
    format: 'date' | 'time' | 'url' | 'timezone' | null;
    /** The values other settings need for this one to show. */
    when: Record<string, string | number | boolean> | null;
}

export function describePlugin(name: string): string {
    // An installed plugin is known by its repository, such as `someone/trains`...
    if (name.includes('/')) return name;

    const words = name.replaceAll('-', ' ');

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
        <span className="ml-2 rounded-md bg-amber-100 px-1.5 py-0.5 text-xs font-medium text-amber-900 dark:bg-amber-900 dark:text-amber-100">
            New
        </span>
    );
}

export function PermissionPrompt({ plugin, request }: { plugin: string; request: PermissionRequest }) {
    const name = describePlugin(plugin);

    return (
        <Form
            action={`/plugins/${plugin}/approval`}
            method="put"
            options={{ preserveScroll: true }}
            aria-label={`Permissions for ${name}`}
            className={`flex flex-col gap-4 text-sm ${panel}`}
        >
            {({ errors, processing }) => (
                <>
                    <div className="flex flex-col gap-1">
                        <h3 className="text-base font-medium">{name} needs your permission</h3>
                        <p className={`max-w-prose ${muted}`}>It doesn’t show anywhere until you allow it to:</p>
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

type SettingValue = Setting['value'];

/** The inputs for a plugin's settings, each named after its setting inside `prefix`. */
export function SettingFields({
    settings,
    prefix,
    errorFor,
}: {
    settings: Setting[];
    prefix: string;
    errorFor: (name: string) => string | undefined;
}) {
    // Some settings only matter while others have certain values...
    const [values, setValues] = useState<Record<string, SettingValue>>(() =>
        Object.fromEntries(settings.map(({ name, value }) => [name, value])),
    );

    return settings
        .filter(({ when }) => Object.entries(when ?? {}).every(([name, value]) => values[name] === value))
        .map((setting) => (
            <SettingField
                key={setting.name}
                setting={setting}
                name={`${prefix}[${setting.name}]`}
                value={values[setting.name]}
                onChange={(value) => setValues({ ...values, [setting.name]: value })}
                error={errorFor(setting.name)}
            />
        ));
}

const inputTypes = { date: 'date', time: 'time', url: 'url', timezone: 'text' };

function SettingField({
    setting: { label, hint, options, multiline, format, value: saved },
    name,
    value,
    onChange,
    error,
}: {
    setting: Setting;
    name: string;
    value: SettingValue;
    onChange: (value: SettingValue) => void;
    error?: string;
}) {
    const zones = useId();

    if (typeof value === 'boolean') {
        return (
            <label className="flex w-full max-w-prose cursor-pointer items-start gap-2.5">
                <input
                    type="checkbox"
                    name={name}
                    value="true"
                    checked={value}
                    onChange={(event) => onChange(event.target.checked)}
                    className="mt-1"
                />
                <span>
                    <span className="font-medium">{label}</span>
                    {hint && <span className={`block ${muted}`}>{hint}</span>}
                </span>
            </label>
        );
    }

    if (Array.isArray(value)) {
        return (
            <fieldset className="flex w-full flex-col gap-1.5 sm:w-56">
                <legend className="mb-1.5 font-medium">{label}</legend>
                {options?.map((option) => (
                    <label key={option.value} className="flex cursor-pointer items-center gap-2.5">
                        <input
                            type="checkbox"
                            name={`${name}[]`}
                            value={option.value}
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
        <Field label={label} hint={hint} error={error} className={multiline ? 'w-full' : 'w-full sm:w-56'}>
            {(props) => {
                const shared = { ...props, name, value, className: `w-full ${inputStyle}` };

                if (options) {
                    return (
                        <select {...shared} onChange={(event) => onChange(event.target.value)}>
                            {options.map((option) => (
                                <option key={option.value} value={option.value}>
                                    {option.label}
                                </option>
                            ))}
                        </select>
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
                            list={format === 'timezone' ? zones : undefined}
                            autoComplete="off"
                            onChange={(event) =>
                                onChange(
                                    typeof saved === 'number' && event.target.value === String(saved)
                                        ? saved
                                        : event.target.value,
                                )
                            }
                        />
                        {format === 'timezone' && (
                            <datalist id={zones}>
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

export interface WebhookAddress {
    kind: 'data' | 'image';
    url: string;
}

/** Where to send a plugin its data, with a command to try it. */
export function WebhookHelp({ kind, url }: WebhookAddress) {
    const [isCopied, setIsCopied] = useState(false);
    const id = useId();
    const command =
        kind === 'image'
            ? `curl -H 'Content-Type: image/png' --data-binary @picture.png ${url}`
            : `curl -H 'Content-Type: application/json' -d '{"merge_variables": {"title": "Hello"}}' ${url}`;

    return (
        <div className="flex w-full flex-col gap-1.5">
            <label htmlFor={id} className="font-medium">
                Webhook address
            </label>
            <div className="flex flex-wrap items-center gap-x-4 gap-y-2">
                <input
                    id={id}
                    readOnly
                    value={url}
                    onFocus={(event) => event.target.select()}
                    className={`w-full max-w-prose ${inputStyle}`}
                />
                <TextButton
                    onClick={async () => {
                        await navigator.clipboard.writeText(url);
                        setIsCopied(true);
                    }}
                >
                    {isCopied ? 'Copied' : 'Copy'}
                </TextButton>
            </div>
            <p className={`max-w-prose ${muted}`}>
                {kind === 'image' ? 'Send it a picture' : 'Send it data'}, and keep the address to yourself. For
                example:
            </p>
            <pre className="rounded-lg bg-stone-100 p-3 text-xs wrap-anywhere whitespace-pre-wrap dark:bg-stone-950">
                {command}
            </pre>
        </div>
    );
}
