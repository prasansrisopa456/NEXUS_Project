#!/usr/bin/env bash
# The tests of `std/aws` against moto, a stand-in for AWS in a container.
# Nothing here reaches AWS: the keys are made by the stand-in and go away
# with it. Needs Docker and the `aws` command.
#
#   scripts/test-aws.sh          start, test, remove
#
# The tests run twice, without and with a check of the signatures (see
# `std/aws/live_test.nx`). `NEXUS` names the compiler; without it,
# `target/release/nexus` of this repository is built.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
name=nexus-test-aws
port=${NEXUS_AWS_PORT:-55000}
endpoint="http://127.0.0.1:$port"

stop() {
    docker rm -f "$name" >/dev/null 2>&1 || true
}
trap stop EXIT

nexus=${NEXUS:-}
if [ -z "$nexus" ]; then
    (cd "$root" && cargo build --release --quiet)
    nexus="$root/target/release/nexus"
fi

# Nothing of the machine's own settings of AWS is used.
export AWS_CONFIG_FILE=/dev/null AWS_SHARED_CREDENTIALS_FILE=/dev/null
export AWS_REGION=ap-southeast-1 AWS_DEFAULT_REGION=ap-southeast-1
export AWS_ENDPOINT_URL="$endpoint" AWS_PAGER=""
unset AWS_SESSION_TOKEN AWS_PROFILE

# Starts moto, with the arguments given to Docker.
start() {
    stop
    docker run -d --name "$name" -p "127.0.0.1:$port:5000" "$@" motoserver/moto:5.1.14 >/dev/null
    export AWS_ACCESS_KEY_ID=setup AWS_SECRET_ACCESS_KEY=setup
    for _ in $(seq 1 60); do
        curl -s -o /dev/null "$endpoint/moto-api/" && return
        sleep 1
    done
    echo "moto did not start" >&2
    exit 1
}

# What the tests use.
resources() {
    aws s3api create-bucket --bucket nexus-test --create-bucket-configuration LocationConstraint=ap-southeast-1 >/dev/null
    aws sqs create-queue --queue-name nexus-test >/dev/null
    aws sns create-topic --name nexus-test >/dev/null
    aws dynamodb create-table --table-name nexus-test --billing-mode PAY_PER_REQUEST \
        --attribute-definitions AttributeName=id,AttributeType=S --key-schema AttributeName=id,KeyType=HASH >/dev/null
    aws secretsmanager create-secret --name nexus-test --secret-string 'a secret' >/dev/null
    aws ssm put-parameter --name /nexus/test --type SecureString --value 'a parameter' >/dev/null
    aws ses verify-email-identity --email-address shop@example.com
}

tests() {
    (cd "$root/std/aws" && NEXUS_STD="$root/std" NEXUS_LEAK_CHECK=1 NEXUS_TEST_AWS=1 "$nexus" test live_test.nx)
}

failed=0

echo "== every service, signatures not checked"
start
resources
tests || failed=1

echo "== signatures checked"
# The first ten requests are not checked: they make the user whose keys
# sign all the others, and what the tests use.
start -e INITIAL_NO_AUTH_ACTION_COUNT=10
aws iam create-user --user-name nexus >/dev/null
aws iam put-user-policy --user-name nexus --policy-name all \
    --policy-document '{"Version":"2012-10-17","Statement":[{"Effect":"Allow","Action":"*","Resource":"*"}]}'
read -r access secret < <(aws iam create-access-key --user-name nexus --query 'AccessKey.[AccessKeyId,SecretAccessKey]' --output text)
resources
export AWS_ACCESS_KEY_ID="$access" AWS_SECRET_ACCESS_KEY="$secret"
export NEXUS_TEST_AWS_SIGNED=1
tests || failed=1

exit $failed
