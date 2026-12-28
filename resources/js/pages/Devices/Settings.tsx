import { Form, router } from '@inertiajs/react';
import type { ReactNode } from 'react';
import { Button, DevicePage, Field, inputStyle, muted, panel, refreshRates, SettingMenu, TextButton } from '@/ui';

interface Props {
    device: { id: string; name: string };
    settings: {
        name: string | null;
        refresh_rate: number;
        quiet_hours: { from: string; until: string } | null;
    };
    timezone: string;
}

const options = { preserveScroll: true, preserveState: true };

export default function Settings({ device, settings, timezone }: Props) {
    const url = `/devices/${device.id}`;

    return (
        <DevicePage title="Settings" device={device}>
            <p className={`text-sm ${muted}`}>Changes reach the device the next time it checks in.</p>

            <Section title="Name">
                <Form action={`${url}/name`} method="put" options={options} className="flex flex-col gap-4">
                    {({ errors, processing, recentlySuccessful }) => (
                        <>
                            <Field label="Name" error={errors.name} className="sm:w-72">
                                {(props) => (
                                    <input
                                        {...props}
                                        name="name"
                                        defaultValue={settings.name ?? ''}
                                        placeholder={device.id}
                                        autoComplete="off"
                                        className={inputStyle}
                                    />
                                )}
                            </Field>
                            <Save processing={processing} isSaved={recentlySuccessful} />
                        </>
                    )}
                </Form>
            </Section>

            <Section title="Refresh rate">
                <SettingMenu
                    label="Check in every"
                    url={`${url}/refresh-rate`}
                    field="refresh_rate"
                    value={settings.refresh_rate}
                    options={refreshRates}
                />
                <p className={`max-w-prose ${muted}`}>
                    Each check-in moves the playlist on to its next screen, unless a screen has its own time. Checking
                    in less often makes the battery last longer.
                </p>
            </Section>

            <Section title="Quiet hours">
                <QuietHours url={`${url}/quiet-hours`} hours={settings.quiet_hours} timezone={timezone} />
            </Section>
        </DevicePage>
    );
}

function Section({ title, children }: { title: string; children: ReactNode }) {
    return (
        <section aria-label={title} className="flex flex-col gap-3 text-sm">
            <h2 className="text-lg font-medium">{title}</h2>
            <div className={`flex flex-col gap-4 ${panel}`}>{children}</div>
        </section>
    );
}

function Save({ processing, isSaved, children }: { processing: boolean; isSaved: boolean; children?: ReactNode }) {
    return (
        <div className="flex flex-wrap items-center gap-x-5 gap-y-3">
            <Button disabled={processing}>Save</Button>
            {children}
            <span role="status" className={muted}>
                {isSaved && 'Saved'}
            </span>
        </div>
    );
}

function QuietHours({
    url,
    hours,
    timezone,
}: {
    url: string;
    hours: Props['settings']['quiet_hours'];
    timezone: string;
}) {
    return (
        // Starts over when the hours are turned off...
        <Form key={hours ? 'on' : 'off'} action={url} method="put" options={options} className="flex flex-col gap-4">
            {({ errors, processing, recentlySuccessful }) => (
                <>
                    <p className={`max-w-prose ${muted}`}>
                        The device sleeps between these times, to save battery. Times are in {timezone}.
                    </p>
                    <div className="flex flex-wrap gap-4">
                        <Field label="From" error={errors.quiet_from}>
                            {(props) => (
                                <input
                                    {...props}
                                    name="quiet_from"
                                    type="time"
                                    required
                                    defaultValue={hours?.from ?? '23:00'}
                                    className={`self-start ${inputStyle}`}
                                />
                            )}
                        </Field>
                        <Field label="Until" error={errors.quiet_until}>
                            {(props) => (
                                <input
                                    {...props}
                                    name="quiet_until"
                                    type="time"
                                    required
                                    defaultValue={hours?.until ?? '07:00'}
                                    className={`self-start ${inputStyle}`}
                                />
                            )}
                        </Field>
                    </div>
                    <div className="flex flex-wrap items-center gap-x-5 gap-y-3">
                        <Button disabled={processing}>{hours ? 'Save' : 'Turn on'}</Button>
                        {hours && (
                            <TextButton onClick={() => router.delete(url, options)}>Turn off quiet hours</TextButton>
                        )}
                        <span role="status" className={muted}>
                            {recentlySuccessful && 'Saved'}
                        </span>
                    </div>
                </>
            )}
        </Form>
    );
}
