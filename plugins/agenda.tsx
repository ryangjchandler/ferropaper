interface Agenda {
    events: Event[];
    /** How many calendars couldn't be read. */
    failed: number;
}

interface Event {
    title: string;
    location: string;
    startDay: string;
    lastDay: string;
    /** Empty for all-day events. */
    startTime: string;
    endTime: string;
    endsAt: number;
}

const dayLength = 24 * 60 * 60 * 1000;

export default definePlugin({
    refresh: 15 * 60,

    permissions: { addresses: ['calendars'] },

    settings: {
        calendars: {
            label: 'Calendar addresses',
            default: '',
            multiline: true,
            optional: true,
            format: 'url',
            hint: 'One ICS address for each line, such as the secret address of a Google, iCloud or Outlook calendar.',
        },
        view: {
            label: 'View',
            default: 'agenda',
            options: { agenda: 'Upcoming events', today: 'Today only', week: 'Week', month: 'Month' },
        },
        days: { label: 'Days ahead', default: 14, min: 1, max: 60, when: { view: 'agenda' } },
        weekStart: { label: 'Weeks start on', default: 'monday', options: { monday: 'Monday', sunday: 'Sunday' } },
        clock: {
            label: 'Times',
            default: '24',
            options: { '24': '24-hour, like 14:30', '12': '12-hour, like 2:30 pm' },
        },
        ignore: {
            label: 'Words to ignore',
            default: '',
            optional: true,
            hint: 'Leave out events with any of these words in their title, separated by commas.',
        },
    },

    async data({
        width,
        timezone,
        previous,
        settings: { calendars, view, days, weekStart, ignore },
    }): Promise<Agenda | null> {
        const addresses = calendars
            .split('\n')
            .map((address) => address.trim())
            .filter(Boolean);
        if (addresses.length === 0) return null;

        const [first, end] = range(view, date('now', '%Y-%m-%d'), weekStart, width, days);
        const window = {
            first: naive(first),
            end: naive(end),
            from: fromLocal(naive(first)),
            to: fromLocal(naive(end)),
        };
        const ignored = ignore
            .toLowerCase()
            .split(',')
            .map((word) => word.trim())
            .filter(Boolean);

        const found: Occurrence[] = [];
        let failed = 0;
        let reason = '';
        for (const address of addresses) {
            try {
                // Calendar apps hand out webcal addresses, which are ordinary web addresses underneath.
                const response = await fetch(address.replace(/^webcal:/i, 'https:'));
                if (!response.ok) throw new Error(`status ${response.status}`);

                found.push(...occurrences(await response.text(), window, timezone));
            } catch (error) {
                failed++;
                reason = error instanceof Error ? error.message : String(error);
            }
        }
        if (failed === addresses.length) {
            if (previous) return { ...previous, failed };
            throw new Error(`The calendar couldn't be read: ${reason}`);
        }

        const events: Event[] = found
            .filter(({ title }) => !ignored.some((word) => title.toLowerCase().includes(word)))
            .map(({ title, location, isAllDay, begins, ends }) => {
                if (isAllDay) {
                    const lastDay = iso(Math.max(begins, ends - dayLength)).slice(0, 10);

                    return {
                        title,
                        location,
                        startDay: iso(begins).slice(0, 10),
                        lastDay,
                        startTime: '',
                        endTime: '',
                        endsAt: fromLocal(naive(lastDay) + dayLength),
                    };
                }
                const last = iso(Math.max(begins, ends - 60 * 1000));

                return {
                    title,
                    location,
                    startDay: date(iso(begins), '%Y-%m-%d'),
                    lastDay: date(last, '%Y-%m-%d'),
                    startTime: date(iso(begins), '%H:%M'),
                    endTime: ends > begins ? date(iso(ends), '%H:%M') : '',
                    endsAt: ends,
                };
            })
            .sort((a, b) => `${a.startDay} ${a.startTime}`.localeCompare(`${b.startDay} ${b.startTime}`))
            .slice(0, 300);

        return { events, failed };
    },

    render(agenda: Agenda | null, { width, height, settings: { view, weekStart, clock } }) {
        if (!agenda) {
            return (
                <Column padding={24} gap={12} align="center" justify="center">
                    <Text font="serif" size={width >= 600 ? 56 : 40} lineHeight={1} align="center">
                        Agenda
                    </Text>
                    <Text size={16} align="center">
                        Add the address of a calendar in this screen's settings
                    </Text>
                </Column>
            );
        }

        const today = date('now', '%Y-%m-%d');
        const isWide = width >= 600;
        const isTall = height >= 420;
        const padding = isTall ? 28 : 20;
        const format = (time: string) => clockTime(time, clock);
        const [first, end] = range(view, today, weekStart, width, 0);
        const note =
            agenda.failed > 0 &&
            `${agenda.failed} ${agenda.failed === 1 ? "calendar couldn't" : "calendars couldn't"} be read`;

        if (view === 'week' || view === 'month') {
            const days = Array.from({ length: daysBetween(first, end) }, (_, index) => addDays(first, index));
            const onDay = (day: string) =>
                agenda.events.filter(({ startDay, lastDay }) => startDay <= day && day <= lastDay);
            const inner = { width: width - 2 * padding, height: height - 2 * padding };

            return view === 'week' ? (
                <Week days={days} today={today} onDay={onDay} format={format} {...inner} padding={padding} />
            ) : (
                <Month
                    days={days}
                    today={today}
                    onDay={onDay}
                    upcoming={agenda.events.filter(({ endsAt }) => endsAt > Date.now())}
                    format={format}
                    {...inner}
                    padding={padding}
                    note={note}
                />
            );
        }

        const isToday = view === 'today';
        const events = agenda.events.filter(
            ({ endsAt, startDay }) => endsAt > Date.now() && (!isToday || startDay <= today),
        );
        const todays = agenda.events.filter(({ startDay, lastDay }) => startDay <= today && today <= lastDay).length;
        const summary = todays === 0 ? 'Nothing today' : `${todays} ${todays === 1 ? 'event' : 'events'} today`;
        const panel = isTall ? 220 : 170;
        // Narrow screens put the date in a heading above the events instead.
        const heading = isWide ? 0 : 52;
        const listWidth = isWide ? width - panel - 2 * padding : width - 2 * padding;
        const listHeight = height - 2 * padding - heading - (note ? 20 : 0);

        const list =
            events.length === 0 ? (
                <Column grow={1} justify="center" align="center" gap={8}>
                    <Text font="serif" size={isWide && isTall ? 48 : 32} align="center">
                        {isToday ? (todays > 0 ? 'Nothing more today' : 'Nothing today') : 'Nothing coming up'}
                    </Text>
                </Column>
            ) : (
                <List
                    events={events}
                    today={today}
                    width={listWidth}
                    height={listHeight}
                    format={format}
                    isLarge={isToday}
                />
            );

        return (
            <Row>
                {isWide && (
                    <Column width={panel} padding={isTall ? 28 : 20} justify="between" background="black">
                        <Text font="serif" size={isTall ? 40 : 28} lineHeight={1} color="white">
                            {date(today, '%A')}
                        </Text>
                        <Text font="serif" size={isTall ? 180 : 96} lineHeight={0.8} color="white">
                            {Number(today.slice(8))}
                        </Text>
                        <Column gap={6}>
                            <Text font="serif" size={isTall ? 28 : 22} lineHeight={1} color="white">
                                {date(today, '%B %Y')}
                            </Text>
                            <Text size={13} color="white">
                                {summary}
                            </Text>
                        </Column>
                    </Column>
                )}
                <Column grow={1} padding={padding} gap={isWide ? 0 : 12}>
                    {!isWide && (
                        <Column gap={10}>
                            <Row justify="between" align="end">
                                <Text font="serif" size={32} lineHeight={1}>
                                    {date(today, '%A')}
                                </Text>
                                <Text font="serif" size={24} lineHeight={1}>
                                    {date(today, width < 300 ? '%-d %b' : '%-d %B')}
                                </Text>
                            </Row>
                            <Column height={2} background="black" />
                        </Column>
                    )}
                    {list}
                    {note ? <Text size={13}>{note}</Text> : null}
                </Column>
            </Row>
        );
    },
});

