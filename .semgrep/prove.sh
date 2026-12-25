#!/usr/bin/env bash
# Prove every ERROR class fails the CI scan on a known-bad snippet (with its
# own rule id) and that the house patterns stay clean. Scratch files live
# under src/Appwrite/Platform/Modules/Databases and crates/appwrite/functions
# only for this process (inside the rule path includes) and are removed on exit.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

SEMGREP="${SEMGREP:-semgrep}"
PHP="$ROOT/src/Appwrite/Platform/Modules/Databases/_semgrep_prove"
RUST="$ROOT/crates/appwrite/functions/src/_semgrep_prove"
mkdir -p "$PHP" "$RUST"
trap 'rm -rf "$PHP" "$RUST"' EXIT

SCRATCH="$PHP" LANGUAGE=php EXTENSION=php

fail() {
    echo "prove: $*" >&2
    exit 1
}

# Semgrep spends seconds loading the rules on every start, so the snippets are only written here
# and `prove` scans them all at once.
EXPECTED=()
CLEAN=()

# expect_error <rule-id> <name>: stdin is the snippet, in $LANGUAGE.
expect_error() {
    local file="$SCRATCH/$2.$EXTENSION"
    [ ! -e "$file" ] || fail "$2 is used twice"
    cat >"$file"
    EXPECTED+=("${file#"$ROOT/"}" "$LANGUAGE.appwrite.$1" "$1" "$2")
}

# expect_clean <name>: stdin is the snippet, in $LANGUAGE.
expect_clean() {
    local file="$SCRATCH/$1.$EXTENSION"
    [ ! -e "$file" ] || fail "$1 is used twice"
    cat >"$file"
    CLEAN+=("${file#"$ROOT/"}" "$1")
}

