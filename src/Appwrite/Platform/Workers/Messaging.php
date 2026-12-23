<?php

namespace Appwrite\Platform\Workers;

use Appwrite\Encryption\Project\Keys;
use Appwrite\Event\Message\Usage;
use Appwrite\Event\Publisher\Usage as UsagePublisher;
use Appwrite\Messaging\Adapter\Mqtt;
use Appwrite\Messaging\Adapter\Push\Appwrite as AppwritePush;
use Appwrite\Messaging\Provider;
use Appwrite\Messaging\Status as MessageStatus;
use Appwrite\Network\Validator\PublicHostname;
use Appwrite\PubSub\Adapter\Pool as PubSubPool;
use Appwrite\Storage\Encryption;
use Appwrite\Usage\Context as UsageContext;
use Utopia\Compression\Algorithms\GZIP;
use Utopia\Compression\Algorithms\Zstd;
use Utopia\Compression\Compression;
use Utopia\Config\Config;
use Utopia\Database\Database;
use Utopia\Database\DateTime;
use Utopia\Database\Document;
use Utopia\Database\Id;
use Utopia\Database\Query;
use Utopia\Lock\Semaphore;
use Utopia\Messaging\Adapter\Email as EmailAdapter;
use Utopia\Messaging\Adapter\Email\Mailgun;
use Utopia\Messaging\Adapter\Email\Sendgrid;
use Utopia\Messaging\Adapter\Email\SMTP;
use Utopia\Messaging\Adapter\Push\APNS;
use Utopia\Messaging\Adapter\Push as PushAdapter;
use Utopia\Messaging\Adapter\Push\FCM;
use Utopia\Messaging\Adapter\Push\Mock;
use Utopia\Messaging\Adapter\SMS as SMSAdapter;
use Utopia\Messaging\Adapter\SMS\GEOSMS\CallingCode;
use Utopia\Messaging\Adapter\SMS\Msg91\MetadataParameter;
use Utopia\Messaging\Exception\InvalidArgumentException;
use Utopia\Messaging\Messages\Email;
use Utopia\Messaging\Messages\Email\Attachment;
use Utopia\Messaging\Messages\Push;
use Utopia\Messaging\Messages\SMS;
use Utopia\Messaging\Priority;
use Utopia\Mqtt\Packet;
use Utopia\Platform\Action;
use Utopia\Pools\Group;
use Utopia\Psr7\Stream;
use Utopia\Queue\Message;
use Utopia\Span\Span;
use Utopia\Storage\Device;
use Utopia\Storage\Device\Local;
use Utopia\Storage\DeviceType;
use Utopia\System\System;
use Utopia\Telemetry\Adapter as Telemetry;

use function Swoole\Coroutine\batch;

class Messaging extends Action
{
    private Telemetry $telemetry;

    private Provider $provider;

    private Group $pools;

    /** The Appwrite push provider, delivered over MQTT. */
    private const APPWRITE_PUSH_PROVIDER = 'appwrite';

    private const APPWRITE_PUSH_WAKEUP_SIGNAL_PROVIDERS = ['apns'];

    // Generic placeholder title; apns only wakes the app, the real message arrives over MQTT.
    private const APPWRITE_PUSH_WAKEUP_SIGNAL_TITLE = 'New message';

    public static function getName(): string
    {
        return 'messaging';
    }

    /**
     * @throws \Exception
     */
    public function __construct()
    {
        $this
            ->desc('Messaging worker')
            ->inject('message')
            ->inject('project')
            ->inject('dbForProject')
            ->inject('deviceForFiles')
            ->inject('publisherForUsage')
            ->inject('telemetry')
            ->inject('pools')
            ->inject('adapterForSMS')
            ->inject('publicHostname')
            ->inject('projectKeys')
            ->callback($this->action(...));
    }

    /**
     * @param Message $message
     * @param Document $project
     * @param Database $dbForProject
     * @param Device $deviceForFiles
     * @param UsagePublisher $publisherForUsage
     * @param Telemetry $telemetry
     * @param Group $pools
     * @param SMSAdapter|null $adapterForSMS
     * @param PublicHostname $publicHostname
     * @param Keys $projectKeys
     * @return void
     * @throws \Exception
     */
    public function action(
        Message $message,
        Document $project,
        Database $dbForProject,
        Device $deviceForFiles,
        UsagePublisher $publisherForUsage,
        Telemetry $telemetry,
        Group $pools,
        ?SMSAdapter $adapterForSMS,
        PublicHostname $publicHostname,
        Keys $projectKeys
    ): void {
        $this->telemetry = $telemetry;
        $this->pools = $pools;
        $this->provider = new Provider($telemetry, $publicHostname);
        $payload = $message->getPayload();

        if (empty($payload)) {
            throw new \Exception('Missing payload');
        }

        $type = $payload['type'] ?? '';

        Span::add('message.type', $type);

        switch ($type) {
            case MESSAGE_SEND_TYPE_INTERNAL:
                $message = new Document($payload['message'] ?? []);
                $recipients = $payload['recipients'] ?? [];

                $this->sendInternalSMSMessage($message, $project, $recipients, $adapterForSMS);
                break;
            case MESSAGE_SEND_TYPE_EXTERNAL:
                // The project was deleted after the job was queued; dbForProject would be the platform database.
                if ($project->isEmpty()) {
                    Span::add('message.skipped', 'deleted');
                    break;
                }

                $messageId = $payload['messageId'];
                $message = $dbForProject->getDocument('messages', $messageId);

                // Unique per job so a redelivery cannot reclaim a directory a live job is still
                // reading; the underscore prefix is unreachable, as a bucket ID may not start with one.
                $attachmentsPath = $this->getLocalDevice($project)->getPath('_attachments/' . Id::unique());

                try {
                    if ($message->isEmpty()) {
                        throw new \Exception('Message not found: ' . $messageId);
                    }

                    $this->sendExternalMessage($dbForProject, $message, $deviceForFiles, $project, $projectKeys, $publisherForUsage, $attachmentsPath);
                } catch (\Throwable $e) {
                    $this->markFailed($dbForProject, $messageId, $e);

                    throw $e;
                } finally {
                    // Decrypted plaintext must not linger. A failed delete and an absent directory both come
                    // back false, so only a directory that is still there after the attempt is worth
                    // reporting; throwing here would bury whatever the send itself threw.
                    $deviceForLocal = $this->getLocalDevice($project);
                    $deviceForLocal->delete($attachmentsPath, true);

                    if ($deviceForLocal->exists($attachmentsPath)) {
                        Span::add('message.attachments_cleanup_failed', $attachmentsPath);
                    }
                }
                break;
            default:
                throw new \Exception('Unknown message type: ' . $type);
        }
    }

    /**
     * Record a failure for a job that died before writing a terminal status. A failed job is dead-lettered
     * rather than redelivered, so a message left processing stays that way for good.
     */
    private function markFailed(Database $dbForProject, string $messageId, \Throwable $error): void
    {
        try {
            $message = $dbForProject->getDocument('messages', $messageId);

            if ($message->isEmpty() || \in_array($message->getAttribute('status'), [MessageStatus::SENT, MessageStatus::FAILED], true)) {
                return;
            }

            $dbForProject->updateDocument('messages', $messageId, new Document([
                'status' => MessageStatus::FAILED,
                'deliveryErrors' => [$error->getMessage()],
            ]));
        } catch (\Throwable) {
            // Never mask the original failure, which the caller rethrows.
        }
    }

