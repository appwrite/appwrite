<?php

namespace Appwrite\Platform\Workers;

use Appwrite\Event\Message\Notification as NotificationMessage;
use Appwrite\Event\Message\Usage as UsageMessage;
use Appwrite\Event\Publisher\Notification as NotificationPublisher;
use Appwrite\Event\Publisher\Usage as UsagePublisher;
use Appwrite\Event\Redelivery;
use Appwrite\Extend\Exception as AppwriteException;
use Appwrite\Network\Validator\PublicHostname;
use Appwrite\Template\Template;
use Appwrite\Usage\Context as UsageContext;
use Exception;
use Psr\Http\Message\UriInterface;
use Swoole\Coroutine\System as Resolver;
use Utopia\Cache\Cache;
use Utopia\Client\Adapter\Curl\Client as CurlAdapter;
use Utopia\Client\Client;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Query;
use Utopia\Platform\Action;
use Utopia\Psr7\ContentType;
use Utopia\Psr7\Header;
use Utopia\Psr7\Method;
use Utopia\Psr7\Request\Factory as RequestFactory;
use Utopia\Queue\Message;
use Utopia\Span\Span;
use Utopia\System\System;

class Webhooks extends Action
{
    private const MAX_FILE_SIZE = 5242880; // 5 MB
    private const TIMEOUT = 15;

    /**
     * Header suffix => hash_hmac algorithm, for the signatures sent next to the legacy HMAC-SHA1 one.
     * Every delivery carries all of them; a receiver verifies the ones it requires.
     */
    public const SIGNATURE_ALGORITHMS = [
        'SHA256' => 'sha256',
        'SHA384' => 'sha384',
        'SHA512' => 'sha512',
        'SHA3-512' => 'sha3-512',
    ];

    public static function getName(): string
    {
        return 'webhooks';
    }

    /**
     * @throws Exception
     */
    public function __construct()
    {
        $this
            ->desc('Webhooks worker')
            ->inject('message')
            ->inject('project')
            ->inject('dbForPlatform')
            ->inject('publisherForNotifications')
            ->inject('publisherForUsage')
            ->inject('platform')
            ->inject('plan')
            ->inject('publicHostname')
            ->inject('cache')
            ->callback($this->action(...));
    }

    /**
     * @param Message $message
     * @param Document $project
     * @param Database $dbForPlatform
     * @param NotificationPublisher $publisherForNotifications
     * @param UsagePublisher $publisherForUsage
     * @param array $platform
     * @param array $plan
     * @param PublicHostname $publicHostname
     * @param Cache $cache
     * @return void
     * @throws Exception
     */
    public function action(Message $message, Document $project, Database $dbForPlatform, NotificationPublisher $publisherForNotifications, UsagePublisher $publisherForUsage, array $platform, array $plan, PublicHostname $publicHostname, Cache $cache): void
    {
        $payload = $message->getPayload();

        if (empty($payload)) {
            throw new Exception('Missing payload');
        }

        $events = $payload['events'];
        $webhookPayload = !empty($payload['body']) ? $payload['body'] : json_encode($payload['payload']);
        $user = new Document($payload['user'] ?? []);

        Span::add('project.id', $project->getId());

        // Deleted, or replaced by a project created under the same ID, after the event was queued.
        if ($project->isEmpty()) {
            Span::add('webhooks.skipped', 'project_not_found');
            return;
        }

        // A redelivery retries only the webhooks that failed. When the record of the others
        // cannot be read they are sent to again: a receiver can drop a repeat by its delivery
        // id, while a skipped delivery is lost. A message redriven from the dead letters starts
        // again at attempt 0, so it re-sends to every webhook, under the same delivery id.
        $redelivery = new Redelivery($cache, 'webhooks', $message, handledWhenUnknown: false);

        $errors = [];
        $delivered = [];
        foreach ($project->getAttribute('webhooks', []) as $webhook) {
            if ($webhook->getAttribute('enabled') !== true) {
                continue;
            }
            if (!array_intersect($webhook->getAttribute('events', []), $events)) {
                continue;
            }

            if ($redelivery->wasHandled($webhook->getId())) {
                Span::add('webhooks.skipped_delivered', $webhook->getId());
                continue;
            }

            $error = $this->execute($events, $webhookPayload, $webhook, $user, $project, $dbForPlatform, $publisherForNotifications, $publisherForUsage, $platform, $plan, $publicHostname, $redelivery->id($webhook->getId()));
            if ($error !== null) {
                $errors[] = $error;
            } else {
                $delivered[] = $webhook->getId();
            }
        }

        if (empty($errors)) {
            return;
        }

        // The throw below asks the broker to deliver this event again. Record the webhooks that
        // already accepted it, so the redelivery retries only the ones that failed. A webhook
        // whose record is lost gets the event again under the same delivery id, which is no
        // reason to hold back the retry the others need.
        $redelivery->record($delivered);

        // The receiver failed, not the worker: unpublished, so it is logged without alerting
        throw new AppwriteException(AppwriteException::WEBHOOK_DELIVERY_FAILED, \implode(" / \n\n", $errors));
    }