# prove: scans every snippet and compares each one's ERROR findings with what it expects.
prove() {
    local index files=() found file status=0
    for ((index = 0; index < ${#EXPECTED[@]}; index += 4)); do files+=("${EXPECTED[index]}"); done
    for ((index = 0; index < ${#CLEAN[@]}; index += 2)); do files+=("${CLEAN[index]}"); done

    found="$("$SEMGREP" scan \
        --config .semgrep \
        --metrics=off \
        --quiet \
        --severity ERROR \
        --exclude .semgrep \
        --json "${files[@]}")" || fail "semgrep could not scan the snippets"
    # A snippet Semgrep skipped or failed to read must not count as clean.
    for file in "${files[@]}"; do
        jq -e --arg file "$file" '.paths.scanned | index($file)' <<<"$found" >/dev/null || fail "$file was not scanned"
    done

    for ((index = 0; index < ${#EXPECTED[@]}; index += 4)); do
        if jq -e --arg file "${EXPECTED[index]}" --arg id "${EXPECTED[index + 1]}" \
            'any(.results[]; .path == $file and (.check_id | endswith($id)))' <<<"$found" >/dev/null; then
            echo "ok: ${EXPECTED[index + 2]} fails on ${EXPECTED[index + 3]}"
        else
            echo "prove: expected ERROR ${EXPECTED[index + 2]} on ${EXPECTED[index + 3]}" >&2
            status=1
        fi
    done
    for ((index = 0; index < ${#CLEAN[@]}; index += 2)); do
        if jq -e --arg file "${CLEAN[index]}" 'any(.results[]; .path == $file)' <<<"$found" >/dev/null; then
            echo "prove: expected no ERROR findings on ${CLEAN[index + 1]}" >&2
            status=1
        else
            echo "ok: ${CLEAN[index + 1]} is clean"
        fi
    done
    return "$status"
}

expect_error skip-ungated-load bad-skip <<'PHP'
<?php
$transaction = $authorization->skip(fn () => $dbForProject->getDocument('transactions', $transactionId));
PHP

expect_error account-token-secret-scope-gate bad-token <<'PHP'
<?php
class Create
{
    public function action(Document $user, Response $response, ?Key $apiKey): void
    {
        $response->dynamic($token, Response::MODEL_TOKEN);
    }
}
PHP

expect_error related-permissions-helper bad-related <<'PHP'
<?php
class Update extends Action
{
    public function action(Document $relatedDocument): void
    {
        $relatedDocument->setAttribute('$permissions', $permissions);
    }
}
PHP

expect_error route-without-scope bad-route-scope <<'PHP'
<?php
class Create extends Action
{
    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_POST)
            ->setHttpPath('/v1/things')
            ->groups(['api', 'things'])
            ->callback($this->action(...));
    }
}
PHP

expect_error route-without-api-group bad-route-group <<'PHP'
<?php
class Delete extends Action
{
    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_DELETE)
            ->setHttpPath('/v1/things/:thingId')
            ->groups(['things'])
            ->label('scope', 'things.write')
            ->callback($this->action(...));
    }
}
PHP

expect_error guest-url-without-publicurl bad-guest-url <<'PHP'
<?php
class Get extends Action
{
    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_GET)
            ->setHttpPath('/v1/avatars/preview')
            ->groups(['api', 'avatars'])
            ->label('scope', 'avatars.read')
            ->param('previewUrl', '', new URL(), 'Page to render.')
            ->callback($this->action(...));
    }
}
PHP

expect_error redirect-param-without-validator bad-redirect <<'PHP'
<?php
class Create extends Action
{
    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_POST)
            ->setHttpPath('/v1/things/redirect')
            ->groups(['api'])
            ->label('scope', 'sessions.write')
            ->param('success', '', new URL(), 'Success URL.')
            ->callback($this->action(...));
    }
}
PHP

expect_error unbounded-map-to-outbound bad-map <<'PHP'
<?php
class Get extends Action
{
    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_GET)
            ->setHttpPath('/v1/avatars/fetch')
            ->groups(['api'])
            ->label('scope', 'public')
            ->param('headers', [], new Assoc(), 'Headers to forward.')
            ->callback($this->action(...));
    }
}
PHP

expect_error header-blocklist-filter bad-blocklist <<'PHP'
<?php
class Get extends Action
{
    private const BLOCKED_HEADERS = ['authorization', 'cookie'];
}
PHP

expect_error client-ip-header bad-ip <<'PHP'
<?php
$ip = $request->getHeader('cf-connecting-ip', '');
PHP

expect_error default-secret-placeholder bad-placeholder <<'PHP'
<?php
$key = System::getEnv('_APP_OPENSSL_KEY_V1', 'changeme');
PHP

expect_error default-secret-placeholder bad-placeholder-constant <<'PHP'
<?php
$key = System::getEnv('_APP_OPENSSL_KEY_V1', EncryptionKey::PLACEHOLDER);
PHP

expect_error unsafe-dynamic-code bad-unserialize <<'PHP'
<?php
$state = \unserialize($request->getCookie('state', ''));
PHP

expect_error shell-exec-in-handler bad-shell <<'PHP'
<?php
\exec('unzip ' . $path);
PHP

expect_error tls-verification-disabled bad-tls <<'PHP'
<?php
\curl_setopt($ch, CURLOPT_SSL_VERIFYPEER, false);
PHP

expect_error superglobal-in-handler bad-superglobal <<'PHP'
<?php
$id = $_GET['id'] ?? '';
PHP

expect_error global-authorization-disable bad-auth-disable <<'PHP'
<?php
$authorization->disable();
$documents = $dbForProject->find('files');
PHP

expect_error show-sensitive-outside-payload bad-sensitive <<'PHP'
<?php
$response->json($response->showSensitive(fn () => $response->output($token, Response::MODEL_TOKEN)));
PHP

expect_error insecure-random bad-random <<'PHP'
<?php
$code = \mt_rand(100000, 999999);
PHP

expect_error xml-external-entities bad-xml <<'PHP'
<?php
$xml = \simplexml_load_string($body, 'SimpleXMLElement', LIBXML_NOENT);
PHP

expect_error raw-sql-interpolation bad-sql <<'PHP'
<?php
$pdo->query("SELECT * FROM {$table} WHERE id = '{$id}'");
PHP

expect_error insecure-cookie-flags bad-cookie <<'PHP'
<?php
$response->addCookie('a_session', $secret, $expire, '/', $domain, true, false, null);
PHP

expect_error debug-output-in-handler bad-debug <<'PHP'
<?php
\var_dump($session);
PHP

expect_error request-path-to-filesystem bad-path <<'PHP'
<?php
class Get extends Action
{
    public function action(string $name, Response $response): void
    {
        $response->send(\file_get_contents(APP_STORAGE_CACHE . '/' . $name));
    }
}
PHP

expect_error regular-expression bad-regex <<'PHP'
<?php
$valid = \preg_match('/^[a-z0-9-]+$/', $value) === 1;
PHP

expect_error list-search-param XList <<'PHP'
<?php
class XList extends Action
{
    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_GET)
            ->setHttpPath('/v1/things')
            ->groups(['api', 'things'])
            ->label('scope', 'things.read')
            ->param('search', '', new Text(256), 'Search term.', true)
            ->callback($this->action(...));
    }
}
PHP

expect_error callable-injection callable-injection <<'PHP'
<?php
class Create extends Action
{
    public function action(string $name, callable $getThing, Response $response): void
    {
        $response->json($getThing($name));
    }
}
PHP

