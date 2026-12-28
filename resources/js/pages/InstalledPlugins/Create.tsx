import { Form, Head, Link } from '@inertiajs/react';
import { PermissionList, type PermissionRequest } from '@/plugins';

interface Line {
    kind: 'same' | 'added' | 'removed' | 'gap';
    number: number | null;
    parts: { kind: keyof typeof partStyles | null; text: string }[];
}

interface Review {
    name: string;
    version: string;
    commit: string;
    sha256: string;
    filename: string;
    permissions: PermissionRequest;
    installed_version: string | null;
    is_installed: boolean;
    is_replaced: boolean;
    lines: Line[];
}

interface Props {
    source: string;
    review: Review | null;
    plugins: string[];
    error: string | null;
}

const buttonStyle =
    'cursor-pointer rounded-lg bg-stone-900 px-4 py-2 font-medium text-white hover:bg-stone-700 disabled:opacity-60 dark:bg-stone-100 dark:text-stone-900 dark:hover:bg-white';

export default function Create({ source, review, plugins, error }: Props) {
    return (
        <>
            <Head title="Install a plugin" />

            <div className="min-h-screen bg-stone-100 px-6 py-10 text-stone-900 sm:py-16 dark:bg-stone-950 dark:text-stone-100">
                <main className="mx-auto flex max-w-5xl flex-col gap-10 text-sm">
                    <div className="flex flex-col gap-3">
                        <Link href="/" className="self-start underline underline-offset-4">
                            Back to devices
                        </Link>
                        <h1 className="font-serif text-4xl">Install a plugin</h1>
                    </div>

                    <SourceForm key={source} source={source} error={error} />

                    {plugins.length > 0 && <Choices plugins={plugins} />}

                    {review && <ReviewSection review={review} />}
                </main>
            </div>
        </>
    );
}

function SourceForm({ source, error }: { source: string; error: string | null }) {
    return (
        <Form action="/installed-plugins/create" method="get" className="flex flex-col gap-1.5">
            {({ processing }) => (
                <>
                    <label htmlFor="source" className="font-medium">
                        GitHub repository
                    </label>
                    <div className="flex flex-wrap gap-3">
                        <input
                            id="source"
                            name="source"
                            type="text"
                            required
                            defaultValue={source}
                            placeholder="someone/trains"
                            autoComplete="off"
                            autoCapitalize="none"
                            spellCheck={false}
                            aria-invalid={error !== null}
                            aria-describedby={error === null ? undefined : 'source-error'}
                            className="min-w-0 flex-1 basis-64 rounded-lg bg-white px-3 py-2 text-base ring-1 ring-stone-900/20 dark:bg-stone-900 dark:ring-white/20"
                        />
                        <button type="submit" disabled={processing} className={buttonStyle}>
                            Review
                        </button>
                    </div>
                    {error && (
                        <p id="source-error" role="alert" className="text-red-700 dark:text-red-400">
                            {error}
                        </p>
                    )}
                </>
            )}
        </Form>
    );
}

function Choices({ plugins }: { plugins: string[] }) {
    return (
        <section aria-labelledby="choices" className="flex flex-col gap-3">
            <h2 id="choices" className="text-lg font-medium">
                Choose a plugin
            </h2>
            <ul className="flex flex-col divide-y divide-stone-900/10 dark:divide-white/10">
                {plugins.map((name) => (
                    <li key={name} className="flex items-baseline justify-between gap-4 py-3">
                        <span className="min-w-0 font-medium wrap-anywhere">{name}</span>
                        <Link
                            href="/installed-plugins/create"
                            data={{ source: name }}
                            className="underline underline-offset-4"
                        >
                            Review<span className="sr-only"> {name}</span>
                        </Link>
                    </li>
                ))}
            </ul>
        </section>
    );
}

