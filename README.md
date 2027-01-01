<picture>
    <source media="(prefers-color-scheme: dark)" srcset=".github/logo-dark.svg">
    <img src=".github/logo.svg" alt="" width="80">
</picture>

# Ferropaper

A self-hosted [TRMNL](https://trmnl.com) server powered by [Laravel Rust](https://laravel.com/rust).

> [!NOTE]
> Ferropaper is in early development. A TRMNL can connect to it and work through a playlist of plugins, such as a clock and the weather.

## Hosting on Laravel Cloud

[Laravel Cloud](https://laravel.com/cloud) detects Ferropaper as a Laravel Rust app and fills in the build and start commands.

1. Fork this repository, then create an application from your fork in Laravel Cloud.
2. Add a **Laravel MySQL** database to the environment. Ferropaper doesn't support Postgres, and Cloud doesn't keep a SQLite file between deployments.
3. Check that the deploy commands include `ferropaper migrate --force`.
4. Click **Deploy**, then [sign in](#signing-in).

Cloud sets `APP_KEY`, `APP_URL` and `DATABASE_URL` for you. To hold each release back until it can serve requests, point the environment's health checks at `/up`. The [Laravel Rust deploy guide](https://laravel.com/cloud/docs/deploy-guides/laravel-rust) covers the rest.

## Self-hosting with Docker

You need [Docker](https://docs.docker.com/get-docker/) with Compose.

```shell
git clone https://github.com/ryangjchandler/ferropaper.git
cd ferropaper
docker compose up -d
```

Then open `http://localhost:8000` and [sign in](#signing-in).

To change the port or address, create a `.env` file next to `compose.yaml` before you start:

```ini
PORT=8080
APP_URL=http://192.168.1.10:8080
```

Your data lives in the `storage` Docker volume, in a SQLite database. To back it up, copy the whole folder while the app is stopped:

```shell
docker compose stop
docker compose cp app:/app/storage ./ferropaper-backup
docker compose start
```

To update, check [UPGRADE.md](UPGRADE.md) for anything you need to do, then run `git pull`, `docker compose pull` and `docker compose up -d`. [CHANGELOG.md](CHANGELOG.md) lists what's new.

The image is for x86-64 servers. On an ARM one, such as a Raspberry Pi, or to run your own changes, add `--build` to `docker compose up -d` and skip the pull. The first build takes several minutes.

To use MySQL instead, add `COMPOSE_FILE=compose.yaml:compose.mysql.yaml` to `.env` before the first start. Nothing copies your data from one to the other.

### On a homelab with Tailscale

A TRMNL can't join a tailnet, but on the same network as the server it doesn't have to. Give it the server's local address, and open Ferropaper yourself through Tailscale. Nothing is public. In `.env`, with your own names and addresses:

```ini
APP_URL=http://homelab.your-tailnet.ts.net:8000
TRUSTED_HOSTS=192.168.1.10
```

Then run `docker compose up -d`, open the `APP_URL` from any device on your tailnet, and enter `http://192.168.1.10:8000` as the TRMNL's server. Reserve that address for the server in your router, so that it stays the same. To use a short name such as `homelab` too, add it to `TRUSTED_HOSTS` after a comma.

Tailscale encrypts the connection already. If you want an `https://` address as well, run `tailscale serve --bg 8000` on the server, and use:

```ini
APP_URL=https://homelab.your-tailnet.ts.net
TRUSTED_HOSTS=192.168.1.10
TRUSTED_PROXIES=172.16.0.0/12
```

`TRUSTED_PROXIES` is the network Docker passes Tailscale's requests on from. If yours uses another, `docker network inspect ferropaper_default` shows it.

Sign in at the Tailscale address. The local one has no encryption, so a password you enter there could be read by others on your network. With an `https://` `APP_URL`, signing in only works over HTTPS.

## Signing in

The first time it starts, Ferropaper creates a user named `admin` and writes a random password to its log. With Docker, find it with:

```shell
docker compose logs app | grep "Sign in"
```

It asks you to choose your own password before anything else. You can change your username under **Account**, in the menu at the top right. A username can be an email address. There's one user for each server.

If you lose the password, get a new one, which you also replace when you sign in, with:

```shell
docker compose exec app entrypoint user:reset-password
```

To need a code from an authenticator app too, turn on **Two-factor sign-in** under **Account**. Save the recovery codes it shows you, because each one signs you in once if you lose your phone. If you lose those as well, `user:turn-off-two-factor` turns it off. Codes depend on the time, so the server's clock has to be right.

On Laravel Cloud, the password is in the application's log, and you can run the same commands there. If you built Ferropaper yourself with `cargo build --release`, run them with `bin/ferropaper`, such as `bin/ferropaper user:reset-password`.

Devices don't sign in. They use the addresses under `/api`, with a key of their own.

## Connecting a TRMNL

In your TRMNL's Wi-Fi setup page, open **Advanced Settings**, then **Server**, and enter your server's address, such as `https://ferropaper.example.com` or `http://192.168.1.10:8000`. The device registers itself and shows its first screen. It can't reach `localhost`, so use an address that works from other machines on your network. With Docker, the server rejects requests for any host that isn't in `APP_URL` or `TRUSTED_HOSTS`, so set one of them to that address.

Screens show times in UTC. To change that, set `DISPLAY_TIMEZONE` to a time zone such as `Europe/London`.

### Playlists

Each device has a playlist, and moves on to the next screen every time it checks in. Open **Screens** under a device to add, order, hide and duplicate them. A new device starts with the `DISPLAY_PLUGIN` plugin, `clock` unless you change it, and a screen you add shows at the next check-in, ahead of the rest.

A screen holds one [plugin](#plugins), or is split into halves and quarters with a plugin in each. To build one, select **New screen**, pick a layout and choose what goes in each part. Select a part to change its settings, and the preview shows what the device would. Nothing changes until you save. Each part has its own settings, so one screen can show the weather in two cities.

Select **Fetch new data** in a screen's menu to get its data again without waiting. The device shows it the next time it checks in.

Under **Schedule**, in the same menu, you can choose:

- How long a screen stays, from five minutes to a day, instead of the device's refresh rate.
- The days, times and dates it can show. Dates can repeat every year.
- Whether it's important. During its times, only important screens show.

The playlist passes over a screen that's hidden, outside its schedule, has nothing to show or has a problem, and the page says which. It can also skip screens that haven't changed for one to seven days. If nothing is left, the device says you're caught up. To stay on one screen until someone presses the device's button, turn on **Keep showing the same screen**. **Coming up** lists the next few hours, and **See it at** shows the playlist at another time.

Save a playlist under a name to bring it back later, on any device. **Change at set times** shows a saved playlist from a time you choose, such as evenings or weekends, until the next one takes over. It can also last from one date to another, such as over Christmas each year.

### Device settings

Devices refresh every five minutes. To change that, choose another time in the device's **Settings**. Refreshing less often makes the battery last longer. When only one screen can show, the device waits for its plugin's next data instead, for up to two hours. Turn that off with **Wait for new data**.

To save battery overnight, turn on quiet hours. The device refreshes once more after they start, then sleeps until they end, with that screen or a sleep screen showing. Times are in `DISPLAY_TIMEZONE`.

A click of the button shows the next screen. Under **Button**, choose what a double click, or holding it for a second, does: show the next page, go back a screen, start the playlist again, keep one screen, sleep for eight hours, show the device's ID, add a Wi-Fi network, turn on guest mode or [send you](#alerts) the screen. Guest mode shows one screen you choose, and nothing else, until its time is up.

**Show the next page** brings up the items a list had no room for, which a number such as "1/6" beside a title points out, and starts again after the last. On a split screen, every part turns together, and shorter ones stay on their last page. The next refresh goes back to the first.

Under **Display**, choose how the device hangs, whether it shows grays, how large everything is and whether black and white are swapped, which leaves photos alone. One screen can look different: choose how when you edit it. Ferropaper draws at the size each device reports, so a TRMNL X gets a sharper screen than an OG. If a device reports no size or the wrong one, enter it under **If the panel looks wrong**.

To show a line above each screen with when it was last updated, the Wi-Fi signal and the battery, open **Status bar** under the device and turn it on. Select **Add a widget** on either side to choose from the [widgets](#status-bar-widgets), and select a widget to change what it shows, move it or remove it. You can do the same in the preview when you edit a screen, though every screen on the device shares the bar. You can also turn the bar on or off for just that screen. **Last updated** is when the oldest data on the screen was fetched, and plugins leave out their own times while it's there. A screen with a status bar doesn't wait for new data, because the bar changes sooner.

Grays make text smoother, but a TRMNL OG flashes for every screen that has them. Turn on **Black and white after a button press** to skip that flash while you're waiting, and get the grays back at the next scheduled refresh. The firmware only does this when the device refreshes at least every 30 minutes.

To install new [TRMNL firmware](https://github.com/usetrmnl/trmnl-firmware) as it comes out, turn on **Update automatically**. This is off until you choose it, and only works for TRMNL's own devices.

A nearly empty battery replaces the playlist with a low battery screen, unless you turn that off.

#### Alerts

Ferropaper can alert you when a device's battery drops below 15%, when it's a day late to check in, or when you ask for its screen with the button. Choose which ones you want in each device's **Settings**. Battery alerts start switched on.

To get them on your phone, install [ntfy](https://ntfy.sh) and subscribe to a topic. Then set the same topic here, and your own server if you have one:

```ini
NTFY_TOPIC=ferropaper-3kq9x
NTFY_URL=https://ntfy.example.com
NTFY_TOKEN=...
```

`NTFY_URL` is ntfy.sh unless you set it. Anyone who knows a topic there can read it, so choose one that's hard to guess. Leave out `NTFY_TOKEN` if the topic doesn't need one. To receive screens, your own server needs an [`attachment-cache-dir`](https://docs.ntfy.sh/config/#attachments).

To get emails, set `ALERT_EMAIL` to your address and add a [Resend](https://resend.com) account to send from:

```ini
ALERT_EMAIL=you@example.com
MAIL_MAILER=resend
MAIL_FROM_ADDRESS=ferropaper@example.com
RESEND_API_KEY=...
```

Until you set `MAIL_MAILER`, emails go to the server's log.

With both an address and a topic, each alert goes to both. Alerts link to the address in `APP_URL`, so set it to one that your phone can open.

Changes to settings apply the next time the device checks in. Press the button on the device to make it check in straight away.

To show the same thing on a tablet or a spare monitor, select **Mirror** in the device's menu. For other software, such as a browser extension, request `/api/display/current` with the device's API key in an `Access-Token` header. No page shows that key. This doesn't move the playlist on.

## Plugins

Each screen is a plugin: one TypeScript file. It's in `plugins/`, [installed from GitHub](#installing-plugins) or [written in the browser](#writing-in-the-browser). Files in `plugins/` end in `.tsx`. A new file appears without a rebuild, ready to add to a [playlist](#playlists). Ferropaper comes with four, and three for the [status bar](#status-bar-widgets):

- `clock` shows the time, with the date if you like.
- `custom-text` shows your own words, and can move through several texts.
- `test-card` shows how much detail a screen can hold.
- `weather` shows a five-day forecast from [Open-Meteo](https://open-meteo.com).

Version 0.0.1 came with 20 more, such as `agenda`, `rss` and `stocks`. To use one, download its file from [that release](https://github.com/ryangjchandler/ferropaper/tree/v0.0.1/plugins), then upload it under **Write a plugin**.

To change a plugin's place or other options, or how often it fetches new data, edit its screen and select the plugin.

### Installing plugins

To add a plugin someone else made, select **Install** on the **Plugins** page and enter its GitHub repository, such as `someone/trains`. If the repository has several plugins, choose one, or enter its folder too, as in `someone/plugins/trains`. You see the latest release's permissions and code before anything is saved. Read both, because installing allows what the plugin asks for.

Ferropaper stores the code in its database with the release, commit and hash, so a plugin keeps working and stays the same whatever happens on GitHub. It checks the hash each time the plugin runs. Plugins never update themselves: select **Check for updates** to see what changed since your version, then choose whether to update. Playlists keep their settings.

### Writing a plugin

A plugin exports one object, with a `render` function that draws it. It can also have a `data` function to fetch what it shows:

```tsx
export default definePlugin({
    refresh: 15 * 60,

    permissions: {
        hosts: ['api.example.com'],
        secrets: { OFFICE_TOKEN: 'api.example.com' },
    },

    async data() {
        const response = await fetch('https://api.example.com/office', {
            headers: { Authorization: `Bearer ${secret('OFFICE_TOKEN')}` },
        });
        const office: { temperature: number } = await response.json();

        return office;
    },

    render: ({ temperature }) => (
        <Frame title="Office">
            <Text size="display">{temperature}°</Text>
        </Frame>
    ),
});
```

`definePlugin` lets TypeScript work out what each function receives, as long as `data` comes before `render`. `refresh` is how many seconds to keep the data before fetching it again, and defaults to 300. `data` and `render` also receive the screen's `width`, `height`, `timezone` and [`settings`](#settings), as the last argument. `render` also gets `updated`, which is when the data was fetched, or `null` when the [status bar](#status-bar-widgets) says so. `date(value, pattern)` formats `'now'`, a date or a timestamp with [strftime patterns](https://docs.rs/jiff/latest/jiff/fmt/strtime/index.html).

### Writing in the browser

On the **Plugins** page, select **Write a plugin** to start from an example, a copy of another plugin or a file you upload. The editor shows what the plugin draws each time you save, with its errors, its data and anything it writes with `console.log`. Playlists use a change as soon as you save it, and Ferropaper keeps the code in its database. **Download** saves any plugin as a file.

### Writing with an agent

The `writing-ferropaper-plugins` skill, in [`.agents/skills/`](.agents/skills/writing-ferropaper-plugins/SKILL.md), teaches a coding agent how to write a plugin, check it and look at what it draws. An agent working in this repository finds it by itself, so ask for what you want on your screen. To use it in a repository of your own, copy its folder into that repository's `.agents/skills/`.

### Settings

A plugin lists what people can choose in `settings`:

```tsx
export default definePlugin({
    settings: {
        room: { label: 'Room', default: 'Kitchen' },
        unit: { label: 'Unit', default: 'c', options: { c: 'Celsius', f: 'Fahrenheit' } },
        limit: { label: 'Limit', default: 21, min: 0, max: 40 },
    },

    render: (_, { settings: { room, unit, limit } }) => <Text>{room}</Text>,
});
```

Ferropaper reads `settings`, `permissions` and `webhook` without running the plugin, so write their values out in full.

Each setting is text, a number, a switch or a list, whichever its `default` is. `options` limits text to a list, or gives a list its values, and `min` and `max` limit a number. Text can also be `multiline`, `optional`, or in a `format`: `date`, `time`, `url` or `timezone`. Any setting can have a `hint`, and can show only `when` others have certain values:

```tsx
    source: { label: 'Source', default: 'office', options: { office: 'The office', other: 'Another place' } },
    feed: { label: 'Feed', default: '', optional: true, format: 'url', when: { source: 'other' } },
```

If an update removes an option someone chose, that screen goes back to the default. Settings aren't private, so use a [secret](#hosts-and-secrets) for a password or token.

### Fitting any size

A plugin can fill a whole screen or share one with others. Say what each piece of text is for, and Ferropaper chooses a size that's readable on the device, wraps it, and shortens it with "…" when there isn't room:

```tsx
render: (stories, { updated }) => (
    <Frame title="News" note={updated && `Updated ${date(updated, '%H:%M')}`}>
        <List more>
            {stories.map(({ title, site }) => (
                <Column gap={2}>
                    <Text>{title}</Text>
                    <Text size="detail">{site}</Text>
                </Column>
            ))}
        </List>
    </Frame>
),
```

`<Text size>` is one of these, and `body` when you leave it out:

- `display` is as large as its space allows, for a number or a quote.
- `title` gets smaller before it takes a second line.
- `heading` takes up to two lines.
- `body` wraps, and gives up lines when something else needs the room.
- `detail` stays on one small line.

`<Frame>` is a whole screen with a title, a line below it and a `note` that disappears when it doesn't fit. When there are more [pages](#pages), it also says which this is, such as "2/6". `<List>` shows as many whole items as it has room for, in two columns if that helps. Add `more` to end it with how many are missing, such as "3 more". The device's button can [turn its pages](#device-settings). `<Chart>` draws a line through its `values`. Give `<List>`, `<Chart>` and `display` text room to fill, since they take the space that's left.

A `size` in pixels turns the fitting off, so that text can overflow. It's never smaller than 11 pixels, or 8 for the pixel font, because less isn't readable on a TRMNL.

To show something different in a small space, use `width` and `height`: 800 × 480 for a whole TRMNL screen, 400 × 480 or 800 × 240 for half, and 400 × 240 for a quarter.

### Pages

A `<List>` has pages without any work. For anything else, such as one photo at a time, call `pages` in `render` with how many there are. It returns the one to draw, counting from 1:

```tsx
render: (days) => <Day forecast={days[pages(days.length) - 1]} />,
```

### Status bar widgets

A plugin with a `widget` function can go in a device's [status bar](#device-settings). Return some text, or components for more:

```tsx
export default definePlugin({
    widget: () => date('now', '%a %-d %b'),
});
```

`widget` works like `render`, with the same `data`, `permissions` and `skip`. It also receives what the device last said about itself, where anything unknown is `null`, and its `updated` is when the oldest data on the screen was fetched:

```tsx
widget: (_, { device: { battery, charging, wifi } }) =>
    battery !== null && battery < 20 && <Text>Charge me</Text>,
```

`battery` is a percentage and `wifi` is in dBm. A widget is as wide as it needs to be and 28 pixels tall. Return nothing to leave it out. A widget has the plugin's [settings](#settings), which people choose for each place in the bar, so the same one can be there twice. Widgets can't receive webhooks yet. A plugin can have both `widget` and `render`, and one with only `widget` stays out of playlists. `last-updated`, `wifi` and `battery` are short examples to copy.

### Skipping

When there's nothing worth showing, call `skip` with a reason, in `data` or `render`. The playlist moves on to the next screen and shows the reason:

```tsx
render(trains) {
    if (trains.length === 0) skip('No more trains today');
```

### Images

`fetchImage` fetches a PNG, JPEG, WebP or GIF, and `<Image>` draws it. Black and white screens dither it:

```tsx
data: () => fetchImage('https://example.com/photo.jpg'),

render: (photo, { width, height }) => <Image src={photo} width={width} height={height} />,
```

### Webhooks

A plugin with a `webhook` can be sent what it shows, instead of fetching it. `webhook: 'data'` takes JSON and `webhook: 'image'` takes a picture:

```tsx
export default definePlugin({
    webhook: 'data',

    render: (_, { webhook }) => <Text size={80}>{webhook?.title ?? 'Waiting'}</Text>,
});
```

Each place in a playlist has its own address, shown when you edit the screen and select the plugin. Anyone who knows it can change that screen. It accepts what TRMNL's [private plugins](https://docs.trmnl.com/go/private-plugins/webhooks) do:

```shell
curl -H 'Content-Type: application/json' -d '{"merge_variables": {"title": "Hello"}}' https://ferropaper.example.com/api/webhooks/...
```

Each request replaces the last. Add `"merge_strategy": "deep_merge"` to change only what you send, or `"stream"` to add to the end of each list, with a `stream_limit` for how many items to keep. Data can be up to 100 KB, and an image up to 5 MB.

### Comparing with last time

`data` receives what it returned last time as `previous`, for up to 90 days. Use it to show what changed. It's `null` the first time, and after the plugin or its settings change.

### Hosts and secrets

A plugin says which hosts it contacts and which secrets it sends them, in `permissions`:

```tsx
permissions: {
    hosts: ['api.example.com'],
    secrets: { OFFICE_TOKEN: 'api.example.com' },
},
```

To contact an address that someone enters in a setting, name the setting in `addresses`, as in `addresses: ['feed']`. The setting needs `format: 'url'`.

When you first choose a plugin from `plugins/` for a screen, the builder lists what it asks for. The plugin runs once you select **Allow**, and has to wait again if it later asks for more. Approvals cover the request, not the code, so check a plugin before you replace its file. To take one back, select **Stop allowing** on the **Plugins** page.

Set each secret's value in an environment variable that starts with `PLUGIN_`, here `PLUGIN_OFFICE_TOKEN`. With Docker, also add that variable to `compose.yaml`. If a host uses an unusual port, include it, as in `192.168.1.10:8123`.

A plugin can reach your own network only when that shows in what you allow: an address such as `192.168.1.10`, or a name such as `homeassistant` or `nas.local`. A public name that points there is refused. Responses can be up to 5 MB.

A plugin never sees a secret. `secret('OFFICE_TOKEN')` returns a stand-in to put in a header, and Ferropaper swaps in the real value as it sends the request, only to that host and only over HTTPS. A plugin does see the response, so give each token as few permissions as you can. Anyone who can open your server can see what a plugin draws.

### Checking plugins

The types in `plugins/ferropaper.d.ts` give your editor completion and catch mistakes such as a misspelled prop. Run `npm install` once, then `npm run types:check` to check every plugin. Ferropaper removes types without checking them, so a plugin with a type error still runs. Plain JavaScript works too, in a file ending in `.jsx`.

This is JSX without React. It has these components, and you can write your own:

| Component | Props |
| --- | --- |
| `<Row>`, `<Column>` | `width`, `height`, `grow`, `padding`, `gap`, `align`, `justify`, `background`, `border` |
| `<Text>` | `size` (`display`, `title`, `heading`, `body`, `detail` or pixels), `font` (`sans`, `serif` or `pixel`), `strike`, `lineHeight`, `align`, `color`, `width`, `grow` |
| `<Frame>` | `title`, `note` |
| `<List>` | `more` |
| `<Chart>` | `values` |
| `<Image>` | `src`, `width`, `height`, `fit` (`cover`, `contain` or `fill`), `position` (`top`, `center` or `bottom`), `background` |
| `<svg>` | Any SVG, with a `width` and `height` in pixels |

Other sizes are in pixels, and a `width` or `height` can also be a percentage such as `"50%"`. `align` is `start`, `center`, `end` or `stretch`, `justify` is `start`, `center`, `end` or `between`, and colors are `black` or `white`. The pixel font is sharpest at multiples of 8.

To see what a plugin draws, run `plugin:preview` with its file, which can be anywhere:

```shell
cargo run --quiet -- plugin:preview plugins/weather.tsx
```

It saves an image for each size a TRMNL screen can give a plugin, and prints errors and anything written with `console.log`. Use `--set` to try a setting, as in `--set list=new`, and `--help` for the rest. It allows everything the file asks for, so only run it on a plugin you wrote or have read. In a fresh clone, it needs no database or `.env`.

To test a plugin with saved responses, use the [npm package](npm). It runs the same engine, without Rust or a server.

On a running server, sign in and open `/previews/` followed by the plugin's name, such as `/previews/weather`. It uses the plugin's default settings. Add `?layout=1Lx1R` for the left half, `1Tx1B` for the top half or `2x2` for a quarter, and `page=2` for the second page. Reload after you save the file; there's no need to rebuild.

If a plugin in a playlist fails, the playlist shows where. When it can't get its data, Ferropaper tries again after a minute, then waits twice as long each time, up to an hour. **Fetch new data** tries straight away.

### Publishing a plugin

Put the plugin in a public GitHub repository, as `plugin.tsx` or `plugin.jsx` at the top level, then publish a [release](https://docs.github.com/en/repositories/releasing-projects-on-github/managing-releases-in-a-repository). People install it by the repository's name. Drafts and pre-releases are ignored.

The plugin has to be a single file of up to 256 KB. Keep its code readable, because people review it before they install it. To publish an update, make another release with a new tag.

To keep several plugins in one repository, give each its own folder with a `plugin.tsx`, and list the folders in a `ferropaper.json` file at the top level:

```json
{
    "plugins": ["trains", "buses"]
}
```

Folder names have to be in lowercase, and can be nested, such as `uk/trains`. People install each plugin separately. They all share the repository's latest release, so a release has to include every plugin.

## License

Ferropaper is open-source software licensed under the [MIT license](LICENSE.md).
