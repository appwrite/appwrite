<?php

namespace Tests\Compat\Messaging;

use Closure;
use Psr\Http\Client\ClientInterface;
use Psr\Http\Message\RequestInterface;
use Psr\Http\Message\ResponseInterface;
use Tests\Compat\Benchmarks;
use Tests\Compat\Session;
use Utopia\Client\Adapter\Curl\Client as Curl;
use Utopia\Client\Client;
use Utopia\Messaging\Adapter as Provider;
use Utopia\Messaging\Adapter\Email as Mail;
use Utopia\Messaging\Adapter\SMS;
use Utopia\Messaging\Adapter\Push;
use Utopia\Messaging\Helpers\JWT;
use Utopia\Messaging\Messages;
use Utopia\Psr7\Request\Factory;
use Utopia\Psr7\Response;
use Utopia\Psr7\Stream;

// Retain the package's request factory and response decoder. The only network
// path creates a fresh request to a fixed local address, without credentials.
final class Replay extends Provider implements ClientInterface
{
    private int $index = 0;
    private int $idIndex = 0;
    public array $hashes = [];
    public string $provider = '';
    private ?Client $client = null;
    private array $responses = [];

    public function __construct(private string $case, array $replies, private bool $check, private array $ids)
    {
        parent::__construct(clientFactory: fn () => $this);
        if (str_ends_with($case, '_loopback')) {
            $this->client = (new Client(new Curl()))->withConnectionReuse()->withFollowRedirects(false);
        }
        foreach ($replies as $reply) {
            if ($reply === null) {
                $this->responses[] = [0, ''];
                continue;
            }
            [$code, $body] = $reply;
            if ($case === 'ses_build_full') {
                $body['BulkEmailEntryResults'] = array_fill(0, 50, ['Status' => 'SUCCESS']);
            }
            $this->responses[] = [$code, $body === null ? '' : json_encode($body, JSON_THROW_ON_ERROR)];
        }
    }

    public function getName(): string { return $this->provider; }
    public function getType(): string { return 'replay'; }
    public function getMessageType(): string { return ''; }
    public function getMaxMessagesPerRequest(): int { return 5000; }

    public function dispatch(string $method, string $url, array $headers, ?array $body): array
    {
        return $this->request($method, $url, $headers, $body);
    }

    public function sendRequest(RequestInterface $request): ResponseInterface
    {
        if ($this->check) {
            $input = $request->getMethod() . "\n" . $request->getUri() . "\n";
            $headers = array_change_key_case($request->getHeaders());
            ksort($headers);
            foreach ($headers as $name => $values) {
                if (in_array($name, ['host', 'content-length', 'x-amz-date'], true)) {
                    continue;
                }
                $value = implode(', ', $values);
                if ($name === 'authorization' && in_array($this->provider, ['SES', 'APNS'], true)) {
                    $value = explode(' ', $value)[0];
                }
                $input .= $name . ':' . $value . "\n";
            }
            $body = (string) $request->getBody();
            if ($this->ids !== []) {
                // Both sends generate unique timestamps. Align just those fields
                // for the offline digest, leaving timed calls untouched.
                $body = preg_replace_callback('/%3A[0-9a-f]{13}(?=%2C|$)/',
                    fn () => '%3A' . ($this->ids[$this->idIndex++] ?? throw new \LogicException('Missing timestamp')), $body);
            }
            $this->hashes[] = hash('sha256', $input . $body);
        }
        if ($this->client !== null) {
            $local = (new Factory())->createRequest('POST', 'http://127.0.0.1:18997/' . $this->case);
            return $this->client->sendRequest($local->withBody($request->getBody()));
        }
        [$code, $bytes] = $this->responses[$this->index++ % count($this->responses)];
        if ($code === 0) {
            throw new class ('reply lost') extends \RuntimeException implements \Psr\Http\Client\ClientExceptionInterface {};
        }
        return new Response($code, body: new Stream($bytes));
    }
}

// Scoped to a disposable benchmark driver. Signing cases start fresh drivers.
final class WarmToken
{
    public static function encode(array $payload, string $key, string $algorithm, ?string $keyId = null): string
    {
        return 'fixture-token';
    }
}

trait Offline
{
    public Replay $wire;

    protected function request(string $method, string $url, array $headers = [], ?array $body = null, int $timeout = 30, int $connectTimeout = 10): array
    {
        if ($url === 'https://www.googleapis.com/oauth2/v4/token') {
            return ['statusCode' => 200, 'response' => ['access_token' => 'fake']];
        }
        return $this->wire->dispatch($method, $url, $headers, $body);
    }

    protected function requestMulti(string $method, array $urls, array $headers = [], array $bodies = [], int $timeout = 30, int $connectTimeout = 10, ?Closure $onResult = null): array
    {
        for ($i = 0; $i < max(count($urls), count($bodies)); $i++) {
            $onResult(['index' => $i] + $this->request($method, $urls[$i] ?? $urls[0], $headers, $bodies[$i] ?? $bodies[0]));
        }
        return [];
    }
}

class Adapter implements \Tests\Compat\Adapter, Benchmarks
{
    protected const FILE = __DIR__ . '/replay.json';

    public function operations(): array { return []; }

    public function benchmarks(): array
    {
        $cases = json_decode(file_get_contents(static::FILE), true, flags: JSON_THROW_ON_ERROR);
        $out = [];
        foreach ($cases as $name => $case) {
            $out[$name] = [$name, fn (Session $session, bool $check = false, array $ids = []) => $this->setup($name, $case, $check, $ids)];
        }
        return $out;
    }

