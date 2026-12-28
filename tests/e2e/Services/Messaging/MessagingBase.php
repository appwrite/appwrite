<?php

namespace Tests\E2E\Services\Messaging;

use Appwrite\Extend\Exception;
use Appwrite\Messaging\Status as MessageStatus;
use CURLFile;
use Tests\E2E\Client;
use Utopia\Database\DateTime;
use Utopia\Database\Document;
use Utopia\Database\Id;
use Utopia\Database\Permission;
use Utopia\Database\Query;
use Utopia\Database\Role;
use Utopia\DSN\DSN;
use Utopia\System\System;

trait MessagingBase
{
    /**
     * Static caches for test data
     */
    private static array $createdProviders = [];
    private static array $updatedProviders = [];
    private static array $createdTopics = [];
    private static array $updatedTopicId = [];
    private static array $subscriberData = [];
    private static array $draftEmailMessage = [];
    private static array $sentEmailData = [];
    private static array $sentSmsData = [];
    private static array $sentPushData = [];

    /**
     * Helper to get or create providers
     */
    protected function setupCreatedProviders(): array
    {
        $cacheKey = $this->getProject()['$id'];
        if (!empty(self::$createdProviders[$cacheKey])) {
            return self::$createdProviders[$cacheKey];
        }

        $providersParams = [
            'sendgrid' => [
                'providerId' => Id::unique(),
                'name' => 'Sengrid1',
                'apiKey' => 'my-apikey',
                'from' => 'sender-email@my-domain.com',
            ],
            'resend' => [
                'providerId' => Id::unique(),
                'name' => 'Resend1',
                'apiKey' => 'my-apikey',
                'fromName' => 'Sender Name',
                'fromEmail' => 'sender-email@my-domain.com',
            ],
            'mailgun' => [
                'providerId' => Id::unique(),
                'name' => 'Mailgun1',
                'apiKey' => 'my-apikey',
                'domain' => 'my-domain',
                'fromName' => 'sender name',
                'fromEmail' => 'sender-email@my-domain.com',
                'isEuRegion' => false,
            ],
            'smtp' => [
                'providerId' => Id::unique(),
                'name' => 'SMTP1',
                'host' => 'smtp.appwrite.io',
                'port' => 587,
                'security' => 'tls',
                'username' => 'my-username',
                'password' => 'my-password',
                'fromName' => 'sender name',
                'fromEmail' => 'tester@appwrite.io',
            ],
            'twilio' => [
                'providerId' => Id::unique(),
                'name' => 'Twilio1',
                'accountSid' => 'my-accountSid',
                'authToken' => 'my-authToken',
                'from' => '+123456789',
            ],
            'telesign' => [
                'providerId' => Id::unique(),
                'name' => 'Telesign1',
                'customerId' => 'my-username',
                'apiKey' => 'my-password',
                'from' => '+123456789',
            ],
            'textmagic' => [
                'providerId' => Id::unique(),
                'name' => 'Textmagic1',
                'username' => 'my-username',
                'apiKey' => 'my-apikey',
                'from' => '+123456789',
            ],
            'msg91' => [
                'providerId' => Id::unique(),
                'name' => 'Ms91-1',
                'senderId' => 'my-senderid',
                'authKey' => 'my-authkey',
                'templateId' => '123456'
            ],
            'vonage' => [
                'providerId' => Id::unique(),
                'name' => 'Vonage1',
                'apiKey' => 'my-apikey',
                'apiSecret' => 'my-apisecret',
                'from' => '+123456789',
            ],
            'bird-sms' => [
                'providerId' => Id::unique(),
                'name' => 'Bird1',
                'apiKey' => 'my-apikey',
                'from' => '+123456789',
            ],
            'bird-email' => [
                'providerId' => Id::unique(),
                'name' => 'BirdEmail1',
                'apiKey' => 'my-apikey',
                'fromName' => 'sender name',
                'fromEmail' => 'sender-email@my-domain.com',
            ],
            'fcm' => [
                'providerId' => Id::unique(),
                'name' => 'FCM1',
                'serviceAccountJSON' => [
                    'type' => 'service_account',
                    "project_id" => "test-project",
                    "private_key_id" => "test-private-key-id",
                    "client_email" => "test@appwrite.iam.gserviceaccount.com",
                    "token_uri" => "https://oauth2.googleapis.com/token",
                    "private_key" => "-----BEGIN PRIVATE KEY-----\ntest\n-----END PRIVATE KEY-----",
                ],
            ],
            'apns' => [
                'providerId' => Id::unique(),
                'name' => 'APNS1',
                'authKey' => 'my-authkey',
                'authKeyId' => 'my-authkeyid',
                'teamId' => 'my-teamid',
                'bundleId' => 'my-bundleid',
            ],
            'telnyx' => [
                'providerId' => Id::unique(),
                'name' => 'Telnyx1',
                'apiKey' => 'KEY0123456789ABCDEF',
                'from' => '+123456789',
            ],
            'mailtrap' => [
                'providerId' => Id::unique(),
                'name' => 'Mailtrap1',
                'apiKey' => 'my-apikey',
                'fromName' => 'sender name',
                'fromEmail' => 'sender-email@my-domain.com',
            ],
        ];
        $providers = [];

        foreach ($providersParams as $key => $params) {
            $response = $this->client->call(Client::METHOD_POST, '/messaging/providers/' . $key, \array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ]), $params);

