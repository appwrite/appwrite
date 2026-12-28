#!/usr/bin/env bash
# The PostgreSQL the database cases run against, as a throwaway container on
# the dev stack's network: the image of docker-compose.yml's `postgresql`
# service (appwrite/postgres, with PostGIS, pgvector and pg_trgm), so both
# runtimes see the server Appwrite runs on.
#
#   tests/compat/database/services.sh up     # start it
#   tests/compat/database/services.sh up-replay  # fresh servers for recorded cases only
#   bin/compat check database
#   tests/compat/database/services.sh down   # stop it
#
# Endpoints match tests/compat/compat.json (`database-postgres`): the PHP
# driver reaches compat-database-postgres:5432 on the network, the Rust
# driver and the runner localhost:16432. Each case runs in its own schema
# (`${ns}`), so the two runtimes never share tables.
#
# The MariaDB and MySQL adapters' cases run on the images of the library's
# own CI and Appwrite's docker-compose.yml (mariadb:10.11, mysql:8.0.43):
# `database-mariadb` (compat-database-mariadb:3306, localhost:16306) and
# `database-mysql` (compat-database-mysql:3306, localhost:16307), where a
# case's schema is a database (`${ns}`).
#
# The extensions and the `utf8_ci_ai` collation Postgres::create() installs
# are server- and database-wide; they are created here once, so the two
# runtimes' concurrent CREATE ... IF NOT EXISTS never race each other.
#
# A Redis next to it (compat-database-redis, the dev stack's image) holds
# the Redis caches and the Redis database adapter's keys (`database-redis*`
# in compat.json): database 0 is PHP's private cache, 1 Rust's, 4 and 5
# their second ones (a Mirror's destination), 2 a cache both runtimes share
# (interop) and 3 the Redis adapter's keyspace, whose keys carry the case
# namespace. It is the cases' own server, so `db.open`
# may flush a private cache database.
set -euo pipefail
network="${COMPAT_NETWORK:-appwrite}"
image="${COMPAT_POSTGRES_IMAGE:-appwrite/postgres:0.1.0}"
mariadb_image="${COMPAT_MARIADB_IMAGE:-mariadb:10.11}"
mysql_image="${COMPAT_MYSQL_IMAGE:-mysql:8.0.43}"
mongo_image="${COMPAT_MONGO_IMAGE:-mongo:8.3.17}"
redis_image="${COMPAT_REDIS_IMAGE:-redis:7.4.7-alpine}"

# Pulls an image that is not here yet, three times at most: a registry that
# resets the connection fails a pull now and then.
pull() {
    docker image inspect "$1" >/dev/null 2>&1 && return 0
    for attempt in 1 2 3; do
        docker pull --quiet "$1" >/dev/null && return 0
        echo "pulling $1 failed (attempt $attempt of 3)" >&2
        [ "$attempt" -lt 3 ] && sleep 10
    done
    return 1
}

# Starts a MariaDB/MySQL server (container, image, host port, server and
# client binaries, then any server options of its own) and waits until it
# answers queries. The cases are DDL-heavy (every case creates and drops its
# collections, every attribute an ALTER TABLE) and InnoDB makes each DDL
# durable with fsyncs, so the data directory is a tmpfs and the servers skip
# what only durability needs (redo log flush at commit, doublewrite, file
# syncs): MySQL runs its cases ~5x faster. No case observes the difference.
mysql_up() {
    local name="$1" img="$2" port="$3" server="$4" client="$5"
    shift 5
    if ! docker ps --format '{{.Names}}' | grep -qx "$name"; then
        docker run -d --rm --network "$network" --name "$name" \
            --tmpfs /var/lib/mysql:rw \
            -e MYSQL_ROOT_PASSWORD=password -p "$port:3306" "$img" \
            "$server" --max_allowed_packet=1G --max_connections=500 \
            --innodb-flush-log-at-trx-commit=0 --innodb-doublewrite=0 --innodb-flush-method=nosync \
            "$@" >/dev/null
    fi
    for _ in $(seq 1 120); do
        if docker exec "$name" "$client" --protocol=tcp -h127.0.0.1 -uroot -ppassword -e 'SELECT 1' >/dev/null 2>&1; then
            return 0
        fi
        sleep 1
    done
    echo "$name did not become ready" >&2
    return 1
}