    private function setup(string $name, array $case, bool $check, array $ids): Closure
    {
        [$kind, $size, $batches, $replies] = $case;
        $wire = new Replay($name, $replies, $check, $ids);
        $key = '';
        if ($kind === 'apns' || $kind === 'fcm') {
            $options = $kind === 'apns' ? ['private_key_type' => OPENSSL_KEYTYPE_EC, 'curve_name' => 'prime256v1']
                : ['private_key_type' => OPENSSL_KEYTYPE_RSA, 'private_key_bits' => 2048];
            openssl_pkey_export(openssl_pkey_new($options), $key);
        }
        if ($name === 'apns_sign' || $name === 'fcm_sign') {
            $apple = $kind === 'apns';
            $claims = $apple ? ['iss' => 'team', 'iat' => 1700000000, 'exp' => 1700003600]
                : ['iss' => 'sample@example.org', 'exp' => 1700003600, 'iat' => 1699999940,
                    'scope' => 'https://www.googleapis.com/auth/firebase.messaging', 'aud' => 'https://www.googleapis.com/oauth2/v4/token'];
            $sign = static fn () => JWT::encode($claims, $key, $apple ? 'ES256' : 'RS256', $apple ? 'kid' : null);
            return $check ? static fn () => hash('sha256', substr($jwt = $sign(), 0, strrpos($jwt, '.'))) : $sign;
        }
        if (in_array($kind, ['apns', 'fcm'], true) && !class_exists(JWT::class, false)) {
            class_alias(WarmToken::class, JWT::class);
        }
        $adapter = match ($kind) {
            'discord' => new class ('https://discord.com/api/webhooks/42/test') extends Provider\Chat\Discord { use Offline; },
            'twilio' => new class ('demo', 'sample') extends SMS\Twilio { use Offline; },
            'telnyx' => new class ('sample') extends SMS\Telnyx { use Offline; },
            'vonage' => new class ('sample', 'test') extends SMS\Vonage { use Offline; },
            'textmagic' => new class ('demo', 'sample') extends SMS\TextMagic { use Offline; },
            'telesign' => new class ('demo', 'sample') extends SMS\Telesign { use Offline; },
            'inforu' => new class ('Test', 'sample') extends SMS\Inforu { use Offline; },
            'fast2sms' => new class ('sample') extends SMS\Fast2SMS { use Offline; },
            'msg91' => new class ('Test', 'sample', 'template') extends SMS\Msg91 { use Offline; },
            'bird_sms' => new class ('bk_eu1_test') extends SMS\Bird { use Offline; },
            'sms_mock', 'geosms' => new class ('demo', 'sample') extends SMS\Mock { use Offline; },
            'push_mock' => new class () extends Push\Mock { use Offline; },
            'apns' => new class ($key, 'kid', 'team', 'example', true) extends Push\APNS { use Offline; },
            'fcm' => new class (json_encode(['project_id' => 'test', 'private_key' => $key, 'client_email' => 'sample@example.org'])) extends Push\FCM { use Offline; },
            'bird_email' => new class ('bk_eu1_test') extends Mail\Bird { use Offline; },
            'sendgrid' => new class ('sample') extends Mail\Sendgrid { use Offline; },
            'resend' => new class ('sample') extends Mail\Resend { use Offline; },
            'mailgun' => new class ('sample', 'example.org') extends Mail\Mailgun { use Offline; },
            'ses' => new class ('demo', 'test', 'us-east-1') extends Mail\SES {
                use Offline;
                public function signatureCase(): string
                {
                    $date = '20231114T221320Z';
                    return $this->sign('POST', '/v2/email/outbound-bulk-emails', '{}',
                        ['content-type' => 'application/json', 'host' => 'email.us-east-1.amazonaws.com', 'x-amz-date' => $date], $date);
                }
            },
        };
        if ($name === 'ses_sign') {
            return static fn () => $check ? hash('sha256', $adapter->signatureCase()) : $adapter->signatureCase();
        }
        $adapter->wire = $wire;
        $wire->provider = $adapter->getName();
        if ($kind === 'geosms') {
            $adapter = new SMS\GEOSMS($adapter);
        }
        $messages = [];
        $start = 0;
        foreach ($batches as $n) {
            $ids = range($start, $start + $n - 1);
            $start += $n;
            $messages[] = match ($adapter->getType()) {
                'chat' => new Messages\Discord('Sample'),
                'email' => new Messages\Email(array_map(fn ($i) => "user{$i}@example.org", $ids), 'Hello', 'Sample', '', 'from@example.org',
                    attachments: str_ends_with($name, '_attachments') ? [new Messages\Email\Attachment('sample.txt', '', 'text/plain', str_repeat('x', 4096))] : null, html: true),
                'push' => new Messages\Push(array_map(fn ($i) => "device{$i}", $ids), title: 'Sample'),
                'sms' => new Messages\SMS(array_map(fn ($i) => sprintf('+155501%05d', $i), $ids), 'Sample', 'Test'),
            };
        }
        return static function () use ($messages, $adapter, $wire, $check, $kind) {
            $statuses = [];
            foreach ($messages as $message) {
                $response = $adapter->send($message);
                if ($kind === 'geosms') {
                    $response = $response['Mock'];
                }
                foreach ($response['results'] as $entry) {
                    $statuses[] = $entry['error'] === 'Expired device token' ? 'expired' : $entry['status'];
                }
            }
            return $check ? ['requests' => $wire->hashes, 'statuses' => $statuses] : $statuses;
        };
    }
}
