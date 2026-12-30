<?php

namespace Utopia\Messaging\Adapter\Push;

use Utopia\Messaging\Adapter\Push as PushAdapter;
use Utopia\Messaging\Helpers\JWT;
use Utopia\Messaging\Messages\Push as PushMessage;
use Utopia\Messaging\Priority;
use Utopia\Messaging\Response;

class APNS extends PushAdapter
{
    protected const NAME = 'APNS';

    protected const string JWT_ALGORITHM = 'ES256';

    public function __construct(
        private readonly string $authKey,
        private readonly string $authKeyId,
        private readonly string $teamId,
        private readonly string $bundleId,
        private readonly bool $sandbox = false,
    ) {
        parent::__construct();
    }

    /**
     * Get adapter name.
     */
    public function getName(): string
    {
        return static::NAME;
    }

    /**
     * Get max messages per request.
     */
    public function getMaxMessagesPerRequest(): int
    {
        return 5000;
    }

    /**
     * {@inheritdoc}
     */
    protected function process(PushMessage $message): array
    {
        $payload = [];

        if (!\is_null($message->getTitle())) {
            $payload['aps']['alert']['title'] = $message->getTitle();
        }
        if (!\is_null($message->getBody())) {
            $payload['aps']['alert']['body'] = $message->getBody();
        }
        if (!\is_null($message->getData())) {
            $payload['data'] = $message->getData();
        }
        if (!\is_null($message->getAction())) {
            $payload['aps']['category'] = $message->getAction();
        }
        if (!\is_null($message->getCritical())) {
            $payload['aps']['sound']['critical'] = 1;
            $payload['aps']['sound']['name'] = 'default';
            $payload['aps']['sound']['volume'] = 1.0;
        }
        if (!\is_null($message->getSound())) {
            if (!\is_null($message->getCritical())) {
                $payload['aps']['sound']['name'] = $message->getSound();
            } else {
                $payload['aps']['sound'] = $message->getSound();
            }
        }
        if (!\is_null($message->getBadge())) {
            $payload['aps']['badge'] = $message->getBadge();
        }
        if (!\is_null($message->getContentAvailable())) {
            $payload['aps']['content-available'] = (int) $message->getContentAvailable();
        }
        if (!\is_null($message->getMutableContent())) {
            $payload['aps']['mutable-content'] = (int) $message->getMutableContent();
        }
        // APNs has no image field: the URL goes beside `aps`, and mutable-content runs the app's notification
        // service extension so it can download and attach it. Without it iOS could never show the image.
        if (!\is_null($message->getImage())) {
            $payload['image'] = $message->getImage();
            $payload['aps']['mutable-content'] = 1;
        }

        $priority = null;
        if (!\is_null($message->getPriority())) {
            $priority = match ($message->getPriority()) {
                Priority::HIGH => '10',
                Priority::NORMAL => '5',
            };
        }

        // No user-facing content means a background push: Apple requires type background, priority 5,
        // and content-available (and rejects an alert push that carries no alert).
        $background = \is_null($message->getTitle())
            && \is_null($message->getBody())
            && \is_null($message->getSound())
            && \is_null($message->getCritical())
            && \is_null($message->getBadge());
        $pushType = $background ? 'background' : 'alert';
        if ($background) {
            $priority = '5';
            $payload['aps']['content-available'] = 1;
        }

        $claims = [
            'iss' => $this->teamId,   // Issuer
            'iat' => time(),         // Issued at time
            'exp' => time() + 3600,  // Expiration time
        ];

        $jwt = JWT::encode(
            $claims,
            $this->authKey,
            self::JWT_ALGORITHM,
            $this->authKeyId,
        );

        $endpoint = 'https://api.push.apple.com';

        if ($this->sandbox) {
            $endpoint = 'https://api.development.push.apple.com';
        }

        // Results map back by request index, not by what the URL path appears to name
        $tokens = \array_values($message->getTo());
        $urls = [];
        foreach ($tokens as $token) {
            $urls[] = $endpoint . '/3/device/' . \rawurlencode($token);
        }

        $headers = [
            'Content-Type: application/json',
            'Authorization: Bearer ' . $jwt,
            'apns-topic: ' . $this->bundleId,
            'apns-push-type: ' . $pushType,
        ];
        if (!\is_null($priority)) {
            $headers[] = 'apns-priority: ' . $priority;
        }
        // A later push with the same tag replaces the earlier one on the device. APNs refuses a
        // collapse ID over 64 bytes, so a longer tag is left out rather than failing the push.
        $tag = $message->getTag();
        if ($tag !== null && \strlen($tag) <= 64) {
            $headers[] = 'apns-collapse-id: ' . $tag;
        }

        $response = new Response($this->getType());

        $this->requestMulti(
            method: 'POST',
            urls: $urls,
            headers: $headers,
            bodies: [$payload],
            onResult: function (array $result) use ($response, $tokens): void {
                $device = $tokens[$result['index']];

                if ($result['statusCode'] === 200) {
                    $response->incrementDeliveredTo();
                    $response->addResult($device);

                    return;
                }

                // Unregistered: the app was removed from the device, or the token is no longer valid for it.
                $error = \in_array($result['response']['reason'] ?? null, ['ExpiredToken', 'BadDeviceToken', 'Unregistered'], true)
                    ? $this->getExpiredErrorMessage()
                    : ($result['response']['reason'] ?? ($result['error'] ?: 'Unknown error'));

                $response->addResult($device, $error);
            },
        );

        return $response->toArray();
    }
}
