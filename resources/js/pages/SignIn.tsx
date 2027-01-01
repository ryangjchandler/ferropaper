import { Form, usePage } from '@inertiajs/react';
import { Button, Field, inputStyle, panel, SignedOutPage } from '@/ui';

export default function SignIn() {
    // Such as that they took too long to enter a code...
    const { status } = usePage<{ status: string | null }>().props;

    return (
        <SignedOutPage title="Sign in" hint="First time here? The server’s log has your username and password.">
            <Form
                action="/login"
                method="post"
                resetOnError={['password']}
                className={`flex w-full max-w-sm flex-col gap-5 ${panel}`}
            >
                {({ errors, processing }) => (
                    <>
                        {status && <p role="status">{status}</p>}
                        <Field label="Username" error={errors.username}>
                            {(props) => (
                                <input
                                    {...props}
                                    name="username"
                                    required
                                    autoFocus
                                    autoComplete="username"
                                    autoCapitalize="none"
                                    spellCheck={false}
                                    className={inputStyle}
                                />
                            )}
                        </Field>
                        <Field label="Password" error={errors.password}>
                            {(props) => (
                                <input
                                    {...props}
                                    name="password"
                                    type="password"
                                    required
                                    autoComplete="current-password"
                                    className={inputStyle}
                                />
                            )}
                        </Field>
                        <label className="flex cursor-pointer items-center gap-2.5">
                            <input
                                type="checkbox"
                                name="remember"
                                value="true"
                                defaultChecked
                                className="size-4 accent-stone-900 dark:accent-stone-100"
                            />
                            Keep me signed in
                        </label>
                        <Button disabled={processing}>Sign in</Button>
                    </>
                )}
            </Form>
        </SignedOutPage>
    );
}
