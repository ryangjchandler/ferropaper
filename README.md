# Ferropaper

A self-hosted [TRMNL](https://trmnl.com) server powered by [Laravel Rust](https://laravel.com/rust).

> [!NOTE]
> Ferropaper is in early development and can't drive a TRMNL device yet.

## Self-hosting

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

## License

Ferropaper is open-source software licensed under the [MIT license](LICENSE.md).
