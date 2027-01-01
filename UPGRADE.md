# Upgrading

What you need to do when you update Ferropaper, newest version first. If you skip versions, follow each one between yours and the new one, from the oldest up. [CHANGELOG.md](CHANGELOG.md) has everything else that changed.

With Docker, `git pull`, `docker compose pull` and `docker compose up -d` update the app and its database. If you build the image yourself, run `git pull` and `docker compose up -d --build` instead. Elsewhere, run `ferropaper migrate --force` before the new version starts.

## From 0.0.3 to 0.0.4

### Keep your data in MySQL

With Docker, Ferropaper now uses SQLite unless you ask for MySQL. To keep the data you have, add this line to `.env` before you update:

```ini
COMPOSE_FILE=compose.yaml:compose.mysql.yaml
```

Without it, Ferropaper starts again with an empty database and a new `admin` password. That doesn't delete your data: add the line and run `docker compose up -d` to get it back. Nothing changes if you don't use this repository's `compose.yaml`.

### Stop using Redis and SQS

This only matters if you changed `CACHE_STORE`, `SESSION_DRIVER` or `QUEUE_CONNECTION` to `redis` or `sqs`. Set them back to `database`, or remove them. If sessions were in Redis, you need to sign in again.

## From 0.0.2 to 0.0.3

### Sign in

Every page now needs a username and password. When the new version starts, it creates a user named `admin` and writes the password to its log:

```shell
docker compose logs app | grep "Sign in"
```

Then change both under **Account**. From 0.0.4, it asks you for your own password when you sign in. If you can't find the password, [get a new one](README.md#signing-in). Your devices keep working without any changes.

If `APP_URL` starts with `https://`, you can only sign in over HTTPS, even if the server also has a local `http://` address.

### Update anything that opens Ferropaper's pages

A monitor or script that requests a page now gets sent to the sign-in page. To check that the server is up, request `/up` instead. Plugin previews moved from `/api/previews/` to `/previews/`, and need you to sign in.

### Keep your `APP_KEY`

If you turn on two-factor sign-in, Ferropaper encrypts it with `APP_KEY`. Docker keeps the key in the `storage` volume unless you set one. If you lose or change the key, you can't sign in until you run `user:turn-off-two-factor`.

## From 0.0.1 to 0.0.2

### Keep the plugins you use

Ferropaper no longer includes [20 of its plugins](CHANGELOG.md#002---2027-01-01), and playlists pass over a screen whose plugin is missing. To keep one:

1. Download its file from [0.0.1](https://github.com/ryangjchandler/ferropaper/tree/v0.0.1/plugins).
2. After you update, open **Plugins**, select **Write a plugin** and upload the file, with the same name.
3. Select **Allow** if it asks. Your screens then use it again, with the same settings.

If you keep `github`, add its token back to `compose.yaml`, under `environment`:

```yaml
PLUGIN_GITHUB_TOKEN: ${PLUGIN_GITHUB_TOKEN:-}
```