expect_clean ok-house-patterns <<'PHP'
<?php
class Create extends Action
{
    private const ALLOWED_HEADERS = ['accept'];

    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_POST)
            ->setHttpPath('/v1/things')
            ->groups(['api', 'things'])
            ->label('scope', 'documents.write')
            ->label('abuse', [Limit::attempts(['ip', 'url'], 60)])
            ->param('url', '', new PublicURL(), 'Public page.')
            ->param('success', '', fn ($redirectValidator) => $redirectValidator, 'Redirect.', true, ['redirectValidator'])
            ->param('headers', [], new Assoc(), 'Filtered against ALLOWED_HEADERS.', true)
            ->callback($this->action(...));
    }

    public function action(string $fileId, Request $request, Response $response): void
    {
        $transaction = ($isAPIKey || $isPrivilegedUser)
            ? $authorization->skip(fn () => $dbForProject->getDocument('transactions', $transactionId))
            : $dbForProject->getDocument('transactions', $transactionId);
        $database = $authorization->skip(fn () => $dbForProject->getDocument('databases', $databaseId));
        $ip = $request->getIP();
        $secret = \bin2hex(\random_bytes(32));
        $state = \unserialize($blob, ['allowed_classes' => false]);
        $statement = $pdo->prepare('SELECT * FROM users WHERE email = :email');
        $contents = \file_get_contents(APP_STORAGE_CACHE . '/' . \basename($fileId));
        $response->addCookie('a_session', $secret, $expire, '/', $domain, true, true, null);
        $queueForEvents->setPayload($response->showSensitive(fn () => $response->output($token, Response::MODEL_TOKEN)), sensitive: ['secret']);
        $dsn = $databases[\array_rand($databases)];
    }
}
PHP

expect_clean ok-placeholder-rejection <<'PHP'
<?php
final class EncryptionKey
{
    public const string PLACEHOLDER = 'your-secret-key';

    public static function isInsecure(?string $key): bool
    {
        return $key === null || $key === '' || $key === self::PLACEHOLDER;
    }

    public static function assertProduction(?string $key): void
    {
        if ($key === self::PLACEHOLDER) {
            Console::warning('_APP_OPENSSL_KEY_V1 is the public default "' . self::PLACEHOLDER . '".');
        }
    }
}
PHP

SCRATCH="$RUST" LANGUAGE=rust EXTENSION=rs

expect_error authorization-bypass bad_disable <<'RUST'
async fn action(context: &mut ActionContext<'_>) -> Result<Response> {
    context.authorization.set_status(false);
    context.no_content()
}
RUST

expect_error authorization-bypass bad_load <<'RUST'
async fn action(context: &mut ActionContext<'_>) -> Result<Response> {
    let file = db.authorization().skip(db.get_document("files", &file_id, Vec::new(), false)).await?;
}
RUST

expect_error credential-exposure bad_log <<'RUST'
fn sign_in(session: &Session) {
    tracing::info!(session = %session.id, secret = %session.secret, "signed in");
}
RUST

expect_error credential-exposure bad_model <<'RUST'
pub static WEBHOOK: Model = Model { rules: &[string("$id", ""), string("secret", "")], filter: unfiltered };
RUST

expect_error forwarded-header-read bad_ip <<'RUST'
fn ip(context: &Context) -> Option<String> {
    context.request.header_line("x-forwarded-for")
}
RUST

expect_error unshared-http-client bad_client <<'RUST'
async fn fetch(url: &str) -> Result<String> {
    reqwest::get(url).await?.text().await
}
RUST

expect_error secret-comparison bad_compare <<'RUST'
fn find<'a>(keys: &'a [Key], header: &str) -> Option<&'a Key> {
    keys.iter().find(|k| k.secret == header)
}
RUST

expect_error tls-verification-off bad_tls <<'RUST'
fn client() -> Client {
    Client::new().with_ssl_verification(false)
}
RUST

expect_error cookie-without-http-only bad_cookie <<'RUST'
fn remember(response: &mut Response, name: String, value: Option<String>) {
    response.add_cookie(Cookie { name, value, expire: None, path: None, domain: None, secure: Some(true), http_only: Some(false), same_site: None });
}
RUST

expect_error secret-env-default bad_default <<'RUST'
fn secret() -> String {
    utopia_system::env_or("_APP_EXECUTOR_SECRET", "a-random-secret").into_owned()
}
RUST

expect_clean ok_house_patterns <<'RUST'
async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let ip = context.client_ip();
    let host = context.forwarded("x-forwarded-host");
    let user = db.authorization().skip(db.get_document("users", &user_id, Vec::new(), true)).await?;
    let file = if context.is_key() || context.is_privileged() {
        db.authorization().skip(db.get_document("files", &file_id, Vec::new(), false)).await?
    } else {
        db.get_document("files", &file_id, Vec::new(), false).await?
    };
    let client = utopia_client::Client::new().with_destinations(Arc::new(PublicInternet::new()));
    tracing::warn!(user = %user.id, has_secret = !secret.is_empty(), "the token was refused");
    let stored = keys.iter().find(|k| auth::hash_equals(&k.secret, header));
    let hook = utopia_client::Client::new().with_ssl_verification(webhook.security);
    let version = utopia_system::env_or("_APP_OPENSSL_KEY_CURRENT", "1");
}
RUST

prove
