import { router } from '@inertiajs/react';
import { useState } from 'react';
import { Editor } from '@/editor';
import { type PermissionRequest, PermissionPrompt } from '@/plugins';
import {
    BackLink,
    Button,
    buttonStyle,
    ErrorText,
    formatDuration,
    muted,
    Page,
    PageHeader,
    panel,
    Select,
    useUnsavedWarning,
} from '@/ui';

interface Run {
    image: string | null;
    problem: string | null;
    is_skip: boolean;
    messages: { level: string; text: string }[];
    data: string | null;
    refreshes_at: string | null;
    milliseconds: number;
}

interface Props {
    name: string;
    code: string;
    layout: string;
    has_widget: boolean;
    has_screen: boolean;
    /** Whether the preview is of its widget. */
    is_widget: boolean;
    permission_request: PermissionRequest | null;
    /** Missing until the plugin has run. */
    run?: Run;
}

const layouts = [
    { label: 'Whole screen', value: 'full' },
    { label: 'Left half', value: '1Lx1R' },
    { label: 'Top half', value: '1Tx1B' },
    { label: 'Quarter', value: '2x2' },
];

export default function Edit({
    name,
    code: saved,
    layout,
    has_widget,
    has_screen,
    is_widget,
    permission_request,
    run,
}: Props) {
    const [code, setCode] = useState(saved);
    const [isSaving, setIsSaving] = useState(false);
    const [error, setError] = useState<string>();
    const url = `/custom-plugins/${name}`;
    const isChanged = code !== saved;

    useUnsavedWarning(isChanged && !isSaving, `${url}/edit`);

    function save() {
        router.put(
            url,
            { code },
            {
                preserveScroll: true,
                preserveState: true,
                onStart: () => setIsSaving(true),
                onSuccess: () => setError(undefined),
                onError: (errors) => setError(errors.code),
                onFinish: () => setIsSaving(false),
            },
        );
    }

    return (
        <Page title={name}>
            <div className="flex flex-col gap-3">
                <BackLink href="/plugins">Plugins</BackLink>
                <PageHeader title={name}>
                    <span role="status" className={`mr-2 ${muted}`}>
                        {isSaving ? 'Saving' : isChanged ? 'Not saved yet' : 'Saved'}
                    </span>
                    <a href={`/plugin-files/${name}`} className={buttonStyle('secondary')}>
                        Download
                    </a>
                    <Button
                        type="button"
                        look="danger"
                        onClick={() => {
                            if (confirm(`Delete ${name}? This also takes it out of every playlist.`)) {
                                setCode(saved);
                                router.delete(url);
                            }
                        }}
                    >
                        Delete
                    </Button>
                    <Button type="button" onClick={save} disabled={isSaving || !isChanged}>
                        Save
                    </Button>
                </PageHeader>
            </div>
            {error && <ErrorText>{error}</ErrorText>}

            {permission_request && <PermissionPrompt plugin={name} request={permission_request} />}

            <div className="grid grid-cols-1 gap-6 lg:grid-cols-2">
                <div className="h-[70vh] min-w-0 rounded-xl shadow-sm ring-1 ring-stone-900/10 dark:ring-white/10">
                    <Editor initial={saved} onChange={setCode} onSave={save} />
                </div>
                <section aria-label="Preview" className="flex min-w-0 flex-col gap-4">
                    <div className="flex flex-wrap items-center justify-between gap-x-5 gap-y-2">
                        <label className="flex items-center gap-2">
                            <span className={muted}>Preview</span>
                            <Select
                                value={is_widget ? 'widget' : layout}
                                onChange={(event) =>
                                    router.get(
                                        `${url}/edit`,
                                        event.target.value === 'widget'
                                            ? { widget: true }
                                            : { layout: event.target.value },
                                        { preserveState: true, preserveScroll: true, replace: true },
                                    )
                                }
                                className="w-44"
                            >
                                {has_screen &&
                                    layouts.map(({ label, value }) => (
                                        <option key={value} value={value}>
                                            {label}
                                        </option>
                                    ))}
                                {has_widget && <option value="widget">Status bar</option>}
                            </Select>
                        </label>
                        <Button type="button" look="secondary" onClick={() => router.reload({ only: ['run'] })}>
                            Run again
                        </Button>
                    </div>
                    {run ? (
                        <Results run={run} isWaiting={permission_request !== null} />
                    ) : (
                        <p className={muted}>Running</p>
                    )}
                    <p className={muted}>
                        This runs what you last saved, with its default settings.{' '}
                        {is_widget && 'The battery and Wi-Fi are examples. '}
                        Devices use a change as soon as you save it.
                    </p>
                </section>
            </div>
        </Page>
    );
}

function Results({ run, isWaiting }: { run: Run; isWaiting: boolean }) {
    const { image, problem, is_skip, messages, data, refreshes_at, milliseconds } = run;

    return (
        <>
            {image && (
                <img
                    src={image}
                    alt="What the plugin draws"
                    className="w-full rounded-lg ring-1 ring-stone-900/10 dark:ring-white/10"
                />
            )}
            {problem && !isWaiting && (
                <div
                    role="alert"
                    className={`rounded-lg p-3 wrap-anywhere ${
                        is_skip
                            ? 'bg-stone-200 dark:bg-stone-800'
                            : 'bg-red-100 text-red-950 dark:bg-red-950 dark:text-red-100'
                    }`}
                >
                    {is_skip ? `Skipped: ${problem}` : problem}
                </div>
            )}
            {!isWaiting && (
                <p className={muted}>
                    Took {milliseconds} ms.{' '}
                    {refreshes_at &&
                        `In a playlist, it fetches again after ${formatDuration(
                            // Rounds up what passed since it ran...
                            Math.ceil((Date.parse(refreshes_at) - Date.now()) / 1000 + 5),
                        )}.`}
                </p>
            )}
            {messages.length > 0 && (
                <section aria-label="Console" className={`flex flex-col gap-2 ${panel}`}>
                    <h2 className="font-medium">Console</h2>
                    <ul className="flex max-h-60 flex-col gap-1 overflow-y-auto font-mono text-xs wrap-anywhere whitespace-pre-wrap">
                        {messages.map(({ level, text }, index) => (
                            <li key={index} className={levelStyles[level]}>
                                {(level === 'warn' || level === 'error') && <span className="sr-only">{level}: </span>}
                                {text}
                            </li>
                        ))}
                    </ul>
                </section>
            )}
            {data !== null && (
                <details className={panel}>
                    <summary className="cursor-pointer font-medium">Data</summary>
                    <pre className="max-h-80 overflow-auto pt-3 text-xs wrap-anywhere whitespace-pre-wrap">{data}</pre>
                </details>
            )}
        </>
    );
}

const levelStyles: Record<string, string> = {
    warn: 'text-amber-800 dark:text-amber-300',
    error: 'text-red-700 dark:text-red-400',
};
