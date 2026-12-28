import { Link, usePoll } from '@inertiajs/react';
import { DevicePage, formatDuration, muted } from '@/ui';

interface CheckIn {
    id: number;
    time: string;
    screen: string;
    trigger: string | null;
    special_function: string;
    passed_over: { screen: string; reason: string }[];
    refresh_rate: number;
    battery_percent: number | null;
    wifi_signal: number | null;
}

interface Props {
    device: { id: string; name: string };
    day: string;
    older: string;
    newer: string | null;
    check_ins: CheckIn[];
}

export default function Timeline({ device, day, older, newer, check_ins }: Props) {
    usePoll(10_000);

    return (
        <DevicePage title="Timeline" device={device}>
            <section aria-labelledby="day" className="flex flex-col gap-4 text-sm">
                <div className="flex flex-wrap items-baseline justify-between gap-x-6 gap-y-2">
                    <h2 id="day" className="text-lg font-medium">
                        {day}
                    </h2>
                    <div className="flex gap-5">
                        <Link href="?" data={{ date: older }} className="underline underline-offset-4">
                            Older
                        </Link>
                        {newer && (
                            <Link href="?" data={{ date: newer }} className="underline underline-offset-4">
                                Newer
                            </Link>
                        )}
                    </div>
                </div>

                {check_ins.length === 0 ? (
                    <p className={muted}>
                        This device didn&apos;t check in on this day. Check-ins are kept for 30 days.
                    </p>
                ) : (
                    <ol className="flex flex-col divide-y divide-stone-900/10 dark:divide-white/10">
                        {check_ins.map((checkIn) => (
                            <li key={checkIn.id} className="flex gap-6 py-3">
                                <time className={`w-10 shrink-0 ${muted}`}>{checkIn.time}</time>
                                <div className="flex min-w-0 flex-col gap-1 wrap-anywhere">
                                    <span className="font-medium">{checkIn.screen}</span>
                                    <span className={muted}>{describe(checkIn)}</span>
                                    {checkIn.passed_over.map(({ screen, reason }, index) => (
                                        <span key={index} className={muted}>
                                            Passed over {screen}: {reason}
                                        </span>
                                    ))}
                                </div>
                            </li>
                        ))}
                    </ol>
                )}
            </section>
        </DevicePage>
    );
}

// What the firmware says woke a device. An X calls its button EXT0, and older boards EXT1...
const triggers: Record<string, string> = {
    timer: 'Woke on time',
    button: 'Button pressed',
    EXT0: 'Button pressed',
    EXT1: 'Button pressed',
    powercycle: 'Restarted',
};

const buttonActions: Record<string, string> = {
    identify: 'Asked for its ID',
    sleep: 'Asked to sleep',
    add_wifi: 'Asked to add Wi-Fi',
    restart_playlist: 'Asked to start the playlist again',
    next_page: 'Asked for the next page',
    rewind: 'Asked for the previous screen',
    guest_mode: 'Asked to turn guest mode on or off',
    toggle_hold: 'Asked to keep or stop keeping one screen',
    send_to_me: 'Asked to email the screen',
};

function describe({ trigger, special_function, refresh_rate, battery_percent }: CheckIn): string {
    return [
        buttonActions[special_function] ?? (trigger ? (triggers[trigger] ?? `Woke by ${trigger}`) : 'Checked in'),
        `told to sleep for ${formatDuration(refresh_rate)}`,
        battery_percent !== null && `battery at ${battery_percent}%`,
    ]
        .filter(Boolean)
        .join(', ');
}