    /**
     * Signatures of one delivery attempt, keyed by header name.
     *
     * Each is a base64 HMAC of "{deliveryId}.{timestamp}.{url}.{payload}": the delivery id lets a
     * receiver drop repeats, and the timestamp lets it reject requests replayed later.
     *
     * @return array<string, string>
     */
    public static function signatures(string $signatureKey, string $deliveryId, int $timestamp, string $url, string $payload): array
    {
        $signed = $deliveryId . '.' . $timestamp . '.' . $url . '.' . $payload;

        $headers = [];
        foreach (self::SIGNATURE_ALGORITHMS as $name => $algorithm) {
            $headers['X-' . APP_NAME . '-Webhook-Signature-' . $name] = \base64_encode(\hash_hmac($algorithm, $signed, $signatureKey, true));
        }

        return $headers;
    }

    /**
     * @param array $events
     * @param string $payload
     * @param Document $webhook
     * @param Document $user
     * @param Document $project
     * @param Database $dbForPlatform
     * @param NotificationPublisher $publisherForNotifications
     * @param UsagePublisher $publisherForUsage
     * @param array $platform
     * @param array $plan
     * @param PublicHostname $publicHostname
     * @param string $deliveryId Identifies this event to this webhook; the same on every attempt
     * @return string|null The error log if the delivery failed, otherwise null
     */
    private function execute(array $events, string $payload, Document $webhook, Document $user, Document $project, Database $dbForPlatform, NotificationPublisher $publisherForNotifications, UsagePublisher $publisherForUsage, array $platform, array $plan, PublicHostname $publicHostname, string $deliveryId): ?string
    {
        $rawUrl = $webhook->getAttribute('url');

        $signatureKey = $webhook->getAttribute('signatureKey');
        $signature = base64_encode(hash_hmac('sha1', $rawUrl . $payload, $signatureKey, true));
        // Signed at each attempt, so a retry is not rejected as stale
        $timestamp = \time();
        $httpUser = $webhook->getAttribute('httpUser');
        $httpPass = $webhook->getAttribute('httpPass');

        $responseBody = '';
        $clientError = '';
        $statusCode = 0;

        try {
            $request = (new RequestFactory())->body(
                method: Method::POST,
                uri: $rawUrl,
                body: $payload,
                contentType: ContentType::JSON,
                headers: [
                    Header::CONTENT_LENGTH => (string) \strlen($payload),
                    Header::USER_AGENT => \sprintf(
                        APP_USERAGENT,
                        System::getEnv('_APP_VERSION', 'UNKNOWN'),
                        System::getEnv('_APP_EMAIL_SECURITY', System::getEnv('_APP_SYSTEM_SECURITY_EMAIL_ADDRESS', APP_EMAIL_SECURITY))
                    ),
                    'X-' . APP_NAME . '-Webhook-Id' => $webhook->getId(),
                    'X-' . APP_NAME . '-Webhook-Delivery-Id' => $deliveryId,
                    'X-' . APP_NAME . '-Webhook-Events' => implode(',', $events),
                    'X-' . APP_NAME . '-Webhook-Name' => $this->stripControlCharacters((string) $webhook->getAttribute('name', '')),
                    'X-' . APP_NAME . '-Webhook-User-Id' => $user->getId(),
                    'X-' . APP_NAME . '-Webhook-Project-Id' => $project->getId(),
                    'X-' . APP_NAME . '-Webhook-Signature' => $signature,
                    'X-' . APP_NAME . '-Webhook-Timestamp' => (string) $timestamp,
                    ...self::signatures($signatureKey, $deliveryId, $timestamp, $rawUrl, $payload),
                ],
            );

            $client = $this->client($request->getUri(), $publicHostname)
                ->withTimeout(self::TIMEOUT)
                ->withConnectTimeout(self::TIMEOUT)
                ->withSslVerification($webhook->getAttribute('security', true));

            if (!empty($httpUser) && !empty($httpPass)) {
                $client = $client->withBasicAuth($httpUser, $httpPass);
            }

            $response = $client->stream(
                request: $request,
                sink: function (string $chunk) use (&$responseBody): void {
                    if (\strlen($responseBody) + \strlen($chunk) > self::MAX_FILE_SIZE) {
                        throw new Exception('Maximum response size exceeded');
                    }

                    $responseBody .= $chunk;
                },
            );
            $statusCode = $response->getStatusCode();
        } catch (Exception $exception) {
            $clientError = $exception->getMessage();
        }

        $error = null;

        if (!empty($clientError) || $statusCode >= 400) {
            $dbForPlatform->increaseDocumentAttribute('webhooks', $webhook->getId(), 'attempts', 1);
            $webhook = $dbForPlatform->getDocument('webhooks', $webhook->getId());

            $logs = '';
            $logs .= 'URL: ' . $rawUrl . "\n";
            $logs .= 'Method: ' . 'POST' . "\n";

            if (!empty($clientError)) {
                $logs .= 'Client Error: ' . $clientError . "\n";
                $logs .= 'Events: ' . implode(', ', $events) . "\n";
            } else {
                $logs .= 'Status code: ' . $statusCode . "\n";
                $logs .= 'Body: ' . "\n" . \mb_strcut($responseBody, 0, 10000) . "\n"; // Limit to 10kb
            }

            $webhook->setAttribute('logs', $logs);

            $threshold = \intval(System::getEnv('_APP_WEBHOOK_MAX_FAILED_ATTEMPTS', '10'));

            // Claim the pause under a row lock, so concurrent deliveries of the same webhook pause it once
            $pausedAttempts = $dbForPlatform->withTransaction(function () use ($dbForPlatform, $webhook, $logs, $threshold): ?int {
                $current = $dbForPlatform->getDocument('webhooks', $webhook->getId(), forUpdate: true);

                if ($current->isEmpty()) {
                    return null;
                }

                $attempts = $current->getAttribute('attempts');
                $pause = $current->getAttribute('enabled') === true && $attempts >= $threshold;

                $dbForPlatform->updateDocument('webhooks', $webhook->getId(), new Document(
                    $pause ? ['logs' => $logs, 'enabled' => false] : ['logs' => $logs]
                ));

                return $pause ? $attempts : null;
            });

            if ($pausedAttempts !== null) {
                $webhook->setAttribute('enabled', false);
                $this->sendAlert($pausedAttempts, $statusCode, $webhook, $project, $dbForPlatform, $publisherForNotifications, $platform, $plan);
            }

            $dbForPlatform->purgeCachedDocument('projects', $project->getId());

            $error = $logs;
            $usage = (new UsageContext())
                ->setResource('webhook')
                ->setResourceInternalId((string) $webhook->getSequence())
                ->addMetric(METRIC_WEBHOOKS_FAILED, 1);
        } else {
            if ($webhook->getAttribute('attempts', 0) > 0) {
                $dbForPlatform->updateDocument('webhooks', $webhook->getId(), new Document([
                    'attempts' => 0,
                ]));

                $dbForPlatform->purgeCachedDocument('projects', $project->getId());
            }

            $usage = (new UsageContext())
                ->setResource('webhook')
                ->setResourceInternalId((string) $webhook->getSequence())
                ->addMetric(METRIC_WEBHOOKS_SENT, 1);
        }

        $publisherForUsage->enqueue(new UsageMessage(
            project: $project,
            metrics: $usage->getMetrics(),
        ));

        return $error;
    }