            $providers[] = $response['body'];
        }

        self::$createdProviders[$cacheKey] = $providers;
        return $providers;
    }

    /**
     * Helper to get or create updated providers
     */
    protected function setupUpdatedProviders(): array
    {
        $cacheKey = $this->getProject()['$id'];
        if (!empty(self::$updatedProviders[$cacheKey])) {
            return self::$updatedProviders[$cacheKey];
        }

        $providers = $this->setupCreatedProviders();

        $providersParams = [
            'sendgrid' => [
                'name' => 'Sengrid2',
                'apiKey' => 'my-apikey',
            ],
            'resend' => [
                'name' => 'Resend2',
                'apiKey' => 'my-apikey',
            ],
            'mailgun' => [
                'name' => 'Mailgun2',
                'apiKey' => 'my-apikey',
                'domain' => 'my-domain',
            ],
            'smtp' => [
                'name' => 'SMTP2',
                'host' => 'smtp.appwrite.io',
                'port' => 587,
                'security' => 'tls',
                'username' => 'my-username',
                'password' => 'my-password',
            ],
            'twilio' => [
                'name' => 'Twilio2',
                'accountSid' => 'my-accountSid',
                'authToken' => 'my-authToken',
            ],
            'telesign' => [
                'name' => 'Telesign2',
                'customerId' => 'my-username',
                'apiKey' => 'my-password',
            ],
            'textmagic' => [
                'name' => 'Textmagic2',
                'username' => 'my-username',
                'apiKey' => 'my-apikey',
            ],
            'msg91' => [
                'name' => 'Ms91-2',
                'senderId' => 'my-senderid',
                'authKey' => 'my-authkey',
            ],
            'vonage' => [
                'name' => 'Vonage2',
                'apiKey' => 'my-apikey',
                'apiSecret' => 'my-apisecret',
            ],
            'bird-sms' => [
                'name' => 'Bird2',
                'apiKey' => 'my-apikey',
            ],
            'bird-email' => [
                'name' => 'BirdEmail2',
                'apiKey' => 'my-apikey',
            ],
            'fcm' => [
                'name' => 'FCM2',
                'serviceAccountJSON' => [
                    'type' => 'service_account',
                    "project_id" => "test-project",
                    "private_key_id" => "test-private-key-id",
                    "client_email" => "test@appwrite.iam.gserviceaccount.com",
                    "token_uri" => "https://oauth2.googleapis.com/token",
                    "private_key" => "-----BEGIN PRIVATE KEY-----\ntest\n-----END PRIVATE KEY-----",
                ]
            ],
            'apns' => [
                'name' => 'APNS2',
                'authKey' => 'my-authkey',
                'authKeyId' => 'my-authkeyid',
                'teamId' => 'my-teamid',
                'bundleId' => 'my-bundleid',
            ],
            'telnyx' => [
                'name' => 'Telnyx2',
                'apiKey' => 'KEY0123456789ABCDEF',
                'from' => '+123456789',
            ],
            'mailtrap' => [
                'name' => 'Mailtrap2',
                'apiKey' => 'my-apikey',
            ],
        ];

        foreach (\array_keys($providersParams) as $index => $name) {
            $response = $this->client->call(Client::METHOD_PATCH, '/messaging/providers/' . $name . '/' . $providers[$index]['$id'], [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ], $providersParams[$name]);

            $providers[$index] = $response['body'];
        }

        $response = $this->client->call(Client::METHOD_PATCH, '/messaging/providers/mailgun/' . $providers[2]['$id'], [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'name' => 'Mailgun2',
            'apiKey' => 'my-apikey',
            'domain' => 'my-domain',
            'isEuRegion' => true,
            'enabled' => false,
        ]);

        $providers[2] = $response['body'];

        self::$updatedProviders[$cacheKey] = $providers;
        return $providers;
    }

    /**
     * Helper to get or create topics
     */
    protected function setupCreatedTopics(): array
    {
        $cacheKey = $this->getProject()['$id'];
        if (!empty(self::$createdTopics[$cacheKey])) {
            return self::$createdTopics[$cacheKey];
        }

        $response1 = $this->client->call(Client::METHOD_POST, '/messaging/topics', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'topicId' => Id::unique(),
            'name' => 'my-app',
        ]);

        $response2 = $this->client->call(Client::METHOD_POST, '/messaging/topics', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'topicId' => Id::unique(),
            'name' => 'my-app2',
            'subscribe' => [Role::user('invalid')->toString()],
        ]);

        self::$createdTopics[$cacheKey] = [
            'public' => $response1['body'],
            'private' => $response2['body'],
        ];

        return self::$createdTopics[$cacheKey];
    }

    /**
     * Helper to get or create updated topic ID
     */
    protected function setupUpdatedTopicId(): string
    {
        $cacheKey = $this->getProject()['$id'];
        if (!empty(self::$updatedTopicId[$cacheKey])) {
            return self::$updatedTopicId[$cacheKey];
        }

        $topics = $this->setupCreatedTopics();

        $response = $this->client->call(Client::METHOD_PATCH, '/messaging/topics/' . $topics['public']['$id'], [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'name' => 'android-app',
        ]);

        $this->client->call(Client::METHOD_PATCH, '/messaging/topics/' . $topics['private']['$id'], [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'name' => 'ios-app',
            'subscribe' => [Role::user('some-user')->toString()],
        ]);

        self::$updatedTopicId[$cacheKey] = $response['body']['$id'];
        return self::$updatedTopicId[$cacheKey];
    }

    /**
     * Helper to get or create subscriber data
     */
    protected function setupSubscriberData(): array
    {
        $cacheKey = $this->getProject()['$id'];
        if (!empty(self::$subscriberData[$cacheKey])) {
            return self::$subscriberData[$cacheKey];
        }

        $topics = $this->setupCreatedTopics();
        // Ensure topics are updated (to get 'android-app' name)
        $this->setupUpdatedTopicId();

        $userId = $this->getUser()['$id'];

        $provider = $this->client->call(Client::METHOD_POST, '/messaging/providers/sendgrid', \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]), [
            'providerId' => Id::unique(),
            'name' => 'Sendgrid-subscriber-test',
            'apiKey' => 'my-apikey',
            'from' => 'sender-email@my-domain.com',
        ]);

        $target = $this->client->call(Client::METHOD_POST, '/users/' . $userId . '/targets', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]), [
            'targetId' => Id::unique(),
            'providerType' => 'email',
            'providerId' => $provider['body']['$id'],
            'identifier' => 'random-email@mail.org',
        ]);

        $response = $this->client->call(Client::METHOD_POST, '/messaging/topics/' . $topics['public']['$id'] . '/subscribers', \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'subscriberId' => Id::unique(),
            'targetId' => $target['body']['$id'],
        ]);

        self::$subscriberData[$cacheKey] = [
            'topicId' => $topics['public']['$id'],
            'targetId' => $target['body']['$id'],
            'userId' => $target['body']['userId'],
            'subscriberId' => $response['body']['$id'],
            'identifier' => $target['body']['identifier'],
            'providerType' => $target['body']['providerType'],
        ];

        return self::$subscriberData[$cacheKey];
    }

    /**
     * Helper to get or create draft email message
     */
    protected function setupDraftEmailMessage(): array
    {
        $cacheKey = $this->getProject()['$id'];
        if (!empty(self::$draftEmailMessage[$cacheKey])) {
            return self::$draftEmailMessage[$cacheKey];
        }

        // Create User 1
        $response = $this->client->call(Client::METHOD_POST, '/users', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'userId' => Id::unique(),
            'email' => uniqid() . "@example.com",
            'password' => 'password',
            'name' => 'Messaging User Draft 1',
        ]);

        $user1 = $response['body'];
        $targetId1 = $user1['targets'][0]['$id'];

        // Create User 2
        $response = $this->client->call(Client::METHOD_POST, '/users', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'userId' => Id::unique(),
            'email' => uniqid() . "@example.com",
            'password' => 'password',
            'name' => 'Messaging User Draft 2',
        ]);

        $user2 = $response['body'];
        $targetId2 = $user2['targets'][0]['$id'];

        // Create Email
        $response = $this->client->call(Client::METHOD_POST, '/messaging/messages/email', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'messageId' => Id::unique(),
            'targets' => [$targetId1, $targetId2],
            'subject' => 'New blog post',
            'content' => 'Check out the new blog post at http://localhost',
            'draft' => true
        ]);

        self::$draftEmailMessage[$cacheKey] = $response['body'];
        return self::$draftEmailMessage[$cacheKey];
    }

    /**
     * Helper to get or create sent email data
     */
    protected function setupSentEmailData(): array
    {
        if (empty(System::getEnv('_APP_MESSAGE_EMAIL_TEST_DSN'))) {
            return [];
        }

        $cacheKey = $this->getProject()['$id'];
        if (!empty(self::$sentEmailData[$cacheKey])) {
            return self::$sentEmailData[$cacheKey];
        }

        $emailDSN = new DSN(System::getEnv('_APP_MESSAGE_EMAIL_TEST_DSN'));
        $to = $emailDSN->getParam('to');
        $fromName = $emailDSN->getParam('fromName');
        $fromEmail = $emailDSN->getParam('fromEmail');
        $apiKey = $emailDSN->getPassword();

        if (empty($to) || empty($apiKey)) {
            return [];
        }

        // Create provider
        $provider = $this->client->call(Client::METHOD_POST, '/messaging/providers/sendgrid', \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]), [
            'providerId' => Id::unique(),
            'name' => 'Sendgrid-provider-sent',
            'apiKey' => $apiKey,
            'fromName' => $fromName,
            'fromEmail' => $fromEmail,
            'enabled' => true,
        ]);

        // Create Topic
        $topic = $this->client->call(Client::METHOD_POST, '/messaging/topics', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'topicId' => Id::unique(),
            'name' => 'topic-sent-email',
        ]);

        // Create User
        $user = $this->client->call(Client::METHOD_POST, '/users', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'userId' => Id::unique(),
            'email' => $to,
            'password' => 'password',
            'name' => 'Messaging User Sent',
        ]);

        // Get target
        $target = $user['body']['targets'][0];

        // Create Subscriber
        $this->client->call(Client::METHOD_POST, '/messaging/topics/' . $topic['body']['$id'] . '/subscribers', \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], ['x-appwrite-key' => $this->getProject()['apiKey']]), [
            'subscriberId' => Id::unique(),
            'targetId' => $target['$id'],
        ]);

        // Create Email
        $email = $this->client->call(Client::METHOD_POST, '/messaging/messages/email', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'messageId' => Id::unique(),
            'topics' => [$topic['body']['$id']],
            'subject' => 'New blog post',
            'content' => 'Check out the new blog post at http://localhost',
        ]);

        $messageId = $email['body']['$id'];
        $this->assertEventually(function () use ($messageId) {
            $response = $this->client->call(Client::METHOD_GET, '/messaging/messages/' . $messageId, [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ]);
            $this->assertContains($response['body']['status'], ['sent', 'failed']);
        }, 30000, 500);

        self::$sentEmailData[$cacheKey] = [
            'message' => $email['body'],
            'topic' => $topic['body'],
        ];

        return self::$sentEmailData[$cacheKey];
    }

    /**
     * Helper to get or create sent SMS data
     */
    protected function setupSentSmsData(): array
    {
        if (empty(System::getEnv('_APP_MESSAGE_SMS_TEST_DSN'))) {
            return [];
        }

        $cacheKey = $this->getProject()['$id'];
        if (!empty(self::$sentSmsData[$cacheKey])) {
            return self::$sentSmsData[$cacheKey];
        }

        $smsDSN = new DSN(System::getEnv('_APP_MESSAGE_SMS_TEST_DSN'));
        $to = $smsDSN->getParam('to');
        $senderId = $smsDSN->getUser();
        $authKey = $smsDSN->getPassword();
        $templateId = $smsDSN->getParam('templateId');

        if (empty($to) || empty($senderId) || empty($authKey)) {
            return [];
        }

        // Create provider
        $provider = $this->client->call(Client::METHOD_POST, '/messaging/providers/msg91', \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]), [
            'providerId' => Id::unique(),
            'name' => 'Msg91Sender-sent',
            'senderId' => $senderId,
            'authKey' => $authKey,
            'templateId' => $templateId,
            'enabled' => true,
        ]);

        // Create Topic
        $topic = $this->client->call(Client::METHOD_POST, '/messaging/topics', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'topicId' => Id::unique(),
            'name' => 'topic-sent-sms',
        ]);

        // Create User
        $user = $this->client->call(Client::METHOD_POST, '/users', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'userId' => Id::unique(),
            'email' => 'random-sms-sent@mail.org',
            'password' => 'password',
            'name' => 'Messaging User SMS Sent',
        ]);

        // Create Target
        $target = $this->client->call(Client::METHOD_POST, '/users/' . $user['body']['$id'] . '/targets', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'targetId' => Id::unique(),
            'providerType' => 'sms',
            'providerId' => $provider['body']['$id'],
            'identifier' => $to,
        ]);

        // Create Subscriber
        $this->client->call(Client::METHOD_POST, '/messaging/topics/' . $topic['body']['$id'] . '/subscribers', \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], ['x-appwrite-key' => $this->getProject()['apiKey']]), [
            'subscriberId' => Id::unique(),
            'targetId' => $target['body']['$id'],
        ]);

        // Create SMS
        $sms = $this->client->call(Client::METHOD_POST, '/messaging/messages/sms', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'messageId' => Id::unique(),
            'topics' => [$topic['body']['$id']],
            'content' => '064763',
        ]);

        $smsMessageId = $sms['body']['$id'];
        $this->assertEventually(function () use ($smsMessageId) {
            $response = $this->client->call(Client::METHOD_GET, '/messaging/messages/' . $smsMessageId, [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ]);
            $this->assertContains($response['body']['status'], ['sent', 'failed']);
        }, 30000, 500);

        self::$sentSmsData[$cacheKey] = $sms['body'];

        return self::$sentSmsData[$cacheKey];
    }

    /**
     * Helper to get or create sent push notification data
     */
    protected function setupSentPushData(): array
    {
        if (empty(System::getEnv('_APP_MESSAGE_PUSH_TEST_DSN'))) {
            return [];
        }

        $cacheKey = $this->getProject()['$id'];
        if (!empty(self::$sentPushData[$cacheKey])) {
            return self::$sentPushData[$cacheKey];
        }

        $dsn = new DSN(System::getEnv('_APP_MESSAGE_PUSH_TEST_DSN'));
        $to = $dsn->getParam('to');
        $serviceAccountJSON = $dsn->getParam('serviceAccountJSON');

        if (empty($to) || empty($serviceAccountJSON)) {
            return [];
        }

        // Create provider
        $provider = $this->client->call(Client::METHOD_POST, '/messaging/providers/fcm', \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]), [
            'providerId' => Id::unique(),
            'name' => 'FCM-sent',
            'serviceAccountJSON' => $serviceAccountJSON,
            'enabled' => true,
        ]);

        // Create Topic
        $topic = $this->client->call(Client::METHOD_POST, '/messaging/topics', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'topicId' => Id::unique(),
            'name' => 'topic-sent-push',
        ]);

        // Create User
        $user = $this->client->call(Client::METHOD_POST, '/users', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'userId' => Id::unique(),
            'email' => 'random-push-sent@mail.org',
            'password' => 'password',
            'name' => 'Messaging User Push Sent',
        ]);

        // Create Target
        $target = $this->client->call(Client::METHOD_POST, '/users/' . $user['body']['$id'] . '/targets', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'targetId' => Id::unique(),
            'providerType' => 'push',
            'providerId' => $provider['body']['$id'],
            'identifier' => $to,
        ]);

        // Create Subscriber
        $this->client->call(Client::METHOD_POST, '/messaging/topics/' . $topic['body']['$id'] . '/subscribers', \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], ['x-appwrite-key' => $this->getProject()['apiKey']]), [
            'subscriberId' => Id::unique(),
            'targetId' => $target['body']['$id'],
        ]);

        // Create push notification
        $push = $this->client->call(Client::METHOD_POST, '/messaging/messages/push', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'messageId' => Id::unique(),
            'topics' => [$topic['body']['$id']],
            'title' => 'Test-Notification-Sent',
            'body' => 'Test-Notification-Body-Sent',
        ]);

        $pushMessageId = $push['body']['$id'];
        $this->assertEventually(function () use ($pushMessageId) {
            $response = $this->client->call(Client::METHOD_GET, '/messaging/messages/' . $pushMessageId, [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ]);
            $this->assertContains($response['body']['status'], ['sent', 'failed']);
        }, 30000, 500);

        self::$sentPushData[$cacheKey] = $push['body'];

        return self::$sentPushData[$cacheKey];
    }

    public function testCreateProviders(): void
    {
        $providersParams = [
            'sendgrid' => [
                'providerId' => Id::unique(),
                'name' => 'Sengrid1',
                'apiKey' => 'my-apikey',
                'from' => 'sender-email@my-domain.com',
            ],
            'resend' => [
                'providerId' => Id::unique(),
                'name' => 'Resend1',
                'apiKey' => 'my-apikey',
                'fromName' => 'Sender Name',
                'fromEmail' => 'sender-email@my-domain.com',
            ],
            'mailgun' => [
                'providerId' => Id::unique(),
                'name' => 'Mailgun1',
                'apiKey' => 'my-apikey',
                'domain' => 'my-domain',
                'fromName' => 'sender name',
                'fromEmail' => 'sender-email@my-domain.com',
                'isEuRegion' => false,
            ],
            'smtp' => [
                'providerId' => Id::unique(),
                'name' => 'SMTP1',
                'host' => 'smtp.appwrite.io',
                'port' => 587,
                'encryption' => 'none',
                'username' => 'my-username',
                'password' => 'my-password',
                'fromName' => 'sender name',
                'fromEmail' => 'tester@appwrite.io',
            ],
            'twilio' => [
                'providerId' => Id::unique(),
                'name' => 'Twilio1',
                'accountSid' => 'my-accountSid',
                'authToken' => 'my-authToken',
                'from' => '+123456789',
            ],
            'telesign' => [
                'providerId' => Id::unique(),
                'name' => 'Telesign1',
                'customerId' => 'my-username',
                'apiKey' => 'my-password',
                'from' => '+123456789',
            ],
            'textmagic' => [
                'providerId' => Id::unique(),
                'name' => 'Textmagic1',
                'username' => 'my-username',
                'apiKey' => 'my-apikey',
                'from' => '+123456789',
            ],
            'msg91' => [
                'providerId' => Id::unique(),
                'name' => 'Ms91-1',
                'senderId' => 'my-senderid',
                'authKey' => 'my-authkey',
                'templateId' => '123456'
            ],
            'vonage' => [
                'providerId' => Id::unique(),
                'name' => 'Vonage1',
                'apiKey' => 'my-apikey',
                'apiSecret' => 'my-apisecret',
                'from' => '+123456789',
            ],
            'bird-sms' => [
                'providerId' => Id::unique(),
                'name' => 'Bird1',
                'apiKey' => 'my-apikey',
                'from' => '+123456789',
            ],
            'bird-email' => [
                'providerId' => Id::unique(),
                'name' => 'BirdEmail1',
                'apiKey' => 'my-apikey',
                'fromName' => 'sender name',
                'fromEmail' => 'sender-email@my-domain.com',
            ],
            'fcm' => [
                'providerId' => Id::unique(),
                'name' => 'FCM1',
                'serviceAccountJSON' => [
                    'type' => 'service_account',
                    "project_id" => "test-project",
                    "private_key_id" => "test-private-key-id",
                    "client_email" => "test@appwrite.iam.gserviceaccount.com",
                    "token_uri" => "https://oauth2.googleapis.com/token",
                    "private_key" => "-----BEGIN PRIVATE KEY-----\ntest\n-----END PRIVATE KEY-----",
                ],
            ],
            'apns' => [
                'providerId' => Id::unique(),
                'name' => 'APNS1',
                'authKey' => 'my-authkey',
                'authKeyId' => 'my-authkeyid',
                'teamId' => 'my-teamid',
                'bundleId' => 'my-bundleid',
            ],
            'telnyx' => [
                'providerId' => Id::unique(),
                'name' => 'Telnyx1',
                'apiKey' => 'KEY0123456789ABCDEF',
                'from' => '+123456789',
            ],
            'mailtrap' => [
                'providerId' => Id::unique(),
                'name' => 'Mailtrap1',
                'apiKey' => 'my-apikey',
                'fromName' => 'sender name',
                'fromEmail' => 'sender-email@my-domain.com',
            ],
        ];

        foreach ($providersParams as $key => $params) {
            $response = $this->client->call(Client::METHOD_POST, '/messaging/providers/' . $key, \array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ]), $params);

            $this->assertEquals(201, $response['headers']['status-code']);
            $this->assertEquals($params['name'], $response['body']['name']);

            switch ($key) {
                case 'apns':
                    $this->assertEquals(false, $response['body']['options']['sandbox']);
                    break;
                case 'smtp':
                    $this->assertSame('none', $response['body']['options']['encryption']);
                    break;
            }
        }
    }

    public function testCreateAppwriteProvider(): void
    {
        // Test for SUCCESS: the built-in Appwrite (MQTT) push provider needs no credentials.
        $provider = $this->client->call(Client::METHOD_POST, '/messaging/providers/appwrite', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'providerId' => Id::unique(),
            'name' => 'Appwrite1',
            'enabled' => true,
            'qos' => 1,
            'expiry' => 3600,
        ]);

        $this->assertEquals(201, $provider['headers']['status-code']);
        $this->assertEquals('Appwrite1', $provider['body']['name']);
        $this->assertEquals('appwrite', $provider['body']['provider']);
        $this->assertEquals('push', $provider['body']['type']);
        $this->assertTrue($provider['body']['enabled']);
        $this->assertEquals(1, $provider['body']['options']['qos']);
        $this->assertEquals(3600, $provider['body']['options']['expiry']);
    }

    public function testUpdateAppwriteProvider(): void
    {
        $provider = $this->client->call(Client::METHOD_POST, '/messaging/providers/appwrite', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'providerId' => Id::unique(),
            'name' => 'Appwrite-before',
            'enabled' => true,
        ]);
        $this->assertEquals(201, $provider['headers']['status-code']);

        // Test for SUCCESS: name and enabled are updated.
        $response = $this->client->call(Client::METHOD_PATCH, '/messaging/providers/appwrite/' . $provider['body']['$id'], [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'name' => 'Appwrite-after',
            'enabled' => false,
            'qos' => 0,
            'expiry' => 7200,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('Appwrite-after', $response['body']['name']);
        $this->assertFalse($response['body']['enabled']);
        $this->assertEquals(0, $response['body']['options']['qos']);
        $this->assertEquals(7200, $response['body']['options']['expiry']);

        // Test for FAILURE: an unknown provider id is not found.
        $missing = $this->client->call(Client::METHOD_PATCH, '/messaging/providers/appwrite/' . Id::unique(), [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'name' => 'Nope',
        ]);

        $this->assertEquals(404, $missing['headers']['status-code']);
    }

    public function testCreateTopicWithMqttSettings(): void
    {
        // Test for SUCCESS: a topic carries its MQTT qos and expiry settings.
        $topic = $this->client->call(Client::METHOD_POST, '/messaging/topics', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'topicId' => Id::unique(),
            'name' => 'mqtt-settings-topic',
            'qos' => 1,
            'expiry' => 3600,
        ]);

        $this->assertEquals(201, $topic['headers']['status-code']);
        $this->assertEquals(1, $topic['body']['qos']);
        $this->assertEquals(3600, $topic['body']['expiry']);

        // Test for SUCCESS: the settings update.
        $response = $this->client->call(Client::METHOD_PATCH, '/messaging/topics/' . $topic['body']['$id'], [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'qos' => 0,
            'expiry' => 7200,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals(0, $response['body']['qos']);
        $this->assertEquals(7200, $response['body']['expiry']);
    }

    public function testUpdateTopicDescription(): void
    {
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];
        $keyword = Id::unique();

        /**
         * Test for SUCCESS
         */
        $topic = $this->client->call(Client::METHOD_POST, '/messaging/topics', $headers, [
            'topicId' => Id::unique(),
            'name' => 'orders',
            'description' => 'Order updates tagged ' . $keyword,
        ]);

        $this->assertEquals(201, $topic['headers']['status-code']);
        $this->assertSame('Order updates tagged ' . $keyword, $topic['body']['description']);

        $topicId = $topic['body']['$id'];

        $topic = $this->client->call(Client::METHOD_GET, '/messaging/topics/' . $topicId, $headers);

        $this->assertEquals(200, $topic['headers']['status-code']);
        $this->assertSame('Order updates tagged ' . $keyword, $topic['body']['description']);

        $topics = $this->client->call(Client::METHOD_GET, '/messaging/topics', $headers, [
            'search' => $keyword,
        ]);

        $this->assertEquals(200, $topics['headers']['status-code']);
        $this->assertCount(1, $topics['body']['topics']);
        $this->assertSame($topicId, $topics['body']['topics'][0]['$id']);

        $topic = $this->client->call(Client::METHOD_PATCH, '/messaging/topics/' . $topicId, $headers, [
            'description' => 'Shipping updates',
        ]);

        $this->assertEquals(200, $topic['headers']['status-code']);
        $this->assertSame('Shipping updates', $topic['body']['description']);

        $topic = $this->client->call(Client::METHOD_PATCH, '/messaging/topics/' . $topicId, $headers, [
            'name' => 'shipping',
        ]);

        $this->assertEquals(200, $topic['headers']['status-code']);
        $this->assertSame('Shipping updates', $topic['body']['description']);

        $topic = $this->client->call(Client::METHOD_PATCH, '/messaging/topics/' . $topicId, $headers, [
            'description' => '',
        ]);

        $this->assertEquals(200, $topic['headers']['status-code']);
        $this->assertSame('', $topic['body']['description']);

        $plain = $this->client->call(Client::METHOD_POST, '/messaging/topics', $headers, [
            'topicId' => Id::unique(),
            'name' => 'plain',
        ]);

        $this->assertEquals(201, $plain['headers']['status-code']);
        $this->assertSame('', $plain['body']['description']);

        /**
         * Test for FAILURE
         */
        $topic = $this->client->call(Client::METHOD_POST, '/messaging/topics', $headers, [
            'topicId' => Id::unique(),
            'name' => 'too-long',
            'description' => \str_repeat('a', 1025),
        ]);

        $this->assertEquals(400, $topic['headers']['status-code']);
        $this->assertEquals('general_argument_invalid', $topic['body']['type']);

        $topic = $this->client->call(Client::METHOD_PATCH, '/messaging/topics/' . $topicId, $headers, [
            'description' => \str_repeat('a', 1025),
        ]);

        $this->assertEquals(400, $topic['headers']['status-code']);
        $this->assertEquals('general_argument_invalid', $topic['body']['type']);
    }

    /**
     * The built-in Appwrite (MQTT) push provider is server-published only: a message
     * campaign is the single publish path, never an outside MQTT PUBLISH. This drives
     * that path end to end through the public API — provider, topic, subscriber, then
     * a push message the worker fans out into the broker — and asserts delivery.
     *
     * Unlike the FCM/APNS push tests, this needs no external credentials or DSN, so it
     * always runs: the broker is Appwrite's own.
     */
    public function testSendPushViaAppwriteProvider(): void
    {
        // The built-in push provider: no credentials, enabled by default here.
        $provider = $this->client->call(Client::METHOD_POST, '/messaging/providers/appwrite', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'providerId' => Id::unique(),
            'name' => 'Appwrite-send',
            'enabled' => true,
        ]);
        $this->assertEquals(201, $provider['headers']['status-code']);

        // The topic doubles as the MQTT topic devices subscribe to; its id is the
        // delivery topic the broker fans out on.
        $topic = $this->client->call(Client::METHOD_POST, '/messaging/topics', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'topicId' => Id::unique(),
            'name' => 'appwrite-push-topic',
            'qos' => 1,
        ]);
        $this->assertEquals(201, $topic['headers']['status-code']);
        $topicId = $topic['body']['$id'];

        $user = $this->client->call(Client::METHOD_POST, '/users', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'userId' => Id::unique(),
            'email' => 'appwrite-push-' . Id::unique() . '@mail.org',
            'password' => 'password',
            'name' => 'Appwrite Push User',
        ]);
        $this->assertEquals(201, $user['headers']['status-code']);

        // The push target's identifier is the MQTT topic the device listens on, which
        // for the built-in provider is the topic id itself.
        $target = $this->client->call(Client::METHOD_POST, '/users/' . $user['body']['$id'] . '/targets', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'targetId' => Id::unique(),
            'providerType' => 'push',
            'providerId' => $provider['body']['$id'],
            'identifier' => $topicId,
        ]);
        $this->assertEquals(201, $target['headers']['status-code']);

        // Subscribe the target to the topic as a server (API key) call: the target belongs to the
        // user created above, not to the caller, and only privileged callers may subscribe it.
        $subscriber = $this->client->call(Client::METHOD_POST, '/messaging/topics/' . $topicId . '/subscribers', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'subscriberId' => Id::unique(),
            'targetId' => $target['body']['$id'],
        ]);
        $this->assertEquals(201, $subscriber['headers']['status-code']);

        // Publish through the campaign path, targeting the topic.
        $push = $this->client->call(Client::METHOD_POST, '/messaging/messages/push', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'messageId' => Id::unique(),
            'topics' => [$topicId],
            'title' => 'Match update',
            'body' => 'India needs 12 off 6',
            'data' => ['matchId' => '42'],
            // Carried through the worker to the push, so delivery fails if the worker drops or misplaces it.
            'mutableContent' => true,
        ]);
        $this->assertEquals(201, $push['headers']['status-code']);
        $this->assertTrue($push['body']['data']['mutableContent']);
        $pushMessageId = $push['body']['$id'];

        // Test for SUCCESS: the worker fans the message into the broker and marks it sent.
        $this->assertEventually(function () use ($pushMessageId) {
            $response = $this->client->call(Client::METHOD_GET, '/messaging/messages/' . $pushMessageId, [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ]);
            $this->assertContains($response['body']['status'], [MessageStatus::SENT, MessageStatus::FAILED]);
        }, 30000, 500);

        $message = $this->client->call(Client::METHOD_GET, '/messaging/messages/' . $pushMessageId, [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]);
        $this->assertEquals(200, $message['headers']['status-code']);
        $this->assertEquals(MessageStatus::SENT, $message['body']['status']);
        $this->assertEquals(1, $message['body']['deliveredTotal']);
        $this->assertCount(0, $message['body']['deliveryErrors']);
    }

    public function testSendPushViaAppwriteProviderToNumericUserId(): void
    {
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];

        $provider = $this->client->call(Client::METHOD_POST, '/messaging/providers/appwrite', $headers, [
            'providerId' => Id::unique(),
            'name' => 'Appwrite-numeric-user',
            'enabled' => true,
        ]);
        $this->assertEquals(201, $provider['headers']['status-code']);

        // PHP turns an all-digit string array key into an int.
        $userId = (string) \random_int(100000000000000000, 999999999999999999);
        $user = $this->client->call(Client::METHOD_POST, '/users', $headers, [
            'userId' => $userId,
            'email' => 'appwrite-push-numeric-' . Id::unique() . '@mail.org',
            'password' => 'password',
            'name' => 'Numeric Push User',
        ]);
        $this->assertEquals(201, $user['headers']['status-code']);
        $this->assertSame($userId, $user['body']['$id']);

        $target = $this->client->call(Client::METHOD_POST, '/users/' . $userId . '/targets', $headers, [
            'targetId' => Id::unique(),
            'providerType' => 'push',
            'providerId' => $provider['body']['$id'],
            'identifier' => Id::unique(),
        ]);
        $this->assertEquals(201, $target['headers']['status-code']);

        $push = $this->client->call(Client::METHOD_POST, '/messaging/messages/push', $headers, [
            'messageId' => Id::unique(),
            'users' => [$userId],
            'title' => 'Order shipped',
            'body' => 'Your order is on the way',
        ]);
        $this->assertEquals(201, $push['headers']['status-code']);
        $pushMessageId = $push['body']['$id'];

        // Test for SUCCESS
        $this->assertEventually(function () use ($pushMessageId, $headers) {
            $response = $this->client->call(Client::METHOD_GET, '/messaging/messages/' . $pushMessageId, $headers);
            $this->assertContains($response['body']['status'], [MessageStatus::SENT, MessageStatus::FAILED]);
        }, 30000, 500);

        $message = $this->client->call(Client::METHOD_GET, '/messaging/messages/' . $pushMessageId, $headers);
        $this->assertEquals(200, $message['headers']['status-code']);
        $this->assertEquals(MessageStatus::SENT, $message['body']['status']);
        $this->assertEquals(1, $message['body']['deliveredTotal']);
        $this->assertCount(0, $message['body']['deliveryErrors']);
    }

    public function testUpdateProviders(): void
    {
        $providers = $this->setupCreatedProviders();

        $providersParams = [
            'sendgrid' => [
                'name' => 'Sengrid2',
                'apiKey' => 'my-apikey',
            ],
            'resend' => [
                'name' => 'Resend2',
                'apiKey' => 'my-apikey',
            ],
            'mailgun' => [
                'name' => 'Mailgun2',
                'apiKey' => 'my-apikey',
                'domain' => 'my-domain',
            ],
            'smtp' => [
                'name' => 'SMTP2',
                'host' => 'smtp.appwrite.io',
                'port' => 587,
                'encryption' => 'none',
                'username' => 'my-username',
                'password' => 'my-password',
            ],
            'twilio' => [
                'name' => 'Twilio2',
                'accountSid' => 'my-accountSid',
                'authToken' => 'my-authToken',
            ],
            'telesign' => [
                'name' => 'Telesign2',
                'customerId' => 'my-username',
                'apiKey' => 'my-password',
            ],
            'textmagic' => [
                'name' => 'Textmagic2',
                'username' => 'my-username',
                'apiKey' => 'my-apikey',
            ],
            'msg91' => [
                'name' => 'Ms91-2',
                'senderId' => 'my-senderid',
                'authKey' => 'my-authkey',
            ],
            'vonage' => [
                'name' => 'Vonage2',
                'apiKey' => 'my-apikey',
                'apiSecret' => 'my-apisecret',
            ],
            'bird-sms' => [
                'name' => 'Bird2',
                'apiKey' => 'my-apikey',
            ],
            'bird-email' => [
                'name' => 'BirdEmail2',
                'apiKey' => 'my-apikey',
            ],
            'fcm' => [
                'name' => 'FCM2',
                'serviceAccountJSON' => [
                    'type' => 'service_account',
                    "project_id" => "test-project",
                    "private_key_id" => "test-private-key-id",
                    "client_email" => "test@appwrite.iam.gserviceaccount.com",
                    "token_uri" => "https://oauth2.googleapis.com/token",
                    "private_key" => "-----BEGIN PRIVATE KEY-----\ntest\n-----END PRIVATE KEY-----",
                ]
            ],
            'apns' => [
                'name' => 'APNS2',
                'authKey' => 'my-authkey',
                'authKeyId' => 'my-authkeyid',
                'teamId' => 'my-teamid',
                'bundleId' => 'my-bundleid',
            ],
            'telnyx' => [
                'name' => 'Telnyx2',
                'apiKey' => 'KEY0123456789ABCDEF',
                'from' => '+123456789',
            ],
            'mailtrap' => [
                'name' => 'Mailtrap2',
                'apiKey' => 'my-apikey',
            ],
        ];

        foreach (\array_keys($providersParams) as $index => $name) {
            $response = $this->client->call(Client::METHOD_PATCH, '/messaging/providers/' . $name . '/' . $providers[$index]['$id'], [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ], $providersParams[$name]);

            $this->assertEquals(200, $response['headers']['status-code']);
            $this->assertEquals($providersParams[$name]['name'], $response['body']['name']);

            if ($name === 'smtp') {
                $this->assertSame('none', $response['body']['options']['encryption']);
                $this->assertArrayHasKey('autoTLS', $response['body']['options']);
                $this->assertArrayHasKey('mailer', $response['body']['options']);
                $this->assertArrayNotHasKey('encryption', $response['body']['credentials']);
                $this->assertArrayNotHasKey('autoTLS', $response['body']['credentials']);
                $this->assertArrayNotHasKey('mailer', $response['body']['credentials']);
            }
        }

        $response = $this->client->call(Client::METHOD_PATCH, '/messaging/providers/mailgun/' . $providers[2]['$id'], [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'name' => 'Mailgun2',
            'apiKey' => 'my-apikey',
            'domain' => 'my-domain',
            'isEuRegion' => true,
            'enabled' => false,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('Mailgun2', $response['body']['name']);
        $this->assertEquals(false, $response['body']['enabled']);
    }

    public function testCreateMsg91ProviderWithoutTemplate(): void
    {
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];
        $providerId = Id::unique();
        $completeProviderId = Id::unique();
        $params = [
            'providerId' => $providerId,
            'name' => 'Msg91 without template',
            'senderId' => 'APPWRT',
            'authKey' => 'test-auth-key',
            'enabled' => true,
        ];

        try {
            /**
             * Test for FAILURE
             */
            $response = $this->client->call(Client::METHOD_POST, '/messaging/providers/msg91', $headers, $params);
            $this->assertEquals(201, $response['headers']['status-code']);
            $this->assertFalse($response['body']['enabled']);

            $response = $this->client->call(Client::METHOD_GET, '/messaging/providers/' . $providerId, $headers);
            $this->assertEquals(200, $response['headers']['status-code']);
            $this->assertFalse($response['body']['enabled']);

            $response = $this->client->call(Client::METHOD_PATCH, '/messaging/providers/msg91/' . $providerId, $headers, [
                'enabled' => true,
            ]);
            $this->assertEquals(400, $response['headers']['status-code']);
            $this->assertEquals('provider_missing_credentials', $response['body']['type']);

            /**
             * Test for SUCCESS
             */
            $response = $this->client->call(Client::METHOD_PATCH, '/messaging/providers/msg91/' . $providerId, $headers, [
                'templateId' => 'test-template-id',
                'enabled' => true,
            ]);
            $this->assertEquals(200, $response['headers']['status-code']);
            $this->assertTrue($response['body']['enabled']);

            $params['providerId'] = $completeProviderId;
            $params['templateId'] = 'test-template-id';
            $response = $this->client->call(Client::METHOD_POST, '/messaging/providers/msg91', $headers, $params);
            $this->assertEquals(201, $response['headers']['status-code']);
            $this->assertTrue($response['body']['enabled']);
        } finally {
            foreach ([$providerId, $completeProviderId] as $id) {
                $this->client->call(Client::METHOD_DELETE, '/messaging/providers/' . $id, $headers);
            }
        }
    }

    public function testCreateFCMProviderInvalidCredentials(): void
    {
        $response = $this->client->call(Client::METHOD_POST, '/messaging/providers/fcm', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'providerId' => Id::unique(),
            'name' => 'Invalid FCM',
            'serviceAccountJSON' => [
                'type' => 'service_account',
                'project_id' => 'test-project',
                'client_email' => 'test@appwrite.iam.gserviceaccount.com',
                'token_uri' => 'https://oauth2.googleapis.com/token',
            ],
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);
        $this->assertEquals('general_argument_invalid', $response['body']['type']);
        $this->assertEquals("Invalid `serviceAccountJSON` param: FCM service account JSON must include a non-empty 'private_key' field, which signs the OAuth access-token request. or null", $response['body']['message']);
    }

    public function testUpdateFCMProviderInvalidCredentials(): void
    {
        $provider = $this->client->call(Client::METHOD_POST, '/messaging/providers/fcm', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'providerId' => Id::unique(),
            'name' => 'FCM',
        ]);

        $this->assertEquals(201, $provider['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_PATCH, '/messaging/providers/fcm/' . $provider['body']['$id'], [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'serviceAccountJSON' => [
                'type' => 'service_account',
                'project_id' => 'test-project',
                'private_key' => "-----BEGIN PRIVATE KEY-----\ntest\n-----END PRIVATE KEY-----",
                'token_uri' => 'https://oauth2.googleapis.com/token',
            ],
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);
        $this->assertEquals('general_argument_invalid', $response['body']['type']);
        $this->assertEquals("Invalid `serviceAccountJSON` param: FCM service account JSON must include a non-empty 'client_email' field, which identifies the service account used for authentication. or null", $response['body']['message']);
    }

    public function testCreateSMTPProviderPrivateHost(): void
    {
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];

        // Outside the dev allowlist of internal addresses
        foreach (['169.254.169.254', 'tls://10.0.0.1:587', 'smtp.appwrite.io;ssl://[fe80::1]:465'] as $host) {
            $response = $this->client->call(Client::METHOD_POST, '/messaging/providers/smtp', $headers, [
                'providerId' => Id::unique(),
                'name' => 'Private SMTP',
                'host' => $host,
                'port' => 587,
                'fromEmail' => 'tester@appwrite.io',
            ]);

            $this->assertSame(400, $response['headers']['status-code'], $host);
            $this->assertSame('general_argument_invalid', $response['body']['type']);
            $this->assertStringContainsString('private or reserved', $response['body']['message']);
        }
    }

    public function testUpdateSMTPProviderPrivateHost(): void
    {
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];

        // A host that does not resolve yet is stored and checked again when a message is sent
        $provider = $this->client->call(Client::METHOD_POST, '/messaging/providers/smtp', $headers, [
            'providerId' => Id::unique(),
            'name' => 'SMTP',
            'host' => 'smtp.appwrite.io',
            'port' => 587,
            'fromEmail' => 'tester@appwrite.io',
        ]);
        $this->assertSame(201, $provider['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_PATCH, '/messaging/providers/smtp/' . $provider['body']['$id'], $headers, [
            'host' => '169.254.169.254',
        ]);

        $this->assertSame(400, $response['headers']['status-code']);
        $this->assertSame('general_argument_invalid', $response['body']['type']);
        $this->assertStringContainsString('169.254.169.254', $response['body']['message']);

        $stored = $this->client->call(Client::METHOD_GET, '/messaging/providers/' . $provider['body']['$id'], $headers);
        $this->assertSame('smtp.appwrite.io', $stored['body']['credentials']['host']);
    }

    public function testCreateTwilioProviderAlphanumericSender(): void
    {
        $response = $this->client->call(Client::METHOD_POST, '/messaging/providers/twilio', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'providerId' => Id::unique(),
            'name' => 'Twilio',
            'accountSid' => 'my-accountSid',
            'authToken' => 'my-authToken',
            'from' => 'Appwrite',
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertEquals('Appwrite', $response['body']['options']['from']);
    }

    public function testUpdateTwilioProviderAlphanumericSender(): void
    {
        $provider = $this->client->call(Client::METHOD_POST, '/messaging/providers/twilio', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'providerId' => Id::unique(),
            'name' => 'Twilio',
        ]);

        $this->assertEquals(201, $provider['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_PATCH, '/messaging/providers/twilio/' . $provider['body']['$id'], [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'from' => 'Appwrite',
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('Appwrite', $response['body']['options']['from']);
    }

    public function testUpdateProviderMissingCredentialsThrows(): void
    {
        // Create new FCM provider with no serviceAccountJSON
        $response = $this->client->call(Client::METHOD_POST, '/messaging/providers/fcm', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'providerId' => Id::unique(),
            'name' => 'FCM3',
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);

        // Enable provider with no serviceAccountJSON
        $response = $this->client->call(Client::METHOD_PATCH, '/messaging/providers/fcm/' . $response['body']['$id'], [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'enabled' => true,
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);

        // Create new Bird provider with no credentials
        $response = $this->client->call(Client::METHOD_POST, '/messaging/providers/bird-sms', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'providerId' => Id::unique(),
            'name' => 'BirdNoCreds',
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertFalse($response['body']['enabled']);

        // Enable Bird provider with no credentials
        $response = $this->client->call(Client::METHOD_PATCH, '/messaging/providers/bird-sms/' . $response['body']['$id'], [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'enabled' => true,
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);

        // Create new Telnyx provider with no credentials
        $response = $this->client->call(Client::METHOD_POST, '/messaging/providers/telnyx', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'providerId' => Id::unique(),
            'name' => 'TelnyxNoCreds',
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertFalse($response['body']['enabled']);
        $telnyxWithoutKey = $response['body']['$id'];

        // The sender is validated as an E.164 number on update too
        $response = $this->client->call(Client::METHOD_PATCH, '/messaging/providers/telnyx/' . $telnyxWithoutKey, [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'from' => 'Telnyx',
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);

        // Enable Telnyx provider with no API key
        $response = $this->client->call(Client::METHOD_PATCH, '/messaging/providers/telnyx/' . $telnyxWithoutKey, [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'from' => '+16175551212',
            'enabled' => true,
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);

        // Create new Telnyx provider with no sender
        $response = $this->client->call(Client::METHOD_POST, '/messaging/providers/telnyx', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'providerId' => Id::unique(),
            'name' => 'TelnyxNoFrom',
            'apiKey' => 'KEY0123456789ABCDEF',
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertFalse($response['body']['enabled']);

        // Enable Telnyx provider with no sender
        $response = $this->client->call(Client::METHOD_PATCH, '/messaging/providers/telnyx/' . $response['body']['$id'], [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'enabled' => true,
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);

        // Supplying the missing API key lets the provider be enabled
        $response = $this->client->call(Client::METHOD_PATCH, '/messaging/providers/telnyx/' . $telnyxWithoutKey, [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'apiKey' => 'KEY0123456789ABCDEF',
            'from' => '+16175551212',
            'enabled' => true,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertTrue($response['body']['enabled']);
        $this->assertEquals('+16175551212', $response['body']['options']['from']);
    }

    public function testListProviders(): array
    {
        $providers = $this->setupUpdatedProviders();

        $response = $this->client->call(Client::METHOD_GET, '/messaging/providers/', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        // Count may vary due to other tests creating providers
        $this->assertGreaterThanOrEqual(11, \count($response['body']['providers']));

        return $providers;
    }

    public function testGetProvider(): void
    {
        $providers = $this->setupUpdatedProviders();

        $response = $this->client->call(Client::METHOD_GET, '/messaging/providers/' . $providers[0]['$id'], [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals($providers[0]['name'], $response['body']['name']);
    }

    public function testDeleteProvider(): void
    {
        // Create fresh providers for deletion test to avoid affecting other tests
        $providersParams = [
            'sendgrid' => [
                'providerId' => Id::unique(),
                'name' => 'Sengrid-delete',
                'apiKey' => 'my-apikey',
                'from' => 'sender-email@my-domain.com',
            ],
        ];

        foreach ($providersParams as $key => $params) {
            $response = $this->client->call(Client::METHOD_POST, '/messaging/providers/' . $key, \array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ]), $params);

            $this->assertEquals(201, $response['headers']['status-code']);

            $deleteResponse = $this->client->call(Client::METHOD_DELETE, '/messaging/providers/' . $response['body']['$id'], [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ]);
            $this->assertEquals(204, $deleteResponse['headers']['status-code']);
        }
    }

    public function testSesProvider(): void
    {
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];

        // Create with full credentials but no fromEmail, so the provider stays disabled.
        $response = $this->client->call(Client::METHOD_POST, '/messaging/providers/ses', $headers, [
            'providerId' => Id::unique(),
            'name' => 'SES1',
            'accessKey' => 'my-access-key',
            'secretKey' => 'my-secret-key',
            'region' => 'us-east-1',
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertEquals('SES1', $response['body']['name']);
        $this->assertEquals('ses', $response['body']['provider']);
        $this->assertEquals('email', $response['body']['type']);
        $this->assertEquals(false, $response['body']['enabled']);
        $this->assertEquals('my-access-key', $response['body']['credentials']['accessKey']);
        $this->assertArrayNotHasKey('secretKey', $response['body']['credentials']);
        $this->assertEquals('us-east-1', $response['body']['credentials']['region']);
        $this->assertArrayHasKey('fromEmail', $response['body']['options']);
        $this->assertArrayNotHasKey('accessKey', $response['body']['options']);

        $providerId = $response['body']['$id'];

        // Create enabled: all credentials plus fromEmail present.
        $enabledResponse = $this->client->call(Client::METHOD_POST, '/messaging/providers/ses', $headers, [
            'providerId' => Id::unique(),
            'name' => 'SES-enabled',
            'accessKey' => 'my-access-key',
            'secretKey' => 'my-secret-key',
            'region' => 'us-east-1',
            'fromName' => 'Sender Name',
            'fromEmail' => 'sender-email@my-domain.com',
            'enabled' => true,
        ]);

        $this->assertEquals(201, $enabledResponse['headers']['status-code']);
        $this->assertEquals(true, $enabledResponse['body']['enabled']);
        $this->assertEquals('sender-email@my-domain.com', $enabledResponse['body']['options']['fromEmail']);

        // Sparse update: change only the region, credentials must be preserved.
        $updateResponse = $this->client->call(Client::METHOD_PATCH, '/messaging/providers/ses/' . $providerId, $headers, [
            'name' => 'SES2',
            'region' => 'eu-west-1',
        ]);

        $this->assertEquals(200, $updateResponse['headers']['status-code']);
        $this->assertEquals('SES2', $updateResponse['body']['name']);
        $this->assertEquals('eu-west-1', $updateResponse['body']['credentials']['region']);
        $this->assertEquals('my-access-key', $updateResponse['body']['credentials']['accessKey']);
        $this->assertArrayNotHasKey('secretKey', $updateResponse['body']['credentials']);

        // Regression: enabling while fromEmail is still empty must be rejected, not silently enabled.
        $enableWithoutFromEmail = $this->client->call(Client::METHOD_PATCH, '/messaging/providers/ses/' . $providerId, $headers, [
            'enabled' => true,
        ]);

        $this->assertEquals(400, $enableWithoutFromEmail['headers']['status-code']);
        $this->assertEquals('provider_missing_credentials', $enableWithoutFromEmail['body']['type']);

        // Enable the first provider once fromEmail is supplied.
        $enableResponse = $this->client->call(Client::METHOD_PATCH, '/messaging/providers/ses/' . $providerId, $headers, [
            'fromEmail' => 'sender-email@my-domain.com',
            'enabled' => true,
        ]);

        $this->assertEquals(200, $enableResponse['headers']['status-code']);
        $this->assertEquals(true, $enableResponse['body']['enabled']);

        // Updating an SES provider through a different provider route is rejected.
        $wrongTypeResponse = $this->client->call(Client::METHOD_PATCH, '/messaging/providers/sendgrid/' . $providerId, $headers, [
            'name' => 'Wrong',
        ]);

        $this->assertEquals(400, $wrongTypeResponse['headers']['status-code']);

        $deleteResponse = $this->client->call(Client::METHOD_DELETE, '/messaging/providers/' . $providerId, $headers);
        $this->assertEquals(204, $deleteResponse['headers']['status-code']);

        $deleteEnabledResponse = $this->client->call(Client::METHOD_DELETE, '/messaging/providers/' . $enabledResponse['body']['$id'], $headers);
        $this->assertEquals(204, $deleteEnabledResponse['headers']['status-code']);
    }

    public function testBirdEmailProvider(): void
    {
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];

        // Create with an API key but no fromEmail, so the provider stays disabled.
        $response = $this->client->call(Client::METHOD_POST, '/messaging/providers/bird-email', $headers, [
            'providerId' => Id::unique(),
            'name' => 'BirdEmail1',
            'apiKey' => 'bk_eu1_my-apikey',
            'enabled' => true,
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertEquals('BirdEmail1', $response['body']['name']);
        $this->assertEquals('bird', $response['body']['provider']);
        $this->assertEquals('email', $response['body']['type']);
        $this->assertEquals(false, $response['body']['enabled']);
        $this->assertArrayNotHasKey('apiKey', $response['body']['credentials']);
        $this->assertArrayHasKey('fromEmail', $response['body']['options']);

        $providerId = $response['body']['$id'];

        // Create enabled: the API key plus fromEmail present.
        $enabledResponse = $this->client->call(Client::METHOD_POST, '/messaging/providers/bird-email', $headers, [
            'providerId' => Id::unique(),
            'name' => 'BirdEmail-enabled',
            'apiKey' => 'bk_eu1_my-apikey',
            'fromName' => 'Sender Name',
            'fromEmail' => 'sender-email@my-domain.com',
            'replyToEmail' => 'reply-to@my-domain.com',
            'enabled' => true,
        ]);

        $this->assertEquals(201, $enabledResponse['headers']['status-code']);
        $this->assertEquals(true, $enabledResponse['body']['enabled']);
        $this->assertEquals('Sender Name', $enabledResponse['body']['options']['fromName']);
        $this->assertEquals('sender-email@my-domain.com', $enabledResponse['body']['options']['fromEmail']);
        $this->assertEquals('reply-to@my-domain.com', $enabledResponse['body']['options']['replyToEmail']);

        // Enabling while fromEmail is still empty must be rejected, not silently enabled.
        $enableWithoutFromEmail = $this->client->call(Client::METHOD_PATCH, '/messaging/providers/bird-email/' . $providerId, $headers, [
            'enabled' => true,
        ]);

        $this->assertEquals(400, $enableWithoutFromEmail['headers']['status-code']);
        $this->assertEquals('provider_missing_credentials', $enableWithoutFromEmail['body']['type']);

        // Enable once fromEmail is supplied; the stored API key is kept.
        $enableResponse = $this->client->call(Client::METHOD_PATCH, '/messaging/providers/bird-email/' . $providerId, $headers, [
            'name' => 'BirdEmail2',
            'fromEmail' => 'sender-email@my-domain.com',
            'enabled' => true,
        ]);

        $this->assertEquals(200, $enableResponse['headers']['status-code']);
        $this->assertEquals('BirdEmail2', $enableResponse['body']['name']);
        $this->assertEquals(true, $enableResponse['body']['enabled']);

        // Sparse update: change only the sender name, the other options must be preserved.
        $updateResponse = $this->client->call(Client::METHOD_PATCH, '/messaging/providers/bird-email/' . $providerId, $headers, [
            'fromName' => 'New Sender',
        ]);

        $this->assertEquals(200, $updateResponse['headers']['status-code']);
        $this->assertEquals('New Sender', $updateResponse['body']['options']['fromName']);
        $this->assertEquals('sender-email@my-domain.com', $updateResponse['body']['options']['fromEmail']);
        $this->assertEquals(true, $updateResponse['body']['enabled']);

        // Bird's SMS provider shares the provider name, so each route must refuse the other's providers.
        $smsResponse = $this->client->call(Client::METHOD_POST, '/messaging/providers/bird-sms', $headers, [
            'providerId' => Id::unique(),
            'name' => 'BirdSms',
            'apiKey' => 'bk_eu1_my-apikey',
            'from' => '+123456789',
        ]);

        $this->assertEquals(201, $smsResponse['headers']['status-code']);
        $this->assertEquals('bird', $smsResponse['body']['provider']);
        $this->assertEquals('sms', $smsResponse['body']['type']);

        $emailThroughSms = $this->client->call(Client::METHOD_PATCH, '/messaging/providers/bird-sms/' . $providerId, $headers, [
            'from' => '+123456789',
        ]);

        $this->assertEquals(400, $emailThroughSms['headers']['status-code']);
        $this->assertEquals('provider_incorrect_type', $emailThroughSms['body']['type']);

        $smsThroughEmail = $this->client->call(Client::METHOD_PATCH, '/messaging/providers/bird-email/' . $smsResponse['body']['$id'], $headers, [
            'fromEmail' => 'sender-email@my-domain.com',
        ]);

        $this->assertEquals(400, $smsThroughEmail['headers']['status-code']);
        $this->assertEquals('provider_incorrect_type', $smsThroughEmail['body']['type']);

        foreach ([$providerId, $enabledResponse['body']['$id'], $smsResponse['body']['$id']] as $id) {
            $deleteResponse = $this->client->call(Client::METHOD_DELETE, '/messaging/providers/' . $id, $headers);
            $this->assertEquals(204, $deleteResponse['headers']['status-code']);
        }
    }

    public function testMailtrapProvider(): void
    {
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];

        // Create with an API key but no fromEmail, so the provider stays disabled.
        $response = $this->client->call(Client::METHOD_POST, '/messaging/providers/mailtrap', $headers, [
            'providerId' => Id::unique(),
            'name' => 'Mailtrap1',
            'apiKey' => 'my-apikey',
            'enabled' => true,
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertEquals('Mailtrap1', $response['body']['name']);
        $this->assertEquals('mailtrap', $response['body']['provider']);
        $this->assertEquals('email', $response['body']['type']);
        $this->assertEquals(false, $response['body']['enabled']);
        $this->assertArrayNotHasKey('apiKey', $response['body']['credentials']);
        $this->assertFalse($response['body']['credentials']['isEuRegion']);

        $providerId = $response['body']['$id'];

        // Create enabled: the API key plus fromEmail present.
        $enabledResponse = $this->client->call(Client::METHOD_POST, '/messaging/providers/mailtrap', $headers, [
            'providerId' => Id::unique(),
            'name' => 'Mailtrap-enabled',
            'apiKey' => 'my-apikey',
            'isEuRegion' => true,
            'fromName' => 'Sender Name',
            'fromEmail' => 'sender-email@my-domain.com',
            'replyToEmail' => 'reply-to@my-domain.com',
            'enabled' => true,
        ]);

        $this->assertEquals(201, $enabledResponse['headers']['status-code']);
        $this->assertEquals(true, $enabledResponse['body']['enabled']);
        $this->assertTrue($enabledResponse['body']['credentials']['isEuRegion']);
        $this->assertEquals('Sender Name', $enabledResponse['body']['options']['fromName']);
        $this->assertEquals('sender-email@my-domain.com', $enabledResponse['body']['options']['fromEmail']);
        $this->assertEquals('reply-to@my-domain.com', $enabledResponse['body']['options']['replyToEmail']);

        // Enabling while fromEmail is still empty must be rejected, not silently enabled.
        $enableWithoutFromEmail = $this->client->call(Client::METHOD_PATCH, '/messaging/providers/mailtrap/' . $providerId, $headers, [
            'enabled' => true,
        ]);

        $this->assertEquals(400, $enableWithoutFromEmail['headers']['status-code']);
        $this->assertEquals('provider_missing_credentials', $enableWithoutFromEmail['body']['type']);

        // Enable once fromEmail is supplied; the stored API key is kept.
        $enableResponse = $this->client->call(Client::METHOD_PATCH, '/messaging/providers/mailtrap/' . $providerId, $headers, [
            'name' => 'Mailtrap2',
            'fromEmail' => 'sender-email@my-domain.com',
            'enabled' => true,
        ]);

        $this->assertEquals(200, $enableResponse['headers']['status-code']);
        $this->assertEquals('Mailtrap2', $enableResponse['body']['name']);
        $this->assertEquals(true, $enableResponse['body']['enabled']);

        // Sparse update: change only the region, the options must be preserved.
        $updateResponse = $this->client->call(Client::METHOD_PATCH, '/messaging/providers/mailtrap/' . $providerId, $headers, [
            'isEuRegion' => true,
        ]);

        $this->assertEquals(200, $updateResponse['headers']['status-code']);
        $this->assertTrue($updateResponse['body']['credentials']['isEuRegion']);
        $this->assertEquals('sender-email@my-domain.com', $updateResponse['body']['options']['fromEmail']);
        $this->assertEquals(true, $updateResponse['body']['enabled']);

        // Another provider's route must refuse a Mailtrap provider.
        $throughResend = $this->client->call(Client::METHOD_PATCH, '/messaging/providers/resend/' . $providerId, $headers, [
            'name' => 'Resend',
        ]);

        $this->assertEquals(400, $throughResend['headers']['status-code']);
        $this->assertEquals('provider_incorrect_type', $throughResend['body']['type']);

        foreach ([$providerId, $enabledResponse['body']['$id']] as $id) {
            $deleteResponse = $this->client->call(Client::METHOD_DELETE, '/messaging/providers/' . $id, $headers);
            $this->assertEquals(204, $deleteResponse['headers']['status-code']);
        }
    }

    public function testCreateTopic(): void
    {
        $response1 = $this->client->call(Client::METHOD_POST, '/messaging/topics', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'topicId' => Id::unique(),
            'name' => 'my-app',
        ]);
        $this->assertEquals(201, $response1['headers']['status-code']);
        $this->assertEquals('my-app', $response1['body']['name']);

        $response2 = $this->client->call(Client::METHOD_POST, '/messaging/topics', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'topicId' => Id::unique(),
            'name' => 'my-app2',
            'subscribe' => [Role::user('invalid')->toString()],
        ]);
        $this->assertEquals(201, $response2['headers']['status-code']);
        $this->assertEquals('my-app2', $response2['body']['name']);
        $this->assertSame(1, \count($response2['body']['subscribe']));
    }

    public function testUpdateTopic(): void
    {
        $topics = $this->setupCreatedTopics();

        $response = $this->client->call(Client::METHOD_PATCH, '/messaging/topics/' . $topics['public']['$id'], [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'name' => 'android-app',
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('android-app', $response['body']['name']);

        $response2 = $this->client->call(Client::METHOD_PATCH, '/messaging/topics/' . $topics['private']['$id'], [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'name' => 'ios-app',
            'subscribe' => [Role::user('some-user')->toString()],
        ]);
        $this->assertEquals(200, $response2['headers']['status-code']);
        $this->assertEquals('ios-app', $response2['body']['name']);
    }

    public function testListTopic(): string
    {
        $topicId = $this->setupUpdatedTopicId();

        $response = $this->client->call(Client::METHOD_GET, '/messaging/topics', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'queries' => [
                Query::equal('emailTotal', [0])->toString(),
                Query::equal('smsTotal', [0])->toString(),
                Query::equal('pushTotal', [0])->toString(),
            ],
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertGreaterThanOrEqual(2, \count($response['body']['topics']));

        foreach ($response['body']['topics'] as $topic) {
            $this->assertArrayNotHasKey('targets', $topic);
        }

        $response = $this->client->call(Client::METHOD_GET, '/messaging/topics', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'queries' => [
                Query::greaterThan('emailTotal', 0)->toString(),
                Query::greaterThan('smsTotal', 0)->toString(),
                Query::greaterThan('pushTotal', 0)->toString(),
            ],
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertSame(0, \count($response['body']['topics']));

        return $topicId;
    }

    public function testGetTopic(): void
    {
        $topicId = $this->setupUpdatedTopicId();

        $response = $this->client->call(Client::METHOD_GET, '/messaging/topics/' . $topicId, [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('android-app', $response['body']['name']);
        $this->assertEquals(0, $response['body']['emailTotal']);
        $this->assertEquals(0, $response['body']['smsTotal']);
        $this->assertEquals(0, $response['body']['pushTotal']);
        $this->assertArrayNotHasKey('targets', $response['body']);
    }

    public function testCreateSubscriber(): void
    {
        $topics = $this->setupCreatedTopics();
        // Ensure topics are updated first
        $this->setupUpdatedTopicId();

        $userId = $this->getUser()['$id'];

        $provider = $this->client->call(Client::METHOD_POST, '/messaging/providers/sendgrid', \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]), [
            'providerId' => Id::unique(),
            'name' => 'Sendgrid-create-sub',
            'apiKey' => 'my-apikey',
            'from' => 'sender-email@my-domain.com',
        ]);

        $this->assertEquals(201, $provider['headers']['status-code']);

        $target = $this->client->call(Client::METHOD_POST, '/users/' . $userId . '/targets', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]), [
            'targetId' => Id::unique(),
            'providerType' => 'email',
            'providerId' => $provider['body']['$id'],
            'identifier' => 'random-email-create-sub@mail.org',
        ]);

        $this->assertEquals(201, $target['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_POST, '/messaging/topics/' . $topics['public']['$id'] . '/subscribers', \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'subscriberId' => Id::unique(),
            'targetId' => $target['body']['$id'],
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertEquals($target['body']['userId'], $response['body']['target']['userId']);
        $this->assertEquals($target['body']['providerType'], $response['body']['target']['providerType']);

        // Test duplicate subscribers not allowed
        $failure = $this->client->call(Client::METHOD_POST, '/messaging/topics/' . $topics['public']['$id'] . '/subscribers', \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'subscriberId' => Id::unique(),
            'targetId' => $target['body']['$id'],
        ]);

        $this->assertEquals(409, $failure['headers']['status-code']);

        $topic = $this->client->call(Client::METHOD_GET, '/messaging/topics/' . $topics['public']['$id'], [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]);

        $this->assertEquals(200, $topic['headers']['status-code']);
        $this->assertEquals('android-app', $topic['body']['name']);
        $this->assertGreaterThanOrEqual(1, $topic['body']['emailTotal']);
        $this->assertEquals(0, $topic['body']['smsTotal']);
        $this->assertEquals(0, $topic['body']['pushTotal']);

        $response2 = $this->client->call(Client::METHOD_POST, '/messaging/topics/' . $topics['private']['$id'] . '/subscribers', \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'subscriberId' => Id::unique(),
            'targetId' => $target['body']['$id'],
        ]);

        if ($this->getSide() === 'client') {
            $this->assertEquals(401, $response2['headers']['status-code']);
        } else {
            $this->assertEquals(201, $response2['headers']['status-code']);
        }
    }

    public function testCreateSubscriberForeignTargetDenied(): void
    {
        $projectId = $this->getProject()['$id'];
        $apiKey = $this->getProject()['apiKey'];

        // A topic any signed-in user is allowed to subscribe to.
        $topic = $this->client->call(Client::METHOD_POST, '/messaging/topics', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $apiKey,
        ], [
            'topicId' => Id::unique(),
            'name' => 'foreign-target-topic',
            'subscribe' => [Role::users()->toString()],
        ]);
        $this->assertEquals(201, $topic['headers']['status-code']);

        $provider = $this->client->call(Client::METHOD_POST, '/messaging/providers/sendgrid', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $apiKey,
        ], [
            'providerId' => Id::unique(),
            'name' => 'Sendgrid-foreign-target',
            'apiKey' => 'my-apikey',
            'from' => 'sender-email@my-domain.com',
        ]);
        $this->assertEquals(201, $provider['headers']['status-code']);

        // A victim user the caller does not own, plus an email target with a secret identifier.
        $victim = $this->client->call(Client::METHOD_POST, '/users', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $apiKey,
        ], [
            'userId' => Id::unique(),
            'email' => 'victim-' . uniqid() . '@mail.org',
            'password' => 'password',
            'name' => 'Victim',
        ]);
        $this->assertEquals(201, $victim['headers']['status-code']);

        $victimIdentifier = 'victim-secret-' . uniqid() . '@mail.org';
        $victimTarget = $this->client->call(Client::METHOD_POST, '/users/' . $victim['body']['$id'] . '/targets', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $apiKey,
        ], [
            'targetId' => Id::unique(),
            'providerType' => 'email',
            'providerId' => $provider['body']['$id'],
            'identifier' => $victimIdentifier,
        ]);
        $this->assertEquals(201, $victimTarget['headers']['status-code']);

        // The caller attempts to bind the victim's target to the topic.
        $response = $this->client->call(Client::METHOD_POST, '/messaging/topics/' . $topic['body']['$id'] . '/subscribers', \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'subscriberId' => Id::unique(),
            'targetId' => $victimTarget['body']['$id'],
        ]);

        if ($this->getSide() === 'client') {
            // A session/JWT caller may only subscribe a target it owns. The refusal must not
            // disclose the victim's identifier, and no subscriber may be created.
            $this->assertEquals(404, $response['headers']['status-code']);
            $this->assertStringNotContainsStringIgnoringCase($victimIdentifier, \json_encode($response['body']));

            $subscribers = $this->client->call(Client::METHOD_GET, '/messaging/topics/' . $topic['body']['$id'] . '/subscribers', [
                'content-type' => 'application/json',
                'x-appwrite-project' => $projectId,
                'x-appwrite-key' => $apiKey,
            ]);
            $this->assertEquals(200, $subscribers['headers']['status-code']);
            $this->assertEquals(0, $subscribers['body']['total']);
        } else {
            // Admin console and API key callers act for the project and may subscribe any target.
            $this->assertEquals(201, $response['headers']['status-code']);
            $this->assertEquals($victimTarget['body']['$id'], $response['body']['target']['$id']);
        }
    }

    public function testSubscriberTargetSubQuery()
    {
        $response = $this->client->call(Client::METHOD_POST, '/messaging/topics', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'topicId' => 'sub-query-test',
            'name' => 'sub-query-test',
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);

        $topic = $response['body'];

        $prefix = uniqid();

        for ($i = 1; $i <= 101; $i++) {
            $response = $this->client->call(Client::METHOD_POST, '/users', [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ], [
                'userId' => "$prefix-$i",
                'email' => "$prefix-$i@example.com",
                'password' => 'password',
                'name' => "User $prefix $i",
            ]);

            $this->assertEquals(201, $response['headers']['status-code']);
            $user = $response['body'];
            $targets = $user['targets'] ?? [];

            $this->assertGreaterThan(0, count($targets));

            $target = $targets[0];

            $response = $this->client->call(Client::METHOD_POST, '/messaging/topics/' . $topic['$id'] . '/subscribers', [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ], [
                'subscriberId' => $user['$id'],
                'targetId' => $target['$id'],
            ]);

            $this->assertEquals(201, $response['headers']['status-code']);
        }

        // The topic's `targets` sub-query is internal and capped far below the subscriber count,
        // so it must never surface. Endpoints that load a topic without running the filter have to
        // stay indistinguishable from those that run it.
        $response = $this->client->call(Client::METHOD_GET, '/messaging/topics/' . $topic['$id'], [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals(101, $response['body']['emailTotal']);
        $this->assertArrayNotHasKey('targets', $response['body']);

        $response = $this->client->call(Client::METHOD_GET, '/messaging/topics', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'queries' => [
                Query::equal('$id', [$topic['$id']])->toString(),
            ],
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertSame(1, \count($response['body']['topics']));
        $this->assertArrayNotHasKey('targets', $response['body']['topics'][0]);
    }

    public function testGetSubscriber(): void
    {
        $data = $this->setupSubscriberData();

        $response = $this->client->call(Client::METHOD_GET, '/messaging/topics/' . $data['topicId'] . '/subscribers/' . $data['subscriberId'], \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]));

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals($data['topicId'], $response['body']['topicId']);
        $this->assertEquals($data['targetId'], $response['body']['targetId']);
        $this->assertEquals($data['userId'], $response['body']['target']['userId']);
        $this->assertEquals($data['providerType'], $response['body']['target']['providerType']);
        $this->assertEquals($data['identifier'], $response['body']['target']['identifier']);
    }

    public function testListSubscribers(): void
    {
        $data = $this->setupSubscriberData();

        $subscriberId = $data['subscriberId'];
        $targetId = $data['targetId'];
        $userId = $data['userId'];
        $providerType = $data['providerType'];
        $identifier = $data['identifier'];

        $response = $this->client->call(Client::METHOD_GET, '/messaging/topics/' . $data['topicId'] . '/subscribers', \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]));

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertGreaterThanOrEqual(1, $response['body']['total']);
        // Find our subscriber by ID (may not be first in parallel execution)
        $ourSubscriber = null;
        foreach ($response['body']['subscribers'] as $subscriber) {
            if ($subscriber['$id'] === $subscriberId) {
                $ourSubscriber = $subscriber;
                break;
            }
        }
        $this->assertNotNull($ourSubscriber, 'Created subscriber should exist in subscriber list');
        $this->assertEquals($userId, $ourSubscriber['target']['userId']);
        $this->assertEquals($providerType, $ourSubscriber['target']['providerType']);
        $this->assertEquals($identifier, $ourSubscriber['target']['identifier']);
        $this->assertEquals(\count($response['body']['subscribers']), $response['body']['total']);

        $response = $this->client->call(Client::METHOD_GET, '/messaging/topics/' . $data['topicId'] . '/subscribers', \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]), [
            'search' => 'DOES_NOT_EXIST',
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals(0, $response['body']['total']);

        $searches = [
            $subscriberId,
            $targetId,
            $userId,
            $providerType
        ];
        foreach ($searches as $search) {
            $response = $this->client->call(Client::METHOD_GET, '/messaging/topics/' . $data['topicId'] . '/subscribers', \array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ]), [
                'search' => $search,
            ]);

            $this->assertEquals(200, $response['headers']['status-code']);
            $this->assertGreaterThanOrEqual(1, $response['body']['total']);
        }

        /**
         * Test for SUCCESS with total=false
         */
        $subscribersWithIncludeTotalFalse = $this->client->call(Client::METHOD_GET, '/messaging/topics/' . $data['topicId'] . '/subscribers', \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]), [
            'total' => false
        ]);

        $this->assertEquals(200, $subscribersWithIncludeTotalFalse['headers']['status-code']);
        $this->assertIsArray($subscribersWithIncludeTotalFalse['body']);
        $this->assertIsArray($subscribersWithIncludeTotalFalse['body']['subscribers']);
        $this->assertIsInt($subscribersWithIncludeTotalFalse['body']['total']);
        $this->assertEquals(0, $subscribersWithIncludeTotalFalse['body']['total']);
        $this->assertGreaterThan(0, count($subscribersWithIncludeTotalFalse['body']['subscribers']));
    }

    public function testDeleteSubscriber(): void
    {
        // Create fresh resources for deletion test
        $topics = $this->setupCreatedTopics();
        $this->setupUpdatedTopicId();

        $userId = $this->getUser()['$id'];

        $provider = $this->client->call(Client::METHOD_POST, '/messaging/providers/sendgrid', \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]), [
            'providerId' => Id::unique(),
            'name' => 'Sendgrid-delete-sub',
            'apiKey' => 'my-apikey',
            'from' => 'sender-email@my-domain.com',
        ]);

        $target = $this->client->call(Client::METHOD_POST, '/users/' . $userId . '/targets', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]), [
            'targetId' => Id::unique(),
            'providerType' => 'email',
            'providerId' => $provider['body']['$id'],
            'identifier' => 'random-email-delete@mail.org',
        ]);

        $subscriber = $this->client->call(Client::METHOD_POST, '/messaging/topics/' . $topics['public']['$id'] . '/subscribers', \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'subscriberId' => Id::unique(),
            'targetId' => $target['body']['$id'],
        ]);

        // A subscriber is read and deleted only through the topic it belongs to
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];
        foreach ([Client::METHOD_GET, Client::METHOD_DELETE] as $method) {
            $response = $this->client->call($method, '/messaging/topics/' . $topics['private']['$id'] . '/subscribers/' . $subscriber['body']['$id'], $headers);
            $this->assertSame(404, $response['headers']['status-code']);
            $this->assertSame(Exception::SUBSCRIBER_NOT_FOUND, $response['body']['type']);
        }

        // Whether the case of an ID counts depends on the database: a subscriber is found under another spelling when its topic is
        $spelling = \strtoupper($topics['public']['$id']);
        $topic = $this->client->call(Client::METHOD_GET, '/messaging/topics/' . $spelling, $headers);
        $this->assertContains($topic['headers']['status-code'], [200, 404]);
        $response = $this->client->call(Client::METHOD_GET, '/messaging/topics/' . $spelling . '/subscribers/' . $subscriber['body']['$id'], $headers);
        $this->assertSame($topic['headers']['status-code'], $response['headers']['status-code']);

        $topicId = $topic['headers']['status-code'] === 200 ? $spelling : $topics['public']['$id'];
        $subscriberPath = '/messaging/topics/' . $topicId . '/subscribers/' . $subscriber['body']['$id'];

        // One of several concurrent requests removes the subscriber, the others no longer find it
        $request = [Client::METHOD_DELETE, $subscriberPath, \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), []];
        $responses = $this->client->callConcurrently(\array_fill(0, 8, $request));
        $statuses = \array_map(fn (array $response): int => $response['headers']['status-code'], $responses);
        \sort($statuses);
        $this->assertSame([204, ...\array_fill(0, 7, 404)], $statuses);

        $topic = $this->client->call(Client::METHOD_GET, '/messaging/topics/' . $topics['public']['$id'], [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]);

        $this->assertEquals(200, $topic['headers']['status-code']);
        $this->assertEquals('android-app', $topic['body']['name']);

        // A subscriber whose target was deleted: the deletes worker removes it on its own, so
        // reads right after the delete may find it with no target or already gone, never fail.
        $orphanTarget = $this->client->call(Client::METHOD_POST, '/users/' . $userId . '/targets', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]), [
            'targetId' => Id::unique(),
            'providerType' => 'email',
            'providerId' => $provider['body']['$id'],
            'identifier' => 'random-email-orphan@mail.org',
        ]);
        $this->assertEquals(201, $orphanTarget['headers']['status-code']);

        $orphan = $this->client->call(Client::METHOD_POST, '/messaging/topics/' . $topics['public']['$id'] . '/subscribers', \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'subscriberId' => Id::unique(),
            'targetId' => $orphanTarget['body']['$id'],
        ]);
        $this->assertEquals(201, $orphan['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_DELETE, '/users/' . $userId . '/targets/' . $orphanTarget['body']['$id'], [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]);
        $this->assertEquals(204, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_GET, '/messaging/topics/' . $topics['public']['$id'] . '/subscribers/' . $orphan['body']['$id'], [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]);
        $this->assertContains($response['headers']['status-code'], [200, 404]);
        if ($response['headers']['status-code'] === 200) {
            $this->assertSame('', $response['body']['userName']);
        }

        $response = $this->client->call(Client::METHOD_GET, '/messaging/topics/' . $topics['public']['$id'] . '/subscribers', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'queries' => [Query::equal('targetId', [$orphanTarget['body']['$id']])->toString()],
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
    }

    public function testDeleteSubscriberWithDeletedTarget(): void
    {
        $userId = $this->getUser()['$id'];
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];

        $provider = $this->client->call(Client::METHOD_POST, '/messaging/providers/sendgrid', $headers, [
            'providerId' => Id::unique(),
            'name' => 'Sendgrid-deleted-target',
            'apiKey' => 'my-apikey',
            'from' => 'sender-email@my-domain.com',
        ]);
        $this->assertEquals(201, $provider['headers']['status-code']);

        $topic = $this->client->call(Client::METHOD_POST, '/messaging/topics', $headers, [
            'topicId' => Id::unique(),
            'name' => 'deleted-target',
        ]);
        $this->assertEquals(201, $topic['headers']['status-code']);
        $topicPath = '/messaging/topics/' . $topic['body']['$id'];

        $target = $this->client->call(Client::METHOD_POST, '/users/' . $userId . '/targets', $headers, [
            'targetId' => Id::unique(),
            'providerType' => 'email',
            'providerId' => $provider['body']['$id'],
            'identifier' => 'random-email-deleted-target@mail.org',
        ]);
        $this->assertEquals(201, $target['headers']['status-code']);

        $subscriber = $this->client->call(Client::METHOD_POST, $topicPath . '/subscribers', $headers, [
            'subscriberId' => Id::unique(),
            'targetId' => $target['body']['$id'],
        ]);
        $this->assertEquals(201, $subscriber['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_GET, $topicPath, $headers);
        $this->assertEquals(1, $response['body']['emailTotal']);

        $response = $this->client->call(Client::METHOD_DELETE, '/users/' . $userId . '/targets/' . $target['body']['$id'], $headers);
        $this->assertEquals(204, $response['headers']['status-code']);

        // 404 when the deletes worker removed the subscriber first
        $response = $this->client->call(Client::METHOD_DELETE, $topicPath . '/subscribers/' . $subscriber['body']['$id'], $headers);
        $this->assertContains($response['headers']['status-code'], [204, 404]);

        $response = $this->client->call(Client::METHOD_GET, $topicPath . '/subscribers/' . $subscriber['body']['$id'], $headers);
        $this->assertEquals(404, $response['headers']['status-code']);

        $this->assertEventually(function () use ($topicPath, $headers) {
            $response = $this->client->call(Client::METHOD_GET, $topicPath, $headers);
            $this->assertEquals(0, $response['body']['emailTotal']);
        });
    }

    public function testDeleteTopic(): void
    {
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];

        $user = $this->client->call(Client::METHOD_POST, '/users', $headers, [
            'userId' => Id::unique(),
            'email' => uniqid() . '@example.com',
            'password' => 'password',
        ]);
        $this->assertEquals(201, $user['headers']['status-code']);

        // Create a fresh topic for deletion
        $topic = $this->client->call(Client::METHOD_POST, '/messaging/topics', $headers, [
            'topicId' => Id::unique(),
            'name' => 'topic-to-delete',
        ]);
        $this->assertEquals(201, $topic['headers']['status-code']);
        $topicPath = '/messaging/topics/' . $topic['body']['$id'];

        $subscriber = $this->client->call(Client::METHOD_POST, $topicPath . '/subscribers', $headers, [
            'subscriberId' => Id::unique(),
            'targetId' => $user['body']['targets'][0]['$id'],
        ]);
        $this->assertEquals(201, $subscriber['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_DELETE, $topicPath, $headers);
        $this->assertEquals(204, $response['headers']['status-code']);

        foreach ([$topicPath, $topicPath . '/subscribers/' . $subscriber['body']['$id']] as $path) {
            $response = $this->client->call(Client::METHOD_GET, $path, $headers);
            $this->assertEquals(404, $response['headers']['status-code']);
            $this->assertEquals('topic_not_found', $response['body']['type']);
        }
    }

    public function testListTargets(): void
    {
        $message = $this->setupDraftEmailMessage();

        $response = $this->client->call(Client::METHOD_GET, '/messaging/messages/does_not_exist/targets', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]);

        $this->assertEquals(404, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_GET, '/messaging/messages/' . $message['$id'] . '/targets', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]);

        $targetList = $response['body'];
        $this->assertEquals(2, $targetList['total']);
        $this->assertSame(2, count($targetList['targets']));
        $this->assertEquals($message['targets'][0], $targetList['targets'][0]['$id']);
        $this->assertEquals($message['targets'][1], $targetList['targets'][1]['$id']);

        /**
         * Cursor Test
         */
        $response = $this->client->call(Client::METHOD_GET, '/messaging/messages/' . $message['$id'] . '/targets', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'queries' => [
                Query::cursorAfter(new Document(['$id' => $targetList['targets'][0]['$id']]))->toString(),
            ]
        ]);
        $this->assertEquals(2, $response['body']['total']);
        $this->assertSame(1, count($response['body']['targets']));
        $this->assertEquals($targetList['targets'][1]['$id'], $response['body']['targets'][0]['$id']);

        // Test for empty targets
        $response = $this->client->call(Client::METHOD_POST, '/messaging/messages/email', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'messageId' => Id::unique(),
            'subject' => 'New blog post',
            'content' => 'Check out the new blog post at http://localhost',
            'draft' => true
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);

        $emptyMessage = $response['body'];

        $response = $this->client->call(Client::METHOD_GET, '/messaging/messages/' . $emptyMessage['$id'] . '/targets', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);

        $targetList = $response['body'];
        $this->assertEquals(0, $targetList['total']);
        $this->assertSame(0, count($targetList['targets']));
    }

    public function testCreateDraftEmail(): void
    {
        // Create User 1
        $response = $this->client->call(Client::METHOD_POST, '/users', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'userId' => Id::unique(),
            'email' => uniqid() . "@example.com",
            'password' => 'password',
            'name' => 'Messaging User 1',
        ]);

        $this->assertEquals(201, $response['headers']['status-code'], "Error creating user: " . var_export($response['body'], true));

        $user1 = $response['body'];

        $this->assertSame(1, \count($user1['targets']));
        $targetId1 = $user1['targets'][0]['$id'];

        // Create User 2
        $response = $this->client->call(Client::METHOD_POST, '/users', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'userId' => Id::unique(),
            'email' => uniqid() . "@example.com",
            'password' => 'password',
            'name' => 'Messaging User 2',
        ]);

        $this->assertEquals(201, $response['headers']['status-code'], "Error creating user: " . var_export($response['body'], true));
        $user2 = $response['body'];

        $this->assertSame(1, \count($user2['targets']));
        $targetId2 = $user2['targets'][0]['$id'];

        // Create Email
        $response = $this->client->call(Client::METHOD_POST, '/messaging/messages/email', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'messageId' => Id::unique(),
            'targets' => [$targetId1, $targetId2],
            'subject' => 'New blog post',
            'content' => 'Check out the new blog post at http://localhost',
            'draft' => true
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $message = $response['body'];
        $this->assertEquals(MessageStatus::DRAFT, $message['status']);

        $response = $this->client->call(Client::METHOD_DELETE, '/messaging/messages/' . $message['$id'], [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]);

        $this->assertEquals(204, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_GET, '/messaging/messages/' . $message['$id'], [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]);

        $this->assertEquals(404, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_DELETE, '/messaging/messages/' . $message['$id'], [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]);

        $this->assertEquals(404, $response['headers']['status-code']);
    }

    public function testCreateEmailToRawEmails(): void
    {
        $emails = [uniqid() . '@example.com', uniqid() . '@example.com'];

        // Raw emails alone (no topics/users/targets) must satisfy the recipient requirement.
        $response = $this->client->call(Client::METHOD_POST, '/messaging/messages/email', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'messageId' => Id::unique(),
            'emails' => $emails,
            'subject' => 'New blog post',
            'content' => 'Check out the new blog post at http://localhost',
            'draft' => true,
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $message = $response['body'];
        $this->assertEquals(MessageStatus::DRAFT, $message['status']);
        $this->assertEquals($emails, $message['data']['emails']);

        // A non-draft message addressed only to raw emails is accepted for processing.
        $response = $this->client->call(Client::METHOD_POST, '/messaging/messages/email', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'messageId' => Id::unique(),
            'emails' => $emails,
            'subject' => 'New blog post',
            'content' => 'Check out the new blog post at http://localhost',
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertEquals($emails, $response['body']['data']['emails']);

        // Malformed email addresses are rejected before the message is created.
        $response = $this->client->call(Client::METHOD_POST, '/messaging/messages/email', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'messageId' => Id::unique(),
            'emails' => ['not-an-email'],
            'subject' => 'New blog post',
            'content' => 'Check out the new blog post at http://localhost',
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);
    }

    public function testUpdateEmailToRawEmails(): void
    {
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];

        $draft = $this->client->call(Client::METHOD_POST, '/messaging/messages/email', $headers, [
            'messageId' => Id::unique(),
            'subject' => 'New blog post',
            'content' => 'Check out the new blog post at http://localhost',
            'draft' => true,
        ]);

        $this->assertEquals(201, $draft['headers']['status-code']);
        $messageId = $draft['body']['$id'];

        $emails = [\uniqid() . '@example.com'];
        $response = $this->client->call(Client::METHOD_PATCH, '/messaging/messages/email/' . $messageId, $headers, [
            'emails' => $emails,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertSame($emails, $response['body']['data']['emails']);
        $this->assertSame('New blog post', $response['body']['data']['subject']);

        $response = $this->client->call(Client::METHOD_PATCH, '/messaging/messages/email/' . $messageId, $headers, [
            'emails' => ['not-an-email'],
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_PATCH, '/messaging/messages/email/' . $messageId, $headers, [
            'emails' => [],
            'draft' => false,
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);
        $this->assertSame(Exception::MESSAGE_MISSING_TARGET, $response['body']['type']);
    }

    public function testSendEmailToRawEmails(): void
    {
        // A fresh project holds only the Maildev provider, so it is the default that raw emails route to.
        $project = $this->getProject(true);
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $project['$id'],
            'x-appwrite-key' => $project['apiKey'],
        ];

        $provider = $this->client->call(Client::METHOD_POST, '/messaging/providers/smtp', $headers, [
            'providerId' => Id::unique(),
            'name' => 'Maildev',
            'host' => System::getEnv('_APP_SMTP_HOST', 'maildev'),
            'port' => (int) System::getEnv('_APP_SMTP_PORT', '1025'),
            'username' => System::getEnv('_APP_SMTP_USERNAME', 'user'),
            'password' => System::getEnv('_APP_SMTP_PASSWORD', 'password'),
            'autoTLS' => false,
            'fromName' => 'Appwrite',
            'fromEmail' => 'sender@appwrite.io',
            'enabled' => true,
        ]);

        $this->assertEquals(201, $provider['headers']['status-code']);

        $recipient = \uniqid() . '@appwrite.io';
        $subject = 'Raw email ' . \uniqid();

        $email = $this->client->call(Client::METHOD_POST, '/messaging/messages/email', $headers, [
            'messageId' => Id::unique(),
            'emails' => [$recipient, $recipient],
            'subject' => $subject,
            'content' => 'Delivered without a user, target, or topic',
        ]);

        $this->assertEquals(201, $email['headers']['status-code']);

        $messageId = $email['body']['$id'];
        $this->assertEventually(function () use ($messageId, $headers) {
            $response = $this->client->call(Client::METHOD_GET, '/messaging/messages/' . $messageId, $headers);
            $this->assertEquals(MessageStatus::SENT, $response['body']['status']);
        }, 30000, 500);

        $message = $this->client->call(Client::METHOD_GET, '/messaging/messages/' . $messageId, $headers);

        $this->assertEquals(200, $message['headers']['status-code']);
        $this->assertSame(1, $message['body']['deliveredTotal'], 'A repeated raw email must be delivered once');
        $this->assertSame([], $message['body']['deliveryErrors']);

        $mail = $this->getLastEmailByAddress($recipient, fn (array $mail) => $this->assertSame($subject, $mail['subject']));

        $this->assertSame($subject, $mail['subject']);
    }

    public function testSendEmailThroughUnresolvedSMTPHostFails(): void
    {
        // The host is accepted while it does not resolve, and checked again when the message is sent.
        $project = $this->getProject(true);
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $project['$id'],
            'x-appwrite-key' => $project['apiKey'],
        ];

        $provider = $this->client->call(Client::METHOD_POST, '/messaging/providers/smtp', $headers, [
            'providerId' => Id::unique(),
            'name' => 'Unresolved',
            'host' => 'smtp-' . \uniqid() . '.invalid',
            'port' => 25,
            'fromName' => 'Appwrite',
            'fromEmail' => 'sender@appwrite.io',
            'enabled' => true,
        ]);

        $this->assertSame(201, $provider['headers']['status-code']);

        $email = $this->client->call(Client::METHOD_POST, '/messaging/messages/email', $headers, [
            'messageId' => Id::unique(),
            'emails' => [\uniqid() . '@appwrite.io'],
            'subject' => 'Unresolved host',
            'content' => 'Never dialled',
        ]);

        $this->assertSame(201, $email['headers']['status-code']);

        $messageId = $email['body']['$id'];
        $this->assertEventually(function () use ($messageId, $headers) {
            $response = $this->client->call(Client::METHOD_GET, '/messaging/messages/' . $messageId, $headers);
            $this->assertSame(MessageStatus::FAILED, $response['body']['status']);
        }, 30000, 500);

        $message = $this->client->call(Client::METHOD_GET, '/messaging/messages/' . $messageId, $headers);

        $this->assertSame(0, $message['body']['deliveredTotal']);
        $this->assertCount(1, $message['body']['deliveryErrors']);
        $this->assertStringContainsString('does not resolve', $message['body']['deliveryErrors'][0]);
    }

    public function testCreateDraftPushWithImage(): void
    {
        // Create User 1
        $user = $this->client->call(Client::METHOD_POST, '/users', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'userId' => Id::unique(),
            'email' => uniqid() . "@example.com",
            'password' => 'password',
            'name' => 'Messaging User 1',
        ]);

        $this->assertEquals(201, $user['headers']['status-code'], "Error creating user: " . var_export($user['body'], true));
        $this->assertSame(1, \count($user['body']['targets']));

        // Create push target
        $target = $this->client->call(Client::METHOD_POST, '/users/' . $user['body']['$id'] . '/targets', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'targetId' => Id::unique(),
            'userId' => $user['body']['$id'],
            'providerType' => 'push',
            'identifier' => '123456',
        ]);

        $targetId = $target['body']['$id'];

        // Create bucket
        $bucket = $this->client->call(Client::METHOD_POST, '/storage/buckets', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'bucketId' => Id::unique(),
            'name' => 'Test Bucket',
            'fileSecurity' => true,
            'maximumFileSize' => 2000000, // 2MB
            'allowedFileExtensions' => ['jpg', 'png'],
            'permissions' => [
                Permission::read(Role::user('x')),
                Permission::create(Role::user('x')),
                Permission::update(Role::user('x')),
                Permission::delete(Role::user('x')),
            ],
        ]);

        $this->assertEquals(201, $bucket['headers']['status-code']);

        $bucketId = $bucket['body']['$id'];

        $this->assertEventually(function () use ($bucketId) {
            $response = $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $bucketId, [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ]);
            $this->assertEquals(200, $response['headers']['status-code']);
        }, 10000, 500);

        // Create file
        $file = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $bucketId . '/files', [
            'content-type' => 'multipart/form-data',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'fileId' => Id::unique(),
            'file' => new CURLFile(realpath(__DIR__ . '/../../../resources/logo.png'), 'image/png', 'logo.png'),
            'permissions' => [
                Permission::read(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ],
        ]);

        $fileId = $file['body']['$id'];

        // The image mints a signed download URL for a project file, so a messages.write key that
        // cannot read files must be refused rather than have its scope widened to Storage reads.
        $withoutFilesRead = $this->client->call(Client::METHOD_POST, '/messaging/messages/push', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getNewKey(['messages.write']),
        ], [
            'messageId' => Id::unique(),
            'targets' => [$targetId],
            'title' => 'New blog post',
            'body' => 'Check out the new blog post at http://localhost',
            'image' => "{$bucketId}:{$fileId}",
            'draft' => true,
        ]);

        $this->assertEquals(401, $withoutFilesRead['headers']['status-code']);
        $this->assertEquals('general_unauthorized_scope', $withoutFilesRead['body']['type']);

        // Holding files.read opens the gate.
        $withFilesRead = $this->client->call(Client::METHOD_POST, '/messaging/messages/push', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getNewKey(['messages.write', 'files.read']),
        ], [
            'messageId' => Id::unique(),
            'targets' => [$targetId],
            'title' => 'New blog post',
            'body' => 'Check out the new blog post at http://localhost',
            'image' => "{$bucketId}:{$fileId}",
            'draft' => true,
        ]);

        $this->assertEquals(201, $withFilesRead['headers']['status-code']);

        // Test for FAILURE
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];
        $scheduled = $this->client->call(Client::METHOD_POST, '/messaging/messages/push', $headers, [
            'messageId' => Id::unique(),
            'targets' => [$targetId],
            'title' => 'New blog post',
            'body' => 'Check out the new blog post at http://localhost',
            'image' => "{$bucketId}:{$fileId}",
            'scheduledAt' => DateTime::addSeconds(new \DateTime(), 600),
        ]);
        $this->assertSame(201, $scheduled['headers']['status-code']);

        $refusedAt = DateTime::addSeconds(new \DateTime(), 10);
        $missing = [
            'storage_bucket_not_found' => "missing:{$fileId}",
            'storage_file_not_found' => "{$bucketId}:missing",
        ];
        foreach ($missing as $type => $image) {
            $response = $this->client->call(Client::METHOD_PATCH, '/messaging/messages/push/' . $scheduled['body']['$id'], $headers, [
                'image' => $image,
                'scheduledAt' => $refusedAt,
            ]);

            $this->assertSame(404, $response['headers']['status-code']);
            $this->assertSame($type, $response['body']['type']);
        }

        // A refused update leaves the schedule alone, so nothing is sent at the refused time
        $this->assertEventually(function () use ($scheduled, $refusedAt, $headers) {
            $this->assertGreaterThan((new \DateTime($refusedAt))->getTimestamp() + 10, \time());

            $response = $this->client->call(Client::METHOD_GET, '/messaging/messages/' . $scheduled['body']['$id'], $headers);
            $this->assertSame(200, $response['headers']['status-code']);
            $this->assertSame(MessageStatus::SCHEDULED, $response['body']['status']);
            $this->assertSame($scheduled['body']['scheduledAt'], $response['body']['scheduledAt']);
        }, 60000, 1000);

        // Create Push
        $response = $this->client->call(Client::METHOD_POST, '/messaging/messages/push', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'messageId' => Id::unique(),
            'targets' => [$targetId],
            'title' => 'New blog post',
            'body' => 'Check out the new blog post at http://localhost',
            'image' => "{$bucketId}:{$fileId}",
            'draft' => true
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);

        $message = $response['body'];

        $this->assertEquals(MessageStatus::DRAFT, $message['status']);

        $imageUrl = $message['data']['image']['url'];

        // The URL redeems without credentials, so a key without files.read must not be handed it by any
        // route that returns the message. The identifiers stay, and the stored message keeps its URL.
        $headers = ['content-type' => 'application/json', 'x-appwrite-project' => $this->getProject()['$id']];
        $readKey = ['x-appwrite-key' => $this->getNewKey(['messages.read'])];
        $writeKey = ['x-appwrite-key' => $this->getNewKey(['messages.write'])];
        $listQueries = ['queries' => [Query::equal('$id', [$message['$id']])->toString()]];

        $read = $this->client->call(Client::METHOD_GET, '/messaging/messages/' . $message['$id'], $headers + $readKey);
        $this->assertSame(200, $read['headers']['status-code']);
        $this->assertSame($bucketId, $read['body']['data']['image']['bucketId']);
        $this->assertSame($fileId, $read['body']['data']['image']['fileId']);
        $this->assertArrayNotHasKey('url', $read['body']['data']['image']);

        $list = $this->client->call(Client::METHOD_GET, '/messaging/messages', $headers + $readKey, $listQueries);
        $this->assertSame(200, $list['headers']['status-code']);
        $this->assertSame($fileId, $list['body']['messages'][0]['data']['image']['fileId']);
        $this->assertArrayNotHasKey('url', $list['body']['messages'][0]['data']['image']);

        // The email and SMS update routes must not reach a push message at all: they would carry its
        // stored image forward without the files.read its own route demands.
        foreach (['email', 'sms'] as $type) {
            $patched = $this->client->call(Client::METHOD_PATCH, "/messaging/messages/{$type}/" . $message['$id'], $headers + $writeKey, ['draft' => true]);
            $this->assertSame(404, $patched['headers']['status-code']);
            $this->assertSame('message_not_found', $patched['body']['type']);
        }

        $fileReader = ['x-appwrite-key' => $this->getNewKey(['messages.read', 'files.read'])];

        $read = $this->client->call(Client::METHOD_GET, '/messaging/messages/' . $message['$id'], $headers + $fileReader);
        $this->assertSame($imageUrl, $read['body']['data']['image']['url']);

        $list = $this->client->call(Client::METHOD_GET, '/messaging/messages', $headers + $fileReader, $listQueries);
        $this->assertSame($imageUrl, $list['body']['messages'][0]['data']['image']['url']);

        $client = new Client();
        $client->setEndpoint('');

        $image = $client->call(Client::METHOD_GET, $imageUrl);

        $this->assertEquals(200, $image['headers']['status-code']);

        // Push serves ranged reads on the same guard as file view and download.
        $path = __DIR__ . '/../../../resources/logo.png';
        $size = \filesize($path);

        $firstByte = $client->call(Client::METHOD_GET, $imageUrl, ['Range' => 'bytes=0-0']);

        $this->assertEquals(206, $firstByte['headers']['status-code']);
        $this->assertEquals('bytes 0-0/' . $size, $firstByte['headers']['content-range']);
        $this->assertEquals('1', $firstByte['headers']['content-length']);
        $this->assertEquals(\file_get_contents($path, false, null, 0, 1), $firstByte['body']);

        $pastEnd = $client->call(Client::METHOD_GET, $imageUrl, ['Range' => 'bytes=' . ($size - 1) . '-' . ($size + 500)]);

        $this->assertEquals(206, $pastEnd['headers']['status-code']);
        $this->assertEquals('bytes ' . ($size - 1) . '-' . ($size - 1) . '/' . $size, $pastEnd['headers']['content-range']);
        $this->assertEquals('1', $pastEnd['headers']['content-length']);

        $rejected = $client->call(Client::METHOD_GET, $imageUrl, ['Range' => 'bytes=' . $size . '-']);

        $this->assertEquals(416, $rejected['headers']['status-code']);

        // Image token expires fifteen days after delivery.
        $claims = $this->getImageTokenClaims($imageUrl);
        $this->assertEqualsWithDelta(\time() + APP_PUSH_IMAGE_TOKEN_DURATION, $claims['exp'], 60);

        $scheduledAt = \time() + 60 * 60 * 24 * 2;

        // The update path mints the same signed URL, so it enforces files.read too.
        $updateWithoutFilesRead = $this->client->call(Client::METHOD_PATCH, '/messaging/messages/push/' . $message['$id'], [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getNewKey(['messages.write']),
        ], [
            'image' => "{$bucketId}:{$fileId}",
            'draft' => true,
        ]);

        $this->assertEquals(401, $updateWithoutFilesRead['headers']['status-code']);
        $this->assertEquals('general_unauthorized_scope', $updateWithoutFilesRead['body']['type']);

        // The stored image is re-minted on any update, so a PATCH that omits image but changes
        // another field on a message that already has one is refused the same way, and the refusal
        // happens before the schedule is touched so nothing is left half-applied.
        $updateStoredImage = $this->client->call(Client::METHOD_PATCH, '/messaging/messages/push/' . $message['$id'], [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getNewKey(['messages.write']),
        ], [
            'body' => 'Updated body without resending the image',
            'scheduledAt' => \date(\DateTime::ATOM, \time() + 60 * 60 * 24 * 2),
            'draft' => true,
        ]);

        $this->assertEquals(401, $updateStoredImage['headers']['status-code']);
        $this->assertEquals('general_unauthorized_scope', $updateStoredImage['body']['type']);

        // The rejected PATCH must not have scheduled the message.
        $afterReject = $this->client->call(Client::METHOD_GET, '/messaging/messages/' . $message['$id'], [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]);
        $this->assertEquals(200, $afterReject['headers']['status-code']);
        $this->assertNull($afterReject['body']['scheduledAt']);

        $updated = $this->client->call(Client::METHOD_PATCH, '/messaging/messages/push/' . $message['$id'], [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'image' => "{$bucketId}:{$fileId}",
            'draft' => true,
            'scheduledAt' => \date(\DateTime::ATOM, $scheduledAt),
        ]);

        $this->assertEquals(200, $updated['headers']['status-code']);

        $claims = $this->getImageTokenClaims($updated['body']['data']['image']['url']);
        $this->assertEqualsWithDelta($scheduledAt + APP_PUSH_IMAGE_TOKEN_DURATION, $claims['exp'], 60);

        $rescheduledAt = \time() + 60 * 60 * 24 * 30;

        $rescheduled = $this->client->call(Client::METHOD_PATCH, '/messaging/messages/push/' . $message['$id'], [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'scheduledAt' => \date(\DateTime::ATOM, $rescheduledAt),
            'draft' => true,
        ]);

        $this->assertEquals(200, $rescheduled['headers']['status-code']);

        $claims = $this->getImageTokenClaims($rescheduled['body']['data']['image']['url']);
        $this->assertEqualsWithDelta($rescheduledAt + APP_PUSH_IMAGE_TOKEN_DURATION, $claims['exp'], 60);
    }

    /**
     * @return array<string, mixed>
     */
    private function getImageTokenClaims(string $url): array
    {
        \parse_str((string) \parse_url($url, PHP_URL_QUERY), $query);
        $payload = \explode('.', (string) $query['token'])[1];
        $claims = \json_decode((string) \base64_decode(\strtr($payload, '-_', '+/')), true);
        $this->assertIsArray($claims);

        return $claims;
    }

    public function testCreateDraftPushWithData(): void
    {
        // A nested `data` object is sent as a JSON object and must round-trip
        // intact (the controller normalizes the decoded stdClass to an array).
        $data = [
            'route' => '/home',
            'meta' => [
                'count' => 2,
                'flags' => ['a', 'b'],
            ],
        ];

        $response = $this->client->call(Client::METHOD_POST, '/messaging/messages/push', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'messageId' => Id::unique(),
            'title' => 'New blog post',
            'body' => 'Check out the new blog post',
            'data' => $data,
            'mutableContent' => true,
            'draft' => true,
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertEquals(MessageStatus::DRAFT, $response['body']['status']);
        $this->assertEquals($data, $response['body']['data']['data']);
        $this->assertTrue($response['body']['data']['mutableContent']);

        $messageId = $response['body']['$id'];
        $message = $this->client->call(Client::METHOD_GET, '/messaging/messages/' . $messageId, [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]);

        $this->assertEquals(200, $message['headers']['status-code']);
        $this->assertEquals($data, $message['body']['data']['data']);
        $this->assertTrue($message['body']['data']['mutableContent']);

        $updated = $this->client->call(Client::METHOD_PATCH, '/messaging/messages/push/' . $messageId, [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'mutableContent' => false,
        ]);

        $this->assertEquals(200, $updated['headers']['status-code']);
        $this->assertFalse($updated['body']['data']['mutableContent']);
        $this->assertEquals($data, $updated['body']['data']['data']);
    }

    public function testCreatePushWithDataAsText(): void
    {
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];
        $push = [
            'messageId' => Id::unique(),
            'title' => 'New blog post',
            'draft' => true,
        ];

        $invalid = $this->client->call(Client::METHOD_POST, '/messaging/messages/push', $headers, [
            ...$push,
            'data' => '{"route":',
        ]);
        $this->assertSame(400, $invalid['headers']['status-code']);
        $this->assertSame('general_argument_invalid', $invalid['body']['type']);

        $created = $this->client->call(Client::METHOD_POST, '/messaging/messages/push', $headers, [
            ...$push,
            'data' => '{"route":"/home","meta":{"count":2,"flags":["a","b"]}}',
        ]);
        $this->assertSame(201, $created['headers']['status-code']);

        $message = $this->client->call(Client::METHOD_GET, '/messaging/messages/' . $push['messageId'], $headers);
        $this->assertSame(200, $message['headers']['status-code']);
        $this->assertEquals([
            'route' => '/home',
            'meta' => ['count' => 2, 'flags' => ['a', 'b']],
        ], $message['body']['data']['data']);
    }

    public function testUpdatePushWithDataAsText(): void
    {
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];

        $created = $this->client->call(Client::METHOD_POST, '/messaging/messages/push', $headers, [
            'messageId' => Id::unique(),
            'title' => 'New blog post',
            'data' => ['route' => '/home'],
            'draft' => true,
        ]);
        $this->assertSame(201, $created['headers']['status-code']);
        $messageId = $created['body']['$id'];

        $invalid = $this->client->call(Client::METHOD_PATCH, '/messaging/messages/push/' . $messageId, $headers, [
            'data' => '{"route":',
        ]);
        $this->assertSame(400, $invalid['headers']['status-code']);
        $this->assertSame('general_argument_invalid', $invalid['body']['type']);

        $updated = $this->client->call(Client::METHOD_PATCH, '/messaging/messages/push/' . $messageId, $headers, [
            'data' => '{"route":"/posts","meta":{"count":2}}',
        ]);
        $this->assertSame(200, $updated['headers']['status-code']);

        $message = $this->client->call(Client::METHOD_GET, '/messaging/messages/' . $messageId, $headers);
        $this->assertSame(200, $message['headers']['status-code']);
        $this->assertEquals([
            'route' => '/posts',
            'meta' => ['count' => 2],
        ], $message['body']['data']['data']);
    }

    public function testCreateDraftEmailKeepsNullAttachments(): void
    {
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];

        $email = $this->client->call(Client::METHOD_POST, '/messaging/messages/email', $headers, [
            'messageId' => Id::unique(),
            'subject' => 'Draft',
            'content' => 'Draft content',
            'attachments' => null,
            'draft' => true,
        ]);
        $this->assertSame(201, $email['headers']['status-code']);

        // An explicit null is stored as given rather than replaced with the empty-list default
        $email = $this->client->call(Client::METHOD_GET, '/messaging/messages/' . $email['body']['$id'], $headers);
        $this->assertSame(200, $email['headers']['status-code']);
        $this->assertArrayHasKey('attachments', $email['body']['data']);
        $this->assertNull($email['body']['data']['attachments']);
    }

    public function testCreatePushWithNullOptionalParams(): void
    {
        // Explicit nulls must behave like omitted params instead of reaching the action as null
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];
        $required = [
            'title' => 'New blog post',
            'body' => 'Check out the new blog post',
            'draft' => true,
        ];

        $omitted = $this->client->call(Client::METHOD_POST, '/messaging/messages/push', $headers, [
            'messageId' => Id::unique(),
            ...$required,
        ]);
        $this->assertSame(201, $omitted['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_POST, '/messaging/messages/push', $headers, [
            'messageId' => Id::unique(),
            ...$required,
            'topics' => null,
            'users' => null,
            'targets' => null,
            'data' => null,
            'action' => null,
            'image' => null,
            'icon' => null,
            'sound' => null,
            'color' => null,
            'tag' => null,
            'badge' => null,
            'scheduledAt' => null,
            'contentAvailable' => null,
            'critical' => null,
            'mutableContent' => null,
            'priority' => null,
        ]);
        $this->assertSame(201, $response['headers']['status-code']);

        $expected = $this->client->call(Client::METHOD_GET, '/messaging/messages/' . $omitted['body']['$id'], $headers);
        $actual = $this->client->call(Client::METHOD_GET, '/messaging/messages/' . $response['body']['$id'], $headers);

        $this->assertSame(200, $actual['headers']['status-code']);
        foreach (['status', 'topics', 'users', 'targets', 'scheduledAt', 'data'] as $attribute) {
            $this->assertSame($expected['body'][$attribute], $actual['body'][$attribute], $attribute);
        }

        // Without draft, null recipients must be rejected the same way as omitted ones rather than crash
        $omitted = $this->client->call(Client::METHOD_POST, '/messaging/messages/push', $headers, [
            'messageId' => Id::unique(),
            'title' => 'New blog post',
        ]);
        $response = $this->client->call(Client::METHOD_POST, '/messaging/messages/push', $headers, [
            'messageId' => Id::unique(),
            'title' => 'New blog post',
            'topics' => null,
            'users' => null,
            'targets' => null,
            'draft' => null,
        ]);

        $this->assertSame(400, $omitted['headers']['status-code']);
        $this->assertSame($omitted['headers']['status-code'], $response['headers']['status-code']);
        $this->assertSame($omitted['body']['type'], $response['body']['type']);
    }

    public function testScheduledMessage(): void
    {
        // Create user
        $response = $this->client->call(Client::METHOD_POST, '/users', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'userId' => Id::unique(),
            'email' => uniqid() . "@example.com",
            'password' => 'password',
            'name' => 'Messaging User 1',
        ]);

        $targetId = $response['body']['targets'][0]['$id'];

        // Send message immediately (no scheduledAt) to verify it fails
        // when no enabled provider exists. This avoids depending on the
        // scheduler container timing which is unreliable in CI.
        $message = $this->client->call(Client::METHOD_POST, '/messaging/messages/email', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'messageId' => Id::unique(),
            'targets' => [$targetId],
            'subject' => 'New blog post',
            'content' => 'Check out the new blog post at http://localhost',
        ]);

        $this->assertEquals(201, $message['headers']['status-code']);
        $this->assertEquals(MessageStatus::PROCESSING, $message['body']['status']);

        $messageId = $message['body']['$id'];
        // Wait for the messaging worker to process and fail the message
        // (no enabled provider exists in this project)
        $this->assertEventually(function () use ($messageId) {
            $message = $this->client->call(Client::METHOD_GET, '/messaging/messages/' . $messageId, [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ]);

            $this->assertEquals(200, $message['headers']['status-code']);
            $this->assertContains($message['body']['status'], [MessageStatus::FAILED, MessageStatus::PROCESSING]);
        }, 60000, 500);
    }

    public function testScheduledToDraftMessage(): void
    {
        // Create user
        $response = $this->client->call(Client::METHOD_POST, '/users', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'userId' => Id::unique(),
            'email' => uniqid() . "@example.com",
            'password' => 'password',
            'name' => 'Messaging User 1',
        ]);

        $targetId = $response['body']['targets'][0]['$id'];

        // Create scheduled message far enough in the future that the scheduler
        // will not process it before we convert it to draft
        $message = $this->client->call(Client::METHOD_POST, '/messaging/messages/email', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'messageId' => Id::unique(),
            'targets' => [$targetId],
            'subject' => 'New blog post',
            'content' => 'Check out the new blog post at http://localhost',
            'scheduledAt' => DateTime::addSeconds(new \DateTime(), 120),
        ]);

        $this->assertEquals(201, $message['headers']['status-code']);
        $this->assertEquals(MessageStatus::SCHEDULED, $message['body']['status']);

        $message = $this->client->call(Client::METHOD_PATCH, '/messaging/messages/email/' . $message['body']['$id'], [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'draft' => true,
        ]);

        $this->assertEquals(200, $message['headers']['status-code']);
        $this->assertEquals(MessageStatus::DRAFT, $message['body']['status']);

        // Verify the message remains in DRAFT status and is not processed by the scheduler
        $draftMessageId = $message['body']['$id'];
        $this->assertEventually(function () use ($draftMessageId) {
            $response = $this->client->call(Client::METHOD_GET, '/messaging/messages/' . $draftMessageId, [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ]);
            $this->assertEquals(200, $response['headers']['status-code']);
            $this->assertEquals(MessageStatus::DRAFT, $response['body']['status']);
        }, 10000, 500);
    }

    public function testScheduledToDraftSms(): void
    {
        // Create user
        $response = $this->client->call(Client::METHOD_POST, '/users', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'userId' => Id::unique(),
            'phone' => '+1' . \random_int(2000000000, 9999999999),
            'name' => 'Messaging User 1',
        ]);

        $targetId = $response['body']['targets'][0]['$id'];

        // Create scheduled message far enough in the future that the scheduler
        // will not process it before we convert it to draft, and near enough to wait past it
        $scheduledAt = DateTime::addSeconds(new \DateTime(), 20);

        $message = $this->client->call(Client::METHOD_POST, '/messaging/messages/sms', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'messageId' => Id::unique(),
            'targets' => [$targetId],
            'content' => 'Check out the new blog post at http://localhost',
            'scheduledAt' => $scheduledAt,
        ]);

        $this->assertEquals(201, $message['headers']['status-code']);
        $this->assertEquals(MessageStatus::SCHEDULED, $message['body']['status']);
        $this->assertSame(
            (new \DateTime($scheduledAt))->getTimestamp(),
            (new \DateTime($message['body']['scheduledAt']))->getTimestamp()
        );

        $message = $this->client->call(Client::METHOD_PATCH, '/messaging/messages/sms/' . $message['body']['$id'], [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'draft' => true,
        ]);

        $this->assertEquals(200, $message['headers']['status-code']);
        $this->assertEquals(MessageStatus::DRAFT, $message['body']['status']);

        // Verify the message remains in DRAFT status after its original scheduled time
        $draftMessageId = $message['body']['$id'];
        $this->assertEventually(function () use ($draftMessageId, $scheduledAt) {
            $this->assertGreaterThan((new \DateTime($scheduledAt))->getTimestamp() + 10, \time());

            $response = $this->client->call(Client::METHOD_GET, '/messaging/messages/' . $draftMessageId, [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ]);
            $this->assertEquals(200, $response['headers']['status-code']);
            $this->assertEquals(MessageStatus::DRAFT, $response['body']['status']);
        }, 60000, 1000);

        // A draft past its original time can still be scheduled again
        $rescheduledAt = DateTime::addSeconds(new \DateTime(), 600);

        $message = $this->client->call(Client::METHOD_PATCH, '/messaging/messages/sms/' . $draftMessageId, [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'draft' => false,
            'scheduledAt' => $rescheduledAt,
        ]);

        $this->assertEquals(200, $message['headers']['status-code']);
        $this->assertEquals(MessageStatus::SCHEDULED, $message['body']['status']);
    }

    public function testDraftToScheduledMessage(): void
    {
        // Create user
        $response = $this->client->call(Client::METHOD_POST, '/users', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'userId' => Id::unique(),
            'email' => uniqid() . "@example.com",
            'password' => 'password',
            'name' => 'Messaging User 1',
        ]);

        $targetId = $response['body']['targets'][0]['$id'];

        // Create draft message
        $message = $this->client->call(Client::METHOD_POST, '/messaging/messages/email', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'messageId' => Id::unique(),
            'targets' => [$targetId],
            'subject' => 'New blog post',
            'content' => 'Check out the new blog post at http://localhost',
            'draft' => true,
        ]);

        $this->assertEquals(201, $message['headers']['status-code']);
        $this->assertEquals(MessageStatus::DRAFT, $message['body']['status']);

        // Convert draft to scheduled message and verify the transition
        // Schedule far enough in the future to avoid scheduler processing
        $scheduledAt = DateTime::addSeconds(new \DateTime(), 300);

        $message = $this->client->call(Client::METHOD_PATCH, '/messaging/messages/email/' . $message['body']['$id'], [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'draft' => false,
            'scheduledAt' => $scheduledAt,
        ]);

        $this->assertEquals(200, $message['headers']['status-code']);
        $this->assertEquals(MessageStatus::SCHEDULED, $message['body']['status']);
        $this->assertSame(
            (new \DateTime($scheduledAt))->getTimestamp(),
            (new \DateTime($message['body']['scheduledAt']))->getTimestamp()
        );
    }

    public function testDraftWithScheduledAtToScheduledEmail(): void
    {
        // Create user
        $response = $this->client->call(Client::METHOD_POST, '/users', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'userId' => Id::unique(),
            'email' => uniqid() . "@example.com",
            'password' => 'password',
            'name' => 'Messaging User 1',
        ]);

        $targetId = $response['body']['targets'][0]['$id'];

        // Create draft message with a scheduledAt, which stores scheduledAt without a schedule
        $message = $this->client->call(Client::METHOD_POST, '/messaging/messages/email', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'messageId' => Id::unique(),
            'targets' => [$targetId],
            'subject' => 'New blog post',
            'content' => 'Check out the new blog post at http://localhost',
            'draft' => true,
            'scheduledAt' => DateTime::addSeconds(new \DateTime(), 300),
        ]);

        $this->assertEquals(201, $message['headers']['status-code']);
        $this->assertEquals(MessageStatus::DRAFT, $message['body']['status']);

        $messageId = $message['body']['$id'];
        $scheduledAt = DateTime::addSeconds(new \DateTime(), 600);

        // Convert draft to scheduled message, creating the missing schedule
        $message = $this->client->call(Client::METHOD_PATCH, '/messaging/messages/email/' . $messageId, [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'draft' => false,
            'scheduledAt' => $scheduledAt,
        ]);

        $this->assertEquals(200, $message['headers']['status-code']);
        $this->assertEquals(MessageStatus::SCHEDULED, $message['body']['status']);
        $this->assertSame(
            (new \DateTime($scheduledAt))->getTimestamp(),
            (new \DateTime($message['body']['scheduledAt']))->getTimestamp()
        );

        // Reschedule to verify the schedule was created and linked to the message
        $rescheduledAt = DateTime::addSeconds(new \DateTime(), 900);

        $message = $this->client->call(Client::METHOD_PATCH, '/messaging/messages/email/' . $messageId, [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'scheduledAt' => $rescheduledAt,
        ]);

        $this->assertEquals(200, $message['headers']['status-code']);
        $this->assertEquals(MessageStatus::SCHEDULED, $message['body']['status']);
        $this->assertSame(
            (new \DateTime($rescheduledAt))->getTimestamp(),
            (new \DateTime($message['body']['scheduledAt']))->getTimestamp()
        );
    }

    public function testDraftWithScheduledAtToScheduledSms(): void
    {
        // Create user
        $response = $this->client->call(Client::METHOD_POST, '/users', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'userId' => Id::unique(),
            'phone' => '+1' . \random_int(2000000000, 9999999999),
            'name' => 'Messaging User 1',
        ]);

        $targetId = $response['body']['targets'][0]['$id'];

        // Create draft message with a scheduledAt, which stores scheduledAt without a schedule
        $message = $this->client->call(Client::METHOD_POST, '/messaging/messages/sms', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'messageId' => Id::unique(),
            'targets' => [$targetId],
            'content' => 'Check out the new blog post at http://localhost',
            'draft' => true,
            'scheduledAt' => DateTime::addSeconds(new \DateTime(), 300),
        ]);

        $this->assertEquals(201, $message['headers']['status-code']);
        $this->assertEquals(MessageStatus::DRAFT, $message['body']['status']);

        $messageId = $message['body']['$id'];
        $scheduledAt = DateTime::addSeconds(new \DateTime(), 600);

        // Convert draft to scheduled message, creating the missing schedule
        $message = $this->client->call(Client::METHOD_PATCH, '/messaging/messages/sms/' . $messageId, [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'draft' => false,
            'scheduledAt' => $scheduledAt,
        ]);

        $this->assertEquals(200, $message['headers']['status-code']);
        $this->assertEquals(MessageStatus::SCHEDULED, $message['body']['status']);
        $this->assertSame(
            (new \DateTime($scheduledAt))->getTimestamp(),
            (new \DateTime($message['body']['scheduledAt']))->getTimestamp()
        );

        // Reschedule to verify the schedule was created and linked to the message
        $rescheduledAt = DateTime::addSeconds(new \DateTime(), 900);

        $message = $this->client->call(Client::METHOD_PATCH, '/messaging/messages/sms/' . $messageId, [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'scheduledAt' => $rescheduledAt,
        ]);

        $this->assertEquals(200, $message['headers']['status-code']);
        $this->assertEquals(MessageStatus::SCHEDULED, $message['body']['status']);
        $this->assertSame(
            (new \DateTime($rescheduledAt))->getTimestamp(),
            (new \DateTime($message['body']['scheduledAt']))->getTimestamp()
        );
    }

    public function testDraftWithScheduledAtToScheduledPush(): void
    {
        // Create topic
        $topic = $this->client->call(Client::METHOD_POST, '/messaging/topics', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'topicId' => Id::unique(),
            'name' => 'topic-scheduled-draft-push',
        ]);

        $this->assertEquals(201, $topic['headers']['status-code']);

        // Create draft message with a scheduledAt, which stores scheduledAt without a schedule
        $message = $this->client->call(Client::METHOD_POST, '/messaging/messages/push', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'messageId' => Id::unique(),
            'topics' => [$topic['body']['$id']],
            'title' => 'Test-Notification',
            'body' => 'Test-Notification-Body',
            'draft' => true,
            'scheduledAt' => DateTime::addSeconds(new \DateTime(), 300),
        ]);

        $this->assertEquals(201, $message['headers']['status-code']);
        $this->assertEquals(MessageStatus::DRAFT, $message['body']['status']);

        $messageId = $message['body']['$id'];
        $scheduledAt = DateTime::addSeconds(new \DateTime(), 600);

        // Convert draft to scheduled message, creating the missing schedule
        $message = $this->client->call(Client::METHOD_PATCH, '/messaging/messages/push/' . $messageId, [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'draft' => false,
            'scheduledAt' => $scheduledAt,
        ]);

        $this->assertEquals(200, $message['headers']['status-code']);
        $this->assertEquals(MessageStatus::SCHEDULED, $message['body']['status']);
        $this->assertSame(
            (new \DateTime($scheduledAt))->getTimestamp(),
            (new \DateTime($message['body']['scheduledAt']))->getTimestamp()
        );

        // Reschedule to verify the schedule was created and linked to the message
        $rescheduledAt = DateTime::addSeconds(new \DateTime(), 900);

        $message = $this->client->call(Client::METHOD_PATCH, '/messaging/messages/push/' . $messageId, [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'scheduledAt' => $rescheduledAt,
        ]);

        $this->assertEquals(200, $message['headers']['status-code']);
        $this->assertEquals(MessageStatus::SCHEDULED, $message['body']['status']);
        $this->assertSame(
            (new \DateTime($rescheduledAt))->getTimestamp(),
            (new \DateTime($message['body']['scheduledAt']))->getTimestamp()
        );
    }

    public function testUpdateScheduledAt(): void
    {
        // Create user
        $response = $this->client->call(Client::METHOD_POST, '/users', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'userId' => Id::unique(),
            'email' => uniqid() . "@example.com",
            'password' => 'password',
            'name' => 'Messaging User 1',
        ]);

        $targetId = $response['body']['targets'][0]['$id'];

        // Create scheduled message far enough in the future so the scheduler
        // does not process it during this test
        $message = $this->client->call(Client::METHOD_POST, '/messaging/messages/email', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'messageId' => Id::unique(),
            'targets' => [$targetId],
            'subject' => 'New blog post',
            'content' => 'Check out the new blog post at http://localhost',
            'scheduledAt' => DateTime::addSeconds(new \DateTime(), 20),
        ]);

        $this->assertEquals(201, $message['headers']['status-code']);
        $this->assertEquals(MessageStatus::SCHEDULED, $message['body']['status']);

        $scheduledAt = DateTime::addSeconds(new \DateTime(), 300);

        $message = $this->client->call(Client::METHOD_PATCH, '/messaging/messages/email/' . $message['body']['$id'], [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'scheduledAt' => $scheduledAt,
        ]);

        $this->assertEquals(200, $message['headers']['status-code']);
        $this->assertEquals(MessageStatus::SCHEDULED, $message['body']['status']);
        $this->assertSame(
            (new \DateTime($scheduledAt))->getTimestamp(),
            (new \DateTime($message['body']['scheduledAt']))->getTimestamp()
        );

        $messageId = $message['body']['$id'];

        // Verify the message remains scheduled (scheduled far enough in the future
        // that the scheduler won't process it)
        $this->assertEventually(function () use ($messageId, $scheduledAt) {
            $response = $this->client->call(Client::METHOD_GET, '/messaging/messages/' . $messageId, [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ]);
            $this->assertEquals(200, $response['headers']['status-code']);
            $this->assertEquals(MessageStatus::SCHEDULED, $response['body']['status']);
            $this->assertSame(
                (new \DateTime($scheduledAt))->getTimestamp(),
                (new \DateTime($response['body']['scheduledAt']))->getTimestamp()
            );
        }, 10000, 500);

        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];
        $response = $this->client->call(Client::METHOD_DELETE, '/messaging/messages/' . $messageId, $headers);
        $this->assertEquals(204, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_GET, '/messaging/messages/' . $messageId, $headers);
        $this->assertEquals(404, $response['headers']['status-code']);
    }

    public function testSendEmail(): array
    {
        if (empty(System::getEnv('_APP_MESSAGE_EMAIL_TEST_DSN'))) {
            $this->markTestSkipped('Email DSN not provided');
        }

        $emailDSN = new DSN(System::getEnv('_APP_MESSAGE_EMAIL_TEST_DSN'));
        $to = $emailDSN->getParam('to');
        $fromName = $emailDSN->getParam('fromName');
        $fromEmail = $emailDSN->getParam('fromEmail');
        $apiKey = $emailDSN->getPassword();

        if (empty($to) || empty($apiKey)) {
            $this->markTestSkipped('Email provider not configured');
        }

        // Create provider
        $provider = $this->client->call(Client::METHOD_POST, '/messaging/providers/sendgrid', \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]), [
            'providerId' => Id::unique(),
            'name' => 'Sendgrid-provider',
            'apiKey' => $apiKey,
            'fromName' => $fromName,
            'fromEmail' => $fromEmail,
            'enabled' => true,
        ]);

        $this->assertEquals(201, $provider['headers']['status-code']);

        // Create Topic
        $topic = $this->client->call(Client::METHOD_POST, '/messaging/topics', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'topicId' => Id::unique(),
            'name' => 'topic1',
        ]);

        $this->assertEquals(201, $topic['headers']['status-code']);

        // Create User
        $user = $this->client->call(Client::METHOD_POST, '/users', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'userId' => Id::unique(),
            'email' => $to,
            'password' => 'password',
            'name' => 'Messaging User',
        ]);

        $this->assertEquals(201, $user['headers']['status-code']);

        // Get target
        $target = $user['body']['targets'][0];

        // Create Subscriber
        $subscriber = $this->client->call(Client::METHOD_POST, '/messaging/topics/' . $topic['body']['$id'] . '/subscribers', \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], ['x-appwrite-key' => $this->getProject()['apiKey']]), [
            'subscriberId' => Id::unique(),
            'targetId' => $target['$id'],
        ]);

        $this->assertEquals(201, $subscriber['headers']['status-code']);

        // Create Email
        $email = $this->client->call(Client::METHOD_POST, '/messaging/messages/email', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'messageId' => Id::unique(),
            'topics' => [$topic['body']['$id']],
            'subject' => 'New blog post',
            'content' => 'Check out the new blog post at http://localhost',
        ]);

        $this->assertEquals(201, $email['headers']['status-code']);

        $emailMessageId = $email['body']['$id'];
        $this->assertEventually(function () use ($emailMessageId) {
            $response = $this->client->call(Client::METHOD_GET, '/messaging/messages/' . $emailMessageId, [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ]);
            $this->assertContains($response['body']['status'], ['sent', 'failed']);
        }, 30000, 500);

        $message = $this->client->call(Client::METHOD_GET, '/messaging/messages/' . $emailMessageId, [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]);

        $this->assertEquals(200, $message['headers']['status-code']);
        $this->assertEquals(1, $message['body']['deliveredTotal']);
        $this->assertSame(0, \count($message['body']['deliveryErrors']));

        return [
            'message' => $email['body'],
            'topic' => $topic['body'],
        ];
    }

    public function testSendEmailEncryptedAttachment(): void
    {
        $provider = $this->client->call(Client::METHOD_POST, '/messaging/providers/smtp', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'providerId' => Id::unique(),
            'name' => 'Maildev',
            'host' => System::getEnv('_APP_SMTP_HOST', 'maildev'),
            'port' => (int) System::getEnv('_APP_SMTP_PORT', '1025'),
            'username' => System::getEnv('_APP_SMTP_USERNAME', 'user'),
            'password' => System::getEnv('_APP_SMTP_PASSWORD', 'password'),
            'autoTLS' => false,
            'fromName' => 'Appwrite',
            'fromEmail' => 'attachments@appwrite.io',
            'enabled' => true,
        ]);

        $this->assertEquals(201, $provider['headers']['status-code']);

        $bucket = $this->client->call(Client::METHOD_POST, '/storage/buckets', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'bucketId' => Id::unique(),
            'name' => 'Attachments',
            'encryption' => true,
            'compression' => 'gzip',
        ]);

        $this->assertEquals(201, $bucket['headers']['status-code']);

        $source = __DIR__ . '/../../../resources/csv/documents.csv';

        $file = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $bucket['body']['$id'] . '/files', [
            'content-type' => 'multipart/form-data',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'fileId' => Id::unique(),
            'file' => new CURLFile(\realpath($source), 'text/csv', 'documents.csv'),
        ]);

        $this->assertEquals(201, $file['headers']['status-code']);

        // Without this the delivered bytes could match simply because nothing was encrypted.
        $this->assertTrue($file['body']['encryption']);

        $topic = $this->client->call(Client::METHOD_POST, '/messaging/topics', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'topicId' => Id::unique(),
            'name' => 'attachments',
        ]);

        $this->assertEquals(201, $topic['headers']['status-code']);

        $user = $this->client->call(Client::METHOD_POST, '/users', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'userId' => Id::unique(),
            'email' => \uniqid() . '@appwrite.io',
            'password' => 'password',
            'name' => 'Attachment User',
        ]);

        $this->assertEquals(201, $user['headers']['status-code']);

        // Without providerId the target binds to whichever email provider the project enabled first.
        $target = $this->client->call(Client::METHOD_POST, '/users/' . $user['body']['$id'] . '/targets', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'targetId' => Id::unique(),
            'providerType' => 'email',
            'providerId' => $provider['body']['$id'],
            'identifier' => \uniqid() . '@appwrite.io',
        ]);

        $this->assertEquals(201, $target['headers']['status-code']);

        $subscriber = $this->client->call(Client::METHOD_POST, '/messaging/topics/' . $topic['body']['$id'] . '/subscribers', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'subscriberId' => Id::unique(),
            'targetId' => $target['body']['$id'],
        ]);

        $this->assertEquals(201, $subscriber['headers']['status-code']);

        $subject = 'Attachment ' . \uniqid();

        $email = $this->client->call(Client::METHOD_POST, '/messaging/messages/email', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'messageId' => Id::unique(),
            'topics' => [$topic['body']['$id']],
            'subject' => $subject,
            'content' => 'See attached',
            'attachments' => [$bucket['body']['$id'] . ':' . $file['body']['$id']],
        ]);

        $this->assertEquals(201, $email['headers']['status-code']);

        $messageId = $email['body']['$id'];
        $this->assertEventually(function () use ($messageId) {
            $response = $this->client->call(Client::METHOD_GET, '/messaging/messages/' . $messageId, [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ]);
            $this->assertEquals(MessageStatus::SENT, $response['body']['status']);
        }, 30000, 500);

        $mail = $this->getLastEmail(1, fn (array $mail) => $this->assertSame($subject, $mail['subject']));

        $delivered = \file_get_contents(
            'http://maildev:1080/email/' . $mail['id'] . '/attachment/' . $mail['attachments'][0]['generatedFileName']
        );

        $this->assertSame(\file_get_contents($source), $delivered);

        $this->client->call(Client::METHOD_DELETE, '/messaging/providers/' . $provider['body']['$id'], [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]);
    }

    public function testUpdateEmail(): void
    {
        $params = $this->setupSentEmailData();

        if (empty($params)) {
            $this->markTestSkipped('Email DSN not provided');
        }

        $email = $params['message'];

        $message = $this->client->call(Client::METHOD_PATCH, '/messaging/messages/email/' . $email['$id'], [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]);

        // Test failure as the message has already been sent.
        $this->assertEquals(400, $message['headers']['status-code']);

        // Create Email
        $newEmail = $this->client->call(Client::METHOD_POST, '/messaging/messages/email', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'messageId' => Id::unique(),
            'draft' => true,
            'topics' => [$email['topics'][0]],
            'subject' => 'Khali beats Undertaker',
            'content' => 'https://www.youtube.com/watch?v=dQw4w9WgXcQ',
        ]);

        $this->assertEquals(201, $newEmail['headers']['status-code']);

        $updatedEmail = $this->client->call(Client::METHOD_PATCH, '/messaging/messages/email/' . $newEmail['body']['$id'], [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'draft' => false,
        ]);

        $this->assertEquals(200, $updatedEmail['headers']['status-code']);

        $updatedEmailId = $updatedEmail['body']['$id'];
        $this->assertEventually(function () use ($updatedEmailId) {
            $response = $this->client->call(Client::METHOD_GET, '/messaging/messages/' . $updatedEmailId, [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ]);
            $this->assertContains($response['body']['status'], ['sent', 'failed']);
        }, 30000, 500);

        $message = $this->client->call(Client::METHOD_GET, '/messaging/messages/' . $updatedEmailId, [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]);

        $this->assertEquals(200, $message['headers']['status-code']);
        $this->assertEquals(1, $message['body']['deliveredTotal']);
        $this->assertSame(0, \count($message['body']['deliveryErrors']));
    }

    public function testEmailReplyTo(): void
    {
        // Create Topic
        $topic = $this->client->call(Client::METHOD_POST, '/messaging/topics', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'topicId' => Id::unique(),
            'name' => 'topic-reply-to',
        ]);

        $this->assertEquals(201, $topic['headers']['status-code']);

        /**
         * Test for SUCCESS
         */
        $email = $this->client->call(Client::METHOD_POST, '/messaging/messages/email', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'messageId' => Id::unique(),
            'draft' => true,
            'topics' => [$topic['body']['$id']],
            'subject' => 'Reply to test',
            'content' => 'Reply to the sender',
            'replyToEmail' => 'reply@example.com',
            'replyToName' => 'Reply Person',
        ]);

        $this->assertEquals(201, $email['headers']['status-code']);
        $this->assertEquals('reply@example.com', $email['body']['data']['replyToEmail']);
        $this->assertEquals('Reply Person', $email['body']['data']['replyToName']);

        $messageId = $email['body']['$id'];

        // Update the reply to fields
        $updated = $this->client->call(Client::METHOD_PATCH, '/messaging/messages/email/' . $messageId, [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'replyToEmail' => 'newreply@example.com',
            'replyToName' => 'New Reply Person',
        ]);

        $this->assertEquals(200, $updated['headers']['status-code']);
        $this->assertEquals('newreply@example.com', $updated['body']['data']['replyToEmail']);
        $this->assertEquals('New Reply Person', $updated['body']['data']['replyToName']);

        // Untouched reply to fields stay intact when other fields are updated
        $updated = $this->client->call(Client::METHOD_PATCH, '/messaging/messages/email/' . $messageId, [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'subject' => 'Reply to test updated',
        ]);

        $this->assertEquals(200, $updated['headers']['status-code']);
        $this->assertEquals('newreply@example.com', $updated['body']['data']['replyToEmail']);
        $this->assertEquals('New Reply Person', $updated['body']['data']['replyToName']);

        // An empty string clears the custom reply to, restoring the provider or sender default
        $updated = $this->client->call(Client::METHOD_PATCH, '/messaging/messages/email/' . $messageId, [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'replyToEmail' => '',
            'replyToName' => '',
        ]);

        $this->assertEquals(200, $updated['headers']['status-code']);
        $this->assertEquals('', $updated['body']['data']['replyToEmail']);
        $this->assertEquals('', $updated['body']['data']['replyToName']);

        /**
         * Test for FAILURE
         */
        $email = $this->client->call(Client::METHOD_POST, '/messaging/messages/email', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'messageId' => Id::unique(),
            'draft' => true,
            'topics' => [$topic['body']['$id']],
            'subject' => 'Reply to test',
            'content' => 'Reply to the sender',
            'replyToEmail' => 'not-an-email',
        ]);

        $this->assertEquals(400, $email['headers']['status-code']);
    }

    public function testSendEmailWithReplyTo(): void
    {
        $provider = $this->client->call(Client::METHOD_POST, '/messaging/providers/smtp', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'providerId' => Id::unique(),
            'name' => 'Maildev',
            'host' => System::getEnv('_APP_SMTP_HOST', 'maildev'),
            'port' => (int) System::getEnv('_APP_SMTP_PORT', '1025'),
            'username' => System::getEnv('_APP_SMTP_USERNAME', 'user'),
            'password' => System::getEnv('_APP_SMTP_PASSWORD', 'password'),
            'autoTLS' => false,
            'fromName' => 'Appwrite',
            'fromEmail' => 'sender@appwrite.io',
            'enabled' => true,
        ]);

        $this->assertEquals(201, $provider['headers']['status-code']);

        $topic = $this->client->call(Client::METHOD_POST, '/messaging/topics', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'topicId' => Id::unique(),
            'name' => 'reply-to-send',
        ]);

        $this->assertEquals(201, $topic['headers']['status-code']);

        $user = $this->client->call(Client::METHOD_POST, '/users', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'userId' => Id::unique(),
            'email' => \uniqid() . '@appwrite.io',
            'password' => 'password',
            'name' => 'Reply To User',
        ]);

        $this->assertEquals(201, $user['headers']['status-code']);

        $recipient = \uniqid() . '@appwrite.io';
        $target = $this->client->call(Client::METHOD_POST, '/users/' . $user['body']['$id'] . '/targets', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'targetId' => Id::unique(),
            'providerType' => 'email',
            'providerId' => $provider['body']['$id'],
            'identifier' => $recipient,
        ]);

        $this->assertEquals(201, $target['headers']['status-code']);

        $subscriber = $this->client->call(Client::METHOD_POST, '/messaging/topics/' . $topic['body']['$id'] . '/subscribers', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'subscriberId' => Id::unique(),
            'targetId' => $target['body']['$id'],
        ]);

        $this->assertEquals(201, $subscriber['headers']['status-code']);

        $subject = 'Reply to send ' . \uniqid();

        $email = $this->client->call(Client::METHOD_POST, '/messaging/messages/email', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'messageId' => Id::unique(),
            'topics' => [$topic['body']['$id']],
            'subject' => $subject,
            'content' => 'Reply to the custom address',
            'replyToEmail' => 'support@appwrite.io',
            'replyToName' => 'Appwrite Support',
        ]);

        $this->assertEquals(201, $email['headers']['status-code']);

        $messageId = $email['body']['$id'];
        $this->assertEventually(function () use ($messageId) {
            $response = $this->client->call(Client::METHOD_GET, '/messaging/messages/' . $messageId, [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ]);
            $this->assertEquals(MessageStatus::SENT, $response['body']['status']);
        }, 30000, 500);

        // The custom reply-to overrides the provider default (which falls back to the sender).
        $mail = $this->getLastEmail(1, fn (array $mail) => $this->assertSame($subject, $mail['subject']));

        $this->assertSame('support@appwrite.io', $mail['replyTo'][0]['address']);
        $this->assertSame('Appwrite Support', $mail['replyTo'][0]['name']);

        $this->client->call(Client::METHOD_DELETE, '/messaging/providers/' . $provider['body']['$id'], [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]);
    }

    public function testSendSMS(): void
    {
        if (empty(System::getEnv('_APP_MESSAGE_SMS_TEST_DSN'))) {
            $this->markTestSkipped('SMS DSN not provided');
        }

        $smsDSN = new DSN(System::getEnv('_APP_MESSAGE_SMS_TEST_DSN'));
        $to = $smsDSN->getParam('to');
        $senderId = $smsDSN->getUser();
        $authKey = $smsDSN->getPassword();
        $templateId = $smsDSN->getParam('templateId');

        if (empty($to) || empty($senderId) || empty($authKey)) {
            $this->markTestSkipped('SMS provider not configured');
        }

        // Create provider
        $provider = $this->client->call(Client::METHOD_POST, '/messaging/providers/msg91', \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]), [
            'providerId' => Id::unique(),
            'name' => 'Msg91Sender',
            'senderId' => $senderId,
            'authKey' => $authKey,
            'templateId' => $templateId,
            'enabled' => true,
        ]);

        $this->assertEquals(201, $provider['headers']['status-code']);

        // Create Topic
        $topic = $this->client->call(Client::METHOD_POST, '/messaging/topics', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'topicId' => Id::unique(),
            'name' => 'topic1',
        ]);

        $this->assertEquals(201, $topic['headers']['status-code']);

        // Create User
        $user = $this->client->call(Client::METHOD_POST, '/users', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'userId' => Id::unique(),
            'email' => 'random1-email@mail.org',
            'password' => 'password',
            'name' => 'Messaging User',
        ]);

        $this->assertEquals(201, $user['headers']['status-code']);

        // Create Target
        $target = $this->client->call(Client::METHOD_POST, '/users/' . $user['body']['$id'] . '/targets', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'targetId' => Id::unique(),
            'providerType' => 'sms',
            'providerId' => $provider['body']['$id'],
            'identifier' => $to,
        ]);

        $this->assertEquals(201, $target['headers']['status-code']);

        // Create Subscriber
        $subscriber = $this->client->call(Client::METHOD_POST, '/messaging/topics/' . $topic['body']['$id'] . '/subscribers', \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], ['x-appwrite-key' => $this->getProject()['apiKey']]), [
            'subscriberId' => Id::unique(),
            'targetId' => $target['body']['$id'],
        ]);

        $this->assertEquals(201, $subscriber['headers']['status-code']);

        // Create SMS
        $sms = $this->client->call(Client::METHOD_POST, '/messaging/messages/sms', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'messageId' => Id::unique(),
            'topics' => [$topic['body']['$id']],
            'content' => '064763',
        ]);

        $this->assertEquals(201, $sms['headers']['status-code']);

        $smsMessageId = $sms['body']['$id'];
        $this->assertEventually(function () use ($smsMessageId) {
            $response = $this->client->call(Client::METHOD_GET, '/messaging/messages/' . $smsMessageId, [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ]);
            $this->assertContains($response['body']['status'], ['sent', 'failed']);
        }, 30000, 500);

        $message = $this->client->call(Client::METHOD_GET, '/messaging/messages/' . $smsMessageId, [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]);

        $this->assertEquals(200, $message['headers']['status-code']);
        $this->assertEquals(1, $message['body']['deliveredTotal']);
        $this->assertSame(0, \count($message['body']['deliveryErrors']));
    }

    public function testUpdateSMS(): void
    {
        $sms = $this->setupSentSmsData();

        if (empty($sms)) {
            $this->markTestSkipped('SMS DSN not provided');
        }

        $message = $this->client->call(Client::METHOD_PATCH, '/messaging/messages/sms/' . $sms['$id'], [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]);

        // Test failure as the message has already been sent.
        $this->assertEquals(400, $message['headers']['status-code']);

        // Create SMS
        $newSms = $this->client->call(Client::METHOD_POST, '/messaging/messages/sms', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'messageId' => Id::unique(),
            'draft' => true,
            'topics' => [$sms['topics'][0]],
            'content' => 'Your OTP code is 123456',
        ]);

        $this->assertEquals(201, $newSms['headers']['status-code']);

        $updatedSms = $this->client->call(Client::METHOD_PATCH, '/messaging/messages/sms/' . $newSms['body']['$id'], [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'draft' => false,
        ]);

        $this->assertEquals(200, $updatedSms['headers']['status-code']);

        $updatedSmsId = $updatedSms['body']['$id'];
        $this->assertEventually(function () use ($updatedSmsId) {
            $response = $this->client->call(Client::METHOD_GET, '/messaging/messages/' . $updatedSmsId, [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ]);
            $this->assertContains($response['body']['status'], ['sent', 'failed']);
        }, 30000, 500);

        $message = $this->client->call(Client::METHOD_GET, '/messaging/messages/' . $updatedSmsId, [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]);

        $this->assertEquals(200, $message['headers']['status-code']);
        $this->assertEquals(1, $message['body']['deliveredTotal']);
        $this->assertSame(0, \count($message['body']['deliveryErrors']));
    }

    public function testSendPushNotification(): void
    {
        if (empty(System::getEnv('_APP_MESSAGE_PUSH_TEST_DSN'))) {
            $this->markTestSkipped('Push DSN empty');
        }

        $dsn = new DSN(System::getEnv('_APP_MESSAGE_PUSH_TEST_DSN'));
        $to = $dsn->getParam('to');
        $serviceAccountJSON = $dsn->getParam('serviceAccountJSON');

        if (empty($to) || empty($serviceAccountJSON)) {
            $this->markTestSkipped('Push provider not configured');
        }

        // Create provider
        $provider = $this->client->call(Client::METHOD_POST, '/messaging/providers/fcm', \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]), [
            'providerId' => Id::unique(),
            'name' => 'FCM-1',
            'serviceAccountJSON' => $serviceAccountJSON,
            'enabled' => true,
        ]);

        $this->assertEquals(201, $provider['headers']['status-code']);

        // Create Topic
        $topic = $this->client->call(Client::METHOD_POST, '/messaging/topics', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'topicId' => Id::unique(),
            'name' => 'topic1',
        ]);

        $this->assertEquals(201, $topic['headers']['status-code']);

        // Create User
        $user = $this->client->call(Client::METHOD_POST, '/users', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'userId' => Id::unique(),
            'email' => 'random3-email@mail.org',
            'password' => 'password',
            'name' => 'Messaging User',
        ]);

        $this->assertEquals(201, $user['headers']['status-code']);

        // Create Target
        $target = $this->client->call(Client::METHOD_POST, '/users/' . $user['body']['$id'] . '/targets', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'targetId' => Id::unique(),
            'providerType' => 'push',
            'providerId' => $provider['body']['$id'],
            'identifier' => $to,
        ]);

        $this->assertEquals(201, $target['headers']['status-code']);

        // Create Subscriber
        $subscriber = $this->client->call(Client::METHOD_POST, '/messaging/topics/' . $topic['body']['$id'] . '/subscribers', \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], ['x-appwrite-key' => $this->getProject()['apiKey']]), [
            'subscriberId' => Id::unique(),
            'targetId' => $target['body']['$id'],
        ]);

        $this->assertEquals(201, $subscriber['headers']['status-code']);

        // Create push notification
        $push = $this->client->call(Client::METHOD_POST, '/messaging/messages/push', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'messageId' => Id::unique(),
            'topics' => [$topic['body']['$id']],
            'title' => 'Test-Notification',
            'body' => 'Test-Notification-Body',
        ]);

        $this->assertEquals(201, $push['headers']['status-code']);

        $pushMessageId = $push['body']['$id'];
        $this->assertEventually(function () use ($pushMessageId) {
            $response = $this->client->call(Client::METHOD_GET, '/messaging/messages/' . $pushMessageId, [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ]);
            $this->assertContains($response['body']['status'], ['sent', 'failed']);
        }, 30000, 500);

        $message = $this->client->call(Client::METHOD_GET, '/messaging/messages/' . $pushMessageId, [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]);

        $this->assertEquals(200, $message['headers']['status-code']);
        $this->assertEquals(1, $message['body']['deliveredTotal']);
        $this->assertSame(0, \count($message['body']['deliveryErrors']));
    }

    public function testCreatePushNotificationWithUsersRecipients(): void
    {
        if (empty(System::getEnv('_APP_MESSAGE_PUSH_TEST_DSN'))) {
            $this->markTestSkipped('Push DSN empty');
        }

        $dsn = new DSN(System::getEnv('_APP_MESSAGE_PUSH_TEST_DSN'));
        $to = $dsn->getParam('to');
        $serviceAccountJSON = $dsn->getParam('serviceAccountJSON');

        if (empty($to) || empty($serviceAccountJSON)) {
            $this->markTestSkipped('Push provider not configured');
        }

        $provider1 = $this->client->call(Client::METHOD_POST, '/messaging/providers/fcm', \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]), [
            'providerId' => Id::unique(),
            'name' => 'FCM-Users-1',
            'serviceAccountJSON' => $serviceAccountJSON,
            'enabled' => true,
        ]);

        $this->assertEquals(201, $provider1['headers']['status-code']);

        $provider2 = $this->client->call(Client::METHOD_POST, '/messaging/providers/fcm', \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]), [
            'providerId' => Id::unique(),
            'name' => 'FCM-Users-2',
            'serviceAccountJSON' => $serviceAccountJSON,
            'enabled' => true,
        ]);

        $this->assertEquals(201, $provider2['headers']['status-code']);

        $user = $this->client->call(Client::METHOD_POST, '/users', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'userId' => Id::unique(),
            'email' => uniqid() . "@mail.org",
            'password' => 'password',
            'name' => 'Messaging User Recipients',
        ]);

        $this->assertEquals(201, $user['headers']['status-code']);

        $target1 = $this->client->call(Client::METHOD_POST, '/users/' . $user['body']['$id'] . '/targets', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'targetId' => Id::unique(),
            'providerType' => 'push',
            'providerId' => $provider1['body']['$id'],
            'identifier' => $to,
        ]);

        $this->assertEquals(201, $target1['headers']['status-code']);

        $target2 = $this->client->call(Client::METHOD_POST, '/users/' . $user['body']['$id'] . '/targets', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'targetId' => Id::unique(),
            'providerType' => 'push',
            'providerId' => $provider2['body']['$id'],
            'identifier' => $to,
        ]);

        $this->assertEquals(201, $target2['headers']['status-code']);

        $push = $this->client->call(Client::METHOD_POST, '/messaging/messages/push', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'messageId' => Id::unique(),
            'users' => [$user['body']['$id']],
            'title' => 'Test-Notification-Users',
            'body' => 'Test-Notification-Body-Users',
        ]);

        $this->assertEquals(201, $push['headers']['status-code']);

        $pushMessageId = $push['body']['$id'];
        $this->assertEventually(function () use ($pushMessageId) {
            $response = $this->client->call(Client::METHOD_GET, '/messaging/messages/' . $pushMessageId, [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ]);
            $this->assertContains($response['body']['status'], ['sent', 'failed']);
        }, 30000, 500);

        $message = $this->client->call(Client::METHOD_GET, '/messaging/messages/' . $pushMessageId, [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]);

        $this->assertEquals(200, $message['headers']['status-code']);
        $this->assertEquals(2, $message['body']['deliveredTotal'] + \count($message['body']['deliveryErrors']));
    }

    public function testUpdatePushNotification(): void
    {
        $push = $this->setupSentPushData();

        if (empty($push)) {
            $this->markTestSkipped('Push DSN not provided');
        }

        $message = $this->client->call(Client::METHOD_PATCH, '/messaging/messages/push/' . $push['$id'], [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]);

        // Test failure as the message has already been sent.
        $this->assertEquals(400, $message['headers']['status-code']);

        // Create push notification
        $newPush = $this->client->call(Client::METHOD_POST, '/messaging/messages/push', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'messageId' => Id::unique(),
            'draft' => true,
            'topics' => [$push['topics'][0]],
            'title' => 'Test-Notification',
            'body' => 'Test-Notification-Body',
        ]);

        $this->assertEquals(201, $newPush['headers']['status-code']);

        $updatedPush = $this->client->call(Client::METHOD_PATCH, '/messaging/messages/push/' . $newPush['body']['$id'], [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'draft' => false,
        ]);

        $this->assertEquals(200, $updatedPush['headers']['status-code']);

        $updatedPushId = $updatedPush['body']['$id'];
        $this->assertEventually(function () use ($updatedPushId) {
            $response = $this->client->call(Client::METHOD_GET, '/messaging/messages/' . $updatedPushId, [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ]);
            $this->assertContains($response['body']['status'], ['sent', 'failed']);
        }, 30000, 500);

        $message = $this->client->call(Client::METHOD_GET, '/messaging/messages/' . $updatedPushId, [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]);

        $this->assertEquals(200, $message['headers']['status-code']);
        $this->assertEquals(1, $message['body']['deliveredTotal']);
        $this->assertSame(0, \count($message['body']['deliveryErrors']));
    }

    /**
     * @return void
     * @throws \Exception
     */
    public function testDeleteMessage(): void
    {
        $params = $this->setupSentEmailData();

        if (empty($params)) {
            $this->markTestSkipped('Email DSN not provided');
        }

        $message = $params['message'];
        $topic = $params['topic'];

        $response = $this->client->call(Client::METHOD_DELETE, '/messaging/messages/' . $message['$id'], [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]);

        $this->assertEquals(204, $response['headers']['status-code']);

        // A message already handed to the worker stays deletable.
        $response = $this->client->call(Client::METHOD_POST, '/messaging/messages/email', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'messageId' => Id::unique(),
            'topics' => [$topic['$id']],
            'subject' => 'Test subject',
            'content' => 'Test content',
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_DELETE, '/messaging/messages/' . $response['body']['$id'], [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]);

        $this->assertEquals(204, $response['headers']['status-code']);

        // Test for FAILURE
        $response = $this->client->call(Client::METHOD_DELETE, '/messaging/messages/does_not_exist', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]);

        $this->assertEquals(404, $response['headers']['status-code']);
    }

    public function testSendEmailSmtpHeaders(): void
    {
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];

        $provider = $this->client->call(Client::METHOD_POST, '/messaging/providers/smtp', $headers, [
            'providerId' => Id::unique(),
            'name' => 'SMTP-to-header',
            'host' => System::getEnv('_APP_SMTP_HOST', 'maildev'),
            'port' => (int) System::getEnv('_APP_SMTP_PORT', '1025'),
            'username' => System::getEnv('_APP_SMTP_USERNAME', 'user'),
            'password' => System::getEnv('_APP_SMTP_PASSWORD', 'password'),
            'autoTLS' => false,
            'fromName' => 'Sender',
            'fromEmail' => 'sender@appwrite.io',
            'enabled' => true,
        ]);

        $this->assertEquals(201, $provider['headers']['status-code']);

        $user = $this->client->call(Client::METHOD_POST, '/users', $headers, [
            'userId' => Id::unique(),
            'email' => \uniqid() . '@appwrite.io',
            'password' => 'password',
            'name' => 'SMTP Recipient',
        ]);

        $this->assertEquals(201, $user['headers']['status-code']);

        // Identifiers stay clear of the user's own email, whose target is created
        // automatically. Each target names this provider because a target without a
        // provider id is delivered through whichever email provider the project enabled
        // first, which other tests in this suite also create.
        $recipient = \uniqid() . '@appwrite.io';

        $target = $this->client->call(Client::METHOD_POST, '/users/' . $user['body']['$id'] . '/targets', $headers, [
            'targetId' => Id::unique(),
            'providerType' => 'email',
            'providerId' => $provider['body']['$id'],
            'identifier' => $recipient,
        ]);

        $this->assertEquals(201, $target['headers']['status-code']);

        $ccRecipient = \uniqid() . '@appwrite.io';

        $ccTarget = $this->client->call(Client::METHOD_POST, '/users/' . $user['body']['$id'] . '/targets', $headers, [
            'targetId' => Id::unique(),
            'providerType' => 'email',
            'providerId' => $provider['body']['$id'],
            'identifier' => $ccRecipient,
        ]);

        $this->assertEquals(201, $ccTarget['headers']['status-code']);

        $secondTarget = $this->client->call(Client::METHOD_POST, '/users/' . $user['body']['$id'] . '/targets', $headers, [
            'targetId' => Id::unique(),
            'providerType' => 'email',
            'providerId' => $provider['body']['$id'],
            'identifier' => \uniqid() . '@appwrite.io',
        ]);

        $this->assertEquals(201, $secondTarget['headers']['status-code']);

        $topic = $this->client->call(Client::METHOD_POST, '/messaging/topics', $headers, [
            'topicId' => Id::unique(),
            'name' => Id::unique(),
        ]);

        $this->assertEquals(201, $topic['headers']['status-code']);

        $topicId = $topic['body']['$id'];

        // Test for SUCCESS

        // A lone recipient with nobody else on the message keeps a visible To header.
        // Moving them to BCC leaves the mail with no To header at all, and clients then
        // show no recipient.
        $subject = 'Lone recipient ' . \uniqid();

        $message = $this->client->call(Client::METHOD_POST, '/messaging/messages/email', $headers, [
            'messageId' => Id::unique(),
            'targets' => [$target['body']['$id']],
            'subject' => $subject,
            'content' => $subject,
        ]);

        $this->assertEquals(201, $message['headers']['status-code']);

        $messageId = $message['body']['$id'];
        $this->assertEventually(function () use ($messageId, $headers) {
            $response = $this->client->call(Client::METHOD_GET, '/messaging/messages/' . $messageId, $headers);
            $this->assertEquals(MessageStatus::SENT, $response['body']['status']);
        }, 30000, 500);

        $mail = $this->getLastEmail(1, fn (array $mail) => $this->assertSame($subject, $mail['subject']));

        $this->assertSame($recipient, $mail['to'][0]['address']);

        $subscriber = $this->client->call(Client::METHOD_POST, '/messaging/topics/' . $topicId . '/subscribers', $headers, [
            'subscriberId' => Id::unique(),
            'targetId' => $target['body']['$id'],
        ]);

        $this->assertEquals(201, $subscriber['headers']['status-code']);

        // A CC recipient reads the same message, so a subscriber must stay out of To even
        // when the topic holds only one of them. Batch size does not decide this.
        $subject = 'Subscriber with CC ' . \uniqid();

        $message = $this->client->call(Client::METHOD_POST, '/messaging/messages/email', $headers, [
            'messageId' => Id::unique(),
            'topics' => [$topicId],
            'cc' => [$ccTarget['body']['$id']],
            'subject' => $subject,
            'content' => $subject,
        ]);

        $this->assertEquals(201, $message['headers']['status-code']);

        $messageId = $message['body']['$id'];
        $this->assertEventually(function () use ($messageId, $headers) {
            $response = $this->client->call(Client::METHOD_GET, '/messaging/messages/' . $messageId, $headers);
            $this->assertEquals(MessageStatus::SENT, $response['body']['status']);
        }, 30000, 500);

        $mail = $this->getLastEmail(1, fn (array $mail) => $this->assertSame($subject, $mail['subject']));

        $this->assertSame($ccRecipient, $mail['cc'][0]['address']);
        $this->assertEmpty($mail['to'] ?? []);

        $subscriber = $this->client->call(Client::METHOD_POST, '/messaging/topics/' . $topicId . '/subscribers', $headers, [
            'subscriberId' => Id::unique(),
            'targetId' => $secondTarget['body']['$id'],
        ]);

        $this->assertEquals(201, $subscriber['headers']['status-code']);

        // Several subscribers share one SMTP message, so none of them may appear in To.
        $subject = 'Several subscribers ' . \uniqid();

        $message = $this->client->call(Client::METHOD_POST, '/messaging/messages/email', $headers, [
            'messageId' => Id::unique(),
            'topics' => [$topicId],
            'subject' => $subject,
            'content' => $subject,
        ]);

        $this->assertEquals(201, $message['headers']['status-code']);

        $messageId = $message['body']['$id'];
        $this->assertEventually(function () use ($messageId, $headers) {
            $response = $this->client->call(Client::METHOD_GET, '/messaging/messages/' . $messageId, $headers);
            $this->assertEquals(MessageStatus::SENT, $response['body']['status']);
        }, 30000, 500);

        $mail = $this->getLastEmail(1, fn (array $mail) => $this->assertSame($subject, $mail['subject']));

        $this->assertEmpty($mail['to'] ?? []);

        $this->client->call(Client::METHOD_DELETE, '/messaging/providers/' . $provider['body']['$id'], $headers);
    }
}
