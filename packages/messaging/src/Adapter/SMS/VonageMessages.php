<?php

namespace Utopia\Messaging\Adapter\SMS;

use Utopia\Messaging\Adapter\SMS as SMSAdapter;
use Utopia\Messaging\Messages\SMS as SMSMessage;
use Utopia\Messaging\Response;

/**
 * Vonage Messages API SMS Adapter
 *
 * Sends through the Vonage Messages API (https://api.nexmo.com/v1/messages)
 * instead of the legacy Nexmo SMS API used by the Vonage adapter. The Messages
 * API is the recommended path for new integrations.
 *
 * Authentication: HTTP Basic Auth using API key and secret.
 *
 * @see https://developer.vonage.com/en/api/messages-olympus
 */
class VonageMessages extends SMSAdapter
{
    protected const NAME = 'VonageMessages';

    /**
     * @param  string  $apiKey    Vonage API Key
     * @param  string  $apiSecret Vonage API Secret
     */
    public function __construct(
        private readonly string $apiKey,
        private readonly string $apiSecret,
        private readonly ?string $from = null,
    ) {
        parent::__construct();
    }

    public function getName(): string
    {
        return static::NAME;
    }

    public function getMaxMessagesPerRequest(): int
    {
        return 1;
    }

    /**
     * {@inheritdoc}
     *
     * @throws \Exception
     */
    protected function process(SMSMessage $message): array
    {
        $response = new Response($this->getType());

        // The Messages API takes E.164 numbers without the leading '+'.
        $body = [
            'message_type' => 'text',
            'channel' => 'sms',
            'to' => \ltrim($message->getTo()[0], '+'),
            'text' => $message->getContent(),
        ];

        $from = $this->from ?? $message->getFrom();
        if (!empty($from)) {
            $body['from'] = \ltrim($from, '+');
        }

        $result = $this->request(
            method: 'POST',
            url: 'https://api.nexmo.com/v1/messages',
            headers: [
                'Content-Type: application/json',
                'Authorization: Basic ' . \base64_encode($this->apiKey . ':' . $this->apiSecret),
            ],
            body: $body,
        );

        if ($result['statusCode'] >= 200 && $result['statusCode'] < 300) {
            $response->setDeliveredTo(\count($message->getTo()));
            foreach ($message->getTo() as $to) {
                $response->addResult($to);
            }
        } else {
            $payload = \is_array($result['response'] ?? null) ? $result['response'] : [];
            $error = $payload['detail'] ?? $payload['title'] ?? 'Unknown error.';
            foreach ($message->getTo() as $to) {
                $response->addResult($to, $error);
            }
        }

        return $response->toArray();
    }
}
