<?php

use Appwrite\Event\Message\Messaging as Payload;
use Appwrite\Event\Message\Usage;
use Appwrite\Event\Publisher\Usage as Publisher;
use Appwrite\Network\Validator\PublicHostname;
use Appwrite\Platform\Workers\Messaging;
use Utopia\Cache\Adapter\None;
use Utopia\Cache\Cache;
use Utopia\Client\Destinations\Anywhere;
use Utopia\Database\Adapter\Memory;
use Utopia\Database\Attribute;
use Utopia\Database\Collection;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Validator\Authorization;
use Utopia\DNS\Lookup;
use Utopia\Pools\Group;
use Utopia\Queue\Message;
use Utopia\Storage\Device\Local;
use Utopia\Telemetry\Adapter\None as NoTelemetry;

if (PHP_SAPI === 'cli-server') {
    $request = [$_SERVER['REQUEST_METHOD'], $_SERVER['REQUEST_URI'], $_SERVER['CONTENT_TYPE'], base64_encode(file_get_contents('php://input'))];
    if ($request[1] === '/oauth2/v4/token') {
        // Check the grant, never record a signed assertion.
        parse_str(base64_decode($request[3]), $form);
        if (empty($form['assertion'])) {
            http_response_code(400);
            return;
        }
        $request[3] = $form['grant_type'];
    }
    file_put_contents('/tmp/requests.jsonl', json_encode($request) . "\n", FILE_APPEND | LOCK_EX);
    header('Content-Type: application/json');
    if ($_SERVER['REQUEST_URI'] === '/dev/bulkV2') {
        echo '{"return":true}';
    } elseif ($_SERVER['REQUEST_URI'] === '/oauth2/v4/token') {
        echo '{"access_token":"fixture","expires_in":3600}';
    } elseif ($_SERVER['REQUEST_URI'] === '/3/device/uncertain') {
        http_response_code(502);
        echo '{"reason":"Unknown"}';
    } elseif ($_SERVER['REQUEST_URI'] === '/3/device/refused') {
        http_response_code(403);
        echo '{"reason":"ExpiredProviderToken"}';
    } elseif (strlen(base64_decode($request[3])) > 4096) {
        http_response_code(413);
        echo '{"reason":"PayloadTooLarge"}';
    } elseif ($_SERVER['REQUEST_URI'] === '/emails/batch') {
        $items = json_decode(base64_decode($request[3]), true);
        if ($items[0]['subject'] === 'Rejected') {
            http_response_code(422);
            echo '{"message":"Rejected"}';
            return;
        }
        echo $items[0]['subject'] === 'Partial'
            ? '{"data":[{"id":"ok"}],"errors":[{"index":1,"message":"Refused"}]}'
            : json_encode(['data' => array_fill(0, count($items), ['id' => 'accepted'])]);
    } else {
        echo '{}';
    }
    return;
}

require __DIR__ . '/../../../vendor/autoload.php';
require __DIR__ . '/../../../app/init/constants.php';

final readonly class Recorder extends Publisher
{
    public function __construct(public ArrayObject $events)
    {
    }

    public function enqueue(Usage $message): string|bool
    {
        $this->events[] = $message->toArray();
        return true;
    }
}

trait LoopbackRequests
{
    protected function destinations(): Utopia\Client\Destinations
    {
        return new Anywhere();
    }

    protected function requestMulti(string $method, array $urls, array $headers = [], array $bodies = [], int $timeout = 30, int $connectTimeout = 10, ?Closure $onResult = null): array
    {
        $urls = array_map(fn ($url) => 'http://127.0.0.1:5000' . parse_url($url, PHP_URL_PATH), $urls);
        return parent::requestMulti($method, $urls, $headers, $bodies, $timeout, $connectTimeout, $onResult);
    }

    protected function request(string $method, string $url, array $headers = [], ?array $body = null, int $timeout = 30, int $connectTimeout = 10): array
    {
        return parent::request($method, 'http://127.0.0.1:5000' . parse_url($url, PHP_URL_PATH), $headers, $body, $timeout, $connectTimeout);
    }
}

final class LocalFast2SMS extends Utopia\Messaging\Adapter\SMS\Fast2SMS
{
    use LoopbackRequests;
}

final class LocalApple extends Utopia\Messaging\Adapter\Push\APNS
{
    use LoopbackRequests;
}

