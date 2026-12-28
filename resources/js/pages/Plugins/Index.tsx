import { Link, router, usePoll } from '@inertiajs/react';
import { describePlugin } from '@/plugins';
import { Badge, muted, Page, TextButton } from '@/ui';

interface Approval {
    plugin: string;
    permissions: { hosts: string[]; addresses?: string[]; secrets: Record<string, string> };
}

interface InstalledPlugin {
    name: string;
    version: string;
    commit: string;
}

interface Props {
    custom: string[];
    installed: InstalledPlugin[];
    included: string[];
    /** The plugins that have a widget for the status bar. */
    widgets: string[];
    approvals: Approval[];
}

export default function Index({ custom, installed, included, widgets, approvals }: Props) {
    usePoll(10_000);

    return (
        <Page title="Plugins">
            <CustomPlugins custom={custom} widgets={widgets} />
            <InstalledPlugins installed={installed} widgets={widgets} />
            <IncludedPlugins included={included} widgets={widgets} />
            {approvals.length > 0 && <Approvals approvals={approvals} />}
        </Page>
    );
}

function WidgetBadge() {
    return (
        <span className="ml-2">
            <Badge>Status bar</Badge>
        </span>
    );
}

function CustomPlugins({ custom, widgets }: { custom: string[]; widgets: string[] }) {
    return (
        <section aria-labelledby="custom" className="flex flex-col gap-3">
            <div className="flex items-baseline justify-between gap-4">
                <h2 id="custom" className="text-lg font-medium">
                    Your plugins
                </h2>
                <Link href="/custom-plugins/create" className="text-sm underline underline-offset-4">
                    Write a plugin
                </Link>
            </div>
            {custom.length === 0 ? (
                <p className={`text-sm ${muted}`}>Plugins you write or upload appear here.</p>
            ) : (
                <ul className="flex flex-col divide-y divide-stone-900/10 text-sm dark:divide-white/10">
                    {custom.map((name) => (
                        <li key={name} className="flex flex-wrap items-baseline justify-between gap-x-4 gap-y-2 py-3">
                            <span className="min-w-0 font-medium wrap-anywhere">
                                {describePlugin(name)}
                                {widgets.includes(name) && <WidgetBadge />}
                            </span>
                            <div className="flex gap-5">
                                <Link href={`/custom-plugins/${name}/edit`} className="underline underline-offset-4">
                                    Edit<span className="sr-only"> {name}</span>
                                </Link>
                                <DownloadLink name={name} />
                            </div>
                        </li>
                    ))}
                </ul>
            )}
        </section>
    );
}

function IncludedPlugins({ included, widgets }: { included: string[]; widgets: string[] }) {
    return (
        <section aria-labelledby="included" className="flex flex-col gap-3">
            <h2 id="included" className="text-lg font-medium">
                Included plugins
            </h2>
            <ul className="flex flex-col divide-y divide-stone-900/10 text-sm dark:divide-white/10">
                {included.map((name) => (
                    <li key={name} className="flex flex-wrap items-baseline justify-between gap-x-4 gap-y-2 py-3">
                        <span className="font-medium">
                            {describePlugin(name)}
                            {widgets.includes(name) && <WidgetBadge />}
                        </span>
                        <div className="flex gap-5">
                            <CopyLink name={name} />
                            <DownloadLink name={name} />
                        </div>
                    </li>
                ))}
            </ul>
        </section>
    );
}

function CopyLink({ name }: { name: string }) {
    return (
        <Link href="/custom-plugins/create" data={{ from: name }} className="underline underline-offset-4">
            Copy<span className="sr-only"> {name}</span>
        </Link>
    );
}

function DownloadLink({ name }: { name: string }) {
    return (
        <a href={`/plugin-files/${name}`} className="underline underline-offset-4">
            Download<span className="sr-only"> {name}</span>
        </a>
    );
}

function InstalledPlugins({ installed, widgets }: { installed: InstalledPlugin[]; widgets: string[] }) {
    function remove(name: string) {
        if (confirm(`Remove ${name}? This also takes it out of every playlist.`)) {
            router.delete(`/installed-plugins/${name}`, { preserveScroll: true });
        }
    }

    return (
        <section aria-labelledby="installed" className="flex flex-col gap-3">
            <div className="flex items-baseline justify-between gap-4">
                <h2 id="installed" className="text-lg font-medium">
                    Installed plugins
                </h2>
                <Link href="/installed-plugins/create" className="text-sm underline underline-offset-4">
                    Install a plugin
                </Link>
            </div>
            {installed.length === 0 ? (
                <p className={`text-sm ${muted}`}>Plugins you install from GitHub appear here.</p>
            ) : (
                <ul className="flex flex-col divide-y divide-stone-900/10 text-sm dark:divide-white/10">
                    {installed.map(({ name, version, commit }) => (
                        <li key={name} className="flex flex-wrap items-baseline justify-between gap-x-4 gap-y-2 py-3">
                            <div className="flex min-w-0 flex-col gap-1 wrap-anywhere">
                                <span className="font-medium">
                                    {name}
                                    {widgets.includes(name) && <WidgetBadge />}
                                </span>
                                <span className={muted}>
                                    {version} · Commit {commit.slice(0, 7)}
                                </span>
                            </div>
                            <div className="flex flex-wrap gap-x-5 gap-y-2">
                                <Link
                                    href="/installed-plugins/create"
                                    data={{ source: name }}
                                    className="underline underline-offset-4"
                                >
                                    Check for updates<span className="sr-only"> to {name}</span>
                                </Link>
                                <CopyLink name={name} />
                                <DownloadLink name={name} />
                                <TextButton onClick={() => remove(name)}>
                                    Remove<span className="sr-only"> {name}</span>
                                </TextButton>
                            </div>
                        </li>
                    ))}
                </ul>
            )}
        </section>
    );
}

function Approvals({ approvals }: { approvals: Approval[] }) {
    return (
        <section aria-labelledby="approvals" className="flex flex-col gap-3">
            <h2 id="approvals" className="text-lg font-medium">
                Allowed plugins
            </h2>
            <ul className="flex flex-col divide-y divide-stone-900/10 text-sm dark:divide-white/10">
                {approvals.map(({ plugin, permissions }) => (
                    <li key={plugin} className="flex items-baseline justify-between gap-4 py-3">
                        <div className="flex min-w-0 flex-col gap-1 wrap-anywhere">
                            <span className="font-medium">{describePlugin(plugin)}</span>
                            <span className={muted}>{describePermissions(permissions)}</span>
                        </div>
                        <TextButton
                            onClick={() => router.delete(`/plugins/${plugin}/approval`, { preserveScroll: true })}
                        >
                            Remove<span className="sr-only"> permission for {describePlugin(plugin)}</span>
                        </TextButton>
                    </li>
                ))}
            </ul>
        </section>
    );
}

function describePermissions({ hosts, addresses = [], secrets }: Approval['permissions']): string {
    const contacts = hosts.length > 0 && `Contacts ${hosts.join(', ')}.`;
    const entered = addresses.length > 0 && `Contacts any address entered as its ${addresses.join(' or ')} setting.`;
    const sends = Object.entries(secrets).map(([secret, host]) => `Sends ${secret} to ${host}.`);

    return [contacts, entered, ...sends].filter(Boolean).join(' ');
}
