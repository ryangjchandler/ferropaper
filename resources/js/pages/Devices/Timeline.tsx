import { Link, usePoll } from '@inertiajs/react';
import { ChevronLeft, ChevronRight } from 'lucide-react';
import { buttonStyle, card, DevicePage, formatDuration, muted, pluralize } from '@/ui';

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
            <section aria-labelledby="day" className="flex flex-col gap-4">
                <div className="flex flex-wrap items-center justify-between gap-x-6 gap-y-2">
                    <h2 id="day" className="text-base font-medium">
                        {day}
                    </h2>
                    <div className="flex gap-2">
                        <Link href="?" data={{ date: older }} className={buttonStyle('secondary')}>
                            <ChevronLeft />
                            Older
                        </Link>
                        {newer && (
                            <Link href="?" data={{ date: newer }} className={buttonStyle('secondary')}>
                                Newer
                                <ChevronRight />
                            </Link>
                        )}
                    </div>
                </div>

                {check_ins.length === 0 ? (
                    <p className={muted}>
                        This device didn&apos;t check in on this day. Check-ins are kept for 30 days.
                    </p>
                ) : (
                    <ol className={`divide-y divide-stone-900/10 dark:divide-white/10 ${card}`}>
                        {check_ins.map((checkIn) => (
                            <li key={checkIn.id} className="flex gap-4 px-5 py-3 sm:gap-6">
                                <time className={`w-10 shrink-0 ${muted}`}>{checkIn.time}</time>
                                <div className="flex min-w-0 flex-col gap-1 wrap-anywhere">
                                    <span className="font-medium">{checkIn.screen}</span>
                                    <span className={muted}>{describe(checkIn)}</span>
                                    {checkIn.passed_over.length > 0 && (
                                        <details className={muted}>
                                            <summary className="cursor-pointer">
                                                Passed over {pluralize(checkIn.passed_over.length, 'screen')}
                                            </summary>
                                            <ul className="flex flex-col gap-1 pt-1.5 pl-4">
                                                {checkIn.passed_over.map(({ screen, reason }, index) => (
                                                    <li key={index}>
                                                        {screen}: {reason}
                                                    </li>
                                                ))}
                                            </ul>
                                        </details>
                                    )}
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