/** The days a view covers, from the first to the day after the last. */
function range(view: string, today: string, weekStart: string, width: number, days: number): [string, string] {
    if (view === 'today') return [today, addDays(today, 1)];
    if (view === 'agenda') return [today, addDays(today, days)];
    if (view === 'week') {
        const first = width >= 600 ? startOfWeek(today, weekStart) : today;

        return [first, addDays(first, width >= 600 ? 7 : 3)];
    }

    const first = startOfWeek(`${today.slice(0, 8)}01`, weekStart);
    const length = new Date(Date.UTC(Number(today.slice(0, 4)), Number(today.slice(5, 7)), 0)).getUTCDate();
    const weeks = Math.ceil((daysBetween(first, today.slice(0, 8) + '01') + length) / 7);

    return [first, addDays(first, weeks * 7)];
}

interface ListProps {
    events: Event[];
    today: string;
    width: number;
    height: number;
    format: (time: string) => string;
    /** Today's events only, bigger and without headings. */
    isLarge: boolean;
}

function List({ events, today, width, height, format, isLarge }: ListProps) {
    const size = isLarge
        ? { time: 24, title: width < 360 ? 20 : 24, detail: 15, gap: 14 }
        : { time: 16, title: 17, detail: 13, gap: 10 };
    const timeWidth = (format('22:30').length > 5 ? 4.6 : 3.8) * size.time;
    const textWidth = width - timeWidth - 12;
    // Each row's height, from its lines of text and the gap below.
    const rowHeight = (hasDetail: boolean) => size.title * 1.2 + (hasDetail ? size.detail * 1.25 + 2 : 0) + size.gap;

    let room = height + size.gap;
    let shown = 0;
    const rows: JSX.Element[] = [];
    for (const day of new Set(events.map(({ startDay }) => (startDay < today ? today : startDay)))) {
        const onDay = events.filter(({ startDay }) => (startDay < today ? today : startDay) === day);
        if (!isLarge) {
            if (room < 32 + rowHeight(true)) break;
            room -= 32;
            rows.push(
                <Column gap={4}>
                    <Text size={13}>
                        {day === today ? 'Today' : day === addDays(today, 1) ? 'Tomorrow' : date(day, '%A %-d %B')}
                    </Text>
                    <Column height={1} background="black" />
                </Column>,
            );
        }

        for (const event of onDay) {
            const detail = describe(event, day, format);
            if (room < rowHeight(detail !== '')) break;
            room -= rowHeight(detail !== '');
            shown++;
            rows.push(
                <Row gap={12}>
                    <Text width={timeWidth} font={isLarge ? 'serif' : 'sans'} size={size.time} lineHeight={1.2}>
                        {!event.startTime ? 'All day' : event.startDay < day ? 'Now' : format(event.startTime)}
                    </Text>
                    <Column grow={1} gap={2}>
                        <Text size={size.title} lineHeight={1.2}>
                            {clip(event.title, 1, textWidth, size.title)}
                        </Text>
                        {detail !== '' && <Text size={size.detail}>{clip(detail, 1, textWidth, size.detail)}</Text>}
                    </Column>
                </Row>,
            );
        }
    }

    const hidden = events.length - shown;

    return (
        <Column grow={1} gap={size.gap}>
            {rows}
            {hidden > 0 && room >= 18 && <Text size={13}>{`${hidden} more`}</Text>}
        </Column>
    );
}

