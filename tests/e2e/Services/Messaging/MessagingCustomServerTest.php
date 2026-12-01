<?php

declare(strict_types=1);

namespace Tests\E2E\Services\Messaging;

use Appwrite\Messaging\Status as MessageStatus;
use CURLFile;
use Swoole\Coroutine;
use Tests\E2E\Client;
use Tests\E2E\Scopes\ProjectCustom;
use Tests\E2E\Scopes\Scope;
use Tests\E2E\Scopes\SideServer;
use Utopia\Database\DateTime;
use Utopia\Database\Document;
use Utopia\Database\Id;
use Utopia\Database\Validator\Authorization;

use function Swoole\Coroutine\run;

final class MessagingCustomServerTest extends Scope
{
    use MessagingBase;
    use ProjectCustom;
    use SideServer;

    public function testEmailAttachmentsRequireFilesRead(): void
    {
        $projectId = $this->getProject()['$id'];
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];
        $withoutFiles = \array_merge($headers, [
            'x-appwrite-key' => $this->getNewKey(['messages.read', 'messages.write']),
        ]);

        $bucket = $this->client->call(Client::METHOD_POST, '/storage/buckets', $headers, [
            'bucketId' => Id::unique(),
            'name' => 'Attachments scope',
        ]);
        $this->assertSame(201, $bucket['headers']['status-code']);