    private function sendExternalMessage(
        Database $dbForProject,
        Document $message,
        Device $deviceForFiles,
        Document $project,
        Keys $projectKeys,
        UsagePublisher $publisherForUsage,
        string $attachmentsPath
    ): void {
        $status = $dbForProject->withTransaction(function () use ($dbForProject, $message): string {
            $current = $dbForProject->getDocument('messages', $message->getId(), forUpdate: true);
            $status = (string) $current->getAttribute('status', '');

            if ($status === MessageStatus::SCHEDULED) {
                $dbForProject->updateDocument('messages', $message->getId(), new Document(['status' => MessageStatus::PROCESSING]));
                $message->setAttribute('status', MessageStatus::PROCESSING);
            }

            return $status;
        });

        // Idempotency guard: queue redelivery can hand us a message that already finished.
        if (\in_array($status, [MessageStatus::SENT, MessageStatus::FAILED], true)) {
            Span::add('message.skipped', 'already_processed');
            return;
        }

        if (!\in_array($status, [MessageStatus::SCHEDULED, MessageStatus::PROCESSING], true)) {
            Span::add('message.skipped', $status === MessageStatus::DRAFT ? 'draft' : 'unclaimable');
            return;
        }

        $topicIds = $message->getAttribute('topics', []);
        $targetIds = $message->getAttribute('targets', []);
        $userIds = $message->getAttribute('users', []);
        $emails = $message->getAttribute('data', [])['emails'] ?? [];
        $providerType = $message->getAttribute('providerType');

        Span::add('message.provider_type', $providerType);

        $default = $dbForProject->findOne('providers', [
            Query::equal('enabled', [true]),
            Query::equal('type', [$providerType]),
        ]);

        if ($default->isEmpty()) {
            $dbForProject->updateDocument('messages', $message->getId(), $message->setAttributes([
                'status' => MessageStatus::FAILED,
                'deliveryErrors' => ['No enabled provider found.']
            ]));

            Span::add('message.skipped', 'no_enabled_provider');
            return;
        }

        // Hoisted out of buildMessage(), which every batch and every retry attempt calls.
        $attachments = $providerType === MESSAGE_TYPE_EMAIL
            ? $this->prepareAttachments($dbForProject, $message, $deviceForFiles, $project, $projectKeys, $attachmentsPath)
            : [];

        /**
         * Resolved providers cached for the lifetime of this job, keyed by provider id.
         * Seeded with the default provider so most sends never touch the providers collection.
         *
         * @var array<string, Document> $providers
         */
        $providers = [
            $default->getId() => $default,
        ];

        $semaphore = new Semaphore(MESSAGE_SEND_CONCURRENCY);

        $deliveredTotal = 0;
        $failedTotal = 0;
        $expiredTotal = 0;
        $wakeSignals = 0;
        $deliveryErrors = [];
        $hasRecipients = false;

        // Providers a batch actually ran through, for the message search; $providers is only a lookup cache.
        $used = [];

        // Topics already published over Appwrite push, so a topic is sent once per message, not once per page.
        $appwriteTopics = [];

        // The enabled Appwrite push provider, whichever provider is the default; empty when there is none.
        $appwrite = $providerType === MESSAGE_TYPE_PUSH
            ? $this->getAppwritePushProvider($dbForProject, $default)
            : new Document();
        if (!$appwrite->isEmpty()) {
            $providers[$appwrite->getId()] = $appwrite;
        }

        $isWakeupSignalEnabled = !$appwrite->isEmpty();

        $mqttUsers = [];
        $topicInternalIds = [];
        if ($isWakeupSignalEnabled) {
            $mqttUsers = $this->getMqttUsersFromTargets($dbForProject, $userIds, $targetIds, $providers, $default);

            if ($topicIds !== []) {
                $topics = $dbForProject->skipFilters(
                    fn () => $dbForProject->find('topics', [
                        Query::select(['$sequence']),
                        Query::equal('$id', $topicIds),
                        Query::limit(\count($topicIds)),
                    ]),
                    APP_TOPICS_SUBQUERIES
                );
                $topicInternalIds = \array_map(fn (Document $topic) => $topic->getSequence(), $topics);
            }
        }

        foreach ($this->streamRecipients($dbForProject, $topicIds, $userIds, $targetIds, $emails, $providerType, $default, $appwrite) as [$page, $topicId]) {
            $perUser = $topicId === null;

            /**
             * @var array<callable> $tasks
             */
            $tasks = [];

            // Addressed MQTT users (known up front) plus this topic page's own, so a send that mixes
            // topics with explicit users or targets suppresses both.
            $mqttReached = $mqttUsers;
            if (!$perUser && $topicInternalIds !== []) {
                $mqttReached += $this->getMqttUsersFromTopicPage($dbForProject, $page, $topicInternalIds, $providers, $default);
            }

            foreach ($page as $providerId => $identifiers) {
                $provider = $this->resolveProvider($dbForProject, $providerId, $providers, $default);
                $resolvedProviderType = $provider->getAttribute('type');

                try {
                    $adapter = match ($resolvedProviderType) {
                        MESSAGE_TYPE_SMS => $this->provider->sms($provider),
                        MESSAGE_TYPE_PUSH => $this->getPushAdapter($provider, $dbForProject, $project, $message),
                        MESSAGE_TYPE_EMAIL => $this->provider->email($provider),
                        default => throw new \Exception('Provider with the requested ID is of the incorrect type')
                    };
                } catch (\InvalidArgumentException $error) {
                    // An SMTP host that is refused or does not resolve fails this provider's recipients, not the whole message.
                    $hasRecipients = true;
                    $used[$provider->getId()] = $provider;
                    $failedTotal += \count($identifiers);
                    $this->recordError($deliveryErrors, 'Failed sending to targets with error: ' . $error->getMessage());

                    continue;
                }

                $isWakeProvider = $resolvedProviderType === MESSAGE_TYPE_PUSH
                    && \in_array($provider->getAttribute('provider'), self::APPWRITE_PUSH_WAKEUP_SIGNAL_PROVIDERS, true);

                if ($perUser && $resolvedProviderType === MESSAGE_TYPE_PUSH && $provider->getAttribute('provider') === self::APPWRITE_PUSH_PROVIDER) {
                    // Appwrite push delivers on the reserved per-user topic users/<userId>, so a user's
                    // targets collapse to that one topic.
                    $userTopics = [];
                    foreach ($identifiers as $userId) {
                        if (!empty($userId)) {
                            $userTopics['users/' . $userId] = null;
                        }
                    }
                    $recipients = \array_keys($userTopics);
                } elseif (!$perUser && $resolvedProviderType === MESSAGE_TYPE_PUSH && $provider->getAttribute('provider') === self::APPWRITE_PUSH_PROVIDER) {
                    // Appwrite push delivers a topic campaign on the topic's own id; the targets only
                    // mark that it has MQTT subscribers, so their identifiers are not wire topics.
                    $recipients = isset($appwriteTopics[$topicId]) ? [] : [$topicId];
                    $appwriteTopics[$topicId] = true;
                } elseif ($isWakeProvider && \count($mqttReached) > 0) {
                    $recipients = [];
                    $wakeRecipients = [];
                    foreach ($identifiers as $identifier => $userId) {
                        if (empty($userId) || !isset($mqttReached[$userId])) {
                            $recipients[] = $identifier;
                        } elseif (!isset($mqttUsers[$userId])) {
                            // Addressed users are woken across all their devices after the loop; wake only
                            // the topic-reached ones here, so a user in both sets isn't woken twice.
                            $wakeRecipients[] = $identifier;
                        }
                    }

                    if (!$perUser && $wakeRecipients !== []) {
                        foreach (\array_chunk($wakeRecipients, $adapter->getMaxMessagesPerRequest()) as $wakeBatch) {
                            $tasks[] = fn (): array => $semaphore->withLock(
                                fn (): array => $this->sendBatch(
                                    $wakeBatch,
                                    $message,
                                    $provider,
                                    MESSAGE_TYPE_PUSH,
                                    $adapter,
                                    $dbForProject,
                                    $project,
                                    $publisherForUsage,
                                    [],
                                    true
                                )
                            );
                        }
                    }
                } else {
                    // Full notification when Appwrite push isn't present, or this provider isn't in the wake-up list.
                    $recipients = \array_keys($identifiers);
                }

                foreach (\array_chunk($recipients, $adapter->getMaxMessagesPerRequest()) as $batch) {
                    $tasks[] = fn (): array => $semaphore->withLock(
                        fn (): array => $this->sendBatch(
                            $batch,
                            $message,
                            $provider,
                            $resolvedProviderType,
                            $adapter,
                            $dbForProject,
                            $project,
                            $publisherForUsage,
                            $attachments,
                            false
                        )
                    );
                }
            }

            // A page can resolve to zero identifiers (e.g. subscribers whose targetInternalId matches no targets
            // row), so an empty task list must not count as recipients or run batch() for nothing.
            if (empty($tasks)) {
                continue;
            }

            $hasRecipients = true;

            /**
             * @var array<array{delivered: int, expired: int, recipients: int, errors: array<string>, wake: bool, provider: Document}> $results
             */
            $results = batch($tasks);

            foreach ($results as $result) {
                $used[$result['provider']->getId()] = $result['provider'];

                // Wake-up signals are billed, but they don't count toward the message's delivered/failed
                // totals — a dead token here shouldn't fail a message that was already delivered over MQTT.
                if ($result['wake']) {
                    $wakeSignals += $result['delivered'];
                    continue;
                }

                $deliveredTotal += $result['delivered'];
                $expiredTotal += $result['expired'];
                $failedTotal += $result['recipients'] - $result['delivered'] - $result['expired'];

                foreach ($result['errors'] as $error) {
                    if (\count($deliveryErrors) >= MESSAGE_DELIVERY_ERRORS_LIMIT) {
                        break;
                    }

                    $deliveryErrors[] = $error;
                }
            }
        }

        if (!$hasRecipients) {
            $dbForProject->updateDocument('messages', $message->getId(), $message->setAttributes([
                'status' => MessageStatus::FAILED,
                'deliveryErrors' => ['No valid recipients found.']
            ]));

            Span::add('message.skipped', 'no_valid_recipients');
            return;
        }

        // Addressed sends wake every wake-channel device of their MQTT-reached users here, so a device
        // not named in the send still gets woken. Topic sends already woke their devices per page above.
        if (\count($mqttUsers) > 0) {
            foreach (batch($this->buildWakeTasks($mqttUsers, $providers, $default, $dbForProject, $project, $message, $publisherForUsage, $semaphore)) as $result) {
                $used[$result['provider']->getId()] = $result['provider'];
                $wakeSignals += $result['delivered'];
            }
        }

        if (empty($deliveryErrors) && $deliveredTotal === 0) {
            // Every recipient was a dead token: nobody was left to deliver to, which is not an unknown failure.
            $deliveryErrors[] = $expiredTotal > 0 ? 'No valid recipients found.' : 'Unknown error';
        }

        $hasFailures = $failedTotal > 0 || \count($deliveryErrors) > 0;
        $message->setAttribute('status', $hasFailures ? MessageStatus::FAILED : MessageStatus::SENT);
        $message->setAttribute('deliveryErrors', $deliveryErrors);

        Span::add('message.delivered_total', $deliveredTotal);
        Span::add('message.errors_total', $failedTotal);
        Span::add('message.expired_total', $expiredTotal);
        Span::add('message.wake_signals', $wakeSignals);

        $message->removeAttribute('to');

        foreach ($used as $provider) {
            $message->setAttribute('search', "{$message->getAttribute('search')} {$provider->getAttribute('name')} {$provider->getAttribute('provider')} {$provider->getAttribute('type')}");
        }

        Span::add('message.providers', \implode(',', \array_unique(\array_map(
            fn (Document $provider) => $provider->getAttribute('provider'),
            \array_values($used)
        ))));

        $message->setAttribute('deliveredTotal', $deliveredTotal);
        $message->setAttribute('deliveredAt', DateTime::now());

        $dbForProject->updateDocument('messages', $message->getId(), new Document([
            'deliveryErrors' => $message->getAttribute('deliveryErrors'),
            'status' => $message->getAttribute('status'),
            'search' => $message->getAttribute('search'),
            'deliveredTotal' => $message->getAttribute('deliveredTotal'),
            'deliveredAt' => $message->getAttribute('deliveredAt'),
        ]));
    }

