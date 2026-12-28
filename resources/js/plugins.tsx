import { Form } from '@inertiajs/react';
import { useId } from 'react';
import { Button, ErrorText, inputStyle, muted, panel } from '@/ui';

export interface PermissionRequest {
    request: string;
    hosts: { host: string; is_new: boolean }[];
    secrets: { name: string; host: string; is_new: boolean }[];
}

export interface Setting {
    name: string;
    label: string;
    value: string | number;
    options: { value: string; label: string }[] | null;
}

export function describePlugin(name: string): string {
    // An installed plugin is known by its repository, such as `someone/trains`...
    if (name.includes('/')) return name;

    const words = name.replaceAll('-', ' ');

    return words.charAt(0).toUpperCase() + words.slice(1);
}

export function PermissionList({ hosts, secrets }: PermissionRequest) {
    return (
        <ul className="flex list-disc flex-col gap-1.5 pl-5 wrap-anywhere">
            {hosts.map(({ host, is_new }) => (
                <li key={host}>
                    Contact <strong className="font-medium">{host}</strong>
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
                        <p className={`max-w-prose ${muted}`}>Playlists pass it over until you allow it to:</p>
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

/** Its input is named after the setting, inside `prefix`. */
export function SettingField({ setting, prefix, error }: { setting: Setting; prefix: string; error?: string }) {
    const id = useId();
    const props = {
        id,
        name: `${prefix}[${setting.name}]`,
        defaultValue: setting.value,
        'aria-invalid': error !== undefined,
        'aria-describedby': error && `${id}-error`,
        className: `w-full ${inputStyle}`,
    };

    return (
        <div className="flex w-full flex-col gap-1.5 sm:w-56">
            <label htmlFor={id} className="font-medium">
                {setting.label}
            </label>
            {setting.options ? (
                <select {...props}>
                    {setting.options.map(({ value, label }) => (
                        <option key={value} value={value}>
                            {label}
                        </option>
                    ))}
                </select>
            ) : (
                // A phone's number keypad can have no minus sign, so ask for text...
                <input {...props} type="text" autoComplete="off" />
            )}
            {error && (
                <p id={`${id}-error`} className="text-red-700 dark:text-red-400">
                    {error}
                </p>
            )}
        </div>
    );
}