/** When an event ends and where it is, such as `until 10:30, Room 4`. */
function describe({ lastDay, startTime, endTime, location }: Event, day: string, format: (time: string) => string) {
    const until = !startTime
        ? lastDay > day && `until ${date(lastDay, '%A %-d %B')}`
        : endTime && `until ${lastDay > day ? `${date(lastDay, '%a')} ` : ''}${format(endTime)}`;

    return [until, location].filter(Boolean).join(', ');
}

interface GridProps {
    days: string[];
    today: string;
    onDay: (day: string) => Event[];
    format: (time: string) => string;
    width: number;
    height: number;
    padding: number;
}

function Week({ days, today, onDay, format, width, height, padding }: GridProps) {
    const gap = 8;
    const columnWidth = Math.floor((width - (days.length - 1) * gap) / days.length);
    const isShort = height < 300;
    const titleLines = isShort ? 1 : 2;

    return (
        <Row padding={padding} gap={gap}>
            {days.map((day) => {
                const isToday = day === today;
                const color = isToday ? 'white' : 'black';
                const events = onDay(day);
                let room = height - (isShort ? 36 : 64);
                let shown = 0;
                const cards: JSX.Element[] = [];
                for (const event of events) {
                    const needed = !event.startTime ? 15.6 * titleLines + 18 : 16.25 + 15.6 * titleLines + 8;
                    // Keep a line for how many more there are.
                    if (room < needed + (shown < events.length - 1 ? 18 : 0)) break;
                    room -= needed;
                    shown++;
                    cards.push(
                        !event.startTime ? (
                            <Column border={1} padding={4}>
                                <Text size={13} lineHeight={1.2}>
                                    {clip(event.title, titleLines, columnWidth - 10, 13)}
                                </Text>
                            </Column>
                        ) : (
                            <Column>
                                <Text size={13}>{event.startDay < day ? 'Continued' : format(event.startTime)}</Text>
                                <Text size={13} lineHeight={1.2}>
                                    {clip(event.title, titleLines, columnWidth, 13)}
                                </Text>
                            </Column>
                        ),
                    );
                }

                return (
                    <Column width={columnWidth} gap={8}>
                        {isShort ? (
                            <Row
                                gap={6}
                                justify="center"
                                align="end"
                                padding={4}
                                background={isToday ? 'black' : undefined}
                            >
                                <Text size={13} color={color}>
                                    {date(day, '%a')}
                                </Text>
                                <Text font="serif" size={22} lineHeight={1} color={color}>
                                    {Number(day.slice(8))}
                                </Text>
                            </Row>
                        ) : (
                            <Column align="center" padding={6} gap={2} background={isToday ? 'black' : undefined}>
                                <Text size={13} color={color}>
                                    {date(day, '%a')}
                                </Text>
                                <Text font="serif" size={32} lineHeight={1} color={color}>
                                    {Number(day.slice(8))}
                                </Text>
                            </Column>
                        )}
                        {cards}
                        {shown < events.length && <Text size={13}>{`${events.length - shown} more`}</Text>}
                    </Column>
                );
            })}
        </Row>
    );
}

