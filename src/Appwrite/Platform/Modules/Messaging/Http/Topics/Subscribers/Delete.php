<?php

namespace Appwrite\Platform\Modules\Messaging\Http\Topics\Subscribers;

use Appwrite\Event\Event;
use Appwrite\Extend\Exception;
use Appwrite\Messaging\Adapter\Mqtt;
use Appwrite\SDK\AuthType;
use Appwrite\SDK\ContentType;
use Appwrite\SDK\Method;
use Appwrite\SDK\Response as SDKResponse;
use Appwrite\Utopia\Response;
use Utopia\Console\Console;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Exception\Limit as LimitException;
use Utopia\Database\Exception\NotFound as NotFoundException;
use Utopia\Database\Query;
use Utopia\Database\Validator\Authorization;
use Utopia\Database\Validator\UID;
use Utopia\Platform\Action;
use Utopia\Platform\Scope\HTTP;

class Delete extends Action
{
    use HTTP;

    public static function getName()
    {
        return 'deleteSubscriber';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_DELETE)
            ->setHttpPath('/v1/messaging/topics/:topicId/subscribers/:subscriberId')
            ->desc('Delete subscriber')
            ->groups(['api', 'messaging'])
            ->label('audits.event', 'subscriber.delete')
            ->label('audits.resource', 'subscriber/{request.subscriberId}')
            ->label('event', 'topics.[topicId].subscribers.[subscriberId].delete')
            ->label('scope', 'subscribers.write')
            ->label('resourceType', RESOURCE_TYPE_SUBSCRIBERS)
            ->label('sdk', new Method(
                namespace: 'messaging',
                group: 'subscribers',
                name: 'deleteSubscriber',
                description: '/docs/references/messaging/delete-subscriber.md',
                auth: [AuthType::JWT, AuthType::SESSION, AuthType::ADMIN, AuthType::KEY],
                responses: [
                    new SDKResponse(
                        code: Response::STATUS_CODE_NOCONTENT,
                        model: Response::MODEL_NONE,
                    )
                ],
                contentType: ContentType::NONE
            ))
            ->param('topicId', '', fn (Database $dbForProject) => new UID($dbForProject->getMaxUidLength()), 'Topic ID. The topic ID subscribed to.', false, ['dbForProject'])
            ->param('subscriberId', '', fn (Database $dbForProject) => new UID($dbForProject->getMaxUidLength()), 'Subscriber ID.', false, ['dbForProject'])
            ->inject('queueForEvents')
            ->inject('dbForProject')
            ->inject('authorization')
            ->inject('response')
            ->inject('project')
            ->inject('mqtt')
            ->callback($this->action(...));
    }

    public function action(string $topicId, string $subscriberId, Event $queueForEvents, Database $dbForProject, Authorization $authorization, Response $response, Document $project, Mqtt $mqtt)
    {
        $topic = $authorization->skip(fn () => $dbForProject->getDocument('topics', $topicId));

        if ($topic->isEmpty()) {
            throw new Exception(Exception::TOPIC_NOT_FOUND);
        }

        $subscriber = $dbForProject->getDocument('subscribers', $subscriberId);

        if ($subscriber->isEmpty() || (string) $subscriber->getAttribute('topicInternalId') !== (string) $topic->getSequence()) {
            throw new Exception(Exception::SUBSCRIBER_NOT_FOUND);
        }

        // The subscriber's own type: its target may already be deleted
        $totalAttribute = match ($subscriber->getAttribute('providerType')) {
            MESSAGE_TYPE_EMAIL => 'emailTotal',
            MESSAGE_TYPE_SMS => 'smsTotal',
            MESSAGE_TYPE_PUSH => 'pushTotal',
            default => throw new Exception(Exception::TARGET_PROVIDER_INVALID_TYPE),
        };

        $removed = $dbForProject->withTransaction(function () use ($dbForProject, $authorization, $subscriberId, $topicId, $totalAttribute): bool {
            // Only the request that removed the row uncounts it, so concurrent deletes count once
            if (!$dbForProject->deleteDocument('subscribers', $subscriberId)) {
                return false;
            }

            try {
                $authorization->skip(fn () => $dbForProject->skipFilters(
                    fn () => $dbForProject->decreaseDocumentAttribute(
                        'topics',
                        $topicId,
                        $totalAttribute,
                        min: 0
                    ),
                    APP_TOPICS_SUBQUERIES
                ));
            } catch (LimitException|NotFoundException) {
                // Already 0 after drift, or the topic was deleted meanwhile; the unsubscribe must still go through
            }

            return true;
        });

        if (!$removed) {
            throw new Exception(Exception::SUBSCRIBER_NOT_FOUND);
        }

        // Drop the user's live MQTT subscription once they hold no other subscriber row for the topic,
        // matching the subscribe gate (membership is per user, not per target).
        $userId = $subscriber->getAttribute('userId');
        $stillSubscribed = $authorization->skip(fn () => $dbForProject->findOne('subscribers', [
            Query::equal('topicInternalId', [$topic->getSequence()]),
            Query::equal('userId', [$userId]),
        ]));

        if ($stillSubscribed->isEmpty()) {
            try {
                $mqtt->revokeTopic($project->getId(), $userId, $topic->getId());
            } catch (\Throwable $error) {
                Console::error('Failed to unsubscribe MQTT connection: ' . $error->getMessage());
            }
        }

        $queueForEvents
            ->setParam('topicId', $topic->getId())
            ->setParam('subscriberId', $subscriber->getId());

        $response
            ->setStatusCode(Response::STATUS_CODE_NOCONTENT)
            ->noContent();
    }
}