    /**
     * Stream a message's recipients in bounded pages, grouped by provider and deduplicated by identifier within each page.
     *
     * Peak memory is O(MESSAGE_RECIPIENTS_PAGE_SIZE), never O(topic size): topics are walked through the
     * subscribers collection with cursor pagination rather than reading the topic's `targets` attribute, which
     * is capped at APP_LIMIT_SUBSCRIBERS_SUBQUERY and would silently drop the rest of the recipients.
     * Decode filters run regardless of Query::select, so the topic lookup below skips that filter explicitly
     * rather than relying on selecting only $sequence.
     *
     * @param array<string> $topicIds
     * @param array<string> $userIds
     * @param array<string> $targetIds
     * @param array<string> $emails Raw email addresses not backed by an Appwrite user, target, or topic.
     * @return \Generator<array{0: array<string, array<string, string>>, 1: ?string}> each page with its topic id, or null when user-addressed
     * @throws \Exception
     */
    private function streamRecipients(
        Database $dbForProject,
        array $topicIds,
        array $userIds,
        array $targetIds,
        array $emails,
        string $providerType,
        Document $default,
        Document $appwrite
    ): \Generator {
        if (\count($topicIds) > 0) {
            $topics = $dbForProject->skipFilters(
                fn () => $dbForProject->find('topics', [
                    Query::select(['$id', '$sequence']),
                    Query::equal('$id', $topicIds),
                    Query::limit(\count($topicIds)),
                ]),
                APP_TOPICS_SUBQUERIES
            );

            foreach ($topics as $topic) {
                $cursor = null;

                do {
                    $queries = [
                        Query::equal('topicInternalId', [$topic->getSequence()]),
                        Query::equal('providerType', [$providerType]),
                        Query::select(['$sequence', 'targetInternalId']),
                        Query::orderAsc('$sequence'),
                        Query::limit(MESSAGE_RECIPIENTS_PAGE_SIZE),
                    ];

                    if ($cursor !== null) {
                        $queries[] = Query::cursorAfter($cursor);
                    }

                    $subscribers = $dbForProject->getAuthorization()->skip(
                        fn () => $dbForProject->find('subscribers', $queries)
                    );

                    $count = \count($subscribers);

                    if ($count === 0) {
                        break;
                    }

                    $cursor = $subscribers[$count - 1];

                    $targetInternalIds = \array_map(
                        fn (Document $subscriber) => $subscriber->getAttribute('targetInternalId'),
                        $subscribers
                    );
                    unset($subscribers);

                    $targets = $dbForProject->skipValidation(
                        fn () => $dbForProject->getAuthorization()->skip(
                            fn () => $dbForProject->find('targets', [
                                Query::equal('$sequence', $targetInternalIds),
                                Query::select(['providerId', 'identifier', 'userId', 'expired']),
                                Query::limit(\count($targetInternalIds)),
                            ])
                        )
                    );

                    $page = $this->groupTargetsByProvider($targets, $default);

                    // The page's documents would otherwise stay alive across the yield, through the whole send.
                    unset($targetInternalIds, $targets);

                    // Topic campaign: deliver on the topic's own channel, not a per-user topic.
                    yield [$page, $topic->getId()];
                } while ($count === MESSAGE_RECIPIENTS_PAGE_SIZE);
            }
        }

        if (\count($userIds) > 0) {
            // Only address users that actually exist, so a bogus id can't create a phantom users/
            // topic or be counted as delivered.
            $existingUserIds = \array_map(
                fn (Document $user) => $user->getId(),
                $dbForProject->getAuthorization()->skip(
                    fn () => $dbForProject->find('users', [
                        Query::equal('$id', \array_values(\array_unique($userIds))),
                        Query::select(['$id']),
                        Query::limit(\count($userIds)),
                    ])
                )
            );

            // Resolve each user's registered device targets first, so FCM/APNS (and any explicit
            // Appwrite target) still receive — the reserved topic is additive, not a replacement.
            $reachedViaTarget = [];
            $cursor = null;

            do {
                $queries = [
                    Query::equal('userId', $existingUserIds),
                    Query::equal('providerType', [$providerType]),
                    Query::select(['$sequence', 'providerId', 'identifier', 'userId', 'expired']),
                    Query::orderAsc('$sequence'),
                    Query::limit(MESSAGE_RECIPIENTS_PAGE_SIZE),
                ];

                if ($cursor !== null) {
                    $queries[] = Query::cursorAfter($cursor);
                }

                $targets = $existingUserIds === [] ? [] : $dbForProject->find('targets', $queries);
                $count = \count($targets);

                if ($count === 0) {
                    break;
                }

                $cursor = $targets[$count - 1];

                foreach ($targets as $target) {
                    // groupTargetsByProvider drops expired targets, so an expired-only user is not
                    // actually reached and must still get the direct MQTT fallback below.
                    if (!$target->getAttribute('expired')) {
                        $reachedViaTarget[$target->getAttribute('userId')] = true;
                    }
                }

                $page = $this->groupTargetsByProvider($targets, $default);
                unset($targets);

                // User-addressed: deliver on the reserved per-user topic (Appwrite push).
                yield [$page, null];
            } while ($count === MESSAGE_RECIPIENTS_PAGE_SIZE);

            // Appwrite push needs no device target: reach existing users with no registered target on
            // their reserved MQTT topic (users/<userId>), which they subscribe to with their session.
            // Uses the enabled Appwrite provider even when another push provider is the default.
            if (!$appwrite->isEmpty()) {
                $targetless = \array_values(\array_filter(
                    $existingUserIds,
                    fn (string $userId) => !isset($reachedViaTarget[$userId]),
                ));

                foreach (\array_chunk($targetless, MESSAGE_RECIPIENTS_PAGE_SIZE) as $chunk) {
                    $identifiers = [];
                    foreach ($chunk as $userId) {
                        $identifiers[$userId] = $userId;
                    }

                    yield [[$appwrite->getId() => $identifiers], null];
                }
            }
        }

        if (\count($targetIds) > 0) {
            $cursor = null;

            do {
                $queries = [
                    Query::equal('$id', $targetIds),
                    Query::equal('providerType', [$providerType]),
                    Query::select(['$sequence', 'providerId', 'identifier', 'userId', 'expired']),
                    Query::orderAsc('$sequence'),
                    Query::limit(MESSAGE_RECIPIENTS_PAGE_SIZE),
                ];

                if ($cursor !== null) {
                    $queries[] = Query::cursorAfter($cursor);
                }

                $targets = $dbForProject->find('targets', $queries);
                $count = \count($targets);

                if ($count === 0) {
                    break;
                }

                $cursor = $targets[$count - 1];

                $page = $this->groupTargetsByProvider($targets, $default);
                unset($targets);

                // User- or target-addressed: deliver on the reserved per-user topic (Appwrite push).
                yield [$page, null];
            } while ($count === MESSAGE_RECIPIENTS_PAGE_SIZE);
        }

        // Raw emails have no backing target or user, so they route straight to the default provider.
        foreach (\array_chunk(\array_values(\array_unique($emails)), MESSAGE_RECIPIENTS_PAGE_SIZE) as $chunk) {
            yield [[$default->getId() => \array_fill_keys($chunk, '')], null];
        }
    }

