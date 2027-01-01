import { Form } from '@inertiajs/react';
import { Button, Field, inputStyle, panel, SignedOutPage } from '@/ui';

export default function EnterCode() {
    return (
        <SignedOutPage
            title="Enter your code"
            hint="Lost your phone? Enter one of your recovery codes instead. Each works once."
        >
            <Form
                action="/login/code"
                method="post"
                resetOnError
                className={`flex w-full max-w-sm flex-col gap-5 ${panel}`}
            >
                {({ errors, processing }) => (
                    <>
                        <Field label="Code" error={errors.code} hint="From your authenticator app.">
                            {(props) => (
                                <input
                                    {...props}
                                    name="code"
                                    required
                                    autoFocus
                                    autoComplete="one-time-code"
                                    autoCapitalize="none"
                                    spellCheck={false}
                                    className={inputStyle}
                                />
                            )}
                        </Field>
                        <Button disabled={processing}>Sign in</Button>
                    </>
                )}
            </Form>
        </SignedOutPage>
    );
}
