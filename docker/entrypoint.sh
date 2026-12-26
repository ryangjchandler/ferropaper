#!/bin/sh
set -eu

# Without an APP_KEY, generate one and keep it in the storage volume so sessions survive restarts.
if [ -z "${APP_KEY:-}" ]; then
    key_file=storage/app.key
    if [ ! -s "$key_file" ]; then
        (umask 077 && ferropaper key:generate --show > "$key_file.tmp")
        mv "$key_file.tmp" "$key_file"
    fi
    APP_KEY=$(cat "$key_file")
    export APP_KEY
fi

# With no arguments, migrate and serve. Otherwise run the given console command.
if [ "$#" -eq 0 ]; then
    ferropaper migrate --force
fi

exec ferropaper "$@"
