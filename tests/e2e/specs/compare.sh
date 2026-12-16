#!/bin/sh
# Run in a disposable Appwrite container with an empty specs directory.
set -eu
out=app/config/specs
mkdir -p "$out"
test -z "$(ls -A "$out")"
cat > /tmp/routes.json

compare() {
    mode=$1
    version=$2
    export _APP_SDK_PREVIEW=$3
    echo "Comparing $mode specs (preview $_APP_SDK_PREVIEW)"
    php app/cli.php specs --version=latest --mode="$mode" --git=no
    mkdir /tmp/reference
    mv "$out"/* /tmp/reference/
    php tests/e2e/specs/rust.php specs --version=latest --mode="$mode" --git=no < /tmp/routes.json

    for suffix in '' -client -server -console; do
        file="open-api3-$version$suffix.json"
        test -s "$out/$file"
    done
    if [ "$mode" = normal ]; then
        grep -q 'teamsCreate' "$out/open-api3-latest.json"
    fi
    # Compare both sets so a missing or additional format also fails.
    for file in /tmp/reference/* "$out"/*; do
        name=$(basename "$file")
        cmp "/tmp/reference/$name" "$out/$name"
    done
    mv /tmp/reference "/tmp/reference-$mode-$3"
    mkdir "/tmp/candidate-$mode-$3"
    mv "$out"/* "/tmp/candidate-$mode-$3/"
}

compare normal latest disabled
compare normal latest enabled
compare mocks mocks disabled