    /**
     * Group a page of target documents by provider id, deduplicating identifiers within the page and
     * dropping targets already known to be unreachable. Each identifier maps to its target's user id,
     * which the Appwrite push provider uses to deliver on the reserved per-user topic (see the send
     * loop); other providers only read the keys.
     *
     * @param array<Document> $targets
     * @return array<string, array<string, string>>
     */
    private function groupTargetsByProvider(array $targets, Document $default): array
    {
        /**
         * @var array<string, array<string, string>> $identifiers
         */
        $identifiers = [];

        foreach ($targets as $target) {
            // sendBatch() flags a target when a provider reports its token as dead, but the row only goes
            // away on the next maintenance sweep. Rows predating the attribute read null, so anything
            // but a positive flag counts as reachable.
            if ($target->getAttribute('expired')) {
                continue;
            }

            $providerId = $target->getAttribute('providerId') ?: $default->getId();

            if (!\array_key_exists($providerId, $identifiers)) {
                $identifiers[$providerId] = [];
            }

            // identifier => userId: the key dedupes recipients; the value lets the Appwrite push
            // provider collapse a user's targets to one users/<userId> topic.
            $identifiers[$providerId][$target->getAttribute('identifier')] = $target->getAttribute('userId');
        }

        return $identifiers;
    }

    /**
     * Resolve and cache a provider for the lifetime of a send job, falling back to the default provider.
     *
     * @param array<string, Document> $providers
     */
    private function resolveProvider(
        Database $dbForProject,
        string $providerId,
        array &$providers,
        Document $default
    ): Document {
        if (\array_key_exists($providerId, $providers)) {
            return $providers[$providerId];
        }

        $provider = $dbForProject->getDocument('providers', $providerId);

        if ($provider->isEmpty() || !$provider->getAttribute('enabled')) {
            // Cache the fallback under this id too, so a topic full of targets pointing at the same
            // disabled/missing provider does not re-query the providers collection once per page.
            $providers[$providerId] = $default;

            return $default;
        }

        $providers[$providerId] = $provider;

        return $provider;
    }

    /** The default provider when it is Appwrite push, else the first enabled one; empty when none is enabled. */
    private function getAppwritePushProvider(Database $dbForProject, Document $default): Document
    {
        if ($default->getAttribute('provider') === self::APPWRITE_PUSH_PROVIDER) {
            return $default;
        }

        return $dbForProject->findOne('providers', [
            Query::equal('provider', [self::APPWRITE_PUSH_PROVIDER]),
            Query::equal('type', [MESSAGE_TYPE_PUSH]),
            Query::equal('enabled', [true]),
        ]);
    }

    /**
     * Addressed users who hold a live Appwrite-provider (MQTT) target. Resolved up front so the per-user
     * wake/full split is correct regardless of the order a user's targets stream in.
     *
     * @param array<string> $userIds
     * @param array<string> $targetIds
     * @param array<string, Document> $providers  resolved-provider cache, shared with the send loop
     * @return array<string, true>
     */
    private function getMqttUsersFromTargets(
        Database $dbForProject,
        array $userIds,
        array $targetIds,
        array &$providers,
        Document $default
    ): array {
        // If an addressed user has a live Appwrite push target, they'll be reached over MQTT.
        $scopes = [];
        if ($userIds !== []) {
            $scopes[] = Query::equal('userId', $userIds);
        }
        if ($targetIds !== []) {
            $scopes[] = Query::equal('$id', $targetIds);
        }

        $mqttUsers = [];

        foreach ($scopes as $scope) {
            $cursor = null;

            do {
                $queries = [
                    $scope,
                    Query::equal('providerType', [MESSAGE_TYPE_PUSH]),
                    Query::select(['$sequence', 'userId', 'providerId', 'expired']),
                    Query::orderAsc('$sequence'),
                    Query::limit(MESSAGE_RECIPIENTS_PAGE_SIZE),
                ];

                if ($cursor !== null) {
                    $queries[] = Query::cursorAfter($cursor);
                }

                $targets = $dbForProject->find('targets', $queries);
                $count = \count($targets);

                if ($count === 0) {
                    break;
                }

                $cursor = $targets[$count - 1];

                foreach ($targets as $target) {
                    // An expired target is never delivered to, so it doesn't count.
                    if ($target->getAttribute('expired')) {
                        continue;
                    }

                    $provider = $this->resolveProvider($dbForProject, $target->getAttribute('providerId') ?? '', $providers, $default);
                    if ($provider->getAttribute('provider') === self::APPWRITE_PUSH_PROVIDER) {
                        $mqttUsers[$target->getAttribute('userId')] = true;
                    }
                }
            } while ($count === MESSAGE_RECIPIENTS_PAGE_SIZE);
        }

        return $mqttUsers;
    }

