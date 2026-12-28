#!/bin/sh
set -e

cd "$(dirname "$0")/../.."

port="${BROWSER_PORT:-8123}"
folder="storage/framework/testing/browser"

rm -rf "$folder"
mkdir -p "$folder"

export APP_ENV=testing
export APP_URL="http://localhost:$port"
export SERVER_PORT="$port"
export DATABASE_URL="sqlite://$PWD/$folder/database.sqlite?mode=rwc"
export SESSION_DRIVER=database
export MAIL_MAILER=log
export LOG_CHANNEL=stderr
export WIREUP_LOCAL_FONTS=false

[ -f public/build/manifest.json ] || bun run build

cargo build --quiet --bin wireup

target/debug/wireup migrate --force > /dev/null
target/debug/wireup wireup:admin --name "Browser Owner" --email owner@browser.test --password browser-pass-1234 > /dev/null

exec target/debug/wireup serve
