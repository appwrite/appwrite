#!/bin/sh
set -eu

smoke="$(dirname "$0")/smoke.php"
version=$(php -r 'echo phpversion("utopia");')

expect_failure() {
    expected=$1
    shift
    status=0
    message=$("$@" "$smoke" 2>&1) || status=$?
    echo "exit $status: $message"
    [ "$status" -eq 1 ] && [ "$message" = "$expected" ] || exit 1
}

expect_failure 'utopia did not load' php -n
expect_failure "phpversion(utopia) is $version, expected wrong" env STAMP=wrong php
expect_failure 'domain check failed' env STAMP= php -d utopia.libraries=system
STAMP="$version" php "$smoke"
