<?php

declare(strict_types=1);

use Utopia\Messaging\Adapter\Push\APNS;
use Utopia\Messaging\Adapter\Push\FCM;
use Utopia\Messaging\Messages\Push;
use Utopia\Messaging\Priority;

require dirname(__DIR__, 5) . '/vendor/autoload.php';

// Capture both HTTP paths, including OAuth. No device or token endpoint is contacted.
trait CapturePush
{
    public string $payload;

    protected function request(
        string $method,
        string $url,
        array $headers = [],
        ?array $body = null,
        int $timeout = 30,
        int $connectTimeout = 10,
    ): array {
        return ['statusCode' => 200, 'response' => ['access_token' => 'offline']];
    }

    protected function requestMulti(
        string $method,
        array $urls,
        array $headers = [],
        array $bodies = [],
        int $timeout = 30,
        int $connectTimeout = 10,
        ?Closure $onResult = null,
    ): array {
        $this->payload = json_encode($bodies[0], JSON_THROW_ON_ERROR);

        return [];
    }
}

openssl_pkey_export(openssl_pkey_new(['private_key_type' => OPENSSL_KEYTYPE_EC, 'curve_name' => 'prime256v1']), $ec);
openssl_pkey_export(openssl_pkey_new(['private_key_type' => OPENSSL_KEYTYPE_RSA, 'private_key_bits' => 2048]), $rsa);
$apple = new class ($ec, 'kid', 'team', 'app.example', true) extends APNS {
    use CapturePush;
};
$account = ['private_key' => $rsa, 'client_email' => 'test@example.org', 'project_id' => 'test'];
$google = new class (json_encode($account, JSON_THROW_ON_ERROR)) extends FCM {
    use CapturePush;
};

$fixtures = json_decode(file_get_contents(__DIR__ . '/push.json'), true, flags: JSON_THROW_ON_ERROR);
foreach ($fixtures as $index => $fixture) {
    $input = $fixture['input'];
    if (isset($input['priority'])) {
        $input['priority'] = Priority::from($input['priority']);
    }
    $message = new Push(['device'], ...$input);
    foreach (['apns' => $apple, 'fcm' => $google] as $name => $adapter) {
        $adapter->send($message);
        if ($adapter->payload !== $fixture[$name]) {
            throw new RuntimeException("Unexpected $name payload in case $index");
        }
    }
}