    /**
     * @param int $attempts
     * @param mixed $statusCode
     * @param Document $webhook
     * @param Document $project
     * @param Database $dbForPlatform
     * @param NotificationPublisher $publisherForNotifications
     * @param array $platform
     * @param array $plan
     * @return void
     */
    public function sendAlert(int $attempts, mixed $statusCode, Document $webhook, Document $project, Database $dbForPlatform, NotificationPublisher $publisherForNotifications, array $platform, array $plan): void
    {
        $memberships = $dbForPlatform->find('memberships', [
            Query::equal('teamInternalId', [$project->getAttribute('teamInternalId')]),
            Query::limit(APP_LIMIT_SUBQUERY)
        ]);

        $ownerMemberships = \array_filter(
            $memberships,
            fn (Document $membership) => self::hasOwnerRole($membership)
        );

        if (empty($ownerMemberships)) {
            return;
        }

        $userIds = \array_values(\array_unique(\array_filter(\array_map(
            fn (Document $membership) => $membership->getAttribute('userId'),
            $ownerMemberships
        ))));

        if (empty($userIds)) {
            return;
        }

        $users = $dbForPlatform->find('users', [
            Query::equal('$id', $userIds),
            Query::limit(APP_LIMIT_SUBQUERY),
        ]);

        if (empty($users)) {
            return;
        }

        $projectId = $project->getId();
        $projectInternalId = $project->getSequence();

        $subject = 'Webhook deliveries have been paused';
        $preview = 'Webhook "' . $webhook->getAttribute('name') . '" has been paused after ' . $attempts . ' failed delivery attempts.';

        foreach ($users as $user) {
            $email = $user->getAttribute('email');
            $userId = $user->getId();

            $recipients = [[
                'address' => $userId,
                'channel' => NOTIFICATION_TYPE_CONSOLE,
                'resourceType' => RESOURCE_TYPE_USERS,
                'resourceId' => $userId,
                'resourceInternalId' => (string) $user->getSequence(),
                'parentResourceType' => RESOURCE_TYPE_PROJECTS,
                'parentResourceId' => $projectId,
                'parentResourceInternalId' => (string) $projectInternalId,
            ]];

            if (!empty($email)) {
                $recipients[] = [
                    'address' => $email,
                    'channel' => NOTIFICATION_TYPE_EMAIL,
                    'resourceType' => RESOURCE_TYPE_USERS,
                    'resourceId' => $userId,
                    'resourceInternalId' => (string) $user->getSequence(),
                    'parentResourceType' => RESOURCE_TYPE_PROJECTS,
                    'parentResourceId' => $projectId,
                    'parentResourceInternalId' => (string) $projectInternalId,
                ];
            }

            $template = Template::fromFile(__DIR__ . '/../../../../app/config/locale/templates/email-webhook-failed.tpl');
            $userName = (string) ($user->getAttribute('name', 'there') ?: 'there');
            $template->setParam('{{user}}', $userName);
            $template->setParam('{{webhook}}', $webhook->getAttribute('name'));
            $template->setParam('{{project}}', $project->getAttribute('name'));
            $template->setParam('{{url}}', $webhook->getAttribute('url'));
            $template->setParam('{{error}}', 'The server returned ' . $statusCode . ' status code');
            $template->setParam('{{host}}', $platform['consoleUrl'] ?? '');
            $template->setParam('{{path}}', "/projects/{$projectId}/settings/webhooks");
            $template->setParam('{{attempts}}', $attempts);

            $publisherForNotifications->enqueue(new NotificationMessage(
                project: $project,
                recipients: $recipients,
                template: MAIL_TEMPLATE_WEBHOOK_FAILED,
                deduplicationKey: 'webhook:' . $webhook->getId() . ':paused:' . $webhook->getUpdatedAt(),
                subject: $subject,
                bodyTemplate: __DIR__ . '/../../../../app/config/locale/templates/email-base-styled.tpl',
                body: $template->render(),
                preview: $preview,
                variables: [
                    'logoUrl' => $plan['logoUrl'] ?? APP_EMAIL_LOGO_URL,
                    'accentColor' => $plan['accentColor'] ?? APP_EMAIL_ACCENT_COLOR,
                    'twitter' => $plan['twitterUrl'] ?? APP_SOCIAL_TWITTER,
                    'discord' => $plan['discordUrl'] ?? APP_SOCIAL_DISCORD,
                    'github' => $plan['githubUrl'] ?? APP_SOCIAL_GITHUB_APPWRITE,
                    'terms' => $plan['termsUrl'] ?? APP_EMAIL_TERMS_URL,
                    'privacy' => $plan['privacyUrl'] ?? APP_EMAIL_PRIVACY_URL,
                    'platform' => $plan['platformName'] ?? APP_NAME,
                ],
            ));
        }
    }

