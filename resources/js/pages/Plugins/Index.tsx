import { Link, router, usePoll } from '@inertiajs/react';
import { CopyPlus, Download, FileCode, Pencil, Plus, RefreshCw, Trash2 } from 'lucide-react';
import type { ReactNode } from 'react';
import { describePlugin, PluginThumbnail } from '@/plugins';
import { Badge, buttonStyle, card, Menu, menuItem, muted, Page, PageHeader, row, TextButton } from '@/ui';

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
    /** The plugins that fill a screen. */
    screens: string[];
    /** The plugins that have a widget for the status bar. */
    widgets: string[];
    /** The plugins that wait for permission. */
    blocked: string[];
    approvals: Approval[];
}

export default function Index({ custom, installed, included, screens, widgets, blocked, approvals }: Props) {
    usePoll(10_000);

    const about = (name: string) => ({
        name,
        isScreen: screens.includes(name),
        isWidget: widgets.includes(name),
        isBlocked: blocked.includes(name),
    });

    return (
        <Page title="Plugins">
            <PageHeader title="Plugins" hint="Everything that can go on a screen or in the status bar.">
                <Link href="/installed-plugins/create" className={buttonStyle('secondary')}>
                    <Plus />
                    Install
                </Link>
                <Link href="/custom-plugins/create" className={buttonStyle()}>
                    <FileCode />
                    Write a plugin
                </Link>
            </PageHeader>

            {custom.length > 0 && (
                <Section title="Yours">
                    {custom.map((name) => (
                        <PluginCard key={name} {...about(name)}>
                            <Link href={`/custom-plugins/${name}/edit`} {...menuItem}>
                                <Pencil />
                                Edit
                            </Link>
                        </PluginCard>
                    ))}
                </Section>
            )}
            {installed.length > 0 && (
                <Section title="Installed">
                    {installed.map(({ name, version, commit }) => (
                        <PluginCard key={name} {...about(name)} detail={`${version}, commit ${commit.slice(0, 7)}`}>
                            <Link href="/installed-plugins/create" data={{ source: name }} {...menuItem}>
                                <RefreshCw />
                                Check for updates
                            </Link>
                            <button type="button" onClick={() => remove(name)} {...menuItem}>
                                <Trash2 />
                                Remove
                            </button>
                        </PluginCard>
                    ))}
                </Section>
            )}
            <Section title="Included">
                {included.map((name) => (
                    <PluginCard key={name} {...about(name)} />
                ))}
            </Section>

            {approvals.length > 0 && <Approvals approvals={approvals} />}
        </Page>
    );
}

function remove(name: string) {
    if (confirm(`Remove ${name}? This also takes it out of every playlist.`)) {
        router.delete(`/installed-plugins/${name}`, { preserveScroll: true });
    }
}

function Section({ title, children }: { title: string; children: ReactNode }) {
    return (
        <section aria-label={title} className="flex flex-col gap-3">
            <h2 className="text-base font-medium">{title}</h2>
            <ul className="grid grid-cols-2 gap-4 sm:grid-cols-3 lg:grid-cols-4">{children}</ul>
        </section>
    );
}

function PluginCard({
    name,
    detail,
    isScreen,
    isWidget,
    isBlocked,
    children,
}: {
    name: string;
    detail?: string;
    isScreen: boolean;
    isWidget: boolean;
    isBlocked: boolean;
    /** What else its menu has. */
    children?: ReactNode;
}) {
    const title = describePlugin(name);

    return (
        // Lets the menu reach past its card...
        <li className={`flex flex-col ${card} overflow-visible!`}>
            <div className="overflow-hidden rounded-t-xl border-b border-stone-900/10 dark:border-white/10">
                {isScreen ? (
                    <PluginThumbnail name={name} isBlocked={isBlocked} />
                ) : (
                    <div className="flex aspect-5/3 items-center justify-center bg-stone-50 dark:bg-stone-950">
                        <Badge>Status bar only</Badge>
                    </div>
                )}
            </div>
            <div className="flex grow items-start justify-between gap-1 py-2 pr-1.5 pl-3.5">
                <div className="flex min-w-0 flex-col gap-1 pt-1.5 wrap-anywhere">
                    <h3 className="font-medium">{title}</h3>
                    {detail && <span className={muted}>{detail}</span>}
                    {isScreen && isWidget && <span className={muted}>Also in the status bar</span>}
                </div>
                <Menu label={`More for ${title}`}>
                    {children}
                    <Link href="/custom-plugins/create" data={{ from: name }} {...menuItem}>
                        <CopyPlus />
                        Make your own copy
                    </Link>
                    <a href={`/plugin-files/${name}`} {...menuItem}>
                        <Download />
                        Download
                    </a>
                </Menu>
            </div>
        </li>
    );
}

function Approvals({ approvals }: { approvals: Approval[] }) {
    return (
        <section aria-labelledby="approvals" className="flex flex-col gap-3">
            <h2 id="approvals" className="text-base font-medium">
                Permissions
            </h2>
            <ul className={`divide-y divide-stone-900/10 dark:divide-white/10 ${card}`}>
                {approvals.map(({ plugin, permissions }) => (
                    <li key={plugin} className={row}>
                        <div className="flex min-w-0 flex-col gap-0.5 wrap-anywhere">
                            <span className="font-medium">{describePlugin(plugin)}</span>
                            <span className={muted}>{describePermissions(permissions)}</span>
                        </div>
                        <TextButton
                            onClick={() => router.delete(`/plugins/${plugin}/approval`, { preserveScroll: true })}
                        >
                            Stop allowing<span className="sr-only"> {describePlugin(plugin)}</span>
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