final class LocalGoogle extends Utopia\Messaging\Adapter\Push\FCM
{
    use LoopbackRequests;
}

final class LocalResend extends Utopia\Messaging\Adapter\Email\Resend
{
    use LoopbackRequests;
}

final class Broker implements Appwrite\PubSub\Adapter
{
    public array $events = [];

    public function ping($message = null): bool
    {
        return true;
    }

    public function subscribe($channels, $callback): void
    {
        throw new LogicException('Unexpected subscription');
    }

    public function publish($channel, $message): void
    {
        $event = json_decode($message, true, flags: JSON_THROW_ON_ERROR);
        if ($channel !== 'mqtt' || $event['publishedAt'] <= 0) {
            throw new LogicException('Invalid publish');
        }
        unset($event['publishedAt']);
        $this->events[] = $event;
    }
}

final class FixtureWorker extends Messaging
{
    public Broker $broker;

    protected function getPushAdapter(Document $provider, Database $dbForProject, Document $project, Document $message): ?Utopia\Messaging\Adapter\Push
    {
        if ($provider['provider'] === 'fcm') {
            return new LocalGoogle(file_get_contents('/tmp/account.json'));
        }
        if ($provider['provider'] === 'apns') {
            return new LocalApple(file_get_contents('/tmp/fixture.pem'), 'kid', 'team', 'example');
        }
        if ($provider['provider'] === 'appwrite') {
            $mqtt = new Appwrite\Messaging\Adapter\Mqtt(new NoTelemetry(), $this->broker);
            return new Appwrite\Messaging\Adapter\Push\Appwrite($mqtt, $dbForProject, $project->getId(), $message->getId(), $message->getSequence());
        }
        return parent::getPushAdapter($provider, $dbForProject, $project, $message);
    }

    protected function getEmailAdapter(Document $provider): ?Utopia\Messaging\Adapter\Email
    {
        return new LocalResend('fixture');
    }
}

function database(array $schema, array $rows): Database
{
    $db = new Database(new Memory(), new Cache(new None()));
    $db->setAuthorization(new Authorization(false))->setDatabase('fixture')->setNamespace('fixture');
    $db->create();
    foreach ($schema as $table => $fields) {
        $attributes = [];
        foreach ($fields as $key => $type) {
            $attributes[] = match ($type) {
                'bool' => Attribute::boolean($key),
                'int' => Attribute::integer($key),
                'json' => Attribute::string($key, 65535, filters: ['json']),
                'list' => Attribute::string($key, 512, array: true),
                default => Attribute::string($key, 512),
            };
        }
        $db->createCollection(Collection::create($table, attributes: $attributes, documentSecurity: false));
        foreach ($rows[$table] ?? [] as $row) {
            $db->createDocument($table, new Document($row));
        }
    }
    return $db;
}