        $file = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $bucket['body']['$id'] . '/files', \array_merge($headers, [
            'content-type' => 'multipart/form-data',
        ]), [
            'fileId' => Id::unique(),
            'file' => new CURLFile(\realpath(__DIR__ . '/../../../resources/logo.png'), 'image/png', 'logo.png'),
        ]);
        $this->assertSame(201, $file['headers']['status-code']);

        $attachment = $bucket['body']['$id'] . ':' . $file['body']['$id'];

        /**
         * Test for SUCCESS
         */
        $draft = $this->client->call(Client::METHOD_POST, '/messaging/messages/email', $headers, [
            'messageId' => Id::unique(),
            'subject' => 'Attachment scope',
            'content' => 'See attached',
            'attachments' => [$attachment],
            'draft' => true,
        ]);
        $this->assertSame(201, $draft['headers']['status-code']);

        $plain = $this->client->call(Client::METHOD_POST, '/messaging/messages/email', $withoutFiles, [
            'messageId' => Id::unique(),
            'subject' => 'No attachment',
            'content' => 'No attachment',
            'draft' => true,
        ]);
        $this->assertSame(201, $plain['headers']['status-code']);

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_POST, '/messaging/messages/email', $withoutFiles, [
            'messageId' => Id::unique(),
            'subject' => 'Attachment scope',
            'content' => 'See attached',
            'attachments' => [$attachment],
            'draft' => true,
        ]);
        $this->assertSame(401, $response['headers']['status-code']);
        $this->assertSame('general_unauthorized_scope', $response['body']['type']);

        $response = $this->client->call(Client::METHOD_PATCH, '/messaging/messages/email/' . $plain['body']['$id'], $withoutFiles, [
            'attachments' => [$attachment],
        ]);
        $this->assertSame(401, $response['headers']['status-code']);
        $this->assertSame('general_unauthorized_scope', $response['body']['type']);

        $response = $this->client->call(Client::METHOD_PATCH, '/messaging/messages/email/' . $draft['body']['$id'], $withoutFiles, [
            'subject' => 'Changed',
            'scheduledAt' => DateTime::addSeconds(new \DateTime(), 86400),
        ]);
        $this->assertSame(401, $response['headers']['status-code']);
        $this->assertSame('general_unauthorized_scope', $response['body']['type']);

        $response = $this->client->call(Client::METHOD_GET, '/messaging/messages/' . $draft['body']['$id'], $headers);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame('draft', $response['body']['status']);
        $this->assertSame('Attachment scope', $response['body']['data']['subject']);
        $this->assertNull($response['body']['scheduledAt']);

        $response = $this->client->call(Client::METHOD_PATCH, '/messaging/messages/email/' . $draft['body']['$id'], $withoutFiles, [
            'attachments' => [],
        ]);
        $this->assertSame(200, $response['headers']['status-code']);
    }

    public function testMessageUpdateRejectsOtherProviderTypes(): void
    {
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];
        $withoutFiles = \array_merge($headers, [
            'x-appwrite-key' => $this->getNewKey(['messages.read', 'messages.write']),
        ]);

        $bucket = $this->client->call(Client::METHOD_POST, '/storage/buckets', $headers, [
            'bucketId' => Id::unique(),
            'name' => 'Provider type attachments',
        ]);
        $this->assertSame(201, $bucket['headers']['status-code']);

        $file = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $bucket['body']['$id'] . '/files', \array_merge($headers, [
            'content-type' => 'multipart/form-data',
        ]), [
            'fileId' => Id::unique(),
            'file' => new CURLFile(\realpath(__DIR__ . '/../../../resources/logo.png'), 'image/png', 'logo.png'),
        ]);
        $this->assertSame(201, $file['headers']['status-code']);

        // The message needs a recipient so that the SMS and push updaters get past their own
        // missing-recipient check and reach the message itself.
        $topic = $this->client->call(Client::METHOD_POST, '/messaging/topics', $headers, [
            'topicId' => Id::unique(),
            'name' => 'Provider type',
        ]);
        $this->assertSame(201, $topic['headers']['status-code']);

        $email = $this->client->call(Client::METHOD_POST, '/messaging/messages/email', $headers, [
            'messageId' => Id::unique(),
            'topics' => [$topic['body']['$id']],
            'subject' => 'Provider type',
            'content' => 'See attached',
            'attachments' => [$bucket['body']['$id'] . ':' . $file['body']['$id']],
            'draft' => true,
        ]);
        $this->assertSame(201, $email['headers']['status-code']);

        $sms = $this->client->call(Client::METHOD_POST, '/messaging/messages/sms', $headers, [
            'messageId' => Id::unique(),
            'content' => 'Provider type',
            'draft' => true,
        ]);
        $this->assertSame(201, $sms['headers']['status-code']);

        $push = $this->client->call(Client::METHOD_POST, '/messaging/messages/push', $headers, [
            'messageId' => Id::unique(),
            'title' => 'Provider type',
            'body' => 'Provider type',
            'draft' => true,
        ]);
        $this->assertSame(201, $push['headers']['status-code']);

        /**
         * Test for FAILURE
         */
        // The worker delivers a message as whatever the stored document says it is, so neither the SMS
        // nor the push updater may touch an email message: its attachments would be read and mailed
        // out on the authority of a key that cannot read files, to recipients this request picks.
        foreach (['sms', 'push'] as $type) {
            $response = $this->client->call(Client::METHOD_PATCH, "/messaging/messages/{$type}/" . $email['body']['$id'], $withoutFiles, [
                'draft' => false,
            ]);
            $this->assertSame(404, $response['headers']['status-code']);
            $this->assertSame('message_not_found', $response['body']['type']);
        }

        // Its own route refuses the same request for the attachments it carries.
        $response = $this->client->call(Client::METHOD_PATCH, '/messaging/messages/email/' . $email['body']['$id'], $withoutFiles, [
            'draft' => false,
        ]);
        $this->assertSame(401, $response['headers']['status-code']);
        $this->assertSame('general_unauthorized_scope', $response['body']['type']);

        // Nothing moved: the message is still a draft with its attachment.
        $response = $this->client->call(Client::METHOD_GET, '/messaging/messages/' . $email['body']['$id'], $headers);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame('draft', $response['body']['status']);
        $this->assertCount(1, $response['body']['data']['attachments']);

        // The mismatch is refused in every direction.
        $mismatches = [
            'email' => $sms['body']['$id'],
            'sms' => $push['body']['$id'],
            'push' => $sms['body']['$id'],
        ];

        foreach ($mismatches as $type => $messageId) {
            $response = $this->client->call(Client::METHOD_PATCH, "/messaging/messages/{$type}/" . $messageId, $headers, [
                'draft' => true,
            ]);
            $this->assertSame(404, $response['headers']['status-code']);
            $this->assertSame('message_not_found', $response['body']['type']);
        }

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_PATCH, '/messaging/messages/sms/' . $sms['body']['$id'], $withoutFiles, [
            'content' => 'Provider type updated',
        ]);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame('Provider type updated', $response['body']['data']['content']);

        $response = $this->client->call(Client::METHOD_PATCH, '/messaging/messages/email/' . $email['body']['$id'], $headers, [
            'subject' => 'Provider type updated',
        ]);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame('Provider type updated', $response['body']['data']['subject']);
    }

    /**
     * A push to a topic where some devices uninstalled the app: the provider reports their tokens dead. That is
     * not a failed send, so the message ends sent, the dead targets are flagged expired and skipped next time,
     * and only a push that reached nobody fails.
     */
    public function testPushWithExpiredTokens(): void
    {
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];

        $provider = $this->client->call(Client::METHOD_POST, '/messaging/providers/apns', $headers, [
            'providerId' => Id::unique(),
            'name' => 'Mock push',
            'authKey' => 'my-authkey',
            'authKeyId' => 'my-authkeyid',
            'teamId' => 'my-teamid',
            'bundleId' => 'my-bundleid',
            'enabled' => true,
        ]);
        $this->assertSame(201, $provider['headers']['status-code'], \json_encode($provider['body']));
        $providerId = $provider['body']['$id'];
        // The mock push provider reports `expired-` tokens dead, as FCM and APNs do for an uninstalled app.
        $this->updateProvider($providerId, ['provider' => 'mock']);

        $user = $this->client->call(Client::METHOD_POST, '/users', $headers, [
            'userId' => Id::unique(),
            'email' => 'expired-tokens-' . \uniqid() . '@appwrite.io',
            'password' => 'password',
        ]);
        $this->assertSame(201, $user['headers']['status-code']);
        $userId = $user['body']['$id'];

        $topic = function (array $tokens) use ($headers, $userId, $providerId): array {
            $topic = $this->client->call(Client::METHOD_POST, '/messaging/topics', $headers, [
                'topicId' => Id::unique(),
                'name' => 'Expired tokens',
            ]);
            $this->assertSame(201, $topic['headers']['status-code']);

            $targets = [];
            foreach ($tokens as $token) {
                $target = $this->client->call(Client::METHOD_POST, '/users/' . $userId . '/targets', $headers, [
                    'targetId' => Id::unique(),
                    'providerType' => 'push',
                    'providerId' => $providerId,
                    'identifier' => $token,
                ]);
                $this->assertSame(201, $target['headers']['status-code'], \json_encode($target['body']));
                $targets[$token] = $target['body']['$id'];

                $subscriber = $this->client->call(Client::METHOD_POST, '/messaging/topics/' . $topic['body']['$id'] . '/subscribers', $headers, [
                    'subscriberId' => Id::unique(),
                    'targetId' => $target['body']['$id'],
                ]);
                $this->assertSame(201, $subscriber['headers']['status-code']);
            }

            return ['$id' => $topic['body']['$id'], 'targets' => $targets];
        };

        $push = function (string $topicId) use ($headers): array {
            $message = $this->client->call(Client::METHOD_POST, '/messaging/messages/push', $headers, [
                'messageId' => Id::unique(),
                'topics' => [$topicId],
                'title' => 'Changelog',
                'body' => 'A new changelog entry',
            ]);
            $this->assertSame(201, $message['headers']['status-code'], \json_encode($message['body']));

            $sent = [];
            $this->assertEventually(function () use ($headers, $message, &$sent) {
                $response = $this->client->call(Client::METHOD_GET, '/messaging/messages/' . $message['body']['$id'], $headers);
                $this->assertContains($response['body']['status'], [MessageStatus::SENT, MessageStatus::FAILED]);
                $sent = $response['body'];
            }, 30000, 500);

            return $sent;
        };

        $live = ['live-' . \uniqid(), 'live-' . \uniqid()];
        $dead = 'expired-' . \uniqid();
        $devices = $topic([...$live, $dead]);

        /**
         * Test for SUCCESS
         */
        // Most devices received it and one had uninstalled the app: sent, with the dead token neither
        // counted as delivered nor reported as an error.
        $message = $push($devices['$id']);
        $this->assertSame(MessageStatus::SENT, $message['status'], \json_encode($message['deliveryErrors']));
        $this->assertSame(2, $message['deliveredTotal']);
        $this->assertSame([], $message['deliveryErrors']);

        $target = $this->client->call(Client::METHOD_GET, '/users/' . $userId . '/targets/' . $devices['targets'][$dead], $headers);
        $this->assertTrue($target['body']['expired']);
        foreach ($live as $token) {
            $target = $this->client->call(Client::METHOD_GET, '/users/' . $userId . '/targets/' . $devices['targets'][$token], $headers);
            $this->assertFalse($target['body']['expired']);
        }

        // The next push skips the flagged target, so it reaches the provider only with live tokens.
        $message = $push($devices['$id']);
        $this->assertSame(MessageStatus::SENT, $message['status']);
        $this->assertSame(2, $message['deliveredTotal']);
        $this->assertSame([], $message['deliveryErrors']);

        // The app comes back with a new token: the target is live again and receives the next push.
        $refreshed = 'live-' . \uniqid();
        $updated = $this->client->call(Client::METHOD_PATCH, '/users/' . $userId . '/targets/' . $devices['targets'][$dead], $headers, [
            'identifier' => $refreshed,
        ]);
        $this->assertSame(200, $updated['headers']['status-code'], \json_encode($updated['body']));
        $this->assertFalse($updated['body']['expired']);

        $message = $push($devices['$id']);
        $this->assertSame(MessageStatus::SENT, $message['status']);
        $this->assertSame(3, $message['deliveredTotal']);

        /**
         * Test for FAILURE
         */
        // Every device had uninstalled the app: nobody was reached, and the error says so.
        $gone = $topic(['expired-' . \uniqid()]);
        $message = $push($gone['$id']);
        $this->assertSame(MessageStatus::FAILED, $message['status']);
        $this->assertSame(0, $message['deliveredTotal']);
        $this->assertSame(['No valid recipients found.'], $message['deliveryErrors']);
    }

    /**
     * Updates a provider straight in the project database, for attributes the API does not expose.
     *
     * @param array<string, mixed> $attributes
     */
    private function updateProvider(string $providerId, array $attributes): void
    {
        $update = function () use ($providerId, $attributes): void {
            global $register;
            $authorization = new Authorization();
            $factory = $register->get('databaseFactory')($register->get('pools'), $register->get('cache'), $authorization);

            $authorization->skip(function () use ($factory, $providerId, $attributes): void {
                $dbForProject = $factory->project($factory->platform()->getDocument('projects', $this->getProject()['$id']));
                $dbForProject->updateDocument('providers', $providerId, new Document($attributes));
            });
        };

        if (Coroutine::getCid() >= 0) {
            $update();
        } else {
            run($update);
        }
    }
}