    /**
     * MQTT-reached users among one topic page's recipients, with a lookup for those whose Appwrite target
     * landed on another page. Keeps the wake/full split correct without holding the whole topic's user set.
     *
     * @param array<string, array<string, string>> $page  provider id => (identifier => user id)
     * @param array<int> $topicInternalIds
     * @param array<string, Document> $providers  resolved-provider cache, shared with the send loop
     * @return array<string, true>
     */
    private function getMqttUsersFromTopicPage(
        Database $dbForProject,
        array $page,
        array $topicInternalIds,
        array &$providers,
        Document $default
    ): array {
        $reached = [];
        $pending = [];

        foreach ($page as $providerId => $identifiers) {
            $provider = $this->resolveProvider($dbForProject, $providerId, $providers, $default);
            $providerName = $provider->getAttribute('provider');

            if ($providerName === self::APPWRITE_PUSH_PROVIDER) {
                foreach ($identifiers as $userId) {
                    if (!empty($userId)) {
                        $reached[$userId] = true;
                    }
                }
            } elseif ($provider->getAttribute('type') === MESSAGE_TYPE_PUSH
                && \in_array($providerName, self::APPWRITE_PUSH_WAKEUP_SIGNAL_PROVIDERS, true)) {
                foreach ($identifiers as $userId) {
                    if (!empty($userId)) {
                        $pending[$userId] = true;
                    }
                }
            }
        }

        $pending = \array_diff_key($pending, $reached);

        if ($pending === []) {
            return $reached;
        }

        $cursor = null;

        do {
            $queries = [
                Query::equal('topicInternalId', $topicInternalIds),
                Query::equal('userId', \array_map(strval(...), \array_keys($pending))),
                Query::equal('providerType', [MESSAGE_TYPE_PUSH]),
                Query::select(['$sequence', 'targetInternalId']),
                Query::orderAsc('$sequence'),
                Query::limit(MESSAGE_RECIPIENTS_PAGE_SIZE),
            ];

            if ($cursor !== null) {
                $queries[] = Query::cursorAfter($cursor);
            }

            $subscribers = $dbForProject->skipValidation(
                fn () => $dbForProject->getAuthorization()->skip(
                    fn () => $dbForProject->find('subscribers', $queries)
                )
            );

            $count = \count($subscribers);

            if ($count === 0) {
                break;
            }

            $cursor = $subscribers[$count - 1];

            $targetInternalIds = \array_map(
                fn (Document $subscriber) => $subscriber->getAttribute('targetInternalId'),
                $subscribers
            );

            $targets = $dbForProject->skipValidation(
                fn () => $dbForProject->getAuthorization()->skip(
                    fn () => $dbForProject->find('targets', [
                        Query::equal('$sequence', $targetInternalIds),
                        Query::select(['providerId', 'userId', 'expired']),
                        Query::limit(\count($targetInternalIds)),
                    ])
                )
            );

            foreach ($targets as $target) {
                if ($target->getAttribute('expired')) {
                    continue;
                }

                $provider = $this->resolveProvider($dbForProject, $target->getAttribute('providerId') ?? '', $providers, $default);
                if ($provider->getAttribute('provider') === self::APPWRITE_PUSH_PROVIDER) {
                    $reached[$target->getAttribute('userId')] = true;
                }
            }
        } while ($count === MESSAGE_RECIPIENTS_PAGE_SIZE);

        return $reached;
    }

    /**
     * Build silent-wake tasks for the wake-channel devices of users reached over MQTT.
     *
     * @param array<string, true> $mqttUsers  set of user ids reached over MQTT
     * @param array<string, Document> $providers  resolved-provider cache, shared with the send loop
     * @return array<callable>
     */
    private function buildWakeTasks(
        array $mqttUsers,
        array &$providers,
        Document $default,
        Database $dbForProject,
        Document $project,
        Document $message,
        UsagePublisher $publisherForUsage,
        Semaphore $semaphore
    ): array {
        if (\count($mqttUsers) === 0) {
            return [];
        }

        // Each target's provider is resolved below; a target with no provider uses the project default.
        /** @var array<string, array<string, true>> $tokens  provider id => (identifier => true) */
        $tokens = [];
        $cursor = null;

        do {
            $queries = [
                Query::equal('userId', \array_map(strval(...), \array_keys($mqttUsers))),
                Query::equal('providerType', [MESSAGE_TYPE_PUSH]),
                Query::select(['$sequence', 'providerId', 'identifier', 'expired']),
                Query::orderAsc('$sequence'),
                Query::limit(MESSAGE_RECIPIENTS_PAGE_SIZE),
            ];

            if ($cursor !== null) {
                $queries[] = Query::cursorAfter($cursor);
            }

            $targets = $dbForProject->find('targets', $queries);
            $count = \count($targets);

            if ($count === 0) {
                break;
            }

            $cursor = $targets[$count - 1];

            foreach ($targets as $target) {
                if ($target->getAttribute('expired')) {
                    continue;
                }

                $provider = $this->resolveProvider($dbForProject, $target->getAttribute('providerId') ?? '', $providers, $default);

                // Only the providers set up as wake-up channels send a wake-up signal.
                if (!\in_array($provider->getAttribute('provider'), self::APPWRITE_PUSH_WAKEUP_SIGNAL_PROVIDERS, true)) {
                    continue;
                }

                $tokens[$provider->getId()][$target->getAttribute('identifier')] = true;
            }
        } while ($count === MESSAGE_RECIPIENTS_PAGE_SIZE);

        $tasks = [];
        foreach ($tokens as $providerId => $identifiers) {
            $provider = $providers[$providerId];
            $adapter = $this->getPushAdapter($provider, $dbForProject, $project, $message);

            if ($adapter === null) {
                continue;
            }

            foreach (\array_chunk(\array_keys($identifiers), $adapter->getMaxMessagesPerRequest()) as $batch) {
                $tasks[] = fn (): array => $semaphore->withLock(
                    fn (): array => $this->sendBatch(
                        $batch,
                        $message,
                        $provider,
                        MESSAGE_TYPE_PUSH,
                        $adapter,
                        $dbForProject,
                        $project,
                        $publisherForUsage,
                        [],
                        true
                    )
                );
            }
        }

        return $tasks;
    }

