#!/bin/sh
# Run in a disposable Appwrite container with an empty specs directory.
set -eu
out=app/config/specs
mkdir -p "$out"
test -z "$(ls -A "$out")"
# Refresh with cargo run --locked -p appwrite-server --bin appwrite-rust -- spec-routes > app/config/sdk-routes/live.json
cmp app/config/sdk-routes/live.json -

compare() {
    mode=$1
    version=$2
    export _APP_SDK_PREVIEW=$3
    echo "Comparing $mode specs (preview $_APP_SDK_PREVIEW)"
    php tests/e2e/specs/generate.php specs --version=latest --mode="$mode" --git=no --legacy
    mkdir /tmp/reference
    mv "$out"/* /tmp/reference/
    php tests/e2e/specs/generate.php specs --version=latest --mode="$mode" --git=no

    for suffix in '' -client -server -console; do
        file="open-api3-$version$suffix.json"
        test -s "$out/$file"
    done
    if [ "$mode" = normal ]; then
        for operation in teamsCreate usersList accountGet storageListBuckets messagingListMessages; do
            grep -q '"operationId": "'"$operation"'"' "$out/open-api3-latest.json"
        done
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