function Month({
    days,
    today,
    onDay,
    upcoming,
    format,
    width,
    height,
    padding,
    note,
}: GridProps & { upcoming: Event[]; note: string | false }) {
    const weeks = Array.from({ length: days.length / 7 }, (_, week) => days.slice(week * 7, week * 7 + 7));
    const month = today.slice(0, 7);
    const isWide = width >= 560;
    const isTall = height >= 380;
    // Narrow, tall screens show the month small, with what's coming up below it.
    const hasList = !isWide && isTall;
    const titleSize = isWide && isTall ? 36 : isTall ? 28 : 24;
    const gridHeight = hasList ? 7 * 30 : height - titleSize - (isTall ? 12 : 8) - (note ? 20 : 0);
    const cellWidth = Math.floor((width - 6 * 4) / 7);
    const cellHeight = (gridHeight - 26) / weeks.length;
    const lines = Math.floor((cellHeight - 24) / 15.6);
    const isDetailed = cellWidth >= 90 && lines >= 1;
    // Six weeks in a short space only just fit.
    const isCompact = !isDetailed && cellHeight < 30;

    return (
        <Column padding={padding} gap={isTall ? 12 : 8}>
            <Text font="serif" size={titleSize} lineHeight={1}>
                {date(today, '%B %Y')}
            </Text>
            <Column height={gridHeight} gap={isCompact ? 1 : 4}>
                <Row gap={4}>
                    {weeks[0].map((day) => (
                        <Text width={cellWidth} size={13} align={isDetailed ? 'start' : 'center'}>
                            {date(day, '%a')}
                        </Text>
                    ))}
                </Row>
                {weeks.map((week) => (
                    <Column grow={1} gap={isCompact ? 1 : 2}>
                        <Column height={1} background="black" />
                        <Row grow={1} gap={4}>
                            {week.map((day) => {
                                const isToday = day === today;
                                const events = day.startsWith(month) ? onDay(day) : [];
                                if (!day.startsWith(month)) return <Column width={cellWidth} />;

                                const number = (
                                    <Column
                                        padding={isDetailed ? 2 : 0}
                                        background={isToday ? 'black' : undefined}
                                        align="center"
                                    >
                                        <Text
                                            size={isDetailed ? 14 : isCompact ? 13 : 15}
                                            lineHeight={isCompact ? 1.1 : 1.2}
                                            color={isToday ? 'white' : 'black'}
                                        >
                                            {Number(day.slice(8))}
                                        </Text>
                                    </Column>
                                );
                                if (!isDetailed) {
                                    return (
                                        <Column
                                            width={cellWidth}
                                            align="center"
                                            justify="center"
                                            gap={isCompact ? 1 : 2}
                                        >
                                            <Row>{number}</Row>
                                            <Column
                                                width={14}
                                                height={isCompact ? 2 : 3}
                                                background={events.length > 0 ? 'black' : undefined}
                                            />
                                        </Column>
                                    );
                                }

                                const shown = events.length > lines ? lines - 1 : lines;
                                return (
                                    <Column width={cellWidth} gap={1}>
                                        <Row>{number}</Row>
                                        {events.slice(0, shown).map((event) => (
                                            <Text size={13} lineHeight={1.2}>
                                                {clip(
                                                    event.startTime && event.startDay === day
                                                        ? `${format(event.startTime)} ${event.title}`
                                                        : event.title,
                                                    1,
                                                    cellWidth,
                                                    13,
                                                )}
                                            </Text>
                                        ))}
                                        {events.length > shown && (
                                            <Text size={13} lineHeight={1.2}>{`${events.length - shown} more`}</Text>
                                        )}
                                    </Column>
                                );
                            })}
                        </Row>
                    </Column>
                ))}
            </Column>
            {hasList &&
                (upcoming.length > 0 ? (
                    <List
                        events={upcoming}
                        today={today}
                        width={width}
                        height={height - gridHeight - titleSize - 24}
                        format={format}
                        isLarge={false}
                    />
                ) : (
                    <Text size={16}>Nothing coming up this month</Text>
                ))}
            {note ? <Text size={13}>{note}</Text> : null}
        </Column>
    );
}

function clockTime(time: string, clock: string): string {
    if (clock === '24') return time;

    const [hours, minutes] = time.split(':').map(Number);
    return `${hours % 12 || 12}${minutes ? `:${time.slice(3)}` : ''} ${hours < 12 ? 'am' : 'pm'}`;
}