    /**
     * Send a single adapter-sized batch and report delivery counts plus a bounded error list.
     *
     * Wraps the provider call in a backoff/retry loop that reacts to provider rate limiting and transient
     * failures (see {@see retrySend()}). Accounting stays exact: only still-failing recipients are ever
     * retried, so `delivered` is summed across attempts without double-counting, and `recipients` always
     * reports the original batch size so the caller's `failed = recipients - delivered` holds.
     *
     * A wake send is billed like any other, but reports `wake: true` so the caller keeps it out of the
     * message's delivery status — its success or failure must not affect the MQTT-delivered message.
     *
     * `expired` counts recipients whose token the provider reported dead. The caller keeps them out of the
     * message's failures, as it does targets already flagged expired before the send.
     *
     * @param array<string> $batch
     * @param array<Attachment> $attachments
     * @return array{delivered: int, expired: int, recipients: int, errors: array<string>, wake: bool, provider: Document}
     */
    private function sendBatch(
        array $batch,
        Document $message,
        Document $provider,
        string $providerType,
        EmailAdapter|SMSAdapter|PushAdapter $adapter,
        Database $dbForProject,
        Document $project,
        UsagePublisher $publisherForUsage,
        array $attachments,
        bool $wake = false
    ): array {
        $recipients = \count($batch);

        [
            'delivered' => $delivered,
            'expired' => $expired,
            'errors' => $errors,
        ] = $this->retrySend($batch, $message, $provider, $providerType, $adapter, $dbForProject, $attachments, $wake);

        $failed = $recipients - $delivered;

        $usage = new UsageContext();
        $usage
            ->setResource(METRIC_MESSAGES_RESOURCE_TYPE)
            ->setResourceId($message->getId())
            ->setResourceInternalId((string) $message->getSequence())
            ->addMetric(METRIC_MESSAGES, $recipients)
            ->addMetric(METRIC_MESSAGES_SENT, $delivered)
            ->addMetric(METRIC_MESSAGES_FAILED, $failed)
            ->addMetric(str_replace('{type}', $provider->getAttribute('type'), METRIC_MESSAGES_TYPE), $recipients)
            ->addMetric(str_replace('{type}', $provider->getAttribute('type'), METRIC_MESSAGES_TYPE_SENT), $delivered)
            ->addMetric(str_replace('{type}', $provider->getAttribute('type'), METRIC_MESSAGES_TYPE_FAILED), $failed)
            ->addMetric(str_replace(['{type}', '{provider}'], [$provider->getAttribute('type'), $provider->getAttribute('provider')], METRIC_MESSAGES_TYPE_PROVIDER), $recipients)
            ->addMetric(str_replace(['{type}', '{provider}'], [$provider->getAttribute('type'), $provider->getAttribute('provider')], METRIC_MESSAGES_TYPE_PROVIDER_SENT), $delivered)
            ->addMetric(str_replace(['{type}', '{provider}'], [$provider->getAttribute('type'), $provider->getAttribute('provider')], METRIC_MESSAGES_TYPE_PROVIDER_FAILED), $failed);

        $publisherForUsage->enqueue(new Usage(
            project: $project,
            metrics: $usage->getMetrics(),
        ));

        return [
            'delivered' => $delivered,
            'expired' => $expired,
            'recipients' => $recipients,
            'errors' => $errors,
            'wake' => $wake,
            'provider' => $provider,
        ];
    }

    /**
     * Drive a batch through provider sends with exponential backoff, reacting to throttling and transient
     * errors by retrying only the recipients that are still failing.
     *
     * Partitioning per attempt: the provider's per-recipient results are split into delivered (summed into
     * the running total, never retried) and failures. A failure whose error matches {@see isRetryableError()}
     * stays pending for the next attempt; any other failure becomes a terminal error immediately. When
     * `send()` throws, the throw is retryable only if its message matches; otherwise every still-pending
     * recipient is recorded as terminal. The next attempt rebuilds the provider message with only the pending
     * recipients in `to`, so an already-delivered recipient is never re-sent. After {@see MESSAGE_SEND_MAX_RETRIES}
     * attempts, any recipients still pending are flushed to terminal errors. A recipient whose token the provider
     * reports expired is neither retried nor recorded as an error: its target is flagged and it is counted apart.
     *
     * Note: provider `Retry-After` hints are not honored — the agnostic adapter {@see \Utopia\Messaging\Response}
     * exposes only generic per-recipient strings, never a structured retry delay, so we keep the library
     * adapter-agnostic and rely on exponential backoff alone.
     *
     * @param array<string> $batch
     * @param array<Attachment> $attachments
     * @return array{delivered: int, expired: int, errors: array<string>}
     */
    private function retrySend(
        array $batch,
        Document $message,
        Document $provider,
        string $providerType,
        EmailAdapter|SMSAdapter|PushAdapter $adapter,
        Database $dbForProject,
        array $attachments,
        bool $wake = false
    ): array {
        $delivered = 0;
        $expired = 0;
        $errors = [];

        // Recipients still awaiting a successful (or terminal) outcome; shrinks to only the failing ones each attempt.
        $pending = $batch;

        for ($attempt = 1; $attempt <= MESSAGE_SEND_MAX_RETRIES; $attempt++) {
            $hasRetriesLeft = $attempt < MESSAGE_SEND_MAX_RETRIES;

            $retry = [];

            // Rebuild the provider message scoped to only the still-pending recipients so a partially-delivered
            // batch never re-sends to recipients that already succeeded on an earlier attempt. A recipient no
            // provider can deliver to is recorded as terminal and dropped, so it never costs the rest their send.
            $data = null;
            while ($pending !== []) {
                try {
                    $data = $this->buildMessage($pending, $message, $provider, $providerType, $dbForProject, $attachments, $wake);
                    break;
                } catch (InvalidArgumentException $e) {
                    $recipient = $e->getValue();

                    if ($recipient === null || !\in_array($recipient, $pending, true)) {
                        $this->recordError($errors, 'Failed sending to targets with error: ' . $e->getMessage());
                        $pending = [];
                        break;
                    }

                    $this->recordError($errors, "Failed sending to target {$recipient} with error: {$e->getMessage()}");
                    $pending = \array_values(\array_diff($pending, [$recipient]));
                }
            }

            if ($data === null) {
                break;
            }

            // The try/catch wraps ONLY the provider send. A whole-batch throw is retryable when transient,
            // otherwise it records one representative terminal error. The previous behaviour of resetting
            // $delivered to 0 on a throw is gone — the retry refactor sums delivered across attempts, and the
            // expired-device-token cleanup below is isolated in its own try so a DB hiccup there can never be
            // misattributed as a send failure.
            try {
                $response = $adapter->send($data);
            } catch (\Throwable $e) {
                if ($hasRetriesLeft && !$e instanceof InvalidArgumentException && $this->isRetryableError($e->getMessage())) {
                    $retry = $pending;
                } else {
                    $this->recordError($errors, 'Failed sending to targets with error: ' . $e->getMessage());
                }

                $response = null;
            }

            if ($response !== null) {
                $delivered += (int) $response['deliveredTo'];

                foreach ($response['results'] as $result) {
                    if ($result['status'] !== 'failure') {
                        continue;
                    }

                    $error = $result['error'] ?? null;
                    $recipient = $result['recipient'];

                    // A dead token is an uninstalled or reinstalled app, not a failed send: flag its target so later
                    // sends skip it and the maintenance sweep deletes it, and keep it out of the errors. The flag is
                    // best-effort, isolated so a transient DB error never affects delivery accounting.
                    if ($error === 'Expired device token') {
                        $expired++;

                        try {
                            $target = $dbForProject->findOne('targets', [
                                Query::equal('identifier', [$recipient])
                            ]);

                            if (!$target->isEmpty()) {
                                $dbForProject->updateDocument('targets', $target->getId(), new Document(['expired' => true]));
                                // The user's targets are read through the cached user document.
                                $dbForProject->purgeCachedDocument('users', $target->getAttribute('userId'));
                            }
                        } catch (\Throwable) {
                            // Best-effort; must not affect accounting.
                        }

                        continue;
                    }

                    if ($hasRetriesLeft && $this->isRetryableError($error)) {
                        $retry[] = $recipient;
                        continue;
                    }

                    $this->recordError($errors, "Failed sending to target {$recipient} with error: {$error}");
                }
            }

            $pending = $retry;

            if (empty($pending)) {
                break;
            }

            // Exponential backoff with jitter; non-blocking under Swoole so sibling sends keep progressing.
            // Skip a non-positive delay: Swoole\Coroutine::sleep() rejects 0/negative values (which tests
            // produce by overriding the base delay to 0 for speed), and it would otherwise emit a warning.
            $delay = $this->retryDelay() * (2 ** ($attempt - 1));
            $delay += $delay * (\random_int(0, 100) / 1000);
            if ($delay > 0) {
                \Swoole\Coroutine::sleep($delay);
            }
        }

        return [
            'delivered' => $delivered,
            'expired' => $expired,
            'errors' => $errors,
        ];
    }

