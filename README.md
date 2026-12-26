# Ferropaper

A self-hosted [TRMNL](https://trmnl.com) server powered by [Laravel Rust](https://laravel.com/rust).

> [!NOTE]
> Ferropaper is in early development. A TRMNL can connect to it, and every device shows a clock that updates every five minutes.

## Hosting on Laravel Cloud

[Laravel Cloud](https://laravel.com/cloud) detects Ferropaper as a Laravel Rust app and fills in the build and start commands.

1. Fork this repository, then create an application from your fork in Laravel Cloud.
2. Add a **Laravel MySQL** database to the environment. Ferropaper doesn't support Postgres.
3. Check that the deploy commands include `ferropaper migrate --force`.
4. Click **Deploy**.

Cloud sets `APP_KEY`, `APP_URL` and `DATABASE_URL` for you. To hold each release back until it can serve requests, point the environment's health checks at `/up`. The [Laravel Rust deploy guide](https://laravel.com/cloud/docs/deploy-guides/laravel-rust) covers the rest.

## Self-hosting with Docker

You need [Docker](https://docs.docker.com/get-docker/) with Compose.

```shell
git clone https://github.com/ryangjchandler/ferropaper.git
cd ferropaper
docker compose up -d
```

The first start builds the image, which takes a few minutes. Then open `http://localhost:8000`.

To change the port or address, create a `.env` file next to `compose.yaml` before you start:

```ini
PORT=8080
APP_URL=http://192.168.1.10:8080
```

Your data lives in Docker volumes. To update, run `git pull` and then `docker compose up -d --build`.

## Connecting a TRMNL

In your TRMNL's Wi-Fi setup page, open **Advanced Settings**, then **Server**, and enter your server's address, such as `https://ferropaper.example.com` or `http://192.168.1.10:8000`. The device registers itself and shows its first screen. It can't reach `localhost`, so use an address that works from other machines on your network. With Docker, set `APP_URL` to that same address, because the server rejects requests for any other host.

Screens show times in UTC. To change that, set `DISPLAY_TIMEZONE` to a time zone such as `Europe/London`.

To see how much detail a screen can hold, set `DISPLAY_TEST_CARD=true`. Every device then shows a test card instead of the clock.

## License

Ferropaper is open-source software licensed under the [MIT license](LICENSE.md).