function record(): void
{
    Utopia\Config\Config::setParam('storage-mimes', require __DIR__ . '/../../../app/config/storage/mimes.php');
    file_put_contents('/tmp/message.txt', "sample\x00attachment");
    $schema = [
        'cache' => ['resource' => 'str', 'resourceType' => 'str', 'accessedAt' => 'str'],
        'buckets' => ['name' => 'str'],
        'bucket_1' => ['name' => 'str', 'mimeType' => 'str', 'path' => 'str', 'sizeOriginal' => 'int', 'algorithm' => 'str'],
        'messages' => ['status' => 'str', 'data' => 'json', 'providerType' => 'str', 'targets' => 'list', 'users' => 'list', 'topics' => 'list', 'search' => 'str', 'deliveredTotal' => 'int', 'deliveredAt' => 'str', 'deliveryErrors' => 'list'],
        'targets' => ['userId' => 'str', 'identifier' => 'str', 'providerType' => 'str', 'providerId' => 'str', 'expired' => 'bool'],
        'providers' => ['provider' => 'str', 'name' => 'str', 'type' => 'str', 'enabled' => 'bool', 'credentials' => 'json', 'options' => 'json'],
        'users' => ['name' => 'str'],
        'subscribers' => ['topicInternalId' => 'str', 'targetInternalId' => 'str', 'providerType' => 'str', 'userId' => 'str'],
        'topics' => ['name' => 'str', 'sequence' => 'int'],
        'pushLedger' => ['topic' => 'str', 'topicInternalId' => 'str', 'data' => 'str', 'messageId' => 'str', 'messageInternalId' => 'str', 'sequence' => 'int'],
    ];
    $project = new Document(['$id' => 'demo', '$sequence' => '1', 'database' => 'fixture']);
    $lookup = new class () implements Lookup {
        public function addresses(string $hostname): array
        {
            throw new LogicException('Unexpected DNS lookup');
        }
    };
    $key = openssl_pkey_new(['private_key_type' => OPENSSL_KEYTYPE_EC, 'curve_name' => 'prime256v1']);
    openssl_pkey_export_to_file($key, '/tmp/fixture.pem');
    $rsa = openssl_pkey_new(['private_key_type' => OPENSSL_KEYTYPE_RSA, 'private_key_bits' => 2048]);
    openssl_pkey_export($rsa, $private);
    file_put_contents('/tmp/account.json', json_encode(['private_key' => $private, 'project_id' => 'demo', 'client_email' => 'fixture@example.org']));
    if (is_file('/tmp/rust-receipt.json')) {
        // Redrive at attempt zero into PHP using the receipt written by Rust.
        $record = json_decode(file_get_contents('/tmp/rust-receipt.json'), true, flags: JSON_THROW_ON_ERROR);
        $db = database($schema, ['cache' => [['$id' => $record['receipt']]]]);
        $sms = (new Appwrite\Messaging\Provider(new NoTelemetry(), new PublicHostname(new Anywhere(), $lookup)))->internalSMS();
        file_put_contents('/tmp/requests.jsonl', '');
        (new FixtureWorker())->action(new Message($record['job']), $project, $db, new Local('/tmp'), new Recorder(new ArrayObject()), new NoTelemetry(), new Group(), $sms, new PublicHostname(new Anywhere(), $lookup));
        if (file_get_contents('/tmp/requests.jsonl') !== '') {
            throw new LogicException('Repeated SMS on consumer switch');
        }
        echo "PHP redrive skipped\n";
        return;
    }
    $fixtures = [];
    foreach ([
        'internal' => ['processing', 'sms', ['+12025550123']],
        'draft' => ['draft', 'sms', []],
        'sent' => ['sent', 'sms', []],
        'failed' => ['failed', 'sms', []],
        'deleted-target' => ['processing', 'sms', []],
        'disabled' => ['processing', 'sms', ['+12025550123']],
        'topic' => ['processing', 'sms', ['+12025550123']],
        'user' => ['processing', 'sms', ['+12025550123']],
        'missing-provider' => ['processing', 'sms', ['+12025550123']],
        'scheduled' => ['scheduled', 'sms', ['+12025550123', '+12025550124']],
        'claimed' => ['processing', 'sms', ['+12025550123']],
        'redis-requeue' => ['processing', 'sms', ['+12025550123']],
        'nats-redrive' => ['processing', 'sms', ['+12025550123']],
        'expired-requeue' => ['processing', 'sms', ['+12025550123']],
        'distinct-sms' => ['processing', 'sms', ['+12025550123']],
        'scheduled-race' => ['scheduled', 'sms', ['+12025550123']],
        'copies' => ['processing', 'email', ['one@example.org', 'two@example.org', 'cc@example.org', 'blind@example.org']],
        'copy-overlap' => ['processing', 'email', ['one@example.org', 'two@example.org', 'cc@example.org', 'blind@example.org', 'later@example.org']],
        'internal-claimed' => ['processing', 'sms', ['+12025550123']],
        'independent' => ['processing', 'sms', ['+12025550123']],
        'failed-write' => ['scheduled', 'sms', ['+12025550123']],
        'overlap' => ['processing', 'email', ['one@example.org']],
        'batch-error' => ['processing', 'email', ['one@example.org', 'two@example.org']],
        'immediate' => ['processing', 'sms', ['+12025550123']],
        'single-email' => ['processing', 'email', ['one@example.org']],
        'batch-email' => ['processing', 'email', ['one@example.org', 'two@example.org']],
        'fast-default' => ['processing', 'sms', ['+919876543210']],
        'fast-quick' => ['processing', 'sms', ['+919876543210']],
        'legacy-gzip' => ['processing', 'email', ['one@example.org']],
        'legacy-zstd' => ['processing', 'email', ['one@example.org']],
        'attachment' => ['scheduled', 'email', ['one@example.org', 'two@example.org']],
        'partial' => ['processing', 'email', ['one@example.org', 'two@example.org']],
        'uncertain' => ['processing', 'push', ['uncertain']],
        'fcm' => ['processing', 'push', ['device']],
        'token' => ['processing', 'push', ['refused']],
        'oversize' => ['processing', 'push', ['device']],
        'mqtt' => ['processing', 'push', ['device']],
        'mixed' => ['processing', 'push', ['valid', 'expired-old']],
        'expired' => ['processing', 'push', ['expired-old']],
    ] as $case => [$status, $type, $addresses]) {
        $targets = [];
        foreach ($addresses as $index => $address) {
            $targets[] = ['$id' => "t$index", 'userId' => "u$index", 'identifier' => $address, 'providerType' => $type, 'providerId' => 'mock', 'expired' => false];
        }
        $data = $type === 'sms' ? ['content' => 'Hello world'] : ['title' => 'Hello', 'body' => 'world', 'data' => ['key' => 'test']];
        $options = ['from' => 'Example'];
        if ($type === 'email') {
            $options = ['fromEmail' => 'hello@example.org', 'fromName' => 'Fixture'];
            $data = ['subject' => 'Hello', 'content' => 'The café / menu'];
        }
        $rows = [
            'messages' => [['$id' => 'msg', 'status' => $status, 'providerType' => $type, 'search' => 'msg', 'targets' => ['t0', 't1'], 'data' => $data]],
            'targets' => $targets,
            'providers' => [['$id' => 'mock', 'provider' => $type === 'email' ? 'resend' : 'mock', 'name' => 'Fixture', 'type' => $type, 'enabled' => $case !== 'disabled', 'credentials' => [], 'options' => $options]],
        ];
        if ($case === 'topic' || $case === 'overlap') {
            $rows['messages'][0]['topics'] = ['topic'];
            $rows['messages'][0]['targets'] = [];
            $rows['topics'] = [['$id' => 'topic', 'name' => 'Test', 'sequence' => 0]];
            $rows['subscribers'] = [['$id' => 'sub', 'topicInternalId' => '1', 'targetInternalId' => '1', 'providerType' => $type, 'userId' => 'u0']];
        }
        if ($case === 'user' || $case === 'overlap') {
            $rows['messages'][0]['users'] = ['u0', 'removed'];
            $rows['messages'][0]['targets'] = [];
            $rows['users'] = [['$id' => 'u0', 'name' => 'Example']];
        }
        if ($case === 'overlap') {
            $rows['messages'][0]['targets'] = ['t0'];
            $rows['messages'][0]['data']['emails'] = $addresses;
        }
        if ($case === 'batch-error') {
            $rows['messages'][0]['data']['subject'] = 'Rejected';
        }
        if ($case === 'claimed') {
            $rows['messages'][0]['deliveryErrors'] = ['Delivery unconfirmed. Reconcile before resending.'];
        }
        $smsId = $case === 'expired-requeue' ? str_repeat('1', 20) : Utopia\Database\Id::unique();
        if ($case === 'copies' || $case === 'copy-overlap') {
            $rows['messages'][0]['data']['cc'] = ['t2'];
            $rows['messages'][0]['data']['bcc'] = ['t3'];
            if ($case === 'copy-overlap') {
                $rows['messages'][0]['data']['cc'] = ['t0', 't2', 't3', 't4'];
                $rows['messages'][0]['data']['bcc'] = ['t1', 't3'];
                $rows['messages'][0]['data']['emails'] = ['later@example.org'];
            }
        }
        if ($case === 'internal-claimed') {
            $rows['cache'] = [['$id' => 'sms-' . md5($smsId), 'resourceType' => 'messaging', 'resource' => 'internal-sms']];
        }
        if ($case === 'missing-provider') {
            $rows['targets'][0]['providerId'] = 'removed';
        }
        if (in_array($case, ['attachment', 'legacy-gzip', 'legacy-zstd'], true)) {
            $rows['buckets'] = [['$id' => 'docs', 'name' => 'Documents']];
            $rows['bucket_1'] = [['$id' => 'file', 'name' => 'notes.txt', 'path' => '/tmp/message.txt', 'mimeType' => 'text/plain', 'sizeOriginal' => filesize('/tmp/message.txt')]];
            if ($case !== 'attachment') {
                $rows['bucket_1'][0]['algorithm'] = substr($case, strlen('legacy-'));
            }
            $rows['messages'][0]['data']['attachments'] = [['bucketId' => 'docs', 'fileId' => 'file']];
        }
        if ($case === 'partial') {
            $rows['messages'][0]['data']['subject'] = 'Partial';
        }
        if (in_array($case, ['token', 'oversize', 'uncertain'], true)) {
            $rows['providers'][0]['provider'] = 'apns';
            if ($case === 'oversize') {
                $rows['messages'][0]['data']['body'] = str_repeat('a', 4097);
            }
        }
        if ($case === 'fcm') {
            $rows['providers'][0]['provider'] = 'fcm';
        }
        if ($case === 'mqtt') {
            $rows['providers'][0]['provider'] = 'appwrite';
            $rows['messages'][0]['data']['title'] = 'Café / test';
        }
        $db = database($schema, $rows);
        $publisher = new Recorder(new ArrayObject());
        $internal = in_array($case, ['internal', 'fast-default', 'fast-quick', 'internal-claimed', 'redis-requeue', 'nats-redrive', 'expired-requeue', 'distinct-sms'], true);
        $sms = $internal ? (new Appwrite\Messaging\Provider(new NoTelemetry(), new PublicHostname(new Anywhere(), $lookup)))->internalSMS() : null;
        if (str_starts_with($case, 'fast-')) {
            // Provider::sms defaults an absent useDLT to true.
            $sms = new LocalFast2SMS('key', 'sender', 'template', $case === 'fast-default');
        }
        $payload = $internal
            ? (new Payload('internal', $project, message: new Document(['$id' => $smsId, 'data' => $data]), recipients: $addresses, providerType: 'sms'))->toArray()
            : (new Payload('external', $project, 'msg', providerType: $type))->toArray();
        $job = ['pid' => 'fixture', 'attempts' => 0, 'timestamp' => time(), 'queue' => 'v1-messaging', 'payload' => $payload];
        file_put_contents('/tmp/requests.jsonl', '');
        $worker = new FixtureWorker();
        $worker->broker = new Broker();
        $redrive = $job;
        if ($case === 'redis-requeue') {
            $redrive['pid'] = 'replacement';
            $redrive['timestamp']++;
            $redrive['attempts'] = 1;
        } elseif ($case === 'distinct-sms') {
            $redrive['payload']['message']['$id'] = Utopia\Database\Id::unique();
        }
        foreach ([$job, $redrive] as $delivery) {
            try {
                $worker->action(new Message($delivery), $project, $db, new Local('/tmp'), $publisher, new NoTelemetry(), new Group(), $sms, new PublicHostname(new Anywhere(), $lookup));
            } catch (Utopia\Queue\PermanentFailure $e) {
                if ($case !== 'expired-requeue') {
                    throw $e;
                }
            }
        }
        $receipt = $internal ? $db->getDocument('cache', 'sms-' . md5($smsId))->getId() : null;
        $message = $db->getDocument('messages', 'msg');
        $state = [];
        foreach (['status', 'search', 'deliveredTotal', 'deliveryErrors'] as $field) {
            $state[$field] = $message->getAttribute($field);
        }
        $state['dated'] = !empty($message['deliveredAt']);
        $expired = array_map(fn ($t) => $db->getDocument('targets', $t['$id'])->getAttribute('expired'), $targets);
        $broker = $worker->broker->events;
        $ledger = array_map(fn (Document $row) => array_intersect_key($row->getArrayCopy(), $schema['pushLedger']), $db->find('pushLedger'));
        $events = $publisher->events->getArrayCopy();
        $requests = array_map(fn ($line) => json_decode($line, true, flags: JSON_THROW_ON_ERROR), file('/tmp/requests.jsonl'));
        $fixtures[$case] = compact('job', 'redrive', 'receipt', 'rows', 'state', 'expired', 'events', 'requests', 'broker', 'ledger');
    }
    echo json_encode(compact('schema', 'fixtures'), JSON_THROW_ON_ERROR | JSON_UNESCAPED_SLASHES) . "\n";
}

Swoole\Coroutine\run(record(...));
