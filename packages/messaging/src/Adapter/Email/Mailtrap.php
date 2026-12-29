<?php

declare(strict_types=1);

namespace Utopia\Messaging\Adapter\Email;

use Utopia\Messaging\Adapter\Email as EmailAdapter;
use Utopia\Messaging\Exception\InvalidArgumentException;
use Utopia\Messaging\Messages\Email as EmailMessage;
use Utopia\Messaging\Response;

// Reference Material
// https://docs.mailtrap.io/developers/email-sending/transactional/batch-send-emails
// https://docs.mailtrap.io/general/eu-data-residency
class Mailtrap extends EmailAdapter
{
    protected const NAME = 'Mailtrap';

    /**
     * @param  string  $apiKey Mailtrap API token with access to the sending domain.
     * @param  bool  $isEU Whether the account is in Mailtrap's EU region. A token only works on the hosts of its own region.
     */
    public function __construct(
        private readonly string $apiKey,
        private readonly bool $isEU = false,
    ) {
        parent::__construct();
    }

    public function getName(): string
    {
        return static::NAME;
    }

    public function getMaxMessagesPerRequest(): int
    {
        return 500;
    }

    /**
     * {@inheritdoc}
     *
     * Every To recipient gets a message of their own, so none of them sees
     * the others, and CC and BCC receive a copy of each.
     */
    protected function process(EmailMessage $message): array
    {
        $recipients = array_values($message->getTo());

        $base = [
            'from' => $this->address($message->getFromEmail(), $message->getFromName()),
            'subject' => $message->getSubject(),
            ($message->isHtml() ? 'html' : 'text') => $message->getContent(),
        ];

        if (!\in_array($message->getReplyToEmail(), ['', '0'], true)) {
            $base['reply_to'] = $this->address($message->getReplyToEmail(), $message->getReplyToName());
        }

        if ($message->getHeaders() !== []) {
            $base['headers'] = $message->getHeaders();
        }

        $attachments = $this->attachments($message);
        if ($attachments !== []) {
            $base['attachments'] = $attachments;
        }

        $copies = [];
        foreach (['cc' => $message->getCC(), 'bcc' => $message->getBCC()] as $field => $addresses) {
            if (!\in_array($addresses, [null, []], true)) {
                $copies[$field] = array_map(
                    fn (array $copy): array => $this->address($copy['email'], $copy['name'] ?? null),
                    $addresses,
                );
            }
        }

        $result = $this->request(
            method: 'POST',
            url: 'https://' . ($this->isEU ? 'send.api.eu.mailtrap.io' : 'send.api.mailtrap.io') . '/api/batch',
            headers: [
                'Content-Type: application/json',
                'Authorization: Bearer ' . $this->apiKey,
            ],
            body: [
                'base' => $base,
                'requests' => array_map(
                    fn (array $to): array => ['to' => [$this->address($to['email'], $to['name'] ?? null)]] + $copies,
                    $recipients,
                ),
            ],
        );

        $body = \is_array($result['response']) ? $result['response'] : [];

        // 400: Mailtrap refused the request as written, so a retry cannot help.
        if ($result['statusCode'] === 400) {
            throw new InvalidArgumentException(
                InvalidArgumentException::PROVIDER_REJECTED,
                $this->describe($body, 'Mailtrap answered with HTTP status 400.'),
                \count($recipients) === 1 ? $recipients[0]['email'] : null,
            );
        }

        $response = new Response($this->getType());

        if ($result['statusCode'] < 200 || $result['statusCode'] >= 300) {
            // The status stays in the error because the retry rules look for it.
            $error = $result['error'] !== ''
                ? $result['error']
                : trim("Mailtrap answered with HTTP status {$result['statusCode']}. " . $this->describe($body, ''));

            foreach ($recipients as $to) {
                $response->addResult($to['email'], $error);
            }

            return $response->toArray();
        }

        // Mailtrap answers 200 even when it refuses some of the messages.
        $results = $body['responses'] ?? null;
        if (!\is_array($results) || !array_is_list($results) || \count($results) !== \count($recipients)) {
            $results = [];
        }

        foreach ($recipients as $index => $to) {
            $outcome = $results[$index] ?? null;

            if (!\is_array($outcome) || !\is_bool($outcome['success'] ?? null)) {
                $response->addResult($to['email'], 'Mailtrap delivery unconfirmed');
                continue;
            }

            if (!$outcome['success']) {
                $response->addResult($to['email'], $this->describe($outcome, 'Mailtrap rejected recipient'));
                continue;
            }

            $response->addResult($to['email']);
            $response->incrementDeliveredTo();
        }

        return $response->toArray();
    }

    /**
     * Mailtrap takes the display name as a field of its own, so it needs no
     * RFC 5322 quoting.
     *
     * @return array{email: string, name?: string}
     */
    private function address(string $email, ?string $name): array
    {
        if (\in_array($name, [null, '', '0'], true)) {
            return ['email' => $email];
        }

        return ['email' => $email, 'name' => $name];
    }

    /**
     * @return array<array{filename: string, content: string, type: string}>
     *
     * @throws \Exception When a file cannot be read or the files exceed the size limit.
     */
    private function attachments(EmailMessage $message): array
    {
        $files = $message->getAttachments() ?? [];
        $size = 0;

        foreach ($files as $file) {
            $bytes = $file->getContent() !== null
                ? \strlen($file->getContent())
                : filesize($file->getPath());

            if ($bytes === false) {
                throw new \Exception('Failed to read attachment file: ' . $file->getPath());
            }

            $size += $bytes;
        }

        // Mailtrap's own limit depends on the plan, so it refuses anything smaller itself.
        if ($size > self::MAX_ATTACHMENT_BYTES) {
            throw new \Exception('Total attachment size exceeds ' . self::MAX_ATTACHMENT_BYTES . ' bytes');
        }

        $attachments = [];

        foreach ($files as $file) {
            $content = $file->getContent() ?? file_get_contents($file->getPath());

            if ($content === false) {
                throw new \Exception('Failed to read attachment file: ' . $file->getPath());
            }

            $attachments[] = [
                'filename' => $file->getName(),
                'content' => base64_encode($content),
                'type' => $file->getType(),
            ];
        }

        return $attachments;
    }

    /**
     * @param  array<string, mixed>  $body
     */
    private function describe(array $body, string $default): string
    {
        $errors = \is_array($body['errors'] ?? null) ? array_filter($body['errors'], is_string(...)) : [];

        return $errors === [] ? $default : implode(' ', $errors);
    }
}
