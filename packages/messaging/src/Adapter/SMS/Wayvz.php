<?php

declare(strict_types=1);

namespace Utopia\Messaging\Adapter\SMS;

use Utopia\Messaging\Adapter\SMS as SMSAdapter;
use Utopia\Messaging\Messages\SMS as SMSMessage;
use Utopia\Messaging\Response;

// Reference Material
// https://api.wayvzgroup.com/docs
class Wayvz extends SMSAdapter
{
    protected const NAME = 'WAYVZ';

    private const string HOST = 'https://api.wayvzgroup.com';

    private const string PATH_MESSAGES = '/v1/messages';

    /**
     * WAYVZ accepts up to 1,000 destinations in one request.
     */
    private const int MAX_DESTINATIONS = 1000;

    private readonly string $endpoint;

    /**
     * @param  string  $apiKey WAYVZ API key. Keys starting with `sk_test_` use the sandbox: nothing is delivered or charged.
     * @param  string|null  $from Sender ID: up to 11 letters or digits, or a number of up to 15 digits. Falls back to the message sender.
     * @param  string|null  $endpoint Overrides the API host, for tests and proxies.
     */
    public function __construct(
        private readonly string $apiKey,
        private readonly ?string $from = null,
        ?string $endpoint = null,
    ) {
        $this->endpoint = rtrim($endpoint ?? self::HOST, '/');

        parent::__construct();
    }

    public function getName(): string
    {
        return static::NAME;
    }

    public function getMaxMessagesPerRequest(): int
    {
        return self::MAX_DESTINATIONS;
    }

    /**
     * {@inheritdoc}
     *
     * All recipients go out as destinations of one message. A number WAYVZ
     * cannot send to does not fail the request: it comes back inside the 202
     * with status group REJECTED, so results are read per destination.
     */
    protected function process(SMSMessage $message): array
    {
        $recipients = $message->getTo();
        $response = new Response($this->getType());

        $result = $this->request(
            method: 'POST',
            url: $this->endpoint . self::PATH_MESSAGES,
            headers: [
                'Content-Type: application/json',
                'Accept: application/json',
                'Authorization: Bearer ' . $this->apiKey,
            ],
            body: [
                'messages' => [
                    [
                        'sender' => $this->from ?? $message->getFrom(),
                        'destinations' => array_map(fn (string $to): array => ['to' => $to], $recipients),
                        'content' => ['text' => $message->getContent()],
                    ],
                ],
                'options' => ['type' => 'transactional'],
            ],
        );

        if ($result['statusCode'] < 200 || $result['statusCode'] >= 300) {
            $error = $this->describe($result);
            foreach ($recipients as $to) {
                $response->addResult($to, $error, code: $result['statusCode']);
            }

            return $response->toArray();
        }

        // One entry per destination, in request order.
        $messages = \is_array($result['response']) ? ($result['response']['messages'] ?? []) : [];

        foreach ($recipients as $index => $to) {
            $entry = \is_array($messages[$index] ?? null) ? $messages[$index] : [];
            $status = \is_array($entry['status'] ?? null) ? $entry['status'] : [];

            if (($status['groupName'] ?? null) === 'REJECTED') {
                $error = \is_array($entry['error'] ?? null) ? $entry['error'] : [];
                $response->addResult(
                    $to,
                    (string) ($error['description'] ?? $status['description'] ?? $status['name'] ?? 'Rejected.'),
                    (bool) ($error['permanent'] ?? false),
                );

                continue;
            }

            $response->incrementDeliveredTo();
            $response->addResult($to);
        }

        return $response->toArray();
    }

    /**
     * Turn the error body into one line: the stable code, the message, and
     * the request ID to quote to support.
     *
     * @param  array{statusCode: int, response: array<string, mixed>|string|null, error: string}  $result
     */
    private function describe(array $result): string
    {
        $envelope = \is_array($result['response']) ? ($result['response']['error'] ?? null) : null;

        if (!\is_array($envelope)) {
            if ($result['error'] !== '') {
                return $result['error'];
            }

            return $result['statusCode'] > 0 ? "HTTP {$result['statusCode']}" : 'Unknown error.';
        }

        $parts = [];
        if (isset($envelope['code'])) {
            $parts[] = (string) $envelope['code'];
        }
        if (isset($envelope['message'])) {
            $parts[] = (string) $envelope['message'];
        }
        if (isset($envelope['requestId'])) {
            $parts[] = "(request {$envelope['requestId']})";
        }

        return $parts === [] ? "HTTP {$result['statusCode']}" : implode(' ', $parts);
    }
}
