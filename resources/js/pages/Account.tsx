import { Form } from '@inertiajs/react';
import { Button, Field, inputStyle, Page, PageHeader, Rows } from '@/ui';

const passwords = [
    { label: 'Current password', name: 'current_password', autoComplete: 'current-password' },
    { label: 'New password', name: 'password', autoComplete: 'new-password' },
    { label: 'New password again', name: 'password_confirmation', autoComplete: 'new-password' },
];

export default function Account({ username }: { username: string }) {
    return (
        <Page title="Account">
            <PageHeader title="Account" />

            <Rows title="Username" hint="What you sign in with. It can be an email address.">
                <Form
                    action="/account/username"
                    method="put"
                    options={{ preserveScroll: true, preserveState: true }}
                    className="px-5 py-4"
                >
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
                    options={{ preserveScroll: true, preserveState: true }}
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
        </Page>
    );
}
