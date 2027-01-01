# Changelog

What changed in each version of Ferropaper, newest first. For what you need to do when you update, see [UPGRADE.md](UPGRADE.md). The npm package `@ferropaper/testing` has versions of its own.

## [0.0.4](https://github.com/ryangjchandler/ferropaper/releases/tag/v0.0.4) - 2027-01-01

### Added

- SQLite, which needs no server of its own.
- After you sign in with a password Ferropaper made up, you have to choose your own.

### Changed

- Docker keeps your data in SQLite by default. MySQL still works, with `compose.mysql.yaml`.
- Usernames are in lower case, and you can enter them in any case.
- Docker downloads a ready-made image from `ghcr.io/ryangjchandler/ferropaper` instead of building one. You can still build it yourself with `docker compose up -d --build`.

### Removed

- Redis and SQS. The cache, queue and sessions use the database, as they did by default.

## [0.0.3](https://github.com/ryangjchandler/ferropaper/releases/tag/v0.0.3) - 2027-01-01

### Added

- You sign in with a username and password. The first start creates a user named `admin` and writes a random password to the log, and the **Account** page changes both.
- Two-factor sign-in, with an authenticator app and recovery codes. It's off until you turn it on under **Account**.
- Commands for when you're locked out: `user:reset-password` and `user:turn-off-two-factor`.
- `bin/ferropaper`, which runs a command with the release build.

### Changed

- Plugin previews moved from `/api/previews/` to `/previews/`, and need you to sign in.

## [0.0.2](https://github.com/ryangjchandler/ferropaper/releases/tag/v0.0.2) - 2027-01-01

### Removed

- 20 of the included plugins: `agenda`, `calendar`, `countdown`, `crypto`, `github`, `github-commits`, `hacker-news`, `image`, `on-this-day`, `poem`, `pushed-image`, `quote`, `rss`, `status-pages`, `stocks`, `sun-and-moon`, `todo-list`, `tube-status`, `wikipedia` and `year-progress`. The ones that stay are `clock`, `custom-text`, `test-card` and `weather`, and the `battery`, `last-updated` and `wifi` widgets.
- `PLUGIN_GITHUB_TOKEN` from `compose.yaml`, because only the `github` plugin used it.

## [0.0.1](https://github.com/ryangjchandler/ferropaper/releases/tag/v0.0.1) - 2027-01-01

The first release.

- Playlists with schedules, split screens and a status bar, set up in a screen builder with live previews.
- Plugins written in TypeScript and JSX. Several are included, and you can write your own in the browser or install them from GitHub releases.
- Settings for each device's refresh rate, quiet hours, button actions and display.
- Alerts by ntfy or email.
