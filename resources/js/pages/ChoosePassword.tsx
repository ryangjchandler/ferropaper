import { Form } from '@inertiajs/react';
import { Button, Field, inputStyle, panel, SignedOutPage } from '@/ui';

const passwords = [
    { label: 'New password', name: 'password' },
    { label: 'New password again', name: 'password_confirmation' },
];

export default function ChoosePassword({ username }: { username: string }) {
    return (
        <SignedOutPage
            title="Choose a password"
            hint="Choose a password to replace the one Ferropaper made for you. You can change your username later, under Account."
        >
            <Form
                action="/choose-password"
                method="post"
                resetOnError
                className={`flex w-full max-w-sm flex-col gap-5 ${panel}`}
            >
                {({ errors, processing }) => (
                    <>
                        {/* Tells a password manager whose password this is... */}
                        <input type="hidden" name="username" value={username} autoComplete="username" />
                        {passwords.map(({ label, name }, index) => (
                            <Field key={name} label={label} error={errors[name]}>
                                {(props) => (
                                    <input
                                        {...props}
                                        name={name}
                                        type="password"
                                        required
                                        autoFocus={index === 0}
                                        autoComplete="new-password"
                                        className={inputStyle}
                                    />
                                )}
                            </Field>
                        ))}
                        <Button disabled={processing}>Save password</Button>
                    </>
                )}
            </Form>
        </SignedOutPage>
    );
}