function ReviewSection({ review }: { review: Review }) {
    const { name, version, commit, filename, permissions, installed_version, is_installed, is_replaced } = review;
    const asksForNothing = [permissions.hosts, permissions.addresses, permissions.secrets].every(
        (asked) => asked.length === 0,
    );

    return (
        <section aria-labelledby="review" className="flex flex-col gap-6">
            <div className="flex flex-col gap-1">
                <h2 id="review" className="text-lg font-medium wrap-anywhere">
                    {name}
                </h2>
                <p className="text-stone-600 wrap-anywhere dark:text-stone-400">
                    {installed_version !== null && installed_version !== version && `${installed_version} → `}
                    {version} ·{' '}
                    <a
                        href={`https://github.com/${name.split('/', 2).join('/')}/blob/${commit}/${filename}`}
                        target="_blank"
                        rel="noreferrer"
                        className="underline underline-offset-4"
                    >
                        Commit {commit.slice(0, 7)}
                    </a>
                </p>
            </div>

            {is_replaced && (
                <p
                    role="alert"
                    className="max-w-prose rounded-xl bg-amber-100 p-4 text-amber-950 dark:bg-amber-950 dark:text-amber-100"
                >
                    {version} points to a different commit than when you installed it. Releases don&apos;t normally
                    change, so check with the author before you update.
                </p>
            )}

            <div className="flex flex-col gap-2">
                <h3 className="font-medium">Permissions</h3>
                {asksForNothing ? <p>It doesn&apos;t contact anything.</p> : <PermissionList {...permissions} />}
            </div>

            {is_installed ? (
                <p>You have the latest release.</p>
            ) : (
                <>
                    <Code review={review} />
                    <InstallForm review={review} />
                </>
            )}
        </section>
    );
}

const lineStyles = {
    same: '',
    added: 'bg-green-100 dark:bg-green-950',
    removed: 'bg-red-100 dark:bg-red-950',
};

const partStyles = {
    keyword: 'text-purple-700 dark:text-purple-300',
    string: 'text-teal-800 dark:text-teal-300',
    number: 'text-orange-800 dark:text-orange-300',
    comment: 'text-stone-600 dark:text-stone-400',
    tag: 'text-blue-700 dark:text-blue-300',
    attribute: 'text-amber-800 dark:text-amber-300',
};

function Code({ review: { filename, installed_version, lines } }: { review: Review }) {
    return (
        <div className="flex flex-col gap-2">
            <h3 className="font-medium">
                {installed_version === null ? filename : `Changes since ${installed_version}`}
            </h3>
            {lines.length === 0 ? (
                <p>The code is the same.</p>
            ) : (
                // Long lines wrap, so that nothing can hide off to the side...
                <div className="rounded-xl bg-white py-3 font-mono text-xs/5 shadow-sm ring-1 ring-stone-900/10 dark:bg-stone-900 dark:ring-white/10">
                    {lines.map(({ kind, number, parts }, index) =>
                        kind === 'gap' ? (
                            <div
                                key={index}
                                className="my-2 border-t border-dashed border-stone-900/20 dark:border-white/20"
                            >
                                <span className="sr-only">Unchanged lines left out</span>
                            </div>
                        ) : (
                            <div key={index} className={`flex gap-3 pr-4 ${lineStyles[kind]}`}>
                                <span
                                    aria-hidden="true"
                                    className="w-10 shrink-0 text-right text-stone-500 select-none dark:text-stone-400"
                                >
                                    {number}
                                </span>
                                <span aria-hidden="true" className="w-2 shrink-0 select-none">
                                    {kind === 'added' ? '+' : kind === 'removed' ? '−' : ''}
                                </span>
                                <code className="min-w-0 whitespace-pre-wrap wrap-anywhere">
                                    {kind !== 'same' && <span className="sr-only">{kind}: </span>}
                                    {parts.length === 0
                                        ? ' '
                                        : parts.map(({ kind: part, text }, position) => (
                                              <span key={position} className={part ? partStyles[part] : undefined}>
                                                  {text}
                                              </span>
                                          ))}
                                </code>
                            </div>
                        ),
                    )}
                </div>
            )}
        </div>
    );
}

function InstallForm({ review }: { review: Review }) {
    const isUpdate = review.installed_version !== null;

    return (
        <Form action="/installed-plugins" method="post" className="flex flex-col gap-3">
            {({ errors, processing }) => (
                <>
                    <input type="hidden" name="source" value={review.name} />
                    <input type="hidden" name="commit" value={review.commit} />
                    <input type="hidden" name="sha256" value={review.sha256} />
                    <p className="max-w-prose text-stone-600 dark:text-stone-400">
                        {isUpdate ? 'Updating' : 'Installing'} allows the permissions above and saves exactly this code.
                        It only changes when you update it.
                    </p>
                    {errors.source && (
                        <p role="alert" className="text-red-700 dark:text-red-400">
                            {errors.source}
                        </p>
                    )}
                    <button type="submit" disabled={processing} className={`self-start ${buttonStyle}`}>
                        {isUpdate ? `Update to ${review.version}` : `Install ${review.version}`}
                    </button>
                </>
            )}
        </Form>
    );
}
