<?php

namespace Appwrite\Notification;

use Appwrite\Event\Message\Notification as NotificationMessage;
use Appwrite\Event\Publisher\Notification as NotificationPublisher;
use Appwrite\Event\Realtime;
use Appwrite\Utopia\Response\Model\Notification as NotificationModel;
use Utopia\Database\Document;

/**
 * Keeps a console user's open Console and devices in step with their notifications. Each
 * notification created or changed reaches their account's realtime channels as
 * `users.[userId].notifications.[notificationId].create` or `.update`, with the notification as
 * its payload. The alerts they read go to their devices as one silent push, so the app clears
 * those alerts from the tray even while it is closed. A team's notifications have no single
 * owner and send nothing.
 */
readonly class Events
{
    /** The `type` of the silent push that names the alerts a user read, in `alertIds`. */
    public const string READ = 'read';

    private const string CREATE = 'create';
    private const string UPDATE = 'update';

    public function __construct(
        private Realtime $queueForRealtime,
        // Without one, read alerts stay in the devices' trays until the app opens.
        private ?NotificationPublisher $publisherForNotifications = null,
        private NotificationModel $model = new NotificationModel(),
    ) {
    }

    public function created(Document $notification): void
    {
        $this->trigger($notification, self::CREATE);
    }

    /**
     * @param array<Document> $notifications
     */
    public function updated(array $notifications): void
    {
        foreach ($notifications as $notification) {
            $this->trigger($notification, self::UPDATE);
        }
    }

    /**
     * Pushes each owner of a read alert notification among `$notifications` once, to every device,
     * with only data: no title, body, sound or tag, so it shows nothing and wakes the app.
     *
     * @param array<Document> $notifications
     */
    public function read(array $notifications): void
    {
        if ($this->publisherForNotifications === null) {
            return;
        }

        $alertIds = [];
        foreach ($notifications as $notification) {
            $alertId = (string) $notification->getAttribute('subjectId', '');
            if (
                !self::owned($notification)
                || $notification->getAttribute('read') !== true
                || $notification->getAttribute('subjectType') !== RESOURCE_TYPE_ALERTS
                || $alertId === ''
            ) {
                continue;
            }
            $alertIds[(string) $notification->getAttribute('resourceId')][$alertId] = true;
        }

        foreach ($alertIds as $userId => $ids) {
            $this->publisherForNotifications->enqueue(new NotificationMessage(
                recipients: [['address' => (string) $userId, 'channel' => NOTIFICATION_TYPE_PUSH]],
                push: ['data' => [
                    'type' => self::READ,
                    'alertIds' => \implode(',', \array_map(\strval(...), \array_keys($ids))),
                ]],
            ));
        }
    }

    private function trigger(Document $notification, string $action): void
    {
        if (!self::owned($notification)) {
            return;
        }

        (clone $this->queueForRealtime)
            ->reset()
            ->setProject(new Document(['$id' => 'console']))
            ->setEvent('users.[userId].notifications.[notificationId].' . $action)
            ->setParam('userId', (string) $notification->getAttribute('resourceId'))
            ->setParam('notificationId', $notification->getId())
            ->setPayload($this->model->payload($notification))
            ->trigger();
    }

    private static function owned(Document $notification): bool
    {
        return $notification->getAttribute('channel') === NOTIFICATION_TYPE_CONSOLE
            && $notification->getAttribute('resourceType') === RESOURCE_TYPE_USERS
            && (string) $notification->getAttribute('resourceId', '') !== '';
    }
}