    private static function hasOwnerRole(Document $membership): bool
    {
        $roles = $membership->getAttribute('roles', []);
        if (\is_string($roles)) {
            $roles = \array_map('trim', \explode(',', $roles));
        }
        if (!\is_array($roles)) {
            return false;
        }

        foreach ($roles as $role) {
            if (!\is_string($role)) {
                continue;
            }

            if (\strtolower($role) === 'owner') {
                return true;
            }
        }

        return false;
    }

    /**
     * A client that connects only to the addresses checked for the URL's host, whatever DNS answers later.
     * The host resolves through the container's own resolver, as cURL would resolve it.
     *
     * @throws \InvalidArgumentException When the host does not resolve or resolves to an address the destination does not allow
     */
    private function client(UriInterface $uri, PublicHostname $publicHostname): Client
    {
        $host = \strtolower(\trim($uri->getHost(), '[]'));
        $literal = \filter_var($host, FILTER_VALIDATE_IP) !== false;
        $destinations = $publicHostname->getDestinations();
        // getaddrinfo() needs a socket type and a service; any port works for the lookup
        // Both lookups share the connect timeout, so a slow resolver cannot hold the worker
        $deadline = \microtime(true) + self::TIMEOUT;
        $addresses = $literal ? [$host] : \array_values(\array_unique([
            ...(Resolver::getaddrinfo($host, AF_INET, SOCK_STREAM, STREAM_IPPROTO_TCP, '80', self::TIMEOUT) ?: []),
            ...(Resolver::getaddrinfo($host, AF_INET6, SOCK_STREAM, STREAM_IPPROTO_TCP, '80', \max(0.001, $deadline - \microtime(true))) ?: []),
        ]));

        if ($addresses === []) {
            throw new \InvalidArgumentException("Hostname {$host} does not resolve.");
        }

        foreach ($addresses as $address) {
            if (!$destinations->allows($address)) {
                throw new \InvalidArgumentException($literal
                    ? "Address {$host} is in a private or reserved range."
                    : "Hostname {$host} resolves to private or reserved address {$address}.");
            }
        }

        $options = [];

        if (!$literal) {
            $port = $uri->getPort() ?? ($uri->getScheme() === 'https' ? 443 : 80);
            $options[\CURLOPT_RESOLVE] = ["{$host}:{$port}:" . \implode(',', \array_map(
                fn (string $address): string => \str_contains($address, ':') ? "[{$address}]" : $address,
                $addresses,
            ))];
        }

        return new Client(new CurlAdapter(options: $options), $destinations);
    }

    /**
     * Header values cannot carry control characters, so a name with line breaks is sent without them.
     */
    private function stripControlCharacters(string $value): string
    {
        $controls = [\chr(127) => ''];
        for ($code = 0; $code < 32; $code++) {
            $controls[\chr($code)] = '';
        }

        return strtr($value, $controls);
    }
}
