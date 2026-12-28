import { useForm } from '@inertiajs/react';
import { useState } from 'react';
import { describePlugin } from '@/plugins';
import { Button, ErrorText, Field, inputStyle, muted, Page, panel } from '@/ui';

export default function Create({ from, plugins }: { from: string | null; plugins: string[] }) {
    const [file, setFile] = useState<File | null>(null);
    const form = useForm({ name: from ? suggestName(from, plugins) : '', from: from ?? '' });

    async function submit() {
        const code = await file?.text();

        form.transform(({ name, from }) => ({ name, from: from || null, code }));
        form.post('/custom-plugins');
    }

    return (
        <Page title="Write a plugin">
            <div className="flex flex-col gap-2">
                <h1 className="text-xl font-medium">Write a plugin</h1>
                <p className={`max-w-prose text-sm ${muted}`}>
                    Start from an example, copy another plugin or upload a file. You can edit it and see what it draws
                    on the next page.
                </p>
            </div>
            <form
                onSubmit={(event) => {
                    event.preventDefault();
                    void submit();
                }}
                className={`flex flex-col gap-5 text-sm ${panel}`}
            >
                <Field
                    label="Name"
                    error={form.errors.name}
                    hint="In lowercase, such as my-plugin."
                    className="sm:w-80"
                >
                    {(props) => (
                        <input
                            {...props}
                            required
                            value={form.data.name}
                            onChange={(event) => form.setData('name', event.target.value)}
                            autoComplete="off"
                            autoCapitalize="none"
                            spellCheck={false}
                            className={inputStyle}
                        />
                    )}
                </Field>
                <Field label="Start from" error={form.errors.from} className="sm:w-80">
                    {(props) => (
                        <select
                            {...props}
                            value={form.data.from}
                            disabled={file !== null}
                            onChange={(event) => form.setData('from', event.target.value)}
                            className={`${inputStyle} disabled:opacity-60`}
                        >
                            <option value="">An example</option>
                            {plugins.map((name) => (
                                <option key={name} value={name}>
                                    A copy of {describePlugin(name)}
                                </option>
                            ))}
                        </select>
                    )}
                </Field>
                <Field label="Or upload a file" hint="A .tsx or .jsx file of up to 256 KB." className="sm:w-80">
                    {(props) => (
                        <input
                            {...props}
                            type="file"
                            accept=".tsx,.jsx"
                            onChange={(event) => {
                                const chosen = event.target.files?.[0] ?? null;

                                setFile(chosen);
                                if (chosen && form.data.name === '') {
                                    form.setData('name', suggestName(chosen.name.replace(/\.[jt]sx$/, ''), plugins));
                                }
                            }}
                            className="file:mr-3 file:cursor-pointer file:rounded-lg file:border-0 file:bg-stone-200 file:px-3 file:py-2 file:font-medium dark:file:bg-stone-800 dark:file:text-stone-100"
                        />
                    )}
                </Field>
                {'code' in form.errors && <ErrorText>{String(form.errors.code)}</ErrorText>}
                <Button disabled={form.processing} className="self-start">
                    Create
                </Button>
            </form>
        </Page>
    );
}

/** A name that isn't taken, such as `my-weather`. */
function suggestName(name: string, plugins: string[]): string {
    const plain = (name.split('/').pop() ?? '')
        .toLowerCase()
        .replace(/[^a-z0-9]+/g, '-')
        .replace(/^-|-$/g, '');
    if (!plugins.includes(plain)) return plain;

    const mine = `my-${plain}`;
    if (!plugins.includes(mine)) return mine;

    let count = 2;
    while (plugins.includes(`${mine}-${count}`)) count += 1;

    return `${mine}-${count}`;
}