/** As many words of some text as fit on a number of lines, judged by the rough width of each letter. */
function clip(text: string, lines: number, width: number, size: number): string {
    // A little to spare, since these widths are rough.
    const room = (width / size) * 0.96;
    let [line, used] = [1, 0];
    const words = text.split(/\s+/).filter(Boolean);

    for (const [index, word] of words.entries()) {
        const length = ems(word);
        if (used + (used > 0 ? 0.28 : 0) + length <= room) {
            used += (used > 0 ? 0.28 : 0) + length;
        } else if (line < lines && length <= room) {
            [line, used] = [line + 1, length];
        } else {
            // Room for an ellipsis after the last word that fits, or after as much of the next word as fits.
            const kept = words.slice(0, index);
            while (kept.length > 1 && used + 1.2 > room) used -= ems(kept.pop()!) + 0.28;
            if (kept.length === index && used < room / 2) {
                let cut = 0;
                while (cut < word.length && used + 0.28 + ems(word.slice(0, cut + 1)) + 1.2 < room) cut++;
                kept.push(word.slice(0, cut));
            }

            return `${kept.join(' ').replace(/[,:;.]$/, '')}…`;
        }
    }

    return words.join(' ');
}

/** How wide Inter draws some text, in multiples of its size. */
function ems(text: string): number {
    let width = 0;
    for (const letter of text) {
        width += /[iljI.,:;'!|]/.test(letter)
            ? 0.28
            : /[ftr()-]/.test(letter)
              ? 0.38
              : /[mwMW]/.test(letter)
                ? 0.86
                : /[A-Z]/.test(letter)
                  ? 0.7
                  : /\d/.test(letter)
                    ? 0.6
                    : 0.56;
    }

    return width;
}

// Reading ICS files. Times are kept as the time on the clock where they happen, written as if that were UTC, until
// it's known which zone that clock is in.

interface Component {
    name: string;
    properties: Record<string, Property[]>;
    children: Component[];
}

interface Property {
    /** As written, such as `;TZID=Europe/London`. */
    params: string;
    value: string;
}

interface Occurrence {
    title: string;
    location: string;
    isAllDay: boolean;
    /** In UTC for timed events, or the day itself for all-day ones. */
    begins: number;
    ends: number;
}

interface Window {
    /** The first day and the day after the last, as clock times. */
    first: number;
    end: number;
    /** The same, in UTC. */
    from: number;
    to: number;
}

// Everything else, such as long descriptions, is left out to save memory.
const wanted = new Set([
    'BEGIN',
    'END',
    'DTSTART',
    'DTEND',
    'DURATION',
    'SUMMARY',
    'LOCATION',
    'STATUS',
    'RRULE',
    'RDATE',
    'EXDATE',
    'RECURRENCE-ID',
    'UID',
    'TZID',
    'TZOFFSETFROM',
    'TZOFFSETTO',
]);

function parse(text: string): Component {
    const root: Component = { name: '', properties: {}, children: [] };
    const stack = [root];
    let line: string | null = null;

    // Long lines are folded onto the next, which starts with a space or tab. Big calendars are too slow to read with
    // regular expressions.
    for (const piece of [...text.split('\n'), '']) {
        const part = piece.endsWith('\r') ? piece.slice(0, -1) : piece;
        if (part[0] === ' ' || part[0] === '\t') {
            if (line !== null) line += part.slice(1);
            continue;
        }
        if (line !== null) add(line);
        line = wanted.has(nameOf(part)) ? part : null;
    }

    return root;

    function add(line: string) {
        const name = nameOf(line);
        // Quoted parameters can hold colons.
        let colon = line.indexOf(':');
        if (line.lastIndexOf('"', colon) !== -1) {
            let isQuoted = false;
            for (colon = 0; colon < line.length && (line[colon] !== ':' || isQuoted); colon++) {
                if (line[colon] === '"') isQuoted = !isQuoted;
            }
        }
        const value = line.slice(colon + 1);

        const top = stack[stack.length - 1];
        if (name === 'BEGIN') {
            const child = { name: value.toUpperCase(), properties: {}, children: [] };
            top.children.push(child);
            stack.push(child);
        } else if (name === 'END') {
            if (stack.length > 1) stack.pop();
        } else {
            (top.properties[name] ??= []).push({ params: line.slice(name.length, colon), value });
        }
    }
}

function nameOf(line: string): string {
    const colon = line.indexOf(':');
    const semicolon = line.indexOf(';');

    return line.slice(0, semicolon !== -1 && semicolon < colon ? semicolon : colon).toUpperCase();
}

function text(component: Component, name: string): string {
    const value = component.properties[name]?.[0]?.value ?? '';
    if (!value.includes('\\')) return value.trim();

    return value.replace(/\\([nN,;\\])/g, (_, char: string) => (char.toLowerCase() === 'n' ? ' ' : char)).trim();
}

function occurrences(source: string, window: Window, timezone: string): Occurrence[] {
    const root = parse(source);
    const calendar = root.children.find(({ name }) => name === 'VCALENDAR') ?? root;
    const zones = new Map(
        calendar.children
            .filter(({ name }) => name === 'VTIMEZONE')
            .map((zone) => [zoneName(text(zone, 'TZID')), zone]),
    );
    const toUtc = (at: number, zone: string) => {
        if (zone === 'UTC' || zone === 'date') return at;
        const vtimezone = zone !== timezone && zones.get(zone);

        return vtimezone ? at - zoneOffset(vtimezone, at) : fromLocal(at);
    };
    const keyOf = (property: Property) =>
        property.value.split(',').map((value) => {
            const time = parseTime(value);

            return time.isDate ? time.at : toUtc(time.at, zoneOf(property, time));
        });

    const events = calendar.children.filter(({ name }) => name === 'VEVENT');
    // Occurrences that were changed, which come as events of their own.
    const moved = new Set(
        events.flatMap((event) =>
            (event.properties['RECURRENCE-ID'] ?? []).flatMap((id) =>
                keyOf(id).map((key) => `${text(event, 'UID')} ${key}`),
            ),
        ),
    );

    const found: Occurrence[] = [];
    for (const event of events) {
        const start = event.properties.DTSTART?.[0];
        if (!start || text(event, 'STATUS').toUpperCase() === 'CANCELLED') continue;

        const begins = parseTime(start.value);
        const zone = zoneOf(start, begins);
        const isAllDay = begins.isDate;
        const rule = event.properties['RECURRENCE-ID'] ? null : parseRule(text(event, 'RRULE'));
        const end = event.properties.DTEND?.[0];
        const ends = end && parseTime(end.value);
        const duration = parseDuration(text(event, 'DURATION'));
        const roughLength = ends ? ends.at - begins.at : (duration ?? (isAllDay ? dayLength : 0));
        if (!rule && (begins.at > window.end + dayLength || begins.at + roughLength < window.first - dayLength))
            continue;

        const length =
            ends && !isAllDay ? toUtc(ends.at, zoneOf(end, ends)) - toUtc(begins.at, zone) : Math.max(roughLength, 0);
        let starts = [begins.at];
        if (rule) {
            const until = rule.until ? parseTime(rule.until) : null;
            const last = !until
                ? Infinity
                : until.isUtc
                  ? until.at
                  : toUtc(until.isDate && !isAllDay ? until.at + dayLength - 1 : until.at, zone);
            starts = expand(
                rule,
                begins.at,
                window.first - dayLength - length,
                window.end + dayLength,
                last < Infinity ? (at) => toUtc(at, zone) > last : () => false,
            );
            starts.push(
                ...(event.properties.RDATE ?? []).flatMap((date) =>
                    date.value.split(',').map((value) => parseTime(value).at),
                ),
            );
        }

        const uid = text(event, 'UID');
        const excluded = new Set((event.properties.EXDATE ?? []).flatMap(keyOf));
        for (const at of starts) {
            const from = toUtc(at, isAllDay ? 'date' : zone);
            if (rule && (excluded.has(from) || moved.has(`${uid} ${from}`))) continue;

            const isInside = isAllDay
                ? from + length > window.first && from < window.end
                : (from + length > window.from || from >= window.from) && from < window.to;
            if (isInside) {
                found.push({
                    title: text(event, 'SUMMARY') || 'Busy',
                    location: text(event, 'LOCATION'),
                    isAllDay,
                    begins: from,
                    ends: from + length,
                });
            }
        }
    }

    return found;
}

function parseTime(value: string) {
    const [, year, month, day, hours = '0', minutes = '0', seconds = '0', utc] =
        /^(\d{4})(\d{2})(\d{2})(?:T(\d{2})(\d{2})(\d{2})?(Z)?)?/.exec(value.trim()) ?? [];

    return {
        at: Date.UTC(Number(year), Number(month) - 1, Number(day), Number(hours), Number(minutes), Number(seconds)),
        isDate: !/T/.test(value),
        isUtc: utc === 'Z',
    };
}

function zoneOf({ params }: Property, time: ReturnType<typeof parseTime>): string {
    if (time.isDate) return 'date';
    if (time.isUtc) return 'UTC';
    // A time without a zone is wherever the screen is.
    const tzid = /;TZID=("?)([^";:]*)\1/i.exec(params)?.[2];

    return tzid ? zoneName(tzid) : '';
}

