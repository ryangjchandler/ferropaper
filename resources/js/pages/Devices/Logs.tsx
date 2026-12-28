import { Link, usePoll } from '@inertiajs/react';
import { Badge, DevicePage, muted } from '@/ui';

interface Entry {
    id: number;
    source: 'device' | 'plugin';
    message: string;
    details: Record<string, unknown>;
    time: string;
}

interface Props {
    device: { id: string; name: string };
    source: Entry['source'] | null;
    entries: Entry[];
}

const filters = [
    { label: 'Everything', value: null },
    { label: 'Device', value: 'device' },
    { label: 'Plugins', value: 'plugin' },
];

export default function Logs({ device, source, entries }: Props) {
    usePoll(10_000);

    return (
        <DevicePage title="Logs" device={device}>
            <section aria-labelledby="logs" className="flex flex-col gap-4 text-sm">
                <div className="flex flex-wrap items-baseline justify-between gap-x-6 gap-y-2">
                    <h2 id="logs" className="text-lg font-medium">
                        What went wrong
                    </h2>
                    <div className="flex gap-5">
                        {filters.map(({ label, value }) => (
                            <Link
                                key={label}
                                href={`/devices/${device.id}/logs`}
                                data={value ? { source: value } : {}}
                                aria-current={source === value ? 'true' : undefined}
                                className="underline-offset-4 hover:underline aria-[current=true]:underline"
                            >
                                {label}
                            </Link>
                        ))}
                    </div>
                </div>

                {entries.length === 0 ? (
                    <p className={muted}>Nothing in the last two weeks.</p>
                ) : (
                    <ol className="flex flex-col divide-y divide-stone-900/10 dark:divide-white/10">
                        {entries.map((entry) => (
                            <li key={entry.id} className="flex flex-col gap-1.5 py-3">
                                <div className="flex flex-wrap items-center gap-3">
                                    <time className={muted}>{entry.time}</time>
                                    <Badge>{entry.source === 'device' ? 'Device' : String(entry.details.plugin)}</Badge>
                                </div>
                                <span className="whitespace-pre-wrap wrap-anywhere">{entry.message}</span>
                                {entry.source === 'device' && (
                                    <details>
                                        <summary className={`cursor-pointer ${muted}`}>Details</summary>
                                        <pre className="mt-2 overflow-x-auto font-mono text-xs">
                                            {JSON.stringify(entry.details, null, 2)}
                                        </pre>
                                    </details>
                                )}
                            </li>
                        ))}
                    </ol>
                )}
            </section>
        </DevicePage>
    );
}
