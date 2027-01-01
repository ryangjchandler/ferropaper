import { Form, router, useForm, usePage } from '@inertiajs/react';
import { Badge, Button, Field, inputStyle, muted, Page, PageHeader, Rows, TextButton } from '@/ui';

const passwords = [
    { label: 'Current password', name: 'current_password', autoComplete: 'current-password' },
    { label: 'New password', name: 'password', autoComplete: 'new-password' },
    { label: 'New password again', name: 'password_confirmation', autoComplete: 'new-password' },
];

interface Props {
    username: string;
    /** Missing while two-factor sign-in is off. */
    recovery_codes_left: number | null;
}

const options = { preserveScroll: true, preserveState: true };

export default function Account({ username, recovery_codes_left }: Props) {
    return (
        <Page title="Account">
            <PageHeader title="Account" />

            <Rows title="Username" hint="What you sign in with. It can be an email address.">
                <Form action="/account/username" method="put" options={options} className="px-5 py-4">
                    {({ errors, processing, recentlySuccessful }) => (
                        <Field label="Username" error={errors.username}>
                            {(props) => (
                                <div className="flex gap-2">
                                    <input
                                        {...props}
                                        name="username"
                                        defaultValue={username}
                                        required
                                        maxLength={255}
                                        autoComplete="username"
                                        autoCapitalize="none"
                                        spellCheck={false}
                                        className={`min-w-0 grow ${inputStyle}`}
                                    />
                                    <Button look="secondary" disabled={processing}>
                                        {recentlySuccessful ? 'Saved' : 'Save'}
                                    </Button>
                                </div>
                            )}
                        </Field>
                    )}
                </Form>
            </Rows>

            <Rows title="Password" hint="Changing it signs you out everywhere else.">
                <Form
                    action="/account/password"
                    method="put"
                    options={options}
                    resetOnSuccess
                    className="flex flex-col gap-5 px-5 py-4"
                >
                    {({ errors, processing, recentlySuccessful }) => (
                        <>
                            {/* Tells a password manager whose password this is... */}
                            <input type="hidden" name="username" value={username} autoComplete="username" />
                            {passwords.map(({ label, name, autoComplete }) => (
                                <Field key={name} label={label} error={errors[name]}>
                                    {(props) => (
                                        <input
                                            {...props}
                                            name={name}
                                            type="password"
                                            required
                                            autoComplete={autoComplete}
                                            className={inputStyle}
                                        />
                                    )}
                                </Field>
                            ))}
                            <Button look="secondary" disabled={processing} className="self-start">
                                {recentlySuccessful ? 'Saved' : 'Change password'}
                            </Button>
                        </>
                    )}
                </Form>
            </Rows>

            <TwoFactor codesLeft={recovery_codes_left} />
        </Page>
    );
}

/** What the server only says once, so that it stays out of the browser's history. */
interface Secrets {
    two_factor_setup?: { qr_code: string; key: string };
    recovery_codes?: string[];
}

function TwoFactor({ codesLeft }: { codesLeft: number | null }) {
    const { two_factor_setup: setup, recovery_codes: codes } = usePage().flash as Secrets;

    return (
        <Rows
            title="Two-factor sign-in"
            hint="Asks for your password and a code from an app on your phone, such as 1Password or Google Authenticator."
        >
            {codes && <RecoveryCodes codes={codes} />}
            {setup ? (
                <Setup qrCode={setup.qr_code} setupKey={setup.key} />
            ) : (
                <Switcher key={String(codesLeft === null)} codesLeft={codesLeft} />
            )}
        </Rows>
    );
}

/** Turns it on or off, which takes a password. */
function Switcher({ codesLeft }: { codesLeft: number | null }) {
    const form = useForm({ current_password: '' });
    const isOn = codesLeft !== null;
    const reset = { ...options, onFinish: () => form.reset() };

    return (
        <form
            onSubmit={(event) => {
                event.preventDefault();
                form.post(isOn ? '/account/two-factor/recovery-codes' : '/account/two-factor', reset);
            }}
            className="flex flex-col gap-5 px-5 py-4"
        >
            {isOn && (
                <p className="flex flex-wrap items-center gap-2.5">
                    <Badge tone="good">On</Badge>
                    {codesLeft === 1 ? '1 recovery code left' : `${codesLeft} recovery codes left`}
                </p>
            )}
            <Field label="Current password" error={form.errors.current_password}>
                {(props) => (
                    <input
                        {...props}
                        type="password"
                        required
                        value={form.data.current_password}
                        onChange={(event) => form.setData('current_password', event.target.value)}
                        autoComplete="current-password"
                        className={inputStyle}
                    />
                )}
            </Field>
            <div className="flex flex-wrap gap-2">
                <Button look="secondary" disabled={form.processing}>
                    {isOn ? 'Get new recovery codes' : 'Turn on'}
                </Button>
                {isOn && (
                    <Button
                        type="button"
                        look="danger"
                        disabled={form.processing}
                        onClick={({ currentTarget }) => {
                            if (currentTarget.form?.reportValidity()) form.delete('/account/two-factor', reset);
                        }}
                    >
                        Turn off
                    </Button>
                )}
            </div>
        </form>
    );
}

function Setup({ qrCode, setupKey }: { qrCode: string; setupKey: string }) {
    return (
        <Form
            action="/account/two-factor/confirmation"
            method="post"
            options={options}
            resetOnError
            className="flex flex-col gap-5 px-5 py-4"
        >
            {({ errors, processing }) => (
                <>
                    <div className="flex flex-col gap-5 sm:flex-row sm:items-center">
                        <img
                            src={`data:image/svg+xml,${encodeURIComponent(qrCode)}`}
                            alt="QR code for your authenticator app"
                            className="size-44 shrink-0 rounded-lg bg-white p-2 ring-1 ring-stone-900/10"
                        />
                        <div className="flex min-w-0 flex-col gap-2">
                            <p>Scan this with your authenticator app, then enter the code it shows.</p>
                            <p className={muted}>
                                If you can&apos;t scan it, enter this key instead:{' '}
                                <code className="font-mono wrap-anywhere text-stone-900 dark:text-stone-100">
                                    {setupKey}
                                </code>
                            </p>
                        </div>
                    </div>
                    <Field label="Code" error={errors.code}>
                        {(props) => (
                            <input
                                {...props}
                                name="code"
                                required
                                autoFocus
                                inputMode="numeric"
                                autoComplete="one-time-code"
                                className={`w-40 ${inputStyle}`}
                            />
                        )}
                    </Field>
                    <div className="flex items-center gap-4">
                        <Button disabled={processing}>Turn on</Button>
                        <TextButton onClick={() => router.delete('/account/two-factor/setup', options)}>
                            Cancel
                        </TextButton>
                    </div>
                </>
            )}
        </Form>
    );
}

function RecoveryCodes({ codes }: { codes: string[] }) {
    return (
        <div role="status" className="flex flex-col gap-3 px-5 py-4">
            <p className="font-medium">Save these recovery codes now</p>
            <p className={muted}>
                Each one signs you in once if you lose your phone. They won&apos;t be shown again, and any older ones
                have stopped working.
            </p>
            <ul className="grid grid-cols-[repeat(auto-fill,minmax(13rem,1fr))] gap-x-6 gap-y-1.5 font-mono">
                {codes.map((code) => (
                    <li key={code}>{code}</li>
                ))}
            </ul>
        </div>
    );
}
