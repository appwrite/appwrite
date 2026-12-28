<?php

namespace Appwrite\Utopia\Messaging\Adapter;

use Appwrite\Alert\Change;
use Appwrite\Notification\Events;
use Appwrite\Utopia\Messaging\Messages\Console as ConsoleMessage;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Exception\Duplicate as DuplicateException;
use Utopia\Database\Id;
use Utopia\Database\Permission;
use Utopia\Database\Role;
use Utopia\Messaging\Adapter;
use Utopia\Messaging\Message;
use Utopia\Messaging\Response;

class Console extends Adapter
{
    protected const NAME = 'Console';
    protected const TYPE = 'console';
    protected const MESSAGE_TYPE = ConsoleMessage::class;

    /**
     * The order a subject's status moves in; it never goes back.
     */
    private const PROGRESS = [Change::Firing->value, Change::Acknowledged->value, Change::Resolved->value];

    public function __construct(protected Database $database, protected ?Events $events = null)
    {
        parent::__construct();
    }

    public function getName(): string
    {
        return static::NAME;
    }

    public function getType(): string
    {
        return static::TYPE;
    }

    public function getMessageType(): string
    {
        return static::MESSAGE_TYPE;
    }

    public function getMaxMessagesPerRequest(): int
    {
        return 1000;
    }

    public function send(Message $message): array
    {
        if (!$message instanceof ConsoleMessage) {
            throw new \Exception('Invalid message type.');
        }

        return $this->process($message);
    }

    protected function process(ConsoleMessage $message): array
    {
        $response = new Response($this->getType());
        $delivered = 0;

        foreach ($message->getRecipients() as $recipient) {
            $resourceType = $recipient['resourceType'];
            $resourceId = $recipient['resourceId'];
            $key = $resourceType . ':' . $resourceId;

            $messageId = $message->getMessageId();
            $recipientKey = self::buildRecipientKey($recipient);
            $recipientHash = $recipient['recipientHash'] ?? \substr(\md5($recipientKey), 0, 16);
            $subject = $message->getSubjectId() !== '';
            // A recipient keeps one notification per subject, which each later message about it updates.
            $documentId = match (true) {
                $subject => \md5($message->getSubjectType() . ':' . $message->getSubjectId() . ':' . $recipientKey),
                $messageId !== null => $recipient['alertId'] ?? \substr($messageId, 0, 19) . '_' . $recipientHash,
                default => Id::unique(),
            };

            try {
                $document = new Document([
                    '$id' => $documentId,
                    '$permissions' => $this->buildPermissions($resourceType, $resourceId, $message->getProjectId() ?? ''),
                    'messageId' => $messageId,
                    'recipientHash' => $recipientHash,
                    'type' => $message->getType(),
                    'channel' => self::TYPE,
                    'projectId' => $message->getProjectId(),
                    'projectInternalId' => $message->getProjectInternalId(),
                    'teamId' => $message->getTeamId(),
                    'teamInternalId' => $message->getTeamInternalId(),
                    'resourceType' => $resourceType,
                    'resourceId' => $resourceId,
                    'resourceInternalId' => $recipient['resourceInternalId'],
                    'parentResourceType' => $recipient['parentResourceType'],
                    'parentResourceId' => $recipient['parentResourceId'],
                    'parentResourceInternalId' => $recipient['parentResourceInternalId'],
                    'title' => $message->getTitle(),
                    'body' => $message->getBody(),
                    'subjectType' => $message->getSubjectType(),
                    'subjectId' => $message->getSubjectId(),
                    'status' => $message->getStatus(),
                ]);

                $created = $this->database->createDocument('notifications', $document);
                $delivered++;
                $response->addResult($key);
                $this->events?->created($created);
            } catch (DuplicateException) {
                if ($subject) {
                    try {
                        $this->advance($documentId, $message);
                    } catch (\Throwable $error) {
                        $response->addResult($key, $error->getMessage());
                        continue;
                    }
                }

                // Idempotent retry: row already exists for this messageId/recipient.
                // Treat as a successful (already-delivered) result so the worker
                // does not throw and re-queue.
                $delivered++;
                $response->addResult($key);
            } catch (\Throwable $error) {
                $response->addResult($key, $error->getMessage());
            }
        }

        $response->setDeliveredTo($delivered);
        return $response->toArray();
    }

    /**
     * Updates the recipient's notification about the subject to `$message`, and marks it unread, so a
     * resolved alert is noticed again. A redelivered message changes nothing, and neither does one that
     * would move the status back, such as a late firing of an alert that has resolved.
     */
    private function advance(string $documentId, ConsoleMessage $message): void
    {
        $current = $this->database->getDocument('notifications', $documentId);
        if ($current->isEmpty() || $current->getAttribute('messageId') === $message->getMessageId()) {
            return;
        }

        $from = \array_search($current->getAttribute('status'), self::PROGRESS, true);
        $to = \array_search($message->getStatus(), self::PROGRESS, true);
        if ($from !== false && $to !== false && $to < $from) {
            return;
        }

        // The recipient may change the notification, so the platform updates it as itself.
        $updated = $this->database->getAuthorization()->skip(fn () => $this->database->updateDocument('notifications', $documentId, new Document([
            'messageId' => $message->getMessageId(),
            'type' => $message->getType(),
            'teamId' => $message->getTeamId(),
            'teamInternalId' => $message->getTeamInternalId(),
            'title' => $message->getTitle(),
            'body' => $message->getBody(),
            'status' => $message->getStatus(),
            'read' => false,
        ])));

        $this->events?->updated([$updated]);
    }

    /**
     * @return array<string>
     */
    private function buildPermissions(string $resourceType, string $resourceId, string $projectId): array
    {
        $permissions = [];
        if ($resourceType === RESOURCE_TYPE_USERS) {
            $permissions[] = Permission::read(Role::user($resourceId));
            $permissions[] = Permission::update(Role::user($resourceId));
            $permissions[] = Permission::delete(Role::user($resourceId));
        }
        if ($resourceType === RESOURCE_TYPE_TEAMS) {
            $permissions[] = Permission::read(Role::team($resourceId));
            $permissions[] = Permission::update(Role::team($resourceId, 'owner'));
            $permissions[] = Permission::delete(Role::team($resourceId, 'owner'));
            if ($projectId !== '') {
                $permissions[] = Permission::read(Role::team($resourceId, 'project-' . $projectId . '-owner'));
                $permissions[] = Permission::update(Role::team($resourceId, 'project-' . $projectId . '-owner'));
                $permissions[] = Permission::delete(Role::team($resourceId, 'project-' . $projectId . '-owner'));
            }
        }
        return $permissions;
    }

    /**
     * @param array{address?: string, resourceType: string, resourceId: string, resourceInternalId: string, parentResourceType: string, parentResourceId: string, parentResourceInternalId: string} $recipient
     */
    private static function buildRecipientKey(array $recipient): string
    {
        return ($recipient['address'] ?? '')
            . ':' . $recipient['resourceType']
            . ':' . $recipient['resourceId']
            . ':' . $recipient['resourceInternalId']
            . ':' . $recipient['parentResourceType']
            . ':' . $recipient['parentResourceId']
            . ':' . $recipient['parentResourceInternalId'];
    }
}