function zoneName(tzid: string): string {
    const name = tzid.replace(/^\/[^/]+\/[^/]+\//, '');

    return /^(UTC|GMT|Etc\/UTC|Etc\/GMT|Z)$/i.test(name) ? 'UTC' : name;
}

function parseDuration(value: string): number | null {
    if (!value) return null;
    const match = /^([+-])?P(?:(\d+)W)?(?:(\d+)D)?(?:T(?:(\d+)H)?(?:(\d+)M)?(?:(\d+)S)?)?$/.exec(value);
    if (!match) return null;

    const [, sign, weeks = 0, days = 0, hours = 0, minutes = 0, seconds = 0] = match;
    const length =
        (((Number(weeks) * 7 + Number(days)) * 24 + Number(hours)) * 60 + Number(minutes)) * 60 + Number(seconds);

    return (sign === '-' ? -1 : 1) * length * 1000;
}

const transitions = new Map<Component, Map<number, [number, number][]>>();

/** How far ahead of UTC a VTIMEZONE's clocks are at one of their own times. */
function zoneOffset(zone: Component, at: number): number {
    const year = new Date(at).getUTCFullYear();
    const years: Map<number, [number, number][]> = transitions.get(zone) ?? new Map();
    transitions.set(zone, years);
    if (!years.has(year)) years.set(year, changes(zone, year));

    return years.get(year)!.findLast(([onset]) => onset <= at)?.[1] ?? years.get(year)![0][1];
}

/** When a VTIMEZONE's clocks change from the start of the year before, and their offset from UTC after each. */
function changes(zone: Component, year: number): [number, number][] {
    // Before its first change, a zone is at the offset that change is from.
    const found: [number, number][] = [[-Infinity, 0]];
    let earliest = Infinity;

    for (const part of zone.children) {
        const start = parseTime(text(part, 'DTSTART')).at;
        const [from, to] = [text(part, 'TZOFFSETFROM'), text(part, 'TZOFFSETTO')].map(parseOffset);
        if (start < earliest) [earliest, found[0][1]] = [start, from];

        const rule = parseRule(text(part, 'RRULE'));
        const until = rule && rule.until ? parseTime(rule.until).at : Infinity;
        const onsets = rule
            ? expand(rule, start, Date.UTC(year - 1, 0, 1), Date.UTC(year + 1, 0, 1), (onset) => onset - from > until)
            : [start];
        for (const date of part.properties.RDATE ?? []) {
            onsets.push(...date.value.split(',').map((value) => parseTime(value).at));
        }
        found.push(...onsets.map((onset): [number, number] => [onset, to]));
    }

    return found.sort((a, b) => a[0] - b[0]);
}

function parseOffset(value: string): number {
    const [, sign, hours, minutes, seconds = '0'] = /^([+-])(\d{2})(\d{2})(\d{2})?$/.exec(value) ?? ['', '+', '0', '0'];

    return (sign === '-' ? -1 : 1) * ((Number(hours) * 60 + Number(minutes)) * 60 + Number(seconds)) * 1000;
}

const weekdays = ['SU', 'MO', 'TU', 'WE', 'TH', 'FR', 'SA'];

interface Rule {
    frequency: string;
    interval: number;
    count: number;
    until: string;
    /** Such as `TU`, `1MO` for the first Monday or `-1FR` for the last Friday. */
    byDay: { nth: number; weekday: number }[];
    byMonthDay: number[];
    byMonth: number[];
    weekStart: number;
}

function parseRule(value: string): Rule | null {
    const parts: Record<string, string> = Object.fromEntries(value.split(';').map((part) => part.split('=')));
    if (!['DAILY', 'WEEKLY', 'MONTHLY', 'YEARLY'].includes(parts.FREQ)) return null;

    const numbers = (list = '') => list.split(',').filter(Boolean).map(Number);

    return {
        frequency: parts.FREQ,
        interval: Number(parts.INTERVAL) || 1,
        count: Number(parts.COUNT) || 0,
        until: parts.UNTIL ?? '',
        byDay: (parts.BYDAY ?? '')
            .split(',')
            .filter(Boolean)
            .map((code) => ({ nth: Number(code.slice(0, -2)) || 0, weekday: weekdays.indexOf(code.slice(-2)) })),
        byMonthDay: numbers(parts.BYMONTHDAY),
        byMonth: numbers(parts.BYMONTH),
        weekStart: weekdays.indexOf(parts.WKST ?? 'MO'),
    };
}

/** The clock times a rule repeats at from `start`, between `from` and `to`, until `isOver` says to stop. */
function expand(rule: Rule, start: number, from: number, to: number, isOver: (at: number) => boolean): number[] {
    const { frequency, interval, count, byDay, byMonthDay, byMonth, weekStart } = rule;
    const first = new Date(start);
    const [year, month, day] = [first.getUTCFullYear(), first.getUTCMonth(), first.getUTCDate()];
    const time = start - Date.UTC(year, month, day);

    const isMatch = (date: number) => {
        const value = new Date(date);
        const length = new Date(Date.UTC(value.getUTCFullYear(), value.getUTCMonth() + 1, 0)).getUTCDate();

        return (
            (byMonth.length === 0 || byMonth.includes(value.getUTCMonth() + 1)) &&
            (byMonthDay.length === 0 ||
                byMonthDay.some((nth) => (nth > 0 ? nth : length + nth + 1) === value.getUTCDate())) &&
            (byDay.length === 0 || byDay.some(({ weekday }) => weekday === value.getUTCDay()))
        );
    };
    // The days of a month or year that `byDay` picks, such as every Tuesday or the last Friday.
    const weekdaysIn = (begin: number, length: number) =>
        byDay.flatMap(({ nth, weekday }) => {
            const offset = (weekday - new Date(begin).getUTCDay() + 7) % 7;
            const all = Array.from(
                { length: Math.ceil((length - offset) / 7) },
                (_, week) => begin + (offset + week * 7) * dayLength,
            );

            return nth === 0 ? all : (all.at(nth > 0 ? nth - 1 : nth) ?? []);
        });
    const daysOfMonth = (y: number, m: number) => {
        const begin = Date.UTC(y, m, 1);
        const length = new Date(Date.UTC(y, m + 1, 0)).getUTCDate();
        if (byMonthDay.length > 0) {
            return byMonthDay
                .map((nth) => (nth > 0 ? nth : length + nth + 1))
                .filter((nth) => nth >= 1 && nth <= length)
                .map((nth) => begin + (nth - 1) * dayLength)
                .filter(
                    (date) => byDay.length === 0 || byDay.some(({ weekday }) => weekday === new Date(date).getUTCDay()),
                );
        }
        if (byDay.length > 0) return weekdaysIn(begin, length);

        return day <= length ? [begin + (day - 1) * dayLength] : [];
    };

    const candidates = (period: number): number[] => {
        if (frequency === 'DAILY') {
            const date = Date.UTC(year, month, day + period * interval);
            return isMatch(date) ? [date] : [];
        }
        if (frequency === 'WEEKLY') {
            const week = Date.UTC(year, month, day - ((first.getUTCDay() - weekStart + 7) % 7) + period * interval * 7);
            const picked = byDay.length > 0 ? byDay.map(({ weekday }) => weekday) : [first.getUTCDay()];

            return picked
                .map((weekday) => week + ((weekday - weekStart + 7) % 7) * dayLength)
                .filter((date) => byMonth.length === 0 || byMonth.includes(new Date(date).getUTCMonth() + 1));
        }
        if (frequency === 'MONTHLY') {
            const date = new Date(Date.UTC(year, month + period * interval, 1));
            return byMonth.length > 0 && !byMonth.includes(date.getUTCMonth() + 1)
                ? []
                : daysOfMonth(date.getUTCFullYear(), date.getUTCMonth());
        }

        const y = year + period * interval;
        if (byMonth.length > 0) return byMonth.flatMap((m) => daysOfMonth(y, m - 1));
        if (byMonthDay.length > 0) return Array.from({ length: 12 }, (_, m) => daysOfMonth(y, m)).flat();
        if (byDay.length > 0)
            return weekdaysIn(Date.UTC(y, 0, 1), (Date.UTC(y + 1, 0, 1) - Date.UTC(y, 0, 1)) / dayLength);
        const date = Date.UTC(y, month, day);
        return new Date(date).getUTCMonth() === month ? [date] : [];
    };

    // Without a count, the periods that end long before the window don't matter.
    let period = 0;
    if (!count) {
        const gap = from - start;
        const months = (new Date(from).getUTCFullYear() - year) * 12 + new Date(from).getUTCMonth() - month;
        const periods =
            { DAILY: gap / dayLength, WEEKLY: gap / (7 * dayLength), MONTHLY: months, YEARLY: months / 12 }[
                frequency
            ] ?? 0;
        period = Math.max(0, Math.floor(periods / interval) - 1);
    }

    const found: number[] = [];
    let counted = 0;
    for (const last = period + 5000; period < last && periodStart(period) < to; period++) {
        const dates = [...new Set(candidates(period))].sort((a, b) => a - b);
        for (const date of dates) {
            const at = date + time;
            if (at < start) continue;
            if (isOver(at) || (count && ++counted > count)) return found;
            if (at >= to) return found;
            if (at >= from) found.push(at);
        }
    }

    return found;

    function periodStart(index: number): number {
        if (frequency === 'DAILY') return Date.UTC(year, month, day + index * interval);
        if (frequency === 'WEEKLY') return Date.UTC(year, month, day - 7 + index * interval * 7);
        if (frequency === 'MONTHLY') return Date.UTC(year, month + index * interval, 1);
        return Date.UTC(year + index * interval, 0, 1);
    }
}

// The screen's own time zone, which only `date` knows about.
const offsets = new Map<number, number>();

function offsetAt(utc: number): number {
    const hour = Math.floor(utc / 3_600_000);
    if (!offsets.has(hour))
        offsets.set(hour, Date.parse(`${date(iso(hour * 3_600_000), '%Y-%m-%dT%H:%M:%S')}Z`) - hour * 3_600_000);

    return offsets.get(hour)!;
}

/** The UTC time when the screen's clocks show a time. */
function fromLocal(at: number): number {
    return at - offsetAt(at - offsetAt(at));
}

function naive(day: string): number {
    return Date.parse(`${day}T00:00:00Z`);
}

function iso(at: number): string {
    return new Date(at).toISOString();
}

function addDays(day: string, count: number): string {
    return iso(naive(day) + count * dayLength).slice(0, 10);
}

function daysBetween(first: string, last: string): number {
    return Math.round((naive(last) - naive(first)) / dayLength);
}

function startOfWeek(day: string, weekStart: string): string {
    const weekday = new Date(naive(day)).getUTCDay();

    return addDays(day, -((weekday - (weekStart === 'sunday' ? 0 : 1) + 7) % 7));
}
