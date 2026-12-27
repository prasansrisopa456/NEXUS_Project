#!/usr/bin/env bash
# The tests that need a database server: those of `packages/postgres`,
# `std/database/mysql`, and `std/database/redis`, and the service of
# `examples/service` while its database is restarted
# (`service-restart.py`), against PostgreSQL, MySQL, and Redis in
# containers that take only TLS from the network, with certificates made
# here and thrown away after. Needs Docker, the `openssl` command, and
# Python.
#
#   scripts/test-databases.sh            start, test everything, remove
#   scripts/test-databases.sh start      start and print how to reach them
#   scripts/test-databases.sh test       the tests of the drivers
#   scripts/test-databases.sh service    the service across a restart
#   scripts/test-databases.sh stop       remove the containers
#
# `test` and `service` need the containers to be running.
#
# `NEXUS` names the compiler; without it, `target/release/nexus` of this
# repository is built.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
work="$root/target/test-databases"
pg=nexus-test-postgres
my=nexus-test-mysql
rd=nexus-test-redis
pg_port=${NEXUS_PG_PORT:-55432}
my_port=${NEXUS_MYSQL_PORT:-53306}
rd_port=${NEXUS_REDIS_PORT:-56379}
# Passwords of databases that exist only while the tests run.
password=nexus-test-only

stop() {
    docker rm -f "$pg" "$my" "$rd" >/dev/null 2>&1 || true
}

certificates() {
    mkdir -p "$work/certs"
    cd "$work/certs"
    openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:P-256 -nodes -keyout ca.key -out ca.pem -days 30 \
        -subj "/CN=NEXUS database tests" -addext "basicConstraints=critical,CA:TRUE" -addext "keyUsage=critical,keyCertSign,cRLSign" 2>/dev/null
    openssl req -newkey ec -pkeyopt ec_paramgen_curve:P-256 -nodes -keyout server.key -out server.csr -subj "/CN=localhost" 2>/dev/null
    printf 'subjectAltName=DNS:localhost,IP:127.0.0.1\nbasicConstraints=CA:FALSE\nextendedKeyUsage=serverAuth\n' > ext.cnf
    openssl x509 -req -in server.csr -CA ca.pem -CAkey ca.key -CAcreateserial -out server.pem -days 30 -extfile ext.cnf 2>/dev/null
    # PostgreSQL takes a password from the network only over TLS.
    printf 'local all all trust\nhostssl all all all scram-sha-256\n' > pg_hba.conf
    chmod 644 pg_hba.conf
    # The key is read inside the containers by another user.
    chmod 644 server.key
    cd "$root"
}

start() {
    stop
    certificates
    docker run -d --name "$pg" -p "127.0.0.1:$pg_port:5432" \
        -e POSTGRES_PASSWORD="$password" -e POSTGRES_USER=nexus -e POSTGRES_DB=nexus \
        -v "$work/certs:/certs:ro" --entrypoint bash postgres:17 -c \
        'install -d -o postgres -m 700 /ssl && install -o postgres -m 600 /certs/server.key /ssl/ && install -o postgres -m 644 /certs/server.pem /certs/pg_hba.conf /ssl/ &&
         exec docker-entrypoint.sh postgres -c hba_file=/ssl/pg_hba.conf -c ssl=on -c ssl_cert_file=/ssl/server.pem -c ssl_key_file=/ssl/server.key' >/dev/null
    docker run -d --name "$my" -p "127.0.0.1:$my_port:3306" \
        -e MYSQL_ROOT_PASSWORD="$password" -e MYSQL_DATABASE=nexus -e MYSQL_USER=nexus -e MYSQL_PASSWORD="$password" \
        -v "$work/certs:/certs:ro" --entrypoint bash mysql:8.4 -c \
        'install -d -o mysql -m 700 /ssl && install -o mysql -m 600 /certs/server.key /ssl/ && install -o mysql -m 644 /certs/server.pem /certs/ca.pem /ssl/ &&
         exec docker-entrypoint.sh mysqld --ssl-ca=/ssl/ca.pem --ssl-cert=/ssl/server.pem --ssl-key=/ssl/server.key --require-secure-transport=ON --mysql-native-password=ON' >/dev/null
    docker run -d --name "$rd" -p "127.0.0.1:$rd_port:6379" -v "$work/certs:/certs:ro" redis:7-alpine \
        redis-server --port 0 --tls-port 6379 --tls-cert-file /certs/server.pem --tls-key-file /certs/server.key \
        --tls-ca-cert-file /certs/ca.pem --tls-auth-clients no --requirepass "$password" >/dev/null
    wait_ready
}

# Both images start the server once to set it up and then again, so a
# server is ready when it answers on the network, which the first does
# not do.
wait_ready() {
    for _ in $(seq 1 180); do
        if docker exec "$pg" pg_isready -q -h 127.0.0.1 -U nexus 2>/dev/null &&
            docker exec "$my" mysqladmin ping -h 127.0.0.1 -P 3306 --protocol=tcp -u nexus -p"$password" --silent >/dev/null 2>&1 &&
            docker exec "$rd" redis-cli --tls --cacert /certs/ca.pem -a "$password" --no-auth-warning ping >/dev/null 2>&1; then
            return
        fi
        sleep 1
    done
    echo "the databases did not start" >&2
    docker logs --tail 30 "$pg" >&2
    docker logs --tail 30 "$my" >&2
    docker logs --tail 30 "$rd" >&2
    exit 1
}

settings() {
    export NEXUS_TEST_DB_CA="$work/certs/ca.pem"
    export NEXUS_TEST_DB_PASSWORD="$password"
    export NEXUS_TEST_POSTGRES_PORT="$pg_port"
    export NEXUS_TEST_MYSQL_PORT="$my_port"
    export NEXUS_TEST_REDIS_PORT="$rd_port"
}

compiler() {
    nexus=${NEXUS:-}
    if [ -z "$nexus" ]; then
        (cd "$root" && cargo build --release --quiet)
        nexus="$root/target/release/nexus"
    fi
}

run_tests() {
    compiler
    settings
    local failed=0
    echo "== packages/postgres"
    (cd "$root/packages/postgres" && NEXUS_LEAK_CHECK=1 "$nexus" test lib_test.nx) || failed=1
    for driver in mysql redis; do
        echo "== std/database/$driver"
        (cd "$root/std/database" && NEXUS_STD="$root/std" NEXUS_LEAK_CHECK=1 "$nexus" test "${driver}_test.nx") || failed=1
    done
    return $failed
}

run_service() {
    compiler
    local failed=0
    python3 "$root/scripts/service-restart.py" "$nexus" postgres "$pg" "$pg_port" "$work/certs/ca.pem" "$password" || failed=1
    python3 "$root/scripts/service-restart.py" "$nexus" mysql "$my" "$my_port" "$work/certs/ca.pem" "$password" || failed=1
    return $failed
}

case "${1:-run}" in
    start)
        start
        settings
        echo "export NEXUS_TEST_DB_CA='$NEXUS_TEST_DB_CA' NEXUS_TEST_DB_PASSWORD=$password NEXUS_TEST_POSTGRES_PORT=$pg_port NEXUS_TEST_MYSQL_PORT=$my_port NEXUS_TEST_REDIS_PORT=$rd_port"
        ;;
    stop) stop ;;
    test) run_tests ;;
    service) run_service ;;
    run)
        trap stop EXIT
        start
        failed=0
        run_tests || failed=1
        run_service || failed=1
        exit $failed
        ;;
    *) echo "usage: $0 [start|test|service|stop]" >&2; exit 2 ;;
esac
