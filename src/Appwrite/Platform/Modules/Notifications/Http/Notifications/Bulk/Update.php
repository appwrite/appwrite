<?php

namespace Appwrite\Platform\Modules\Notifications\Http\Notifications\Bulk;

use Appwrite\Event\Publisher\Notification as NotificationPublisher;
use Appwrite\Event\Realtime;
use Appwrite\Extend\Exception;
use Appwrite\Notification\Events;
use Appwrite\SDK\AuthType;
use Appwrite\SDK\Method;
use Appwrite\SDK\Response as SDKResponse;
use Appwrite\Utopia\Database\Validator\Queries\Notifications as NotificationQueries;
use Appwrite\Utopia\Response;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Exception\Query as QueryException;
use Utopia\Database\Query;
use Utopia\Platform\Action;
use Utopia\Platform\Scope\HTTP;
use Utopia\Validator\Boolean;

class Update extends Action
{
    use HTTP;

    /** Notifications changed per request. A caller with more asks again until fewer come back. */
    public const int LIMIT = 100;

    public static function getName(): string
    {
        return 'updateMany';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_PATCH)
            ->setHttpPath('/v1/notifications')
            ->desc('Update notifications')
            ->groups(['api', 'notifications'])
            ->label('scope', 'account')
            ->label('sdk', new Method(
                namespace: 'notifications',
                group: null,
                name: 'updateMany',
                description: <<<EOT
                Mark the signed-in user's notifications that match the queries as read or unread, such as every notification about one alert, filtered by `subjectType` and `subjectId`, or every unread one. Without queries, every notification of the user changes. At most 100 notifications change per request, and the response lists them, so repeat the request while it returns 100.
                EOT,
                auth: [AuthType::ADMIN],
                responses: [
                    new SDKResponse(
                        code: Response::STATUS_CODE_OK,
                        model: Response::MODEL_NOTIFICATION_LIST,
                    )
                ]
            ))
            ->param('read', null, new Boolean(), 'Notification read status.')
            ->param('queries', [], new NotificationQueries(), 'Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of ' . APP_LIMIT_ARRAY_PARAMS_SIZE . ' queries are allowed, each ' . APP_LIMIT_ARRAY_ELEMENT_SIZE . ' characters long. You may filter on the following attributes: ' . implode(', ', NotificationQueries::ALLOWED_ATTRIBUTES), true)
            ->inject('response')
            ->inject('dbForPlatform')
            ->inject('project')
            ->inject('user')
            ->inject('queueForRealtime')
            ->inject('publisherForNotifications')
            ->callback($this->action(...));
    }

    /**
     * @param array<string> $queries
     */
    public function action(
        bool $read,
        array $queries,
        Response $response,
        Database $dbForPlatform,
        Document $project,
        Document $user,
        Realtime $queueForRealtime,
        NotificationPublisher $publisherForNotifications,
    ): void {
        if ($project->getId() !== 'console' || $user->isEmpty()) {
            throw new Exception(Exception::USER_UNAUTHORIZED);
        }

        try {
            $queries = Query::parseQueries($queries);
        } catch (QueryException $e) {
            throw new Exception(Exception::GENERAL_QUERY_INVALID, $e->getMessage());
        }

        // Only the user's own inbox, and only the notifications that change.
        $filters = Query::groupByType($queries)->filters;
        $filters[] = Query::equal('channel', [NOTIFICATION_TYPE_CONSOLE]);
        $filters[] = Query::equal('resourceType', [RESOURCE_TYPE_USERS]);
        $filters[] = Query::equal('resourceId', [$user->getId()]);
        $filters[] = Query::equal('read', [!$read]);

        $found = $dbForPlatform->find('notifications', [...$filters, Query::limit(self::LIMIT)]);

        // One at a time, so each keeps its own last change and its place in the inbox, as reading one does.
        $updated = [];
        foreach ($found as $notification) {
            $updated[] = $dbForPlatform->withPreserveDates(true, fn () => $dbForPlatform->updateDocument('notifications', $notification->getId(), new Document([
                'read' => $read,
                '$updatedAt' => $notification->getUpdatedAt(),
            ])));
        }

        $events = new Events($queueForRealtime, $publisherForNotifications);
        $events->updated($updated);
        $events->read($updated);

        $response->dynamic(new Document([
            'notifications' => $updated,
            'total' => \count($updated),
        ]), Response::MODEL_NOTIFICATION_LIST);
    }
}
