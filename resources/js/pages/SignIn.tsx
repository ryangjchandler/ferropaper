import { Form, Head } from '@inertiajs/react';
import { Button, Field, inputStyle, Logo, muted, panel } from '@/ui';

export default function SignIn() {
    return (
        <main className="flex min-h-screen flex-col items-center justify-center gap-8 bg-stone-100 px-4 py-10 text-sm text-stone-900 dark:bg-stone-950 dark:text-stone-100">
            <Head title="Sign in" />

            <h1 className="flex items-center gap-2.5 font-serif text-3xl">
                <Logo className="size-7" />
                Ferropaper
            </h1>
            <Form
                action="/login"
                method="post"
                resetOnError={['password']}
                className={`flex w-full max-w-sm flex-col gap-5 ${panel}`}
            >
                {({ errors, processing }) => (
                    <>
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
            <p className={`max-w-sm text-center ${muted}`}>
                First time here? The server&apos;s log has your username and password.
            </p>
        </main>
    );
}
