#!/bin/sh
set -eu
umask 077
export _APP_SMS_FROM=Example _APP_SMS_PROVIDER=sms://mock
php -S 127.0.0.1:5000 apps/worker-messaging/tests/replay.php >/tmp/server.log 2>&1 &
server=$!
trap 'kill "$server" 2>/dev/null || true' EXIT
php -r 'for ($i = 0; $i < 100; $i++) { if (@fsockopen("127.0.0.1", 5000)) exit(0); usleep(10000); } exit(1);'
php -d display_errors=stderr -d opcache.enable_cli=1 -d opcache.jit_buffer_size=64M -d opcache.jit=tracing apps/worker-messaging/tests/replay.php > /tmp/recording.json 2>/tmp/recording-errors.log || { echo "PHP recording failed" >&2; exit 1; }
/replay --ignored --nocapture
test -s /tmp/rust-receipt.json
php apps/worker-messaging/tests/replay.php 2>/tmp/redrive-errors.log | grep -qx 'PHP redrive skipped'