# Starts the MongoDB the MongoDB adapter's cases run on (`database-mongo`,
# compat-database-mongo:27017, localhost:16717): the image of
# docker-compose.yml's `mongodb` service, as a single-node replica set with
# authentication, as Appwrite runs it, so transactions work. The Rust driver
# and the runner dial it directly, since the set advertises its member by its
# network name. Each case works in its own database (`${ns}`).
mongo_up() {
    # Recorded TTL polls replay without PHP's sleeps. Keep the expired row
    # until both drivers have checked it. Normal up retains physical expiry
    # for the recorder and the database integration suite.
    local ttl_monitor=true
    if [ "$1" = up-replay ]; then
        ttl_monitor=false
    fi
    if ! docker ps --format '{{.Names}}' | grep -qx compat-database-mongo; then
        # A replica set with authentication needs a keyfile its members share. WiredTiger keeps
        # a file open per collection and index, and the cases make thousands, so the open-file
        # limit is docker-compose.yml's.
        docker run -d --rm --network "$network" --name compat-database-mongo -p 16717:27017 \
            --tmpfs /data/db:rw --ulimit nofile=262144:262144 \
            -e MONGO_INITDB_ROOT_USERNAME=root -e MONGO_INITDB_ROOT_PASSWORD=password \
            --entrypoint bash "$mongo_image" -c '
                openssl rand -base64 756 > /etc/mongo-keyfile
                chmod 400 /etc/mongo-keyfile
                chown mongodb:mongodb /etc/mongo-keyfile
                exec docker-entrypoint.sh mongod --replSet rs0 --bind_ip_all --keyFile /etc/mongo-keyfile --wiredTigerCacheSizeGB 0.5
            ' >/dev/null
    fi
    for _ in $(seq 1 120); do
        state=$(docker exec compat-database-mongo mongosh -u root -p password --authenticationDatabase admin --quiet --eval "
            try {
                const hello = db.adminCommand({hello: 1});
                if (hello.isWritablePrimary && hello.setName === 'rs0') {
                    if (!db.adminCommand({setParameter: 1, ttlMonitorEnabled: $ttl_monitor}).ok) quit(1);
                    // Writes acknowledged by the one member, so a write's
                    // latency is its round trip, not the journal's interval.
                    db.adminCommand({setDefaultRWConcern: 1, defaultWriteConcern: {w: 1}});
                    print('ready');
                    quit(0);
                }
            } catch (e) {}
            try { rs.initiate({_id: 'rs0', members: [{_id: 0, host: 'compat-database-mongo:27017'}]}); } catch (e) {}
            print('waiting');
        " 2>/dev/null || true)
        if [ "$state" = "ready" ]; then
            return 0
        fi
        sleep 1
    done
    echo "compat-database-mongo did not become ready" >&2
    return 1
}

case "${1:-up}" in
up|up-replay)
    pids=()
    for each in "$image" "$redis_image" "$mariadb_image" "$mysql_image" "$mongo_image"; do
        pull "$each" &
        pids+=("$!")
    done
    for pid in "${pids[@]}"; do
        wait "$pid"
    done
    if ! docker ps --format '{{.Names}}' | grep -qx compat-database-postgres; then
        docker run -d --rm --network "$network" --name compat-database-postgres \
            -e POSTGRES_USER=root -e POSTGRES_PASSWORD=password -e POSTGRES_DB=root \
            -p 16432:5432 "$image" postgres -c max_connections=500 >/dev/null
    fi
    if ! docker ps --format '{{.Names}}' | grep -qx compat-database-redis; then
        docker run -d --rm --network "$network" --name compat-database-redis \
            -p 16479:6379 "$redis_image" >/dev/null
    fi
    for _ in $(seq 1 90); do
        if docker exec compat-database-redis redis-cli ping >/dev/null 2>&1 \
            && docker exec compat-database-postgres pg_isready -U root -d root >/dev/null 2>&1 \
            && docker exec compat-database-postgres psql -U root -d root -Atc 'select 1' >/dev/null 2>&1; then
            docker exec compat-database-postgres psql -U root -d root -q -v ON_ERROR_STOP=1 \
                -c 'CREATE EXTENSION IF NOT EXISTS postgis' \
                -c 'CREATE EXTENSION IF NOT EXISTS vector' \
                -c 'CREATE EXTENSION IF NOT EXISTS pg_trgm' \
                -c "CREATE COLLATION IF NOT EXISTS utf8_ci_ai (provider = icu, locale = 'und-u-ks-level1', deterministic = false)" \
                >/dev/null
            # A second database for a Mirror's destination
            # (`database-postgres-mirror`), set up the same way.
            if [ "$(docker exec compat-database-postgres psql -U root -d root -Atc "SELECT 1 FROM pg_database WHERE datname = 'mirror'")" != 1 ]; then
                docker exec compat-database-postgres psql -U root -d root -q -c 'CREATE DATABASE mirror' >/dev/null
            fi
            docker exec compat-database-postgres psql -U root -d mirror -q -v ON_ERROR_STOP=1 \
                -c 'CREATE EXTENSION IF NOT EXISTS postgis' \
                -c 'CREATE EXTENSION IF NOT EXISTS vector' \
                -c 'CREATE EXTENSION IF NOT EXISTS pg_trgm' \
                -c "CREATE COLLATION IF NOT EXISTS utf8_ci_ai (provider = icu, locale = 'und-u-ks-level1', deterministic = false)" \
                >/dev/null
            mysql_up compat-database-mariadb "$mariadb_image" 16306 mariadbd mariadb
            mysql_up compat-database-mysql "$mysql_image" 16307 mysqld mysql --skip-log-bin
            mongo_up "${1:-up}"
            exit 0
        fi
        sleep 1
    done
    echo "compat-database-postgres or compat-database-redis did not become ready" >&2
    exit 1
    ;;
down)
    docker stop compat-database-postgres compat-database-redis >/dev/null 2>&1 || true
    docker stop compat-database-mariadb >/dev/null 2>&1 || true
    docker stop compat-database-mysql >/dev/null 2>&1 || true
    docker stop compat-database-mongo >/dev/null 2>&1 || true
    ;;
*)
    echo "usage: $0 up|up-replay|down" >&2
    exit 2
    ;;
esac
