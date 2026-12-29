#!/usr/bin/env bash
set -euo pipefail

[[ ${GITHUB_ACTIONS:?} == true && ${RUNNER_ENVIRONMENT:?} == github-hosted ]]
work=$(mktemp -d "$RUNNER_TEMP/servers.XXXXXX")
cd "$work"
mkdir tls
for ca in ca wrong-ca; do
    openssl req -x509 -newkey rsa:2048 -noenc -days 1 -subj "/CN=Test $ca" \
        -addext 'basicConstraints=critical,CA:TRUE' -keyout "$ca.key" -out "$ca.crt"
done
openssl req -x509 -newkey rsa:2048 -noenc -days 1 -subj /CN=localhost \
    -CA ca.crt -CAkey ca.key -keyout tls/server.key -out tls/server.crt \
    -addext 'basicConstraints=critical,CA:FALSE' -addext 'extendedKeyUsage=serverAuth' \
    -addext 'subjectAltName=DNS:localhost'
openssl verify -CAfile ca.crt -verify_hostname localhost tls/server.crt
cp ca.crt tls/
# Only this subdirectory is mounted. The container users have different IDs.
chmod 644 tls/server.key
echo "STATSCRAFT_TLS_DIR=$work" >> "$GITHUB_ENV"

# A client connecting to localhost may use either loopback address.
docker run -d --name postgres -p 127.0.0.1:5432:5432 -p '[::1]:5432:5432' -v "$work/tls:/tls:ro" \
    -e POSTGRES_PASSWORD=test "postgres:$1" bash -ec '
        install -o postgres -m 600 /tls/server.key /tmp/server.key
        exec docker-entrypoint.sh postgres -c ssl=on -c ssl_cert_file=/tls/server.crt -c ssl_key_file=/tmp/server.key
    '

options=(--ssl-ca=/tls/ca.crt --ssl-cert=/tls/server.crt --ssl-key=/tls/server.key)
docker run -d --name mysql -p 127.0.0.1:3306:3306 -p '[::1]:3306:3306' -v "$work/tls:/tls:ro" \
    -e MYSQL_ROOT_PASSWORD=test -e MYSQL_DATABASE=statscraft "mysql:$2" "${options[@]}"
docker run -d --name mariadb -p 127.0.0.1:3307:3306 -p '[::1]:3307:3306' -v "$work/tls:/tls:ro" \
    -e MARIADB_ROOT_PASSWORD=test -e MARIADB_DATABASE=statscraft "mariadb:$3" "${options[@]}"

mkdir dolt
cat >dolt/config.yaml <<'YAML'
listener:
  host: 0.0.0.0
  tls_key: /tls/server.key
  tls_cert: /tls/server.crt
YAML
start_dolt() {
    docker run -d --name "$1" -p "127.0.0.1:$2:3306" -p "[::1]:$2:3306" -v "$work/tls:/tls:ro" \
        -v "$work/dolt:/etc/dolt/servercfg.d:ro" -e DOLT_ROOT_PASSWORD=test \
        -e DOLT_ROOT_HOST=% -e DOLT_DATABASE=statscraft "dolthub/dolt-sql-server:$3"
}
start_dolt dolt 3309 2.2.2
start_dolt dolt2 3310 2.2.3

wait_for_tls() {
    for attempt in {1..60}; do
        if timeout 3 openssl s_client -starttls "$3" -connect "127.0.0.1:$2" \
            -CAfile ca.crt -verify_hostname localhost -verify_return_error -brief \
            </dev/null >probe.log 2>&1; then
            return
        fi
        sleep 1
    done
    echo "$1 did not accept TLS on port $2" >&2
    cat probe.log
    docker logs "$1"
    exit 1
}
wait_for_tls postgres 5432 postgres
wait_for_tls mysql 3306 mysql
wait_for_tls mariadb 3307 mysql
wait_for_tls dolt 3309 mysql
wait_for_tls dolt2 3310 mysql