    /**
     * Append a delivery error while keeping the retained list bounded by {@see MESSAGE_DELIVERY_ERRORS_LIMIT}.
     *
     * @param array<string> $errors
     */
    private function recordError(array &$errors, string $error): void
    {
        if (\count($errors) >= MESSAGE_DELIVERY_ERRORS_LIMIT) {
            return;
        }

        $errors[] = $error;
    }

    /**
     * Conservatively classify a provider error string as retryable. The agnostic adapter
     * {@see \Utopia\Messaging\Response} returns only free-form error strings, so string matching is the only
     * provider-agnostic signal available. The pattern list is intentionally narrow — throttling, rate limits,
     * quota, service-unavailable and timeout phrasing — so permanent failures (e.g. invalid recipients) are
     * never retried.
     */
    private function isRetryableError(?string $error): bool
    {
        if ($error === null || $error === '') {
            return false;
        }

        $patterns = [
            'throttl',
            'rate exceeded',
            'rate limit',
            'too many requests',
            '429',
            'quota',
            'service unavailable',
            '503',
            'timed out',
            'timeout',
            'temporarily',
        ];

        $needle = \strtolower($error);

        foreach ($patterns as $pattern) {
            if (\str_contains($needle, $pattern)) {
                return true;
            }
        }

        return false;
    }

    /**
     * Base seconds for exponential backoff between send retries. Isolated so tests can override it to keep the
     * suite instant without touching the production constant.
     */
    protected function retryDelay(): float
    {
        return MESSAGE_SEND_RETRY_DELAY;
    }

    /**
     * Build the provider-specific message for a set of recipients.
     *
     * @param array<string> $to
     * @param array<Attachment> $attachments
     */
    private function buildMessage(
        array $to,
        Document $message,
        Document $provider,
        string $providerType,
        Database $dbForProject,
        array $attachments,
        bool $wake = false
    ): Email|SMS|Push {
        $messageData = clone $message;
        $messageData->setAttribute('to', $to);

        $data = match ($providerType) {
            MESSAGE_TYPE_SMS => $this->buildSmsMessage($messageData, $provider),
            MESSAGE_TYPE_PUSH => $this->buildPushMessage($messageData, $wake, $provider->getAttribute('provider') === 'fcm'),
            MESSAGE_TYPE_EMAIL => $this->buildEmailMessage($dbForProject, $messageData, $provider, $attachments),
            default => throw new \Exception('Provider with the requested ID is of the incorrect type')
        };

        $data->setOrigin(MESSAGE_SEND_TYPE_EXTERNAL);

        return $data;
    }

    private function sendInternalSMSMessage(Document $message, Document $project, array $recipients, ?SMSAdapter $adapterForSMS): void
    {
        if ($adapterForSMS === null) {
            throw new \Exception('SMS adapter is not set.');
        }

        if ($project->isEmpty()) {
            throw new \Exception('Project not set in payload');
        }

        $denyList = System::getEnv('_APP_SMS_PROJECTS_DENY_LIST', '');
        $denyList = explode(',', $denyList);
        if (\in_array($project->getId(), $denyList)) {
            Span::add('message.skipped', 'project_denied');
            return;
        }

        $from = System::getEnv('_APP_SMS_FROM', '');
        Span::add('message.from', $from);

        Span::add('message.country_code', CallingCode::fromPhoneNumber($recipients[0] ?? '') ?? 'unknown');

        $sms = new SMS(
            $recipients,
            $message->getAttribute('data')['content'],
            $from
        );
        $sms->setOrigin(MESSAGE_SEND_TYPE_INTERNAL);

        // Attach the project ID so the SMS provider's delivery logs and
        // webhooks can be attributed back to the originating project.
        $sms->setMetadata([MetadataParameter::UUID->value => $project->getId()]);

        $adapterForSMS->send($sms);
    }


    protected function getPushAdapter(Document $provider, Database $dbForProject, Document $project, Document $message): ?PushAdapter
    {
        $credentials = $provider->getAttribute('credentials');
        $options = $provider->getAttribute('options');

        $adapter = match ($provider->getAttribute('provider')) {
            // Test-only: posts to the e2e request catcher and reports `expired-` tokens as dead, like FCM and APNs.
            'mock' => (new Mock())->setEndpoint('http://request-catcher-webhook:5000/mock-push'),
            'apns' => new APNS(
                $credentials['authKey'] ?? '',
                $credentials['authKeyId'] ?? '',
                $credentials['teamId'] ?? '',
                // Earlier provider updates stored a changed bundle ID under `bundle`, leaving `bundleId` on the old one.
                $credentials['bundle'] ?? $credentials['bundleId'] ?? '',
                $options['sandbox'] ?? false
            ),
            'fcm' => new FCM(\json_encode($credentials['serviceAccountJSON'])),
            'appwrite' => new AppwritePush(
                new Mqtt($this->telemetry, new PubSubPool($this->pools->get('pubsub'))),
                $dbForProject,
                $project->getId(),
                $message->getId(),
                $message->getSequence(),
                $options['qos'] ?? Packet::QOS_1,
            ),
            default => null
        };

        if ($adapter !== null) {
            $adapter->setTelemetry($this->telemetry);
        }

        return $adapter;
    }

    /**
     * Materialise a message's attachments as files the adapters can read.
     *
     * Uploads are compressed and then encrypted, so a stored file is not what the recipient should get; both
     * are undone here in reverse, as the storage read endpoints do. The plaintext is written under
     * $directory and never back to the file's own path, which on a local install is the stored original.
     *
     * Bytes travel as a path rather than as Attachment content because Sendgrid and Mailgun read only
     * getPath(), and content would otherwise stay resident for the whole fan-out.
     *
     * @return array<Attachment>
     */
    private function prepareAttachments(
        Database $dbForProject,
        Document $message,
        Device $deviceForFiles,
        Document $project,
        Keys $projectKeys,
        string $directory
    ): array {
        $prepared = [];
        $mimes = Config::getParam('storage-mimes');

        foreach ($message->getAttribute('data', [])['attachments'] ?? [] as $attachment) {
            $bucket = $dbForProject->getDocument('buckets', $attachment['bucketId']);
            if ($bucket->isEmpty()) {
                throw new \Exception('Storage bucket with the requested ID could not be found');
            }

            $file = $dbForProject->getDocument('bucket_' . $bucket->getSequence(), $attachment['fileId']);
            if ($file->isEmpty()) {
                throw new \Exception('Storage file with the requested ID could not be found');
            }

            $path = $file->getAttribute('path', '');
            if (!$deviceForFiles->exists($path)) {
                throw new \Exception('File not found in ' . $path);
            }

            $contentType = \in_array($file->getAttribute('mimeType'), $mimes)
                ? $file->getAttribute('mimeType')
                : 'text/plain';

            $cipher = $file->getAttribute('openSSLCipher', '');
            $algorithm = $file->getAttribute('algorithm', Compression::NONE);
            $target = $directory . '/' . $bucket->getId() . '/' . $file->getId();

            if (empty($cipher) && !\in_array($algorithm, [Compression::GZIP, Compression::ZSTD], true)) {
                if ($deviceForFiles->getType() !== DeviceType::Local) {
                    $deviceForFiles->copy($path, $target, $this->getLocalDevice($project));
                    $path = $target;
                }

                $prepared[] = new Attachment($file->getAttribute('name'), $path, $contentType);
                continue;
            }

            $encryption = new Encryption($file, $bucket, $project, $projectKeys);
            if ($encryption->isSegmented()) {
                $encryption->copy($deviceForFiles, $this->getLocalDevice($project), $target, $contentType);
                $prepared[] = new Attachment($file->getAttribute('name'), $target, $contentType);
                continue;
            }

            $source = (string) $deviceForFiles->read($path);

            if (!empty($cipher)) {
                // A rotated or missing key throws, failing the send rather than reaching a recipient.
                $source = $encryption->decrypt($source);
            }

            $decompressed = match ($algorithm) {
                Compression::ZSTD => (new Zstd())->decompress($source),
                Compression::GZIP => (new GZIP())->decompress($source),
                default => $source,
            };

            // A decompressor reports failure as an empty string. Files stored above the read buffer before 1.5.0
            // recorded an algorithm they were never compressed with, so their bytes are already what the
            // recipient wants; the storage read endpoints fall back to them rather than failing the read.
            $source = $decompressed === '' && (int) $file->getAttribute('sizeOriginal') > 0
                ? $source
                : $decompressed;

            if (!$this->getLocalDevice($project)->write($target, new Stream($source), $contentType)) {
                throw new \Exception('Failed to prepare attachment ' . $file->getId());
            }

            $prepared[] = new Attachment($file->getAttribute('name'), $target, $contentType);
        }

        return $prepared;
    }

    /**
     * @param array<Attachment> $attachments
     */
    private function buildEmailMessage(
        Database $dbForProject,
        Document $message,
        Document $provider,
        array $attachments,
    ): Email {
        $fromName = $provider['options']['fromName'] ?? null;
        $fromEmail = $provider['options']['fromEmail'] ?? null;
        $data = $message['data'] ?? [];
        $replyToEmail = !empty($data['replyToEmail']) ? $data['replyToEmail'] : ($provider['options']['replyToEmail'] ?? null);
        $replyToName = !empty($data['replyToName']) ? $data['replyToName'] : ($provider['options']['replyToName'] ?? null);
        $ccTargets = $data['cc'] ?? [];
        $bccTargets = $data['bcc'] ?? [];
        $cc = [];
        $bcc = [];

        if (!empty($ccTargets)) {
            $ccTargets = $dbForProject->find('targets', [
                Query::equal('$id', $ccTargets),
                Query::limit(\count($ccTargets)),
            ]);
            foreach ($ccTargets as $ccTarget) {
                $cc[] = ['email' => $ccTarget['identifier']];
            }
        }

        if (!empty($bccTargets)) {
            $bccTargets = $dbForProject->find('targets', [
                Query::equal('$id', $bccTargets),
                Query::limit(\count($bccTargets)),
            ]);
            foreach ($bccTargets as $bccTarget) {
                $bcc[] = ['email' => $bccTarget['identifier']];
            }
        }

        $to = $message['to'];
        $subject = $data['subject'];
        $content = $data['content'];
        $html = $data['html'] ?? false;

        // An SMTP batch is one message, so a visible To header is readable by every other address on
        // it. Only a lone recipient with nobody else on the envelope keeps theirs; the rest move to
        // BCC, which leaves the message with no To header at all.
        if ($provider->getAttribute('provider') === 'smtp' && (\count($to) > 1 || !empty($cc) || !empty($bcc))) {
            foreach ($to as $recipient) {
                $bcc[] = ['email' => $recipient];
            }

            $to = [];
        }

        return new Email(
            $to,
            $subject,
            $content,
            $fromName,
            $fromEmail,
            $replyToName,
            $replyToEmail,
            $cc,
            $bcc,
            $attachments,
            $html
        );
    }

    private function buildSmsMessage(Document $message, Document $provider): SMS
    {
        $to = $message['to'];
        $content = $message['data']['content'];
        $from = $provider['options']['from'];

        return new SMS(
            $to,
            $content,
            $from
        );
    }

    private function buildPushMessage(Document $message, bool $wake = false, bool $fcm = false): Push
    {
        $to = $message['to'];

        // The wake is a placeholder push: a generic title and mutable-content, so iOS runs the app's
        // notification service extension, which pulls the real message over MQTT and swaps it in. No
        // content or message id goes through Apple; a swiped-away app shows this where a silent push
        // would have been dropped.
        if ($wake) {
            return new Push(
                to: $to,
                title: self::APPWRITE_PUSH_WAKEUP_SIGNAL_TITLE,
                priority: Priority::HIGH,
                mutableContent: true,
            );
        }

        $title = $message['data']['title'] ?? null;
        $body = $message['data']['body'] ?? null;
        $data = $message['data']['data'] ?? null;
        $action = $message['data']['action'] ?? null;
        $image = $message['data']['image']['url'] ?? null;
        $sound = $message['data']['sound'] ?? null;
        $icon = $message['data']['icon'] ?? null;
        $color = $message['data']['color'] ?? null;
        $tag = $message['data']['tag'] ?? null;
        $badge = $message['data']['badge'] ?? null;
        $contentAvailable = $message['data']['contentAvailable'] ?? null;
        $critical = $message['data']['critical'] ?? null;
        $priority = $message['data']['priority'] ?? null;
        $channelId = $message['data']['channelId'] ?? null;
        $mutableContent = $message['data']['mutableContent'] ?? null;

        if ($title === '') {
            $title = null;
        }
        if ($body === '') {
            $body = null;
        }
        if ($priority !== null) {
            $priority = $priority === 'high'
                ? Priority::HIGH
                : Priority::NORMAL;
        }

        // A data message runs the Android app's own handler, which draws the notification itself.
        // Any notification field would make FCM draw it instead, so they all move into data.
        if ($fcm && ($message['data']['dataOnly'] ?? false)) {
            return new Push(
                to: $to,
                data: $this->buildFcmData($data ?? [], [
                    'title' => $title,
                    'body' => $body,
                    'message' => $body,
                    'channelId' => $channelId,
                    'tag' => $tag,
                    'icon' => $icon,
                    'color' => $color,
                    'sound' => $sound,
                    'action' => $action,
                    'image' => $image,
                ]),
                badge: $badge,
                contentAvailable: $contentAvailable,
                critical: $critical,
                priority: $priority,
                mutableContent: $mutableContent,
            );
        }

        return new Push(
            $to,
            $title,
            $body,
            $data,
            $action,
            $sound,
            $image,
            $icon,
            $color,
            $tag,
            $badge,
            $contentAvailable,
            $critical,
            $priority,
            $channelId,
            mutableContent: $mutableContent,
        );
    }

    /**
     * Merge the notification fields into the sender's data. Fields win on a clash; FCM accepts only string values.
     *
     * @param array<string, mixed> $data
     * @param array<string, mixed> $fields
     * @return array<string, string>
     */
    private function buildFcmData(array $data, array $fields): array
    {
        $fields = \array_filter($fields, fn ($value) => $value !== null && $value !== '');

        return \array_map(
            fn ($value) => \is_string($value) ? $value : (string) \json_encode($value),
            $fields + $data,
        );
    }

    private function getLocalDevice($project): Local
    {
        // Not cached: the path is project-scoped and the worker handles
        // messages from many projects (and coroutines run them concurrently).
        return new Local(APP_STORAGE_UPLOADS . '/app-' . $project->getId());
    }

}
