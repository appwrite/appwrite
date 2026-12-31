<?php

namespace Tests\E2E\Services\Users;

use Appwrite\Tests\Retry;
use Appwrite\Utopia\Response;
use PHPUnit\Framework\Attributes\DataProvider;
use Tests\E2E\Client;
use Utopia\Auth\Tests\Passkeys\Authenticator;
use Utopia\Database\Document;
use Utopia\Database\Id;
use Utopia\Database\Query;

trait UsersBase
{
    /**
     * Static caches for test data
     */
    private static array $cachedUser = [];
    private static array $cachedHashedPasswordUsers = [];
    private static array $cachedUserTarget = [];
    private static bool $userNameUpdated = false;
    private static bool $userEmailUpdated = false;
    private static bool $userNumberUpdated = false;

    /**
     * Helper to get or create a base test user
     */
    protected function setupUser(): array
    {
        $projectId = $this->getProject()['$id'];
        if (!empty(self::$cachedUser[$projectId])) {
            return self::$cachedUser[$projectId];
        }

        $user = $this->client->call(Client::METHOD_POST, '/users', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'userId' => Id::unique(),
            'email' => 'cristiano.ronaldo@manchester-united.co.uk',
            'password' => 'password',
            'name' => 'Cristiano Ronaldo',
        ]);

        if ($user['headers']['status-code'] === 409) {
            // User already exists, fetch by searching
            $response = $this->client->call(Client::METHOD_GET, '/users', array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $projectId,
            ], $this->getHeaders()), [
                'search' => 'cristiano.ronaldo@manchester-united.co.uk',
            ]);

            if (!empty($response['body']['users'])) {
                self::$cachedUser[$projectId] = ['userId' => $response['body']['users'][0]['$id']];
                return self::$cachedUser[$projectId];
            }
        }

        if ($user['headers']['status-code'] === 201) {
            self::$cachedUser[$projectId] = ['userId' => $user['body']['$id']];
        }

        return self::$cachedUser[$projectId];
    }

    /**
     * Helper to create user1 (Lionel Messi)
     */
    protected function setupUser1(): void
    {
        $projectId = $this->getProject()['$id'];

        $res = $this->client->call(Client::METHOD_POST, '/users', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'userId' => Id::custom('user1'),
            'email' => 'lionel.messi@psg.fr',
            'password' => 'password',
            'name' => 'Lionel Messi',
        ]);

        // Ignore 409 conflict - user already exists
    }

    /**
     * Helper to create all hashed password users for testing
     */
    protected function setupHashedPasswordUsers(): void
    {
        $projectId = $this->getProject()['$id'];
        if (!empty(self::$cachedHashedPasswordUsers[$projectId])) {
            return;
        }

        // MD5 user
        $this->client->call(Client::METHOD_POST, '/users/md5', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'userId' => 'md5',
            'email' => 'md5@appwrite.io',
            'password' => '144fa7eaa4904e8ee120651997f70dcc', // appwrite
            'name' => 'MD5 User',
        ]);

        // Bcrypt user
        $this->client->call(Client::METHOD_POST, '/users/bcrypt', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'userId' => 'bcrypt',
            'email' => 'bcrypt@appwrite.io',
            'password' => '$2a$15$xX/myGbFU.ZSKHSi6EHdBOySTdYm8QxBLXmOPHrYMwV0mHRBBSBOq', // appwrite (15 rounds)
            'name' => 'Bcrypt User',
        ]);

        // Argon2 user
        $this->client->call(Client::METHOD_POST, '/users/argon2', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'userId' => 'argon2',
            'email' => 'argon2@appwrite.io',
            'password' => '$argon2i$v=19$m=20,t=3,p=2$YXBwd3JpdGU$A/54i238ed09ZR4NwlACU5XnkjNBZU9QeOEuhjLiexI', // appwrite (salt appwrite, parallel 2, memory 20, iterations 3, length 32)
            'name' => 'Argon2 User',
        ]);

        // Argon2id user with the previous sign-up costs
        $this->client->call(Client::METHOD_POST, '/users/argon2', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'userId' => 'argon2id',
            'email' => 'argon2id@appwrite.io',
            'password' => '$argon2id$v=19$m=65536,t=4,p=3$azFVSGhPaXVBYnZMblNRaw$Pzm3TowCIbab0S5GL2id3OhZMexfFvutVSDoZ8D/Z8o', // appwrite (memory 65536, iterations 4, parallel 3)
            'name' => 'Argon2id User',
        ]);

        // SHA512 user
        $this->client->call(Client::METHOD_POST, '/users/sha', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'userId' => 'sha512',
            'email' => 'sha512@appwrite.io',
            'password' => '4243da0a694e8a2f727c8060fe0507c8fa01ca68146c76d2c190805b638c20c6bf6ba04e21f11ae138785d0bff63c416e6f87badbffad37f6dee50094cc38c70', // appwrite (sha512)
            'name' => 'SHA512 User',
            'passwordVersion' => 'sha512'
        ]);

        // Scrypt user
        $this->client->call(Client::METHOD_POST, '/users/scrypt', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'userId' => 'scrypt',
            'email' => 'scrypt@appwrite.io',
            'password' => '3fdef49701bc4cfaacd551fe017283513284b4731e6945c263246ef948d3cf63b5d269c31fd697246085111a428245e24a4ddc6b64c687bc60a8910dbafc1d5b', // appwrite (salt appwrite, cpu 16384, memory 13, parallel 2, length 64)
            'name' => 'Scrypt User',
            'passwordSalt' => 'appwrite',
            'passwordCpu' => 16384,
            'passwordMemory' => 13,
            'passwordParallel' => 2,
            'passwordLength' => 64
        ]);

        // PHPass user
        $this->client->call(Client::METHOD_POST, '/users/phpass', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'userId' => 'phpass',
            'email' => 'phpass@appwrite.io',
            'password' => '$P$Br387rwferoKN7uwHZqNMu98q3U8RO.',
            'name' => 'PHPass User',
        ]);

        // Scrypt Modified user
        $this->client->call(Client::METHOD_POST, '/users/scrypt-modified', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'userId' => 'scrypt-modified',
            'email' => 'scrypt-modified@appwrite.io',
            'password' => 'UlM7JiXRcQhzAGlaonpSqNSLIz475WMddOgLjej5De9vxTy48K6WtqlEzrRFeK4t0COfMhWCb8wuMHgxOFCHFQ==', // appwrite
            'name' => 'Scrypt Modified User',
            'passwordSalt' => 'UxLMreBr6tYyjQ==',
            'passwordSaltSeparator' => 'Bw==',
            'passwordSignerKey' => 'XyEKE9RcTDeLEsL/RjwPDBv/RqDl8fb3gpYEOQaPihbxf1ZAtSOHCjuAAa7Q3oHpCYhXSN9tizHgVOwn6krflQ==',
        ]);

        self::$cachedHashedPasswordUsers[$projectId] = true;
    }

    /**
     * Helper to create or get a user target
     */
    protected function setupUserTarget(): array
    {
        $projectId = $this->getProject()['$id'];
        if (!empty(self::$cachedUserTarget[$projectId])) {
            return self::$cachedUserTarget[$projectId];
        }

        $data = $this->setupUser();

        // Create provider
        $provider = $this->client->call(Client::METHOD_POST, '/messaging/providers/sendgrid', \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'providerId' => Id::unique(),
            'name' => 'Sengrid1',
            'apiKey' => 'my-apikey',
            'from' => 'from@domain.com',
        ]);

        if ($provider['headers']['status-code'] !== 201) {
            // Provider may already exist, try to find it
            $providers = $this->client->call(Client::METHOD_GET, '/messaging/providers', \array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $projectId,
            ], $this->getHeaders()));

            foreach ($providers['body']['providers'] ?? [] as $p) {
                if ($p['name'] === 'Sengrid1') {
                    $provider = ['body' => $p];
                    break;
                }
            }
        }

        // Create target
        $response = $this->client->call(Client::METHOD_POST, '/users/' . $data['userId'] . '/targets', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'targetId' => Id::unique(),
            'providerId' => $provider['body']['$id'],
            'providerType' => 'email',
            'identifier' => 'random-email@mail.org',
        ]);

        if ($response['headers']['status-code'] === 201) {
            self::$cachedUserTarget[$projectId] = $response['body'];
        }

        return self::$cachedUserTarget[$projectId] ?? [];
    }

    /**
     * Helper to ensure user name is updated (for search tests)
     */
    protected function ensureUserNameUpdated(): array
    {
        $data = $this->setupUser();
        $projectId = $this->getProject()['$id'];

        if (self::$userNameUpdated) {
            return $data;
        }

        $this->client->call(Client::METHOD_PATCH, '/users/' . $data['userId'] . '/name', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'name' => 'Updated name',
        ]);

        self::$userNameUpdated = true;
        return $data;
    }

    /**
     * Helper to ensure user email is updated (for search and password tests)
     */
    protected function ensureUserEmailUpdated(): array
    {
        $data = $this->setupUser();
        $projectId = $this->getProject()['$id'];

        if (self::$userEmailUpdated) {
            return $data;
        }

        $this->client->call(Client::METHOD_PATCH, '/users/' . $data['userId'] . '/email', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'email' => 'users.service@updated.com',
        ]);

        self::$userEmailUpdated = true;
        return $data;
    }

    /**
     * Helper to ensure user phone number is updated (for search tests)
     */
    protected function ensureUserNumberUpdated(): array
    {
        $data = $this->setupUser();
        $projectId = $this->getProject()['$id'];

        if (self::$userNumberUpdated) {
            return $data;
        }

        $this->client->call(Client::METHOD_PATCH, '/users/' . $data['userId'] . '/phone', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'number' => '+910000000000',
        ]);

        self::$userNumberUpdated = true;
        return $data;
    }

    public function testCreateUser(): void
    {
        /**
         * Test for SUCCESS
         */
        $user = $this->client->call(Client::METHOD_POST, '/users', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'userId' => Id::unique(),
            'email' => 'cristiano.ronaldo@manchester-united.co.uk',
            'password' => 'password',
            'name' => 'Cristiano Ronaldo',
        ], false);
        $this->assertEquals($user['headers']['status-code'], 201);

        // Test empty prefs is object not array
        $bodyString = $user['body'];
        $prefs = substr($bodyString, strpos($bodyString, '"prefs":') + 8, 2);
        $this->assertSame('{}', $prefs);

        $body = json_decode($bodyString, true);

        $this->assertEquals($user['headers']['status-code'], 201);
        $this->assertEquals($body['name'], 'Cristiano Ronaldo');
        $this->assertEquals($body['email'], 'cristiano.ronaldo@manchester-united.co.uk');
        $this->assertEquals($body['status'], true);
        $this->assertGreaterThan('2000-01-01 00:00:00', $body['registration']);
        $this->assertEquals($body['labels'], []);
        $this->assertEquals('cristiano.ronaldo@manchester-united.co.uk', $body['emailCanonical']);
        $this->assertEquals(false, $body['emailIsFree']);
        $this->assertEquals(false, $body['emailIsDisposable']);
        $this->assertEquals(true, $body['emailIsCorporate']);
        $this->assertEquals(true, $body['emailIsCanonical']);

        /**
         * Test Create with Custom ID for SUCCESS
         */
        $res = $this->client->call(Client::METHOD_POST, '/users', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'userId' => Id::custom('user1'),
            'email' => 'lionel.messi@psg.fr',
            'password' => 'password',
            'name' => 'Lionel Messi',
        ]);

        $this->assertEquals($res['headers']['status-code'], 201);
        $this->assertEquals($res['body']['$id'], 'user1');
        $this->assertEquals($res['body']['name'], 'Lionel Messi');
        $this->assertEquals($res['body']['email'], 'lionel.messi@psg.fr');
        $this->assertEquals(true, $res['body']['status']);
        $this->assertGreaterThan('2000-01-01 00:00:00', $res['body']['registration']);

        /**
         * Test Create with hashed passwords
         */
        $res = $this->client->call(Client::METHOD_POST, '/users/md5', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'userId' => 'md5',
            'email' => 'md5@appwrite.io',
            'password' => '144fa7eaa4904e8ee120651997f70dcc', // appwrite
            'name' => 'MD5 User',
        ]);

        $res = $this->client->call(Client::METHOD_POST, '/users/bcrypt', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'userId' => 'bcrypt',
            'email' => 'bcrypt@appwrite.io',
            'password' => '$2a$15$xX/myGbFU.ZSKHSi6EHdBOySTdYm8QxBLXmOPHrYMwV0mHRBBSBOq', // appwrite (15 rounds)
            'name' => 'Bcrypt User',
        ]);

        $this->assertEquals($res['headers']['status-code'], 201);
        $this->assertEquals($res['body']['password'], '$2a$15$xX/myGbFU.ZSKHSi6EHdBOySTdYm8QxBLXmOPHrYMwV0mHRBBSBOq');
        $this->assertEquals($res['body']['hash'], 'bcrypt');

        $res = $this->client->call(Client::METHOD_POST, '/users/argon2', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'userId' => 'argon2',
            'email' => 'argon2@appwrite.io',
            'password' => '$argon2i$v=19$m=20,t=3,p=2$YXBwd3JpdGU$A/54i238ed09ZR4NwlACU5XnkjNBZU9QeOEuhjLiexI', // appwrite (salt appwrite, parallel 2, memory 20, iterations 3, length 32)
            'name' => 'Argon2 User',
        ]);

        $this->assertEquals($res['headers']['status-code'], 201);
        $this->assertEquals($res['body']['password'], '$argon2i$v=19$m=20,t=3,p=2$YXBwd3JpdGU$A/54i238ed09ZR4NwlACU5XnkjNBZU9QeOEuhjLiexI');
        $this->assertEquals($res['body']['hash'], 'argon2');

        $res = $this->client->call(Client::METHOD_POST, '/users/sha', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'userId' => 'sha512',
            'email' => 'sha512@appwrite.io',
            'password' => '4243da0a694e8a2f727c8060fe0507c8fa01ca68146c76d2c190805b638c20c6bf6ba04e21f11ae138785d0bff63c416e6f87badbffad37f6dee50094cc38c70', // appwrite (sha512)
            'name' => 'SHA512 User',
            'passwordVersion' => 'sha512'
        ]);

        $this->assertEquals($res['headers']['status-code'], 201);
        $this->assertEquals($res['body']['password'], '4243da0a694e8a2f727c8060fe0507c8fa01ca68146c76d2c190805b638c20c6bf6ba04e21f11ae138785d0bff63c416e6f87badbffad37f6dee50094cc38c70');
        $this->assertEquals($res['body']['hash'], 'sha');
        $this->assertEquals($res['body']['hashOptions']['version'], 'sha512');

        $res = $this->client->call(Client::METHOD_POST, '/users/scrypt', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'userId' => 'scrypt',
            'email' => 'scrypt@appwrite.io',
            'password' => '3fdef49701bc4cfaacd551fe017283513284b4731e6945c263246ef948d3cf63b5d269c31fd697246085111a428245e24a4ddc6b64c687bc60a8910dbafc1d5b', // appwrite (salt appwrite, cpu 16384, memory 13, parallel 2, length 64)
            'name' => 'Scrypt User',
            'passwordSalt' => 'appwrite',
            'passwordCpu' => 16384,
            'passwordMemory' => 13,
            'passwordParallel' => 2,
            'passwordLength' => 64
        ]);

        $this->assertEquals($res['headers']['status-code'], 201);
        $this->assertEquals($res['body']['password'], '3fdef49701bc4cfaacd551fe017283513284b4731e6945c263246ef948d3cf63b5d269c31fd697246085111a428245e24a4ddc6b64c687bc60a8910dbafc1d5b');
        $this->assertEquals($res['body']['hash'], 'scrypt');
        $this->assertEquals($res['body']['hashOptions']['salt'], 'appwrite');
        $this->assertEquals($res['body']['hashOptions']['costCpu'], 16384);
        $this->assertEquals($res['body']['hashOptions']['costMemory'], 13);
        $this->assertEquals($res['body']['hashOptions']['costParallel'], 2);
        $this->assertEquals($res['body']['hashOptions']['length'], 64);

        $res = $this->client->call(Client::METHOD_POST, '/users/phpass', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'userId' => 'phpass',
            'email' => 'phpass@appwrite.io',
            'password' => '$P$Br387rwferoKN7uwHZqNMu98q3U8RO.',
            'name' => 'PHPass User',
        ]);

        $this->assertEquals($res['headers']['status-code'], 201);
        $this->assertEquals($res['body']['password'], '$P$Br387rwferoKN7uwHZqNMu98q3U8RO.');

        $res = $this->client->call(Client::METHOD_POST, '/users/scrypt-modified', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'userId' => 'scrypt-modified',
            'email' => 'scrypt-modified@appwrite.io',
            'password' => 'UlM7JiXRcQhzAGlaonpSqNSLIz475WMddOgLjej5De9vxTy48K6WtqlEzrRFeK4t0COfMhWCb8wuMHgxOFCHFQ==', // appwrite
            'name' => 'Scrypt Modified User',
            'passwordSalt' => 'UxLMreBr6tYyjQ==',
            'passwordSaltSeparator' => 'Bw==',
            'passwordSignerKey' => 'XyEKE9RcTDeLEsL/RjwPDBv/RqDl8fb3gpYEOQaPihbxf1ZAtSOHCjuAAa7Q3oHpCYhXSN9tizHgVOwn6krflQ==',
        ]);

        $this->assertEquals($res['headers']['status-code'], 201);
        $this->assertEquals($res['body']['password'], 'UlM7JiXRcQhzAGlaonpSqNSLIz475WMddOgLjej5De9vxTy48K6WtqlEzrRFeK4t0COfMhWCb8wuMHgxOFCHFQ==');
        $this->assertEquals($res['body']['hash'], 'scryptMod');
        $this->assertEquals($res['body']['hashOptions']['salt'], 'UxLMreBr6tYyjQ==');
        $this->assertEquals($res['body']['hashOptions']['signerKey'], 'XyEKE9RcTDeLEsL/RjwPDBv/RqDl8fb3gpYEOQaPihbxf1ZAtSOHCjuAAa7Q3oHpCYhXSN9tizHgVOwn6krflQ==');
        $this->assertEquals($res['body']['hashOptions']['saltSeparator'], 'Bw==');

        // Cache the user ID for other tests
        $projectId = $this->getProject()['$id'];
        self::$cachedUser[$projectId] = ['userId' => $body['$id']];
    }

    /**
     * Plaintext create and password update must use proofForPassword Argon2 costs
     * (memory 7168 KiB, time 5, threads 1), not library defaults (65536/4/3).
     */
    public function testCreateUserConfiguredArgon2Params(): void
    {
        $email = 'argon2-params-' . uniqid('', true) . '@localhost.test';
        $password = 'password';

        $created = $this->client->call(Client::METHOD_POST, '/users', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'userId' => Id::unique(),
            'email' => $email,
            'password' => $password,
            'name' => 'Configured Argon2 User',
        ]);

        $this->assertEquals(201, $created['headers']['status-code']);
        $this->assertConfiguredArgon2Hash($created['body']);

        $updated = $this->client->call(Client::METHOD_PATCH, '/users/' . $created['body']['$id'] . '/password', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'password' => 'password-updated',
        ]);

        $this->assertEquals(200, $updated['headers']['status-code']);
        $this->assertConfiguredArgon2Hash($updated['body']);
    }

    /**
     * @param array<string, mixed> $user
     */
    private function assertConfiguredArgon2Hash(array $user): void
    {
        $this->assertSame('argon2', $user['hash']);
        $this->assertStringStartsWith('$argon2id$v=19$m=7168,t=5,p=1$', $user['password']);

        $options = $user['hashOptions'] ?? [];
        $memoryCost = $options['memory_cost'] ?? $options['memoryCost'] ?? null;
        $timeCost = $options['time_cost'] ?? $options['timeCost'] ?? null;
        $threads = $options['threads'] ?? null;

        $this->assertSame(7168, $memoryCost);
        $this->assertSame(5, $timeCost);
        $this->assertSame(1, $threads);
    }

    public function testCreateScryptModified(): void
    {
        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders());
        $options = [
            'password' => 'UlM7JiXRcQhzAGlaonpSqNSLIz475WMddOgLjej5De9vxTy48K6WtqlEzrRFeK4t0COfMhWCb8wuMHgxOFCHFQ==', // appwrite
            'passwordSalt' => 'UxLMreBr6tYyjQ==',
            'passwordSaltSeparator' => 'Bw==',
            'passwordSignerKey' => 'XyEKE9RcTDeLEsL/RjwPDBv/RqDl8fb3gpYEOQaPihbxf1ZAtSOHCjuAAa7Q3oHpCYhXSN9tizHgVOwn6krflQ==',
        ];

        /**
         * Test for SUCCESS
         */
        $userId = Id::unique();
        $response = $this->client->call(Client::METHOD_POST, '/users/scrypt-modified', $headers, array_merge($options, [
            'userId' => $userId,
            'email' => $userId . '@example.com',
        ]));

        $this->assertSame(201, $response['headers']['status-code']);
        $this->assertSame($userId, $response['body']['$id']);
        $this->assertSame('scryptMod', $response['body']['hash']);

        $response = $this->client->call(Client::METHOD_GET, '/users/' . $userId, $headers);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame($options['password'], $response['body']['password']);
        $this->assertSame($options['passwordSalt'], $response['body']['hashOptions']['salt']);
        $this->assertSame($options['passwordSaltSeparator'], $response['body']['hashOptions']['saltSeparator']);
        $this->assertSame($options['passwordSignerKey'], $response['body']['hashOptions']['signerKey']);

        /**
         * Test for FAILURE
         */
        foreach ([
            ['passwordSalt', 'not-base64!'],
            ['passwordSaltSeparator', 'not-base64!'],
            ['passwordSignerKey', 'not-base64!'],
            ['passwordSalt', '0'],
            ['passwordSignerKey', '0'],
        ] as [$parameter, $value]) {
            $userId = Id::unique();
            $response = $this->client->call(Client::METHOD_POST, '/users/scrypt-modified', $headers, array_merge($options, [
                'userId' => $userId,
                'email' => $userId . '@example.com',
                $parameter => $value,
            ]));

            $this->assertSame(400, $response['headers']['status-code'], $parameter . ': ' . $value);
            $this->assertSame('general_argument_invalid', $response['body']['type']);
            $this->assertNotEmpty($response['body']['message']);

            $response = $this->client->call(Client::METHOD_GET, '/users/' . $userId, $headers);

            $this->assertSame(404, $response['headers']['status-code']);
            $this->assertSame('user_not_found', $response['body']['type']);
        }
    }

    /**
     * Tries to login into all accounts created with hashed password. Ensures hash veifying logic.
     */
    public function testCreateUserSessionHashed(): void
    {
        $this->setupHashedPasswordUsers();
        $userIds = ['md5', 'bcrypt', 'argon2', 'argon2id', 'sha512', 'scrypt', 'phpass', 'scrypt-modified'];

        foreach ($userIds as $userId) {
            // Ensure sessions can be created with hashed passwords
            $response = $this->client->call(Client::METHOD_POST, '/account/sessions/email', array_merge([
                'origin' => 'http://localhost',
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ]), [
                'email' => $userId . '@appwrite.io',
                'password' => 'appwrite',
            ]);

            $this->assertEquals(201, $response['headers']['status-code']);
            $this->assertEquals($userId, $response['body']['userId']);
        }

        foreach ($userIds as $userId) {
            // Ensure all passwords were re-hashed to the configured Argon2 costs
            $response = $this->client->call(Client::METHOD_GET, '/users/' . $userId, array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getHeaders()), []);

            $this->assertEquals(200, $response['headers']['status-code']);
            $this->assertEquals($userId, $response['body']['$id']);
            $this->assertEquals($userId . '@appwrite.io', $response['body']['email']);
            $this->assertEquals('argon2', $response['body']['hash']);
            $this->assertConfiguredArgon2Hash($response['body']);
        }

        foreach ($userIds as $userId) {
            // Ensure sessions can be created after re-hashing of passwords
            $response = $this->client->call(Client::METHOD_POST, '/account/sessions/email', array_merge([
                'origin' => 'http://localhost',
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ]), [
                'email' => $userId . '@appwrite.io',
                'password' => 'appwrite',
            ]);

            $this->assertEquals(201, $response['headers']['status-code']);
            $this->assertEquals($userId, $response['body']['userId']);
        }
    }

    public function testCreateToken(): void
    {
        $data = $this->setupUser();

        /**
         * Test for SUCCESS
         */
        $token = $this->client->call(Client::METHOD_POST, '/users/' . $data['userId'] . '/tokens', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals(201, $token['headers']['status-code']);
        $this->assertEquals($data['userId'], $token['body']['userId']);
        $this->assertNotEmpty($token['body']['secret']);
        $this->assertNotEmpty($token['body']['expire']);
        $this->assertNotFalse(\DateTime::createFromFormat('Y-m-d\TH:i:s.uP', $token['body']['expire']));

        $token = $this->client->call(Client::METHOD_POST, '/users/' . $data['userId'] . '/tokens', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'length' => 15,
            'expire' => 60,
        ]);

        $this->assertEquals(201, $token['headers']['status-code']);
        $this->assertEquals($data['userId'], $token['body']['userId']);
        $this->assertSame(15, strlen($token['body']['secret']));
        $this->assertNotEmpty($token['body']['expire']);

        /**
         * Test for FAILURE
         */
        $token = $this->client->call(Client::METHOD_POST, '/users/' . $data['userId'] . '/tokens', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'length' => 1,
            'expire' => 1,
        ]);

        $this->assertEquals(400, $token['headers']['status-code']);
        $this->assertArrayNotHasKey('userId', $token['body']);
        $this->assertArrayNotHasKey('secret', $token['body']);

        $token = $this->client->call(Client::METHOD_POST, '/users/' . $data['userId'] . '/tokens', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'expire' => 999999999999999,
        ]);

        $this->assertEquals(400, $token['headers']['status-code']);
        $this->assertArrayNotHasKey('userId', $token['body']);
        $this->assertArrayNotHasKey('secret', $token['body']);
    }

    public function testCreateSession(): void
    {
        $data = $this->setupUser();

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_POST, '/users/' . $data['userId'] . '/sessions', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals(201, $response['headers']['status-code']);

        $session = $response['body'];
        $this->assertEquals($data['userId'], $session['userId']);
        $this->assertNotEmpty($session['secret']);
        $this->assertNotEmpty($session['expire']);
        $this->assertEquals('server', $session['provider']);
        $this->assertNotFalse(\DateTime::createFromFormat('Y-m-d\TH:i:s.uP', $session['expire']));

        $response = $this->client->call(Client::METHOD_GET, '/account', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-session' => $session['secret']
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_DELETE, '/account/sessions/current', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-session' => $session['secret']
        ]);

        $this->assertEquals(204, $response['headers']['status-code']);

        /**
         * Test for FAILURE
         */
        $user = $this->client->call(Client::METHOD_POST, '/users', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'userId' => Id::unique(),
            'email' => \uniqid() . '@appwrite.io',
            'password' => 'password',
            'name' => 'Blocked User',
        ]);

        $this->assertEquals(201, $user['headers']['status-code']);
        $blockedId = $user['body']['$id'];

        $status = $this->client->call(Client::METHOD_PATCH, '/users/' . $blockedId . '/status', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'status' => false,
        ]);

        $this->assertEquals(200, $status['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_POST, '/users/' . $blockedId . '/sessions', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals(403, $response['headers']['status-code']);
        $this->assertEquals('user_blocked', $response['body']['type']);
    }

    public function testGetMFAChallenge(): void
    {
        $projectId = $this->getProject()['$id'];

        // Enable the custom factor, which the MFA factors policy disables by default
        $policy = $this->client->call(Client::METHOD_PATCH, '/project/policies/mfa-factors', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'custom' => true,
        ]);

        $this->assertEquals(200, $policy['headers']['status-code']);

        $user = $this->client->call(Client::METHOD_POST, '/users', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'userId' => Id::unique(),
            'email' => \uniqid() . '@appwrite.io',
            'password' => 'password',
            'name' => 'MFA Challenge User',
        ]);

        $this->assertEquals(201, $user['headers']['status-code']);
        $userId = $user['body']['$id'];

        $session = $this->client->call(Client::METHOD_POST, '/users/' . $userId . '/sessions', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()));

        $this->assertEquals(201, $session['headers']['status-code']);
        $sessionSecret = $session['body']['secret'];

        $challenge = $this->client->call(Client::METHOD_POST, '/account/mfa/challenge', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-session' => $sessionSecret,
        ], [
            'factor' => 'custom'
        ]);

        $this->assertEquals(201, $challenge['headers']['status-code']);
        $this->assertArrayNotHasKey('code', $challenge['body']);
        $challengeId = $challenge['body']['$id'];

        /**
         * Test for SUCCESS: server (API key) can read the code
         */
        $response = $this->client->call(Client::METHOD_GET, '/users/' . $userId . '/mfa/challenges/' . $challengeId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()));

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals($challengeId, $response['body']['$id']);
        $this->assertEquals($userId, $response['body']['userId']);
        $this->assertNotEmpty($response['body']['code']);

        /**
         * Test for FAILURE: a client session (not a server key) must be rejected
         */
        $response = $this->client->call(Client::METHOD_GET, '/users/' . $userId . '/mfa/challenges/' . $challengeId, [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-session' => $sessionSecret,
        ]);

        $this->assertEquals(401, $response['headers']['status-code']);

        /**
         * Test for FAILURE: a challenge belonging to a different user must not be readable
         */
        $otherUser = $this->client->call(Client::METHOD_POST, '/users', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'userId' => Id::unique(),
            'email' => \uniqid() . '@appwrite.io',
            'password' => 'password',
            'name' => 'Other User',
        ]);

        $this->assertEquals(201, $otherUser['headers']['status-code']);
        $otherUserId = $otherUser['body']['$id'];

        $response = $this->client->call(Client::METHOD_GET, '/users/' . $otherUserId . '/mfa/challenges/' . $challengeId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()));

        $this->assertEquals(401, $response['headers']['status-code']);

        /**
         * Test for FAILURE: nonexistent challengeId
         */
        $response = $this->client->call(Client::METHOD_GET, '/users/' . $userId . '/mfa/challenges/nonexistent', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()));

        $this->assertEquals(401, $response['headers']['status-code']);

        /**
         * Test for FAILURE: nonexistent userId
         */
        $response = $this->client->call(Client::METHOD_GET, '/users/nonexistent/mfa/challenges/' . $challengeId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()));

        $this->assertEquals(404, $response['headers']['status-code']);

        /**
         * Test for FAILURE: a non-custom challenge (e.g. totp) must not be readable,
         * even with valid ownership and a valid API key. Native factors deliver their
         * own code out of band (email/SMS); this endpoint only exists to hand the
         * 'custom' factor's code to the developer's own delivery mechanism.
         */
        $totpChallenge = $this->client->call(Client::METHOD_POST, '/account/mfa/challenge', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-session' => $sessionSecret,
        ], [
            'factor' => 'totp'
        ]);

        $this->assertEquals(201, $totpChallenge['headers']['status-code']);
        $totpChallengeId = $totpChallenge['body']['$id'];

        $response = $this->client->call(Client::METHOD_GET, '/users/' . $userId . '/mfa/challenges/' . $totpChallengeId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()));

        $this->assertEquals(401, $response['headers']['status-code']);
    }


    /**
     * Tests all optional parameters of createUser (email, phone, anonymous..)
     */
    public function testCreateUserTypes(): void
    {
        /**
         * Test for SUCCESS
         */

        // Email + password
        $response = $this->client->call(Client::METHOD_POST, '/users', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'userId' => 'unique()',
            'email' => 'emailuser@appwrite.io',
            'password' => 'emailUserPassword',
        ]);

        $this->assertNotEmpty($response['body']['email']);
        $this->assertNotEmpty($response['body']['password']);
        $this->assertEmpty($response['body']['phone']);

        // Réunion and an unassigned calling code with the same number of digits.
        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders());

        $response = $this->client->call(Client::METHOD_POST, '/users', $headers, [
            'userId' => 'unique()',
            'phone' => '+262692000000',
        ]);

        $this->assertSame(201, $response['headers']['status-code']);
        $this->assertEmpty($response['body']['email']);
        $this->assertEmpty($response['body']['password']);
        $this->assertSame('+262692000000', $response['body']['phone']);

        $response = $this->client->call(Client::METHOD_POST, '/users', $headers, [
            'userId' => 'unique()',
            'phone' => '+999692000000',
        ]);

        $this->assertSame(400, $response['headers']['status-code']);
        $this->assertSame('general_argument_invalid', $response['body']['type']);

        // Anonymous
        $response = $this->client->call(Client::METHOD_POST, '/users', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'userId' => 'unique()',
        ]);

        $this->assertEmpty($response['body']['email']);
        $this->assertEmpty($response['body']['password']);
        $this->assertEmpty($response['body']['phone']);

        // Email-only
        $response = $this->client->call(Client::METHOD_POST, '/users', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'userId' => 'unique()',
            'email' => 'emailonlyuser@appwrite.io',
        ]);

        $this->assertNotEmpty($response['body']['email']);
        $this->assertEmpty($response['body']['password']);
        $this->assertEmpty($response['body']['phone']);

        // Password-only
        $response = $this->client->call(Client::METHOD_POST, '/users', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'userId' => 'unique()',
            'password' => 'passwordOnlyUser',
        ]);

        $this->assertEmpty($response['body']['email']);
        $this->assertNotEmpty($response['body']['password']);
        $this->assertEmpty($response['body']['phone']);

        // Password and phone
        $response = $this->client->call(Client::METHOD_POST, '/users', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'userId' => 'unique()',
            'password' => 'passwordOnlyUser',
            'phone' => '+123456789013',
        ]);

        $this->assertEmpty($response['body']['email']);
        $this->assertNotEmpty($response['body']['password']);
        $this->assertNotEmpty($response['body']['phone']);
    }

    public function testListIdentitiesInvalidSearch(): void
    {
        $response = $this->client->call(Client::METHOD_GET, '/users/identities', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'search' => 'identity',
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);
        $this->assertSame('general_query_invalid', $response['body']['type']);
    }

    public function testListUsersRejectsADottedPathOnAPlainAttribute(): void
    {
        $response = $this->client->call(Client::METHOD_GET, '/users', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [Query::equal('name.x', ['a'])->toString()],
        ]);

        $this->assertSame(400, $response['headers']['status-code'], \json_encode($response['body']));
        $this->assertSame('general_argument_invalid', $response['body']['type']);
        $this->assertStringContainsString('nested attribute on: name', $response['body']['message']);
    }

    public function testListUsersDefaultOrderIsCreationOrder(): void
    {
        $created = [];
        foreach (['First', 'Second', 'Third'] as $name) {
            $user = $this->client->call(Client::METHOD_POST, '/users', array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getHeaders()), [
                'userId' => Id::unique(),
                'email' => Id::unique() . '@localhost.test',
                'password' => 'password',
                'name' => $name,
            ]);
            $this->assertSame(201, $user['headers']['status-code']);
            $created[] = $user['body']['$id'];
        }

        $listed = $this->client->call(Client::METHOD_GET, '/users', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::equal('$id', \array_reverse($created))->toString(),
            ],
        ]);
        $this->assertSame(200, $listed['headers']['status-code']);

        $this->assertSame($created, \array_column($listed['body']['users'], '$id'), 'Main lists users in the order they were created when no order is given');
    }

    public function testListUsersTotalAcceptsBooleanStrings(): void
    {
        $user = $this->client->call(Client::METHOD_POST, '/users', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'userId' => Id::unique(),
            'email' => Id::unique() . '@localhost.test',
            'password' => 'password',
        ]);
        $this->assertSame(201, $user['headers']['status-code']);

        foreach (['false' => 0, '0' => 0, 'true' => 1, '1' => 1] as $total => $expected) {
            $users = $this->client->call(Client::METHOD_GET, '/users', array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getHeaders()), [
                'queries' => [
                    Query::equal('$id', [$user['body']['$id']])->toString(),
                ],
                'total' => (string) $total,
            ]);

            $this->assertSame(200, $users['headers']['status-code']);
            $this->assertCount(1, $users['body']['users']);
            $this->assertSame($expected, $users['body']['total'], 'total=' . $total . ' must yield a total of ' . $expected);
        }
    }

    public function testListUsers(): void
    {
        // Cursor assertions require users created in order, without earlier test data.
        self::$project = $this->getProject(true);
        $data = $this->setupUser();
        $this->setupUser1();
        $this->setupHashedPasswordUsers();
        // setupUser: 1 + setupUser1: 1 + setupHashedPasswordUsers: 8
        $minUsers = 10;

        /**
         * Test for SUCCESS listUsers
         */
        $response = $this->client->call(Client::METHOD_GET, '/users', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals($response['headers']['status-code'], 200);
        $this->assertNotEmpty($response['body']);
        $this->assertNotEmpty($response['body']['users']);
        $this->assertGreaterThanOrEqual($minUsers, count($response['body']['users']));

        // Find our users by ID instead of assuming position
        $userIds = array_column($response['body']['users'], '$id');
        $this->assertContains($data['userId'], $userIds);
        $this->assertContains('user1', $userIds);

        // Find user1 for later use in queries
        $user1 = null;
        foreach ($response['body']['users'] as $user) {
            if ($user['$id'] === 'user1') {
                $user1 = $user;
                break;
            }
        }
        $this->assertNotNull($user1, 'user1 should exist in user list');
        $this->assertArrayHasKey('emailCanonical', $user1);
        $this->assertArrayHasKey('emailIsFree', $user1);
        $this->assertArrayHasKey('emailIsDisposable', $user1);
        $this->assertArrayHasKey('emailIsCorporate', $user1);
        $this->assertArrayHasKey('emailIsCanonical', $user1);

        // This test ensures that by default, endpoints dont support select queries
        // If we add select query to this endpoint, you will need to remove this test
        // Please make sure to add it to another place, unless all endpoints support select queries
        $response = $this->client->call(Client::METHOD_GET, '/users', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::select(['name'])->toString()
            ]
        ]);
        $this->assertEquals($response['headers']['status-code'], 400);

        $response = $this->client->call(Client::METHOD_GET, '/users', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::equal('name', [$user1['name']])->toString()
            ]
        ]);

        $this->assertEquals($response['headers']['status-code'], 200);
        $this->assertNotEmpty($response['body']);
        $this->assertNotEmpty($response['body']['users']);
        $this->assertCount(1, $response['body']['users']);
        $this->assertEquals($response['body']['users'][0]['name'], $user1['name']);


        $response = $this->client->call(Client::METHOD_GET, '/users', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::equal('name', [$user1['name']])->toString()
            ]
        ]);

        $this->assertEquals($response['headers']['status-code'], 200);
        $this->assertNotEmpty($response['body']);
        $this->assertNotEmpty($response['body']['users']);
        $this->assertCount(1, $response['body']['users']);
        $this->assertEquals($response['body']['users'][0]['email'], $user1['email']);

        $response = $this->client->call(Client::METHOD_GET, '/users', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::equal('status', [true])->toString()
            ]
        ]);

        $this->assertEquals($response['headers']['status-code'], 200);
        $this->assertNotEmpty($response['body']);
        $this->assertNotEmpty($response['body']['users']);
        // In parallel mode, count may vary - just ensure our known users are present
        $this->assertGreaterThanOrEqual($minUsers, count($response['body']['users']));
        // Verify our test users are in the results by ID
        $userIds = array_column($response['body']['users'], '$id');
        $this->assertContains($data['userId'], $userIds);
        $this->assertContains('user1', $userIds);

        $response = $this->client->call(Client::METHOD_GET, '/users', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::equal('status', [false])->toString()
            ]
        ]);

        $this->assertEquals($response['headers']['status-code'], 200);
        $this->assertNotEmpty($response['body']);
        $this->assertEmpty($response['body']['users']);
        $this->assertCount(0, $response['body']['users']);

        $response = $this->client->call(Client::METHOD_GET, '/users', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::equal('passwordUpdate', [$user1['passwordUpdate']])->toString()
            ]
        ]);

        $this->assertEquals($response['headers']['status-code'], 200);
        $this->assertNotEmpty($response['body']);
        $this->assertNotEmpty($response['body']['users']);
        $this->assertCount(1, $response['body']['users']);
        $this->assertEquals($response['body']['users'][0]['passwordUpdate'], $user1['passwordUpdate']);

        $response = $this->client->call(Client::METHOD_GET, '/users', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::equal('registration', [$user1['registration']])->toString()
            ]
        ]);

        $this->assertEquals($response['headers']['status-code'], 200);
        $this->assertNotEmpty($response['body']);
        $this->assertNotEmpty($response['body']['users']);
        $this->assertCount(1, $response['body']['users']);
        $this->assertEquals($response['body']['users'][0]['registration'], $user1['registration']);

        $response = $this->client->call(Client::METHOD_GET, '/users', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::equal('emailVerification', [false])->toString()
            ]
        ]);

        $this->assertEquals($response['headers']['status-code'], 200);
        $this->assertNotEmpty($response['body']);
        $this->assertNotEmpty($response['body']['users']);
        // In parallel mode, count may vary - just ensure our known users are present
        $this->assertGreaterThanOrEqual($minUsers, count($response['body']['users']));
        // Verify our test users are in the results by ID
        $userIds = array_column($response['body']['users'], '$id');
        $this->assertContains($data['userId'], $userIds);
        $this->assertContains('user1', $userIds);

        $response = $this->client->call(Client::METHOD_GET, '/users', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::equal('emailVerification', [true])->toString()
            ]
        ]);

        $this->assertEquals($response['headers']['status-code'], 200);
        $this->assertNotEmpty($response['body']);
        $this->assertEmpty($response['body']['users']);
        $this->assertCount(0, $response['body']['users']);

        $response = $this->client->call(Client::METHOD_GET, '/users', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::equal('phoneVerification', [false])->toString()
            ]
        ]);

        $this->assertEquals($response['headers']['status-code'], 200);
        $this->assertNotEmpty($response['body']);
        $this->assertIsArray($response['body']['users']);
        $this->assertGreaterThanOrEqual($minUsers, count($response['body']['users']));

        $response = $this->client->call(Client::METHOD_GET, '/users', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::equal('phoneVerification', [true])->toString()
            ]
        ]);

        $this->assertEquals($response['headers']['status-code'], 200);
        $this->assertNotEmpty($response['body']);
        $this->assertEmpty($response['body']['users']);
        $this->assertCount(0, $response['body']['users']);

        $response = $this->client->call(Client::METHOD_GET, '/users', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::cursorAfter(new Document(['$id' => $data['userId']]))->toString()
            ]
        ]);

        $this->assertEquals($response['headers']['status-code'], 200);
        $this->assertNotEmpty($response['body']);
        $this->assertNotEmpty($response['body']['users']);

        $after = array_column($response['body']['users'], '$id');
        $order = $this->listUserIdsInDefaultOrder();
        $cursorAt = array_search($data['userId'], $order, true);
        $this->assertNotFalse($cursorAt, 'cursor user missing from the unpaginated listing');
        $this->assertNotContains($data['userId'], $after, 'cursorAfter returned the cursor itself');

        foreach ($after as $id) {
            $at = array_search($id, $order, true);
            $this->assertNotFalse($at, "cursorAfter returned {$id}, absent from the listing");
            $this->assertGreaterThan($cursorAt, $at, "cursorAfter returned {$id}, which sorts before the cursor");
        }

        $response = $this->client->call(Client::METHOD_GET, '/users', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::cursorBefore(new Document(['$id' => 'user1']))->toString()
            ]
        ]);

        $this->assertEquals($response['headers']['status-code'], 200);
        $this->assertNotEmpty($response['body']['users']);

        $before = array_column($response['body']['users'], '$id');
        $order = $this->listUserIdsInDefaultOrder();
        $cursorAt = array_search('user1', $order, true);
        $this->assertNotFalse($cursorAt, 'cursor user missing from the unpaginated listing');
        $this->assertNotContains('user1', $before, 'cursorBefore returned the cursor itself');
        $this->assertContains($data['userId'], $before, 'cursorBefore dropped a user created before the cursor');

        foreach ($before as $id) {
            $at = array_search($id, $order, true);
            $this->assertNotFalse($at, "cursorBefore returned {$id}, absent from the listing");
            $this->assertLessThan($cursorAt, $at, "cursorBefore returned {$id}, which sorts after the cursor");
        }

        /**
         * Test for SUCCESS searchUsers
         */
        $response = $this->client->call(Client::METHOD_GET, '/users', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'search' => "Ronaldo",
        ]);
        $this->assertEquals($response['headers']['status-code'], 200);
        $this->assertNotEmpty($response['body']);
        $this->assertNotEmpty($response['body']['users']);
        $this->assertCount(1, $response['body']['users']);
        $this->assertEquals($response['body']['users'][0]['$id'], $data['userId']);

        $response = $this->client->call(Client::METHOD_GET, '/users', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'search' => "cristiano.ronaldo@manchester-united.co.uk",
        ]);
        $this->assertEquals($response['headers']['status-code'], 200);
        $this->assertNotEmpty($response['body']);
        $this->assertNotEmpty($response['body']['users']);
        $this->assertCount(1, $response['body']['users']);
        $this->assertEquals($response['body']['users'][0]['$id'], $data['userId']);

        $response = $this->client->call(Client::METHOD_GET, '/users', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'search' => "cristiano.ronaldo",
        ]);
        $this->assertEquals($response['headers']['status-code'], 200);
        $this->assertNotEmpty($response['body']);
        $this->assertNotEmpty($response['body']['users']);
        $this->assertCount(1, $response['body']['users']);
        $this->assertEquals($response['body']['users'][0]['$id'], $data['userId']);

        $response = $this->client->call(Client::METHOD_GET, '/users', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'search' => "manchester",
        ]);
        $this->assertEquals($response['headers']['status-code'], 200);
        $this->assertNotEmpty($response['body']);
        $this->assertNotEmpty($response['body']['users']);
        $this->assertCount(1, $response['body']['users']);
        $this->assertEquals($response['body']['users'][0]['$id'], $data['userId']);

        $response = $this->client->call(Client::METHOD_GET, '/users', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'search' => "united.co.uk",
        ]);

        $this->assertEquals($response['headers']['status-code'], 200);
        $this->assertIsArray($response['body']);
        $this->assertIsArray($response['body']['users']);
        $this->assertIsInt($response['body']['total']);
        $this->assertEquals(1, $response['body']['total']);
        $this->assertCount(1, $response['body']['users']);

        // Some databases only support fulltext search on complete words
        if ($this->getSupportForFulltextWildcard()) {
            $response = $this->client->call(Client::METHOD_GET, '/users', array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getHeaders()), [
                'search' => "man",
            ]);


            $this->assertEquals($response['headers']['status-code'], 200);
            $this->assertIsArray($response['body']);
            $this->assertIsArray($response['body']['users']);
            $this->assertIsInt($response['body']['total']);
            $this->assertEquals(1, $response['body']['total']);
            $this->assertCount(1, $response['body']['users']);
        }

        $response = $this->client->call(Client::METHOD_GET, '/users', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'search' => $data['userId'],
        ]);

        $this->assertEquals($response['headers']['status-code'], 200);
        $this->assertNotEmpty($response['body']);
        $this->assertNotEmpty($response['body']['users']);
        $this->assertCount(1, $response['body']['users']);
        $this->assertEquals($response['body']['users'][0]['$id'], $data['userId']);

        $response = $this->client->call(Client::METHOD_GET, '/users', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'search' => '>',
        ]);

        $this->assertEquals($response['headers']['status-code'], 200);
        $this->assertNotEmpty($response['body']);
        $this->assertEmpty($response['body']['users']);
        $this->assertCount(0, $response['body']['users']);

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_GET, '/users', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::cursorAfter(new Document(['$id' => 'unknown']))->toString()
            ]
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);
    }

    public function testGetUser(): void
    {
        $data = $this->setupUser();

        /**
         * Test for SUCCESS
         */
        $user = $this->client->call(Client::METHOD_GET, '/users/' . $data['userId'], array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals($user['headers']['status-code'], 200);
        $this->assertNotEmpty($user['body']['name']);
        $this->assertNotEmpty($user['body']['email']);
        $this->assertEquals($user['body']['status'], true);
        $this->assertGreaterThan('2000-01-01 00:00:00', $user['body']['registration']);
        $this->assertArrayHasKey('emailCanonical', $user['body']);
        $this->assertArrayHasKey('emailIsFree', $user['body']);
        $this->assertArrayHasKey('emailIsDisposable', $user['body']);
        $this->assertArrayHasKey('emailIsCorporate', $user['body']);
        $this->assertArrayHasKey('emailIsCanonical', $user['body']);

        $sessions = $this->client->call(Client::METHOD_GET, '/users/' . $data['userId'] . '/sessions', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals($sessions['headers']['status-code'], 200);
        $this->assertIsArray($sessions['body']);

        $users = $this->client->call(Client::METHOD_GET, '/users', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals($users['headers']['status-code'], 200);
        $this->assertIsArray($users['body']);
        $this->assertIsArray($users['body']['users']);
        $this->assertIsInt($users['body']['total']);
        $this->assertGreaterThan(0, $users['body']['total']);

        /**
         * Test for SUCCESS with total=false
         */
        $usersWithIncludeTotalFalse = $this->client->call(Client::METHOD_GET, '/users', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'total' => false
        ]);

        $this->assertEquals(200, $usersWithIncludeTotalFalse['headers']['status-code']);
        $this->assertIsArray($usersWithIncludeTotalFalse['body']);
        $this->assertIsArray($usersWithIncludeTotalFalse['body']['users']);
        $this->assertIsInt($usersWithIncludeTotalFalse['body']['total']);
        $this->assertEquals(0, $usersWithIncludeTotalFalse['body']['total']);
        $this->assertGreaterThan(0, count($usersWithIncludeTotalFalse['body']['users']));

        /**
         * Test for FAILURE
         */
        $user = $this->client->call(Client::METHOD_GET, '/users/non_existent', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals($user['headers']['status-code'], 404);
        $this->assertEquals($user['body']['code'], 404);
        $this->assertEquals($user['body']['message'], 'User with the requested ID could not be found.');
        $this->assertEquals($user['body']['type'], 'user_not_found');

        $response = $this->client->call(Client::METHOD_GET, '/users', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::orderDesc('accessedAt')->toString()
            ]
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['users']);

        $response = $this->client->call(Client::METHOD_GET, '/users', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::orderAsc('accessedAt')->toString()
            ]
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['users']);
    }

    public function testListUserMemberships(): void
    {
        $data = $this->setupUser();
        /**
         * Test for SUCCESS
         */

        // create a new team
        $team = $this->client->call(Client::METHOD_POST, '/teams', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'teamId' => 'unique()',
            'name' => 'Test Team',
        ]);

        // create a new membership
        $membership = $this->client->call(Client::METHOD_POST, '/teams/' . $team['body']['$id'] . '/memberships', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'userId' => $data['userId'],
            'roles' => ['new-role'],
        ]);

        // list the memberships
        $response = $this->client->call(Client::METHOD_GET, '/users/' . $data['userId'] . '/memberships', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals($response['headers']['status-code'], 200);
        $this->assertEquals($response['body']['memberships'][0]['$id'], $membership['body']['$id']);
        $this->assertEquals($response['body']['memberships'][0]['roles'], ['new-role']);
        $this->assertEquals($response['body']['total'], 1);

        // create another membership with a new role
        $team = $this->client->call(Client::METHOD_POST, '/teams', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'teamId' => 'unique()',
            'name' => 'Test Team 2',
        ]);

        $membership = $this->client->call(Client::METHOD_POST, '/teams/' . $team['body']['$id'] . '/memberships', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'userId' => $data['userId'],
            'roles' => ['new-role-2'],
        ]);

        // list out memberships and query by role
        $response = $this->client->call(Client::METHOD_GET, '/users/' . $data['userId'] . '/memberships', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::containsAny('roles', ['new-role-2'])->toString()
            ]
        ]);

        $this->assertEquals($response['headers']['status-code'], 200);
        $this->assertEquals($response['body']['memberships'][0]['$id'], $membership['body']['$id']);
        $this->assertEquals($response['body']['memberships'][0]['roles'], ['new-role-2']);
        $this->assertEquals($response['body']['total'], 1);

        /**
         * Test for FAILURE
         */

        // query using equal on array field
        $response = $this->client->call(Client::METHOD_GET, '/users/' . $data['userId'] . '/memberships', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::equal('roles', ['new-role-2'])->toString()
            ]
        ]);

        $this->assertEquals($response['body']['code'], 400);
        $this->assertEquals($response['body']['message'], 'Invalid `queries` param: Invalid query: Cannot query equal on attribute "roles" because it is an array.');
        $this->assertEquals($response['body']['type'], 'general_argument_invalid');
    }

    public function testListUserMembershipsPaginatesWithACursor(): void
    {
        [$userId, $membershipIds] = $this->createUserWithMemberships(3);

        $next = $this->listUserMemberships($userId, [
            Query::cursorAfter(new Document(['$id' => $membershipIds[0]]))->toString(),
            Query::limit(1)->toString(),
        ]);
        $this->assertSame(200, $next['headers']['status-code'], $next['body']['message'] ?? '');
        $this->assertSame([$membershipIds[1]], \array_column($next['body']['memberships'], '$id'));

        $previous = $this->listUserMemberships($userId, [
            Query::cursorBefore(new Document(['$id' => $membershipIds[2]]))->toString(),
        ]);
        $this->assertSame(200, $previous['headers']['status-code'], $previous['body']['message'] ?? '');
        $this->assertSame([$membershipIds[0], $membershipIds[1]], \array_column($previous['body']['memberships'], '$id'));

        $missing = $this->listUserMemberships($userId, [
            Query::cursorAfter(new Document(['$id' => 'missing']))->toString(),
        ]);
        $this->assertSame(400, $missing['headers']['status-code']);
        $this->assertSame('general_cursor_not_found', $missing['body']['type']);
    }

    public function testListUserMembershipsTotalCountsEveryMembership(): void
    {
        [$userId, $membershipIds] = $this->createUserWithMemberships(3);

        $page = $this->listUserMemberships($userId, [Query::limit(1)->toString()]);
        $this->assertSame(200, $page['headers']['status-code'], $page['body']['message'] ?? '');
        $this->assertSame([$membershipIds[0]], \array_column($page['body']['memberships'], '$id'));
        $this->assertSame(3, $page['body']['total'], 'total counts every membership of the user, not the page');

        $uncounted = $this->listUserMemberships($userId, [Query::limit(1)->toString()], false);
        $this->assertSame(200, $uncounted['headers']['status-code']);
        $this->assertSame(0, $uncounted['body']['total']);
    }

    /**
     * @return array{string, list<string>}
     */
    private function createUserWithMemberships(int $count): array
    {
        $headers = $this->getUserMembershipsHeaders();

        $user = $this->client->call(Client::METHOD_POST, '/users', $headers, [
            'userId' => Id::unique(),
            'email' => 'memberships-' . \uniqid() . '@appwrite.io',
            'password' => 'password',
            'name' => 'Memberships',
        ]);
        $this->assertSame(201, $user['headers']['status-code'], $user['body']['message'] ?? '');
        $userId = $user['body']['$id'];

        $membershipIds = [];
        for ($index = 0; $index < $count; $index++) {
            $team = $this->client->call(Client::METHOD_POST, '/teams', $headers, [
                'teamId' => Id::unique(),
                'name' => 'Team ' . $index,
            ]);
            $this->assertSame(201, $team['headers']['status-code'], $team['body']['message'] ?? '');

            $membership = $this->client->call(Client::METHOD_POST, '/teams/' . $team['body']['$id'] . '/memberships', $headers, [
                'userId' => $userId,
                'roles' => ['member'],
            ]);
            $this->assertSame(201, $membership['headers']['status-code'], $membership['body']['message'] ?? '');
            $membershipIds[] = $membership['body']['$id'];
        }

        return [$userId, $membershipIds];
    }

    /**
     * @param list<string> $queries
     * @return array<string, mixed>
     */
    private function listUserMemberships(string $userId, array $queries, bool $total = true): array
    {
        return $this->client->call(Client::METHOD_GET, '/users/' . $userId . '/memberships', $this->getUserMembershipsHeaders(), [
            'queries' => $queries,
            'total' => $total,
        ]);
    }

    /**
     * @return array<string, string>
     */
    private function getUserMembershipsHeaders(): array
    {
        return \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders());
    }

    public function testUpdateUserName(): void
    {
        $data = $this->setupUser();

        /**
         * Test for SUCCESS
         */
        $user = $this->client->call(Client::METHOD_PATCH, '/users/' . $data['userId'] . '/name', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'name' => '',
        ]);

        $this->assertEquals($user['headers']['status-code'], 200);
        $this->assertEquals($user['body']['name'], '');

        $user = $this->client->call(Client::METHOD_GET, '/users/' . $data['userId'], array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals($user['headers']['status-code'], 200);
        $this->assertEquals($user['body']['name'], '');

        $user = $this->client->call(Client::METHOD_PATCH, '/users/' . $data['userId'] . '/name', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'name' => 'Updated name',
        ]);

        $this->assertEquals($user['headers']['status-code'], 200);
        $this->assertEquals($user['body']['name'], 'Updated name');

        $user = $this->client->call(Client::METHOD_GET, '/users/' . $data['userId'], array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals($user['headers']['status-code'], 200);
        $this->assertEquals($user['body']['name'], 'Updated name');

        // Mark name as updated for search tests
        self::$userNameUpdated = true;
    }

    public function testUpdateUserNameSearch(): void
    {
        $data = $this->ensureUserNameUpdated();
        $id = $data['userId'] ?? '';
        $newName = 'Updated name';

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_GET, '/users', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'search' => $newName,
        ]);

        $this->assertEquals($response['headers']['status-code'], 200);
        $this->assertNotEmpty($response['body']);
        $this->assertNotEmpty($response['body']['users']);
        $this->assertCount(1, $response['body']['users']);
        $this->assertEquals($response['body']['users'][0]['$id'], $id);

        $response = $this->client->call(Client::METHOD_GET, '/users', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'search' => $id,
        ]);

        $this->assertEquals($response['headers']['status-code'], 200);
        $this->assertNotEmpty($response['body']);
        $this->assertNotEmpty($response['body']['users']);
        $this->assertCount(1, $response['body']['users']);
        $this->assertEquals($response['body']['users'][0]['$id'], $id);
    }

    public function testUpdateUserEmail(): void
    {
        $data = $this->setupUser();

        /**
         * Test for SUCCESS
         */
        $user = $this->client->call(Client::METHOD_PATCH, '/users/' . $data['userId'] . '/email', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'email' => '',
        ]);

        $this->assertEquals($user['headers']['status-code'], 200);
        $this->assertEquals($user['body']['email'], '');

        $user = $this->client->call(Client::METHOD_GET, '/users/' . $data['userId'], array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals($user['headers']['status-code'], 200);
        $this->assertEquals($user['body']['email'], '');

        $user = $this->client->call(Client::METHOD_PATCH, '/users/' . $data['userId'] . '/email', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'email' => 'users.service@updated.com',
        ]);

        $this->assertEquals($user['headers']['status-code'], 200);
        $this->assertEquals($user['body']['email'], 'users.service@updated.com');

        $user = $this->client->call(Client::METHOD_GET, '/users/' . $data['userId'], array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals($user['headers']['status-code'], 200);
        $this->assertEquals($user['body']['email'], 'users.service@updated.com');

        // Mark email as updated for search tests
        self::$userEmailUpdated = true;
    }

    #[Retry(count: 1)]
    public function testUpdateUserEmailClearsRecovery(): void
    {
        $projectId = $this->getProject()['$id'];
        $email = uniqid() . 'users-recovery@localhost.test';
        $newEmail = uniqid() . 'users-recovery-new@localhost.test';
        $headers = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ];

        $user = $this->client->call(Client::METHOD_POST, '/users', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'userId' => Id::unique(),
            'email' => $email,
            'password' => 'password',
            'name' => 'Users Recovery Email',
        ]);
        $this->assertEquals(201, $user['headers']['status-code']);
        $userId = $user['body']['$id'];

        $session = $this->client->call(Client::METHOD_POST, '/account/sessions/email', $headers, [
            'email' => $email,
            'password' => 'password',
        ]);
        $this->assertEquals(201, $session['headers']['status-code']);
        $cookie = $session['cookies']['a_session_' . $projectId];

        $recovery = $this->client->call(Client::METHOD_POST, '/account/recovery', $headers, [
            'email' => $email,
            'url' => 'http://localhost/recovery',
        ]);
        $this->assertEquals(201, $recovery['headers']['status-code']);

        $lastEmail = $this->getLastEmailByAddress($email, function ($mail) {
            $this->assertStringContainsString('Password Reset', (string) $mail['subject']);
        });
        $tokens = $this->extractQueryParamsFromEmailLink($lastEmail['html']);
        $secret = $tokens['secret'] ?? '';
        $this->assertNotEmpty($secret);

        $update = $this->client->call(Client::METHOD_PATCH, '/users/' . $userId . '/email', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'email' => $newEmail,
        ]);
        $this->assertEquals(200, $update['headers']['status-code']);
        $this->assertEquals($newEmail, $update['body']['email']);

        $account = $this->client->call(Client::METHOD_GET, '/account', array_merge($headers, [
            'cookie' => 'a_session_' . $projectId . '=' . $cookie,
        ]));
        $this->assertEquals(200, $account['headers']['status-code']);
        $this->assertEquals($newEmail, $account['body']['email']);

        $stale = $this->client->call(Client::METHOD_PUT, '/account/recovery', $headers, [
            'userId' => $userId,
            'secret' => $secret,
            'password' => 'new-password',
        ]);
        $this->assertEquals(401, $stale['headers']['status-code']);

        $newRecovery = $this->client->call(Client::METHOD_POST, '/account/recovery', $headers, [
            'email' => $newEmail,
            'url' => 'http://localhost/recovery',
        ]);
        $this->assertEquals(201, $newRecovery['headers']['status-code']);

        $newMail = $this->getLastEmailByAddress($newEmail, function ($mail) {
            $this->assertStringContainsString('Password Reset', (string) $mail['subject']);
        });
        $newTokens = $this->extractQueryParamsFromEmailLink($newMail['html']);
        $this->assertNotEmpty($newTokens['secret'] ?? '');

        $complete = $this->client->call(Client::METHOD_PUT, '/account/recovery', $headers, [
            'userId' => $userId,
            'secret' => $newTokens['secret'],
            'password' => 'new-password',
        ]);
        $this->assertEquals(200, $complete['headers']['status-code']);
    }

    public function testUpdateUserEmailSearch(): void
    {
        $data = $this->ensureUserEmailUpdated();
        $id = $data['userId'] ?? '';
        $newEmail = '"users.service@updated.com"';

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_GET, '/users', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'search' => $newEmail,
        ]);

        $this->assertEquals($response['headers']['status-code'], 200);
        $this->assertNotEmpty($response['body']);
        $this->assertNotEmpty($response['body']['users']);
        $this->assertCount(1, $response['body']['users']);
        $this->assertEquals($response['body']['users'][0]['$id'], $id);

        $response = $this->client->call(Client::METHOD_GET, '/users', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'search' => $id,
        ]);

        $this->assertEquals($response['headers']['status-code'], 200);
        $this->assertNotEmpty($response['body']);
        $this->assertNotEmpty($response['body']['users']);
        $this->assertCount(1, $response['body']['users']);
        $this->assertEquals($response['body']['users'][0]['$id'], $id);
    }

    public function testUpdateUserPassword(): void
    {
        $data = $this->ensureUserEmailUpdated();

        /**
         * Test for SUCCESS
         */
        $session = $this->client->call(Client::METHOD_POST, '/account/sessions/email', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'email' => 'users.service@updated.com',
            'password' => 'password'
        ]);

        $this->assertEquals($session['headers']['status-code'], 201);

        $user = $this->client->call(Client::METHOD_PATCH, '/users/' . $data['userId'] . '/password', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'password' => '',
        ]);

        $this->assertEquals($user['headers']['status-code'], 200);
        $this->assertNotEmpty($user['body']['$id']);
        $this->assertEmpty($user['body']['password']);

        $this->assertEventually(function () {
            $session = $this->client->call(Client::METHOD_POST, '/account/sessions/email', [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], [
                'email' => 'users.service@updated.com',
                'password' => 'password'
            ]);

            $this->assertEquals(401, $session['headers']['status-code']);
        }, 15_000, 500);
        $this->updateProjectinvalidateSessionsProperty(true);
        $user = $this->client->call(Client::METHOD_PATCH, '/users/' . $data['userId'] . '/password', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'password' => 'password2',
        ]);

        $this->assertEquals($user['headers']['status-code'], 200);
        $this->assertNotEmpty($user['body']['$id']);
        $this->assertNotEmpty($user['body']['password']);
        $this->assertConfiguredArgon2Hash($user['body']);

        $sessions = $this->client->call(Client::METHOD_GET, '/users/' . $data['userId'] . '/sessions', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals($sessions['headers']['status-code'], 200);
        $this->assertIsArray($sessions['body']);
        $this->assertEmpty($sessions['body']['sessions']);

        $session = $this->client->call(Client::METHOD_POST, '/account/sessions/email', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'email' => 'users.service@updated.com',
            'password' => 'password2'
        ]);

        $this->assertEquals($session['headers']['status-code'], 201);
        $this->updateProjectinvalidateSessionsProperty(false);
    }

    public function testUpdateUserPasswordEmpty(): void
    {
        $hash = '$2y$04$zsTzx5Gh9luG1E6kRKwKm.FyJ4YLHDgA1NYC.tnKgyToZfrarfJtu';

        $user = $this->client->call(Client::METHOD_POST, '/users/bcrypt', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'userId' => Id::unique(),
            'email' => 'password-empty-' . \uniqid() . '@appwrite.io',
            'password' => $hash,
        ]);

        $this->assertSame(201, $user['headers']['status-code']);
        $this->assertSame('bcrypt', $user['body']['hash']);

        $userId = $user['body']['$id'];

        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $userId . '/password', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'password' => '',
        ]);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame('', $response['body']['password']);

        $user = $this->client->call(Client::METHOD_GET, '/users/' . $userId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertSame(200, $user['headers']['status-code']);
        $this->assertSame('', $user['body']['password']);
        $this->assertSame('bcrypt', $user['body']['hash']);
    }

    public function testCreateUserHashLimits(): void
    {
        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders());

        /**
         * Test for SUCCESS
         */
        $user = $this->client->call(Client::METHOD_POST, '/users/argon2', $headers, [
            'userId' => Id::unique(),
            'email' => 'argon2-limit-' . \uniqid() . '@appwrite.io',
            'password' => '$argon2id$v=19$m=1024,t=2,p=1$TmtWSjZ3aE5keWNEdFlhcg$KjIALjgKcbZxSfJh1RkK6/9wqD+WbGVRjzTJ3BIQaBg',
        ]);

        $this->assertSame(201, $user['headers']['status-code']);
        $this->assertSame('argon2', $user['body']['hash']);

        $digest = 'xX/myGbFU.ZSKHSi6EHdBOySTdYm8QxBLXmOPHrYMwV0mHRBBSBOq';
        $tail = '$TmtWSjZ3aE5keWNEdFlhcg$KjIALjgKcbZxSfJh1RkK6/9wqD+WbGVRjzTJ3BIQaBg';
        $accepted = [
            '/users/bcrypt' => ['$2y$04$' . $digest, '$2a$15$' . $digest, '$2b$12$' . $digest, '$2x$10$' . $digest],
            '/users/argon2' => ['$argon2i$v=19$m=20,t=3,p=2' . $tail, '$argon2i$v=16$m=65536,t=4,p=1' . $tail, '$argon2id$v=19$m=262144,t=10,p=16' . $tail],
            '/users/phpass' => ['$H$9r387rwferoKN7uwHZqNMu98q3U8RO.', '$P$5r387rwferoKN7uwHZqNMu98q3U8RO.', '$P$Er387rwferoKN7uwHZqNMu98q3U8RO.', '$2a$08$' . $digest],
        ];

        foreach ($accepted as $path => $hashes) {
            foreach ($hashes as $hash) {
                $response = $this->client->call(Client::METHOD_POST, $path, $headers, [
                    'userId' => Id::unique(),
                    'email' => 'hash-limit-' . \uniqid() . '@appwrite.io',
                    'password' => $hash,
                ]);

                $this->assertSame(201, $response['headers']['status-code'], $path . ' refused ' . $hash);
            }
        }

        /**
         * Test for FAILURE
         */
        $imports = [
            '/users/bcrypt' => [
                '$2y$16$' . $digest,
                '$2y$31$' . $digest,
                '$2y$03$' . $digest,
                '$2y$1a$' . $digest,
                '$2z$10$' . $digest,
                '$2y$10x' . $digest,
                '$2y$10$' . \substr($digest, 1),
                '$6$rounds=999999999$saltsalt$' . $digest,
                '$2y$10$' . \str_repeat('!', 53),
                '$argon2id$v=19$m=1024,t=2,p=1' . $tail,
            ],
            '/users/argon2' => [
                '$argon2id$v=19$m=4194304,t=2,p=1' . $tail,
                '$argon2id$v=19$m=1024,t=64,p=1' . $tail,
                '$argon2id$v=19$m=262145,t=4,p=1' . $tail,
                '$argon2id$v=19$m=65536,t=4,p=17' . $tail,
                '$argon2id$v=19$m=64,t=1,p=16' . $tail,
                '$argon2id$v=19$m=8,t=1,p=1$YQ$YQ',
                '$argon2id$v=19$m=65536,t=4,p=1$YWJj$KjIALjgKcbZxSfJh1RkK6/9wqD+WbGVRjzTJ3BIQaBg',
                '$argon2id$v=19$m=65536,t=4,p=1$TmtWSjZ3aE5keWNEdFlhcg$YWI',
                '$argon2id$v=19$m=65536,t=0,p=1' . $tail,
                '$argon2id$v=19$t=4,m=65536,p=1' . $tail,
                '$argon2id$v=19$m=65536,t=4,p=1,x=1' . $tail,
                '$argon2id$v=19$m=-1,t=4,p=1' . $tail,
                '$argon2id$m=65536,t=4,p=1' . $tail,
                '$argon2id$v=garbage$m=65536,t=4,p=1' . $tail,
                '$argon2id$v=20$m=65536,t=4,p=1' . $tail,
                '$argon2d$v=19$m=65536,t=4,p=1' . $tail,
                '$argon2id$v=19$m=65536,t=4,p=1$TmtWSjZ3aE5keWNEdFlhcg$',
                '$argon2id$v=19$m=65536,t=4,p=1$TmtWSjZ3aE5keWNEdFlhcg$' . \str_repeat('!', 43),
                '$argon2id$v=19$m=65536,t=4,p=1$!!!!$KjIALjgKcbZxSfJh1RkK6/9wqD+WbGVRjzTJ3BIQaBg',
                '$argon2id$v=19$m=65536,t=4,p=1$TmtWSjZ3aE5keWNEdFlhcg$KjIALjgKcbZxSfJh1RkK6/9wqD+WbGVRjzTJ3BIQaBgaa',
                '$2y$10$' . $digest,
            ],
            '/users/phpass' => [
                '$P$Sr387rwferoKN7uwHZqNMu98q3U8RO.',
                '$P$Fr387rwferoKN7uwHZqNMu98q3U8RO.',
                '$P$4r387rwferoKN7uwHZqNMu98q3U8RO.',
                '$P$-r387rwferoKN7uwHZqNMu98q3U8RO.',
                '$P$Br387rwferoKN7uwHZqNMu98q3U8RO',
                '$S$Br387rwferoKN7uwHZqNMu98q3U8RO.',
                '$P$B' . \str_repeat('!', 30),
                '$2y$10$' . \str_repeat('!', 53),
                '_zzzzsaltiAm7ZTrEBv.k',
                '$2a$31$' . $digest,
            ],
        ];

        foreach ($imports as $path => $hashes) {
            foreach ($hashes as $hash) {
                $response = $this->client->call(Client::METHOD_POST, $path, $headers, [
                    'userId' => Id::unique(),
                    'email' => 'hash-limit-' . \uniqid() . '@appwrite.io',
                    'password' => $hash,
                ]);

                $this->assertSame(400, $response['headers']['status-code'], $path . ' accepted ' . $hash);
                $this->assertSame('general_argument_invalid', $response['body']['type']);
            }
        }

        $costs = [
            ['passwordCpu' => 1048576],
            ['passwordCpu' => 3],
            ['passwordMemory' => 64],
            ['passwordParallel' => 64],
            ['passwordLength' => 4096],
        ];

        foreach ($costs as $cost) {
            $response = $this->client->call(Client::METHOD_POST, '/users/scrypt', $headers, array_merge([
                'userId' => Id::unique(),
                'email' => 'scrypt-limit-' . \uniqid() . '@appwrite.io',
                'password' => '3fdef49701bc4cfaacd551fe017283513284b4731e6945c263246ef948d3cf63b5d269c31fd697246085111a428245e24a4ddc6b64c687bc60a8910dbafc1d5b',
                'passwordSalt' => 'appwrite',
            ], $cost));

            $this->assertSame(400, $response['headers']['status-code'], \array_key_first($cost) . ' was accepted');
            $this->assertSame('general_argument_invalid', $response['body']['type']);
        }
    }

    #[Retry(count: 1)]
    public function testUpdateUserStatus(): void
    {
        $data = $this->setupUser();
        /**
         * Test for SUCCESS
         */
        $user = $this->client->call(Client::METHOD_PATCH, '/users/' . $data['userId'] . '/status', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'status' => false,
        ]);

        $this->assertEquals($user['headers']['status-code'], 200);
        $this->assertEquals($user['body']['status'], false);

        $user = $this->client->call(Client::METHOD_GET, '/users/' . $data['userId'], array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals($user['headers']['status-code'], 200);
        $this->assertEquals($user['body']['status'], false);

        // Reset status back to true for other tests
        $this->client->call(Client::METHOD_PATCH, '/users/' . $data['userId'] . '/status', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'status' => true,
        ]);
    }

    public function testUpdateEmailVerification(): void
    {
        $data = $this->setupUser();
        /**
         * Test for SUCCESS
         */
        $user = $this->client->call(Client::METHOD_PATCH, '/users/' . $data['userId'] . '/verification', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'emailVerification' => true,
        ]);

        $this->assertEquals($user['headers']['status-code'], 200);
        $this->assertEquals($user['body']['emailVerification'], true);

        $user = $this->client->call(Client::METHOD_GET, '/users/' . $data['userId'], array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals($user['headers']['status-code'], 200);
        $this->assertEquals($user['body']['emailVerification'], true);
    }

    #[Retry(count: 1)]
    public function testUpdateAndGetUserPrefs(): void
    {
        $data = $this->setupUser();
        /**
         * Test for SUCCESS
         */
        $user = $this->client->call(Client::METHOD_PATCH, '/users/' . $data['userId'] . '/prefs', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'prefs' => [
                'funcKey1' => 'funcValue1',
                'funcKey2' => 'funcValue2',
            ],
        ]);

        $this->assertEquals($user['headers']['status-code'], 200);
        $this->assertEquals($user['body']['funcKey1'], 'funcValue1');
        $this->assertEquals($user['body']['funcKey2'], 'funcValue2');

        $user = $this->client->call(Client::METHOD_GET, '/users/' . $data['userId'] . '/prefs', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals($user['headers']['status-code'], 200);
        $this->assertEquals($user['body'], [
            'funcKey1' => 'funcValue1',
            'funcKey2' => 'funcValue2',
        ]);

        /**
         * Test for FAILURE
         */
        $user = $this->client->call(Client::METHOD_PATCH, '/users/' . $data['userId'] . '/prefs', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'prefs' => 'bad-string',
        ]);

        $this->assertEquals($user['headers']['status-code'], 400);

        $user = $this->client->call(Client::METHOD_PATCH, '/users/' . $data['userId'] . '/prefs', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals($user['headers']['status-code'], 400);
    }

    public function testUpdateUserNumber(): void
    {
        $data = $this->setupUser();
        $this->setupUser1();

        /**
         * Test for SUCCESS
         */
        $updatedNumber = "";
        $user = $this->client->call(Client::METHOD_PATCH, '/users/' . $data['userId'] . '/phone', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'number' => $updatedNumber,
        ]);

        $this->assertEquals($user['headers']['status-code'], 200);
        $this->assertEmpty($user['body']['phone'] ?? '');

        $user = $this->client->call(Client::METHOD_GET, '/users/' . $data['userId'], array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals($user['headers']['status-code'], 200);
        $this->assertEmpty($user['body']['phone'] ?? '');

        $updatedNumber = "+910000000000"; //dummy number
        $user = $this->client->call(Client::METHOD_PATCH, '/users/' . $data['userId'] . '/phone', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'number' => $updatedNumber,
        ]);

        $this->assertEquals($user['headers']['status-code'], 200);
        $this->assertEquals($user['body']['phone'], $updatedNumber);

        $user = $this->client->call(Client::METHOD_GET, '/users/' . $data['userId'], array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals($user['headers']['status-code'], 200);
        $this->assertEquals($user['body']['phone'], $updatedNumber);

        /**
         * Test for FAILURE
         */

        $errorType = "user_target_already_exists";
        $user1Id = "user1";
        $statusCodeForUserPhoneAlredyExists = 409;

        // adding same number ($updatedNumber) to different user i.e user1
        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $user1Id . '/phone', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'number' => $updatedNumber,
        ]);
        $this->assertEquals($response['headers']['status-code'], $statusCodeForUserPhoneAlredyExists);
        $this->assertNotEmpty($response['body']);
        $this->assertEquals($response['body']['type'], $errorType);

        // Mark phone as updated for search tests
        self::$userNumberUpdated = true;
    }

    public function testUpdateTwoUsersPhoneToEmpty(): void
    {
        $projectId = $this->getProject()['$id'];
        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders());

        // Create two users with distinct valid phone numbers
        $user1 = $this->client->call(Client::METHOD_POST, '/users', $headers, [
            'userId' => Id::unique(),
            'email' => 'user1-phone-empty-test@appwrite.io',
            'password' => 'password',
            'name' => 'User One',
            'phone' => '+16175551201',
        ]);
        $this->assertEquals(201, $user1['headers']['status-code']);
        $this->assertEquals('+16175551201', $user1['body']['phone']);

        $user2 = $this->client->call(Client::METHOD_POST, '/users', $headers, [
            'userId' => Id::unique(),
            'email' => 'user2-phone-empty-test@appwrite.io',
            'password' => 'password',
            'name' => 'User Two',
            'phone' => '+16175551202',
        ]);
        $this->assertEquals(201, $user2['headers']['status-code']);
        $this->assertEquals('+16175551202', $user2['body']['phone']);

        // Update first user's phone to empty - must succeed
        $response1 = $this->client->call(Client::METHOD_PATCH, '/users/' . $user1['body']['$id'] . '/phone', $headers, [
            'number' => '',
        ]);
        $this->assertEquals(200, $response1['headers']['status-code'], 'First user phone should update to empty');
        $this->assertEmpty($response1['body']['phone'] ?? '');

        // Update second user's phone to empty - must succeed (would fail with duplicate if empty was stored as '')
        $response2 = $this->client->call(Client::METHOD_PATCH, '/users/' . $user2['body']['$id'] . '/phone', $headers, [
            'number' => '',
        ]);
        $this->assertEquals(200, $response2['headers']['status-code'], 'Second user phone should update to empty without duplicate error');
        $this->assertEmpty($response2['body']['phone'] ?? '');

        // Verify both users have empty phone via GET
        $get1 = $this->client->call(Client::METHOD_GET, '/users/' . $user1['body']['$id'], $headers);
        $get2 = $this->client->call(Client::METHOD_GET, '/users/' . $user2['body']['$id'], $headers);
        $this->assertEquals(200, $get1['headers']['status-code']);
        $this->assertEquals(200, $get2['headers']['status-code']);
        $this->assertEmpty($get1['body']['phone'] ?? '');
        $this->assertEmpty($get2['body']['phone'] ?? '');
    }

    public function testUpdateUserNumberSearch(): void
    {
        $data = $this->ensureUserNumberUpdated();
        $id = $data['userId'] ?? '';
        $newNumber = "+910000000000"; //dummy number

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_GET, '/users', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'search' => $newNumber,
        ]);

        $this->assertEquals($response['headers']['status-code'], 200);
        $this->assertNotEmpty($response['body']);
        $this->assertNotEmpty($response['body']['users']);
        $this->assertCount(1, $response['body']['users']);
        $this->assertEquals($response['body']['users'][0]['$id'], $id);
        $this->assertEquals($response['body']['users'][0]['phone'], $newNumber);
    }

    public static function userLabelsProvider(): array
    {
        return [
            'single label' => [
                ['admin'],
                Response::STATUS_CODE_OK,
                ['admin'],
            ],
            'replace with multiple labels' => [
                ['vip', 'pro'],
                Response::STATUS_CODE_OK,
                ['vip', 'pro'],
            ],
            'clear labels' => [
                [],
                Response::STATUS_CODE_OK,
                [],
            ],
            'duplicate labels' => [
                ['vip', 'vip', 'pro'],
                Response::STATUS_CODE_OK,
                ['vip', 'pro'],
            ],
            'invalid label' => [
                ['invalid-label'],
                Response::STATUS_CODE_BAD_REQUEST,
                [],
            ],
            'too long' => [
                [\str_repeat('a', 129)],
                Response::STATUS_CODE_BAD_REQUEST,
                [],
            ],
            'too many labels' => [
                [\array_fill(0, 101, 'a')],
                Response::STATUS_CODE_BAD_REQUEST,
                [],
            ],
        ];
    }

    #[DataProvider('userLabelsProvider')]
    public function testUpdateUserLabels(array $labels, int $expectedStatus, array $expectedLabels): void
    {
        $data = $this->setupUser();

        $user = $this->client->call(Client::METHOD_PUT, '/users/' . $data['userId'] . '/labels', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'labels' => $labels,
        ]);

        $this->assertEquals($expectedStatus, $user['headers']['status-code']);
        if ($expectedStatus === Response::STATUS_CODE_OK) {
            $this->assertEquals($user['body']['labels'], $expectedLabels);
        }
    }

    public function testUpdateUserLabelsWithoutLabels(): void
    {
        $data = $this->setupUser();

        $user = $this->client->call(Client::METHOD_PUT, '/users/' . $data['userId'] . '/labels', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), []);

        $this->assertEquals(Response::STATUS_CODE_BAD_REQUEST, $user['headers']['status-code']);
    }

    public function testUpdateUserLabelsNonExistentUser(): void
    {
        $user = $this->client->call(Client::METHOD_PUT, '/users/dne/labels', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'labels' => ['admin'],
        ]);

        $this->assertEquals(Response::STATUS_CODE_NOT_FOUND, $user['headers']['status-code']);
    }

    public function testCreateUserTarget(): void
    {
        $data = $this->setupUser();

        $provider = $this->client->call(Client::METHOD_POST, '/messaging/providers/sendgrid', \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'providerId' => Id::unique(),
            'name' => 'Sengrid1',
            'apiKey' => 'my-apikey',
            'from' => 'from@domain.com',
        ]);
        $this->assertEquals(201, $provider['headers']['status-code']);
        $response = $this->client->call(Client::METHOD_POST, '/users/' . $data['userId'] . '/targets', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'targetId' => Id::unique(),
            'providerId' => $provider['body']['$id'],
            'providerType' => 'email',
            'identifier' => 'random-email@mail.org',
        ]);
        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertEquals($provider['body']['$id'], $response['body']['providerId']);
        $this->assertEquals('random-email@mail.org', $response['body']['identifier']);

        // Cache for other tests
        $projectId = $this->getProject()['$id'];
        self::$cachedUserTarget[$projectId] = $response['body'];
    }

    public function testUpdateUserTarget(): void
    {
        $data = $this->setupUserTarget();

        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $data['userId'] . '/targets/' . $data['$id'], array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'identifier' => 'random-email1@mail.org',
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('random-email1@mail.org', $response['body']['identifier']);
        $this->assertEquals(false, $response['body']['expired']);

        // Update cache with new data
        $projectId = $this->getProject()['$id'];
        self::$cachedUserTarget[$projectId] = $response['body'];
    }

    public function testListUserTarget(): void
    {
        $data = $this->setupUserTarget();

        $response = $this->client->call(Client::METHOD_GET, '/users/' . $data['userId'] . '/targets', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertGreaterThanOrEqual(1, \count($response['body']['targets']));
    }

    public function testGetUserTarget(): void
    {
        $data = $this->setupUserTarget();

        $response = $this->client->call(Client::METHOD_GET, '/users/' . $data['userId'] . '/targets/' . $data['$id'], array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals($data['$id'], $response['body']['$id']);
    }

    public function testDeleteUserTarget(): void
    {
        $data = $this->setupUserTarget();

        $response = $this->client->call(Client::METHOD_DELETE, '/users/' . $data['userId'] . '/targets/' . $data['$id'], array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals(204, $response['headers']['status-code']);

        // Clear cached target since it was deleted
        $projectId = $this->getProject()['$id'];
        unset(self::$cachedUserTarget[$projectId]);

        $response = $this->client->call(Client::METHOD_GET, '/users/' . $data['userId'] . '/targets', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals(200, $response['headers']['status-code']);
    }

    public function testDeleteUser(): void
    {
        // Create a new user specifically for deletion test
        $userId = Id::unique();
        $user = $this->client->call(Client::METHOD_POST, '/users', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'userId' => $userId,
            'email' => 'deletetest@example.com',
            'password' => 'password',
            'name' => 'Delete Test User',
        ]);

        $this->assertEquals(201, $user['headers']['status-code']);

        /**
         * Test for SUCCESS
         */
        $user = $this->client->call(Client::METHOD_DELETE, '/users/' . $userId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals($user['headers']['status-code'], 204);

        /**
         * Test for FAILURE
         */
        $user = $this->client->call(Client::METHOD_DELETE, '/users/' . $userId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals($user['headers']['status-code'], 404);
    }

    public function testUserJWT()
    {
        // Create user
        $userId = Id::unique();
        $user = $this->client->call(Client::METHOD_POST, '/users', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'userId' => $userId,
            'email' => 'jwtuser@appwrite.io',
            'password' => 'password',
        ], false);
        $this->assertEquals($user['headers']['status-code'], 201);

        // Create JWT 0, with no session available
        $response = $this->client->call(Client::METHOD_POST, '/users/' . $userId . '/jwts', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), []);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['jwt']);
        $jwt0 = $response['body']['jwt'];

        // Ensure JWT 0 works
        $response = $this->client->call(Client::METHOD_GET, '/account', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-jwt' => $jwt0,
        ]));

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals($userId, $response['body']['$id']);

        // Create two sessions
        $response = $this->client->call(Client::METHOD_POST, '/account/sessions/email', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'email' => 'jwtuser@appwrite.io',
            'password' => 'password',
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertEquals($userId, $response['body']['userId']);
        $this->assertNotEmpty($response['body']['$id']);
        $session1Id = $response['body']['$id'];

        $response = $this->client->call(Client::METHOD_POST, '/account/sessions/email', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'email' => 'jwtuser@appwrite.io',
            'password' => 'password',
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertEquals($userId, $response['body']['userId']);
        $this->assertNotEmpty($response['body']['$id']);
        $session2Id = $response['body']['$id'];

        // Create JWT 1 for older session by ID
        $response = $this->client->call(Client::METHOD_POST, '/users/' . $userId . '/jwts', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'sessionId' => $session1Id
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['jwt']);
        $jwt1 = $response['body']['jwt'];

        // Ensure JWT 1 works
        $response = $this->client->call(Client::METHOD_GET, '/account', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-jwt' => $jwt1,
        ]));

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals($userId, $response['body']['$id']);

        // Create JWT 2 for latest session using the 'recent()' keyword. The
        // legacy bare 'recent' is rewritten by the V27 request filter, covered
        // by tests/unit/Utopia/Request/Filters/V27Test.php.
        $response = $this->client->call(Client::METHOD_POST, '/users/' . $userId . '/jwts', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'duration' => 5,
            'sessionId' => 'recent()'
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['jwt']);
        $jwt2 = $response['body']['jwt'];

        // Older clients still send the bare 'recent'; the V27 request filter
        // rewrites it to 'recent()' for any pre-2.0.0 response format.
        $response = $this->client->call(Client::METHOD_POST, '/users/' . $userId . '/jwts', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.5',
        ], $this->getHeaders()), [
            'duration' => 5,
            'sessionId' => 'recent'
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['jwt']);

        // Without the legacy header the bare word is an ordinary session ID,
        // so no session matches and the JWT carries none.
        $response = $this->client->call(Client::METHOD_POST, '/users/' . $userId . '/jwts', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'duration' => 5,
            'sessionId' => 'recent'
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['jwt']);

        // Ensure JWT 2 works
        $response = $this->client->call(Client::METHOD_GET, '/account', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-jwt' => $jwt2,
        ]));

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals($userId, $response['body']['$id']);

        // Create JWT 3 without session ID, defaults to the most recent session
        $response = $this->client->call(Client::METHOD_POST, '/users/' . $userId . '/jwts', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), []);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['jwt']);
        $jwt3 = $response['body']['jwt'];

        // Ensure JWT 3 works
        $response = $this->client->call(Client::METHOD_GET, '/account', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-jwt' => $jwt3,
        ]));

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals($userId, $response['body']['$id']);

        // Wait, ensure JWT 2 no longer works because of short duration

        \sleep(10);
        $response = $this->client->call(Client::METHOD_GET, '/account', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-jwt' => $jwt2,
        ]));

        $this->assertEquals(401, $response['headers']['status-code']);

        // Delete session 1, ensure JWT 1 no longer works because of session missing

        $response = $this->client->call(Client::METHOD_DELETE, '/users/' . $userId . '/sessions/' . $session1Id, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals(204, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_GET, '/account', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-jwt' => $jwt1,
        ]));

        $this->assertEquals(401, $response['headers']['status-code']);

        // Delete session 2, ensure JWT 3 no longer works because of session missing

        $response = $this->client->call(Client::METHOD_DELETE, '/users/' . $userId . '/sessions/' . $session2Id, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals(204, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_GET, '/account', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-jwt' => $jwt3,
        ]));

        $this->assertEquals(401, $response['headers']['status-code']);

        // Ensure JWT 0 works still even with no sessions

        $response = $this->client->call(Client::METHOD_GET, '/account', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-jwt' => $jwt0,
        ]));

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals($userId, $response['body']['$id']);

        // Cleanup after test

        $response = $this->client->call(Client::METHOD_DELETE, '/users/' . $userId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals($response['headers']['status-code'], 204);
    }

    public function testDeleteUserSessionRequiresOwnership(): void
    {
        $projectId = $this->getProject()['$id'];
        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders());

        $userAId = Id::unique();
        $userA = $this->client->call(Client::METHOD_POST, '/users', $headers, [
            'userId' => $userAId,
            'email' => 'session-owner-' . $userAId . '@example.com',
            'password' => 'password',
            'name' => 'Session Owner',
        ]);
        $this->assertEquals(201, $userA['headers']['status-code']);

        $userBId = Id::unique();
        $userB = $this->client->call(Client::METHOD_POST, '/users', $headers, [
            'userId' => $userBId,
            'email' => 'session-other-' . $userBId . '@example.com',
            'password' => 'password',
            'name' => 'Other User',
        ]);
        $this->assertEquals(201, $userB['headers']['status-code']);

        $session = $this->client->call(Client::METHOD_POST, '/users/' . $userAId . '/sessions', $headers);
        $this->assertEquals(201, $session['headers']['status-code']);
        $sessionId = $session['body']['$id'];

        $sessions = $this->client->call(Client::METHOD_GET, '/users/' . $userAId . '/sessions', $headers);
        $this->assertEquals(200, $sessions['headers']['status-code']);
        $this->assertEquals(1, $sessions['body']['total']);
        $this->assertCount(1, $sessions['body']['sessions']);
        $this->assertEquals($sessionId, $sessions['body']['sessions'][0]['$id']);

        $response = $this->client->call(Client::METHOD_DELETE, '/users/' . $userBId . '/sessions/' . $sessionId, $headers);
        $this->assertEquals(404, $response['headers']['status-code']);
        $this->assertEquals('user_session_not_found', $response['body']['type']);

        $sessions = $this->client->call(Client::METHOD_GET, '/users/' . $userAId . '/sessions', $headers);
        $this->assertEquals(200, $sessions['headers']['status-code']);
        $this->assertEquals(1, $sessions['body']['total']);
        $this->assertCount(1, $sessions['body']['sessions']);
        $this->assertEquals($sessionId, $sessions['body']['sessions'][0]['$id']);

        $response = $this->client->call(Client::METHOD_DELETE, '/users/' . $userAId . '/sessions/' . $sessionId, $headers);
        $this->assertEquals(204, $response['headers']['status-code']);

        $sessions = $this->client->call(Client::METHOD_GET, '/users/' . $userAId . '/sessions', $headers);
        $this->assertEquals(200, $sessions['headers']['status-code']);
        $this->assertEquals(0, $sessions['body']['total']);
        $this->assertEmpty($sessions['body']['sessions']);

        $response = $this->client->call(Client::METHOD_DELETE, '/users/' . $userAId, $headers);
        $this->assertEquals(204, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_DELETE, '/users/' . $userBId, $headers);
        $this->assertEquals(204, $response['headers']['status-code']);
    }

    // TODO add test for all sessions delete

    /**
     * Test PATCH /users/:userId/impersonator - set and unset impersonator capability
     */
    public function testUpdateUserImpersonator(): void
    {
        $projectId = $this->getProject()['$id'];
        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders());

        $user = $this->client->call(Client::METHOD_POST, '/users', $headers, [
            'userId' => Id::unique(),
            'email' => 'impersonator-update-test@appwrite.io',
            'password' => 'password',
            'name' => 'Impersonator Update Test',
        ]);
        $this->assertEquals(201, $user['headers']['status-code']);
        $userId = $user['body']['$id'];

        $this->assertFalse($user['body']['impersonator'] ?? false);

        $updated = $this->client->call(Client::METHOD_PATCH, '/users/' . $userId . '/impersonator', $headers, [
            'impersonator' => true,
        ]);
        $this->assertEquals(200, $updated['headers']['status-code']);
        $this->assertTrue($updated['body']['impersonator']);
        $this->assertEquals($userId, $updated['body']['$id']);

        $get = $this->client->call(Client::METHOD_GET, '/users/' . $userId, $headers);
        $this->assertEquals(200, $get['headers']['status-code']);
        $this->assertTrue($get['body']['impersonator']);

        $updated = $this->client->call(Client::METHOD_PATCH, '/users/' . $userId . '/impersonator', $headers, [
            'impersonator' => false,
        ]);
        $this->assertEquals(200, $updated['headers']['status-code']);
        $this->assertFalse($updated['body']['impersonator']);

        $get = $this->client->call(Client::METHOD_GET, '/users/' . $userId, $headers);
        $this->assertEquals(200, $get['headers']['status-code']);
        $this->assertFalse($get['body']['impersonator']);
    }

    /**
     * Test impersonation by user ID: session auth + header → act as target user, account returns target + impersonatorUserId
     */
    public function testImpersonateByUserId(): void
    {
        $projectId = $this->getProject()['$id'];
        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders());

        $userA = $this->client->call(Client::METHOD_POST, '/users', $headers, [
            'userId' => Id::unique(),
            'email' => 'impersonator-a@appwrite.io',
            'password' => 'password',
            'name' => 'User A Impersonator',
        ]);
        $this->assertEquals(201, $userA['headers']['status-code']);
        $idA = $userA['body']['$id'];

        $userB = $this->client->call(Client::METHOD_POST, '/users', $headers, [
            'userId' => Id::unique(),
            'email' => 'impersonator-target-b@appwrite.io',
            'password' => 'password',
            'name' => 'User B Target',
        ]);
        $this->assertEquals(201, $userB['headers']['status-code']);
        $idB = $userB['body']['$id'];

        $patch = $this->client->call(Client::METHOD_PATCH, '/users/' . $idA . '/impersonator', $headers, ['impersonator' => true]);
        $this->assertEquals(200, $patch['headers']['status-code']);

        $session = $this->client->call(Client::METHOD_POST, '/users/' . $idA . '/sessions', $headers);
        $this->assertEquals(201, $session['headers']['status-code']);
        $sessionSecret = $session['body']['secret'];

        $accountHeaders = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-session' => $sessionSecret,
            'x-appwrite-impersonate-user-id' => $idB,
        ];

        $account = $this->client->call(Client::METHOD_GET, '/account', $accountHeaders);
        $this->assertEquals(200, $account['headers']['status-code']);
        $this->assertEquals($idB, $account['body']['$id']);
        $this->assertEquals('User B Target', $account['body']['name']);
        $this->assertEquals($idA, $account['body']['impersonatorUserId']);

        $withoutHeader = $this->client->call(Client::METHOD_GET, '/account', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-session' => $sessionSecret,
        ]);
        $this->assertEquals(200, $withoutHeader['headers']['status-code']);
        $this->assertEquals($idA, $withoutHeader['body']['$id']);
        $this->assertEquals('User A Impersonator', $withoutHeader['body']['name']);
        $this->assertArrayHasKey('impersonatorUserId', $withoutHeader['body']);
        $this->assertNull($withoutHeader['body']['impersonatorUserId']);
    }

    public function testImpersonationRequiresUnblockedImpersonator(): void
    {
        $projectId = $this->getProject()['$id'];
        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders());

        $impersonator = $this->client->call(Client::METHOD_POST, '/users', $headers, [
            'userId' => Id::unique(),
            'email' => 'blocked-impersonator-' . \uniqid() . '@appwrite.io',
            'password' => 'password',
        ]);
        $this->assertEquals(201, $impersonator['headers']['status-code']);
        $impersonatorId = $impersonator['body']['$id'];

        $target = $this->client->call(Client::METHOD_POST, '/users', $headers, [
            'userId' => Id::unique(),
            'email' => 'blocked-impersonator-target-' . \uniqid() . '@appwrite.io',
            'password' => 'password',
        ]);
        $this->assertEquals(201, $target['headers']['status-code']);
        $targetId = $target['body']['$id'];

        $patch = $this->client->call(Client::METHOD_PATCH, '/users/' . $impersonatorId . '/impersonator', $headers, ['impersonator' => true]);
        $this->assertEquals(200, $patch['headers']['status-code']);

        $session = $this->client->call(Client::METHOD_POST, '/users/' . $impersonatorId . '/sessions', $headers);
        $this->assertEquals(201, $session['headers']['status-code']);

        $accountHeaders = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-session' => $session['body']['secret'],
            'x-appwrite-impersonate-user-id' => $targetId,
        ];

        /**
         * Test for SUCCESS
         */
        $account = $this->client->call(Client::METHOD_GET, '/account', $accountHeaders);
        $this->assertEquals(200, $account['headers']['status-code']);
        $this->assertEquals($targetId, $account['body']['$id']);

        /**
         * Test for FAILURE
         */
        $status = $this->client->call(Client::METHOD_PATCH, '/users/' . $impersonatorId . '/status', $headers, ['status' => false]);
        $this->assertEquals(200, $status['headers']['status-code']);

        $account = $this->client->call(Client::METHOD_GET, '/account', $accountHeaders);
        $this->assertEquals(403, $account['headers']['status-code']);
        $this->assertEquals('user_blocked', $account['body']['type']);

        $account = $this->client->call(Client::METHOD_GET, '/account', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-session' => $session['body']['secret'],
        ], [
            'impersonateUserId' => $targetId,
        ]);
        $this->assertEquals(403, $account['headers']['status-code']);
        $this->assertEquals('user_blocked', $account['body']['type']);
    }

    /**
     * Test impersonation by email header
     */
    public function testImpersonateByEmail(): void
    {
        $projectId = $this->getProject()['$id'];
        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders());

        $userA = $this->client->call(Client::METHOD_POST, '/users', $headers, [
            'userId' => Id::unique(),
            'email' => 'impersonate-by-email-actor@appwrite.io',
            'password' => 'password',
            'name' => 'Actor',
        ]);
        $this->assertEquals(201, $userA['headers']['status-code']);
        $idA = $userA['body']['$id'];

        $targetEmail = 'impersonate-by-email-target@appwrite.io';
        $userB = $this->client->call(Client::METHOD_POST, '/users', $headers, [
            'userId' => Id::unique(),
            'email' => $targetEmail,
            'password' => 'password',
            'name' => 'Target By Email',
        ]);
        $this->assertEquals(201, $userB['headers']['status-code']);
        $idB = $userB['body']['$id'];

        $this->client->call(Client::METHOD_PATCH, '/users/' . $idA . '/impersonator', $headers, ['impersonator' => true]);
        $session = $this->client->call(Client::METHOD_POST, '/users/' . $idA . '/sessions', $headers);
        $this->assertEquals(201, $session['headers']['status-code']);

        $account = $this->client->call(Client::METHOD_GET, '/account', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-session' => $session['body']['secret'],
            'x-appwrite-impersonate-user-email' => $targetEmail,
        ]);
        $this->assertEquals(200, $account['headers']['status-code']);
        $this->assertEquals($idB, $account['body']['$id']);
        $this->assertEquals($idA, $account['body']['impersonatorUserId']);
    }

    /**
     * Test impersonation by phone header
     */
    public function testImpersonateByPhone(): void
    {
        $projectId = $this->getProject()['$id'];
        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders());

        $userA = $this->client->call(Client::METHOD_POST, '/users', $headers, [
            'userId' => Id::unique(),
            'email' => 'impersonate-by-phone-actor@appwrite.io',
            'password' => 'password',
            'name' => 'Actor Phone',
        ]);
        $this->assertEquals(201, $userA['headers']['status-code']);
        $idA = $userA['body']['$id'];

        $targetPhone = '+1555010200';
        $userB = $this->client->call(Client::METHOD_POST, '/users', $headers, [
            'userId' => Id::unique(),
            'phone' => $targetPhone,
            'name' => 'Target By Phone',
        ]);
        $this->assertEquals(201, $userB['headers']['status-code']);
        $idB = $userB['body']['$id'];

        $this->client->call(Client::METHOD_PATCH, '/users/' . $idA . '/impersonator', $headers, ['impersonator' => true]);
        $session = $this->client->call(Client::METHOD_POST, '/users/' . $idA . '/sessions', $headers);
        $this->assertEquals(201, $session['headers']['status-code']);

        $account = $this->client->call(Client::METHOD_GET, '/account', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-session' => $session['body']['secret'],
            'x-appwrite-impersonate-user-phone' => $targetPhone,
        ]);
        $this->assertEquals(200, $account['headers']['status-code']);
        $this->assertEquals($idB, $account['body']['$id']);
        $this->assertEquals($idA, $account['body']['impersonatorUserId']);
    }

    /**
     * Test that user without impersonator capability does not get swapped when sending impersonation header
     */
    public function testImpersonationRequiresCapability(): void
    {
        $projectId = $this->getProject()['$id'];
        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders());

        $userA = $this->client->call(Client::METHOD_POST, '/users', $headers, [
            'userId' => Id::unique(),
            'email' => 'non-impersonator@appwrite.io',
            'password' => 'password',
            'name' => 'Non Impersonator',
        ]);
        $this->assertEquals(201, $userA['headers']['status-code']);
        $idA = $userA['body']['$id'];

        $userB = $this->client->call(Client::METHOD_POST, '/users', $headers, [
            'userId' => Id::unique(),
            'email' => 'other-user@appwrite.io',
            'password' => 'password',
            'name' => 'Other User',
        ]);
        $this->assertEquals(201, $userB['headers']['status-code']);
        $idB = $userB['body']['$id'];

        $session = $this->client->call(Client::METHOD_POST, '/users/' . $idA . '/sessions', $headers);
        $this->assertEquals(201, $session['headers']['status-code']);

        $account = $this->client->call(Client::METHOD_GET, '/account', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-session' => $session['body']['secret'],
            'x-appwrite-impersonate-user-id' => $idB,
        ]);
        $this->assertEquals(200, $account['headers']['status-code']);
        $this->assertEquals($idA, $account['body']['$id']);
        $this->assertEquals('Non Impersonator', $account['body']['name']);
        $this->assertArrayHasKey('impersonatorUserId', $account['body']);
        $this->assertNull($account['body']['impersonatorUserId']);
    }

    /**
     * Test that a normal user does not gain users.read while sending impersonation headers
     */
    public function testImpersonationUsersReadScopeRequiresCapability(): void
    {
        $projectId = $this->getProject()['$id'];
        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders());

        $userA = $this->client->call(Client::METHOD_POST, '/users', $headers, [
            'userId' => Id::unique(),
            'email' => 'non-impersonator-scope@appwrite.io',
            'password' => 'password',
            'name' => 'Non Impersonator Scope',
        ]);
        $this->assertEquals(201, $userA['headers']['status-code']);
        $idA = $userA['body']['$id'];

        $userB = $this->client->call(Client::METHOD_POST, '/users', $headers, [
            'userId' => Id::unique(),
            'email' => 'non-impersonator-scope-target@appwrite.io',
            'password' => 'password',
            'name' => 'Non Impersonator Scope Target',
        ]);
        $this->assertEquals(201, $userB['headers']['status-code']);

        $session = $this->client->call(Client::METHOD_POST, '/users/' . $idA . '/sessions', $headers);
        $this->assertEquals(201, $session['headers']['status-code']);

        $users = $this->client->call(Client::METHOD_GET, '/users', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-session' => $session['body']['secret'],
            'x-appwrite-impersonate-user-id' => $userB['body']['$id'],
        ]);
        $this->assertEquals(401, $users['headers']['status-code']);
        $this->assertEquals('general_unauthorized_scope', $users['body']['type']);
    }

    /**
     * Test that email and phone impersonation headers are ignored for users without impersonator capability
     */
    public function testImpersonationByEmailAndPhoneRequireCapability(): void
    {
        $projectId = $this->getProject()['$id'];
        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders());

        $userA = $this->client->call(Client::METHOD_POST, '/users', $headers, [
            'userId' => Id::unique(),
            'email' => 'non-impersonator-headers@appwrite.io',
            'password' => 'password',
            'name' => 'Non Impersonator Headers',
        ]);
        $this->assertEquals(201, $userA['headers']['status-code']);
        $idA = $userA['body']['$id'];

        $targetEmail = 'non-impersonator-target-email@appwrite.io';
        $targetByEmail = $this->client->call(Client::METHOD_POST, '/users', $headers, [
            'userId' => Id::unique(),
            'email' => $targetEmail,
            'password' => 'password',
            'name' => 'Target Email',
        ]);
        $this->assertEquals(201, $targetByEmail['headers']['status-code']);

        $targetPhone = '+1555010300';
        $targetByPhone = $this->client->call(Client::METHOD_POST, '/users', $headers, [
            'userId' => Id::unique(),
            'phone' => $targetPhone,
            'name' => 'Target Phone',
        ]);
        $this->assertEquals(201, $targetByPhone['headers']['status-code']);

        $session = $this->client->call(Client::METHOD_POST, '/users/' . $idA . '/sessions', $headers);
        $this->assertEquals(201, $session['headers']['status-code']);

        $accountByEmail = $this->client->call(Client::METHOD_GET, '/account', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-session' => $session['body']['secret'],
            'x-appwrite-impersonate-user-email' => $targetEmail,
        ]);
        $this->assertEquals(200, $accountByEmail['headers']['status-code']);
        $this->assertEquals($idA, $accountByEmail['body']['$id']);
        $this->assertEquals('Non Impersonator Headers', $accountByEmail['body']['name']);
        $this->assertArrayHasKey('impersonatorUserId', $accountByEmail['body']);
        $this->assertNull($accountByEmail['body']['impersonatorUserId']);

        $accountByPhone = $this->client->call(Client::METHOD_GET, '/account', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-session' => $session['body']['secret'],
            'x-appwrite-impersonate-user-phone' => $targetPhone,
        ]);
        $this->assertEquals(200, $accountByPhone['headers']['status-code']);
        $this->assertEquals($idA, $accountByPhone['body']['$id']);
        $this->assertEquals('Non Impersonator Headers', $accountByPhone['body']['name']);
        $this->assertArrayHasKey('impersonatorUserId', $accountByPhone['body']);
        $this->assertNull($accountByPhone['body']['impersonatorUserId']);
    }

    /**
     * Test that impersonator users get users.read before selecting a target
     */
    public function testImpersonatorUsersReadScopeWithoutActiveImpersonation(): void
    {
        $projectId = $this->getProject()['$id'];
        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders());

        $user = $this->client->call(Client::METHOD_POST, '/users', $headers, [
            'userId' => Id::unique(),
            'email' => 'impersonator-browse-users@appwrite.io',
            'password' => 'password',
            'name' => 'Impersonator Browse Users',
        ]);
        $this->assertEquals(201, $user['headers']['status-code']);

        $patch = $this->client->call(
            Client::METHOD_PATCH,
            '/users/' . $user['body']['$id'] . '/impersonator',
            $headers,
            ['impersonator' => true]
        );
        $this->assertEquals(200, $patch['headers']['status-code']);

        $session = $this->client->call(Client::METHOD_POST, '/users/' . $user['body']['$id'] . '/sessions', $headers);
        $this->assertEquals(201, $session['headers']['status-code']);

        $users = $this->client->call(Client::METHOD_GET, '/users', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-session' => $session['body']['secret'],
        ]);
        $this->assertEquals(200, $users['headers']['status-code']);
        $this->assertIsArray($users['body']['users']);
        $this->assertGreaterThanOrEqual(1, count($users['body']['users']));
    }

    /**
     * Test that when impersonating, users.read scope is granted and list users succeeds
     */
    public function testImpersonationUsersReadScope(): void
    {
        $projectId = $this->getProject()['$id'];
        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders());

        $userA = $this->client->call(Client::METHOD_POST, '/users', $headers, [
            'userId' => Id::unique(),
            'email' => 'impersonator-list-test@appwrite.io',
            'password' => 'password',
            'name' => 'Impersonator List Test',
        ]);
        $this->assertEquals(201, $userA['headers']['status-code']);
        $idA = $userA['body']['$id'];

        $userB = $this->client->call(Client::METHOD_POST, '/users', $headers, [
            'userId' => Id::unique(),
            'email' => 'impersonator-list-target@appwrite.io',
            'password' => 'password',
            'name' => 'List Target',
        ]);
        $this->assertEquals(201, $userB['headers']['status-code']);
        $idB = $userB['body']['$id'];

        $this->client->call(Client::METHOD_PATCH, '/users/' . $idA . '/impersonator', $headers, ['impersonator' => true]);
        $session = $this->client->call(Client::METHOD_POST, '/users/' . $idA . '/sessions', $headers);
        $this->assertEquals(201, $session['headers']['status-code']);

        $listHeaders = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-session' => $session['body']['secret'],
            'x-appwrite-impersonate-user-id' => $idB,
        ];

        $users = $this->client->call(Client::METHOD_GET, '/users', $listHeaders);
        $this->assertEquals(200, $users['headers']['status-code']);
        $this->assertIsArray($users['body']['users']);
        $this->assertGreaterThanOrEqual(2, count($users['body']['users']));
    }

    /**
     * Test list users with query filter on impersonator attribute
     */
    public function testListUsersFilterByImpersonator(): void
    {
        $projectId = $this->getProject()['$id'];
        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders());

        $userWithImpersonator = $this->client->call(Client::METHOD_POST, '/users', $headers, [
            'userId' => Id::unique(),
            'email' => 'filter-impersonator-true@appwrite.io',
            'password' => 'password',
            'name' => 'Has Impersonator',
        ]);
        $this->assertEquals(201, $userWithImpersonator['headers']['status-code']);
        $this->client->call(Client::METHOD_PATCH, '/users/' . $userWithImpersonator['body']['$id'] . '/impersonator', $headers, ['impersonator' => true]);

        $response = $this->client->call(Client::METHOD_GET, '/users', $headers, [
            'queries' => [
                Query::equal('impersonator', [true])->toString(),
            ],
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertIsArray($response['body']['users']);
        $userIds = array_column($response['body']['users'], '$id');
        $this->assertContains($userWithImpersonator['body']['$id'], $userIds);

        $response = $this->client->call(Client::METHOD_GET, '/users', $headers, [
            'queries' => [
                Query::equal('impersonator', [false])->toString(),
            ],
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertIsArray($response['body']['users']);
    }

    /**
     * Test impersonation via URL query params — mirrors the ?project= pattern.
     * Allows Console to embed impersonation in direct file/image URLs where headers cannot be set.
     */
    public function testImpersonateByQueryParams(): void
    {
        $projectId = $this->getProject()['$id'];
        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders());

        $emailA = 'queryparam-impersonator-' . \uniqid() . '@appwrite.io';
        $emailB = 'queryparam-target-' . \uniqid() . '@appwrite.io';
        $emailC = 'queryparam-target-c-' . \uniqid() . '@appwrite.io';
        $phone = '+1' . \rand(1000000000, 9999999999);

        $userA = $this->client->call(Client::METHOD_POST, '/users', $headers, [
            'userId' => Id::unique(),
            'email' => $emailA,
            'password' => 'password',
            'name' => 'Query Param Impersonator',
        ]);
        $this->assertEquals(201, $userA['headers']['status-code']);
        $idA = $userA['body']['$id'];

        $userB = $this->client->call(Client::METHOD_POST, '/users', $headers, [
            'userId' => Id::unique(),
            'email' => $emailB,
            'password' => 'password',
            'name' => 'Query Param Target',
        ]);
        $this->assertEquals(201, $userB['headers']['status-code']);
        $idB = $userB['body']['$id'];

        $patch = $this->client->call(Client::METHOD_PATCH, '/users/' . $idA . '/impersonator', $headers, ['impersonator' => true]);
        $this->assertEquals(200, $patch['headers']['status-code']);

        $session = $this->client->call(Client::METHOD_POST, '/users/' . $idA . '/sessions', $headers);
        $this->assertEquals(201, $session['headers']['status-code']);
        $sessionSecret = $session['body']['secret'];

        $sessionHeaders = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-session' => $sessionSecret,
        ];

        // Impersonate by user ID via query param
        $account = $this->client->call(Client::METHOD_GET, '/account', $sessionHeaders, [
            'impersonateUserId' => $idB,
        ]);
        $this->assertEquals(200, $account['headers']['status-code']);
        $this->assertEquals($idB, $account['body']['$id']);
        $this->assertEquals('Query Param Target', $account['body']['name']);
        $this->assertEquals($idA, $account['body']['impersonatorUserId']);

        // Impersonate by email via query param
        $accountByEmail = $this->client->call(Client::METHOD_GET, '/account', $sessionHeaders, [
            'impersonateEmail' => $emailB,
        ]);
        $this->assertEquals(200, $accountByEmail['headers']['status-code']);
        $this->assertEquals($idB, $accountByEmail['body']['$id']);
        $this->assertEquals($idA, $accountByEmail['body']['impersonatorUserId']);

        // Impersonate by phone via query param (update target user with a phone first)
        $this->client->call(Client::METHOD_PATCH, '/users/' . $idB . '/phone', $headers, [
            'number' => $phone,
        ]);
        $accountByPhone = $this->client->call(Client::METHOD_GET, '/account', $sessionHeaders, [
            'impersonatePhone' => $phone,
        ]);
        $this->assertEquals(200, $accountByPhone['headers']['status-code']);
        $this->assertEquals($idB, $accountByPhone['body']['$id']);
        $this->assertEquals($idA, $accountByPhone['body']['impersonatorUserId']);

        // Header takes priority over query param when both are present
        $userC = $this->client->call(Client::METHOD_POST, '/users', $headers, [
            'userId' => Id::unique(),
            'email' => $emailC,
            'password' => 'password',
            'name' => 'Query Param Target C',
        ]);
        $this->assertEquals(201, $userC['headers']['status-code']);
        $idC = $userC['body']['$id'];

        $accountHeaderPriority = $this->client->call(
            Client::METHOD_GET,
            '/account',
            array_merge($sessionHeaders, ['x-appwrite-impersonate-user-id' => $idC]),
            ['impersonateUserId' => $idB]
        );
        $this->assertEquals(200, $accountHeaderPriority['headers']['status-code']);
        $this->assertEquals($idC, $accountHeaderPriority['body']['$id'], 'header must take priority over query param');
    }

    /**
     * Test PATCH /users/:userId/impersonator for non-existent user returns 404
     */
    /**
     * Test that account reads report the impersonated user, not the impersonator
     */
    public function testImpersonationReadsTargetAccount(): void
    {
        $projectId = $this->getProject()['$id'];
        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders());

        $suffix = Id::unique();

        $impersonator = $this->client->call(Client::METHOD_POST, '/users', $headers, [
            'userId' => Id::unique(),
            'email' => 'reads-impersonator-' . $suffix . '@appwrite.io',
            'password' => 'password',
            'name' => 'Reads Impersonator',
        ]);
        $this->assertEquals(201, $impersonator['headers']['status-code']);
        $impersonatorId = $impersonator['body']['$id'];

        $target = $this->client->call(Client::METHOD_POST, '/users', $headers, [
            'userId' => Id::unique(),
            'email' => 'reads-target-' . $suffix . '@appwrite.io',
            'password' => 'password',
            'name' => 'Reads Target',
        ]);
        $this->assertEquals(201, $target['headers']['status-code']);
        $targetId = $target['body']['$id'];

        $this->client->call(Client::METHOD_PATCH, '/users/' . $impersonatorId . '/impersonator', $headers, ['impersonator' => true]);
        $this->client->call(Client::METHOD_PATCH, '/users/' . $impersonatorId . '/prefs', $headers, ['prefs' => ['owner' => 'impersonator']]);
        $this->client->call(Client::METHOD_PATCH, '/users/' . $targetId . '/prefs', $headers, ['prefs' => ['owner' => 'target']]);
        $this->client->call(Client::METHOD_POST, '/users/' . $targetId . '/sessions', $headers);

        $session = $this->client->call(Client::METHOD_POST, '/users/' . $impersonatorId . '/sessions', $headers);
        $this->assertEquals(201, $session['headers']['status-code']);

        $accountHeaders = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-session' => $session['body']['secret'],
            'x-appwrite-impersonate-user-id' => $targetId,
        ];

        $prefs = $this->client->call(Client::METHOD_GET, '/account/prefs', $accountHeaders);
        $this->assertEquals(200, $prefs['headers']['status-code']);
        $this->assertEquals('target', $prefs['body']['owner']);

        $sessions = $this->client->call(Client::METHOD_GET, '/account/sessions', $accountHeaders);
        $this->assertEquals(200, $sessions['headers']['status-code']);
        $this->assertEquals([$targetId], \array_values(\array_unique(\array_column($sessions['body']['sessions'], 'userId'))));

        // The request runs on the impersonator's session, so the target has no current one.
        $current = $this->client->call(Client::METHOD_GET, '/account/sessions/current', $accountHeaders);
        $this->assertEquals(404, $current['headers']['status-code']);
    }

    /**
     * Test that account writes are refused while impersonating, except the ones acting on
     * the impersonator's own session
     */
    public function testImpersonationRefusesAccountWrites(): void
    {
        $projectId = $this->getProject()['$id'];
        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders());

        $suffix = Id::unique();

        $impersonator = $this->client->call(Client::METHOD_POST, '/users', $headers, [
            'userId' => Id::unique(),
            'email' => 'writes-impersonator-' . $suffix . '@appwrite.io',
            'password' => 'password',
            'name' => 'Writes Impersonator',
        ]);
        $this->assertEquals(201, $impersonator['headers']['status-code']);
        $impersonatorId = $impersonator['body']['$id'];

        $target = $this->client->call(Client::METHOD_POST, '/users', $headers, [
            'userId' => Id::unique(),
            'email' => 'writes-target-' . $suffix . '@appwrite.io',
            'password' => 'password',
            'name' => 'Writes Target',
        ]);
        $this->assertEquals(201, $target['headers']['status-code']);
        $targetId = $target['body']['$id'];

        $this->client->call(Client::METHOD_PATCH, '/users/' . $impersonatorId . '/impersonator', $headers, ['impersonator' => true]);

        $session = $this->client->call(Client::METHOD_POST, '/users/' . $impersonatorId . '/sessions', $headers);
        $this->assertEquals(201, $session['headers']['status-code']);

        $accountHeaders = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-session' => $session['body']['secret'],
            'x-appwrite-impersonate-user-id' => $targetId,
        ];

        $name = $this->client->call(Client::METHOD_PATCH, '/account/name', $accountHeaders, ['name' => 'Renamed By Impersonator']);
        $this->assertEquals(403, $name['headers']['status-code']);
        $this->assertEquals('user_impersonation_read_only', $name['body']['type']);

        $prefs = $this->client->call(Client::METHOD_PATCH, '/account/prefs', $accountHeaders, ['prefs' => ['owner' => 'impersonator']]);
        $this->assertEquals(403, $prefs['headers']['status-code']);

        // Labelled `impersonation: allow` -- it mints a token for the impersonator's own
        // session rather than touching the target's account.
        $jwt = $this->client->call(Client::METHOD_POST, '/account/jwts', $accountHeaders);
        $this->assertEquals(201, $jwt['headers']['status-code']);
    }

    /**
     * Test that an impersonator cannot delete the impersonated user's account
     */
    public function testImpersonationRefusesAccountDelete(): void
    {
        $projectId = $this->getProject()['$id'];
        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders());

        $suffix = Id::unique();

        $impersonator = $this->client->call(Client::METHOD_POST, '/users', $headers, [
            'userId' => Id::unique(),
            'email' => 'delete-impersonator-' . $suffix . '@appwrite.io',
            'password' => 'password',
            'name' => 'Delete Impersonator',
        ]);
        $this->assertEquals(201, $impersonator['headers']['status-code']);
        $impersonatorId = $impersonator['body']['$id'];

        $target = $this->client->call(Client::METHOD_POST, '/users', $headers, [
            'userId' => Id::unique(),
            'email' => 'delete-target-' . $suffix . '@appwrite.io',
            'password' => 'password',
            'name' => 'Delete Target',
        ]);
        $this->assertEquals(201, $target['headers']['status-code']);
        $targetId = $target['body']['$id'];

        $this->client->call(Client::METHOD_PATCH, '/users/' . $impersonatorId . '/impersonator', $headers, ['impersonator' => true]);

        $session = $this->client->call(Client::METHOD_POST, '/users/' . $impersonatorId . '/sessions', $headers);
        $this->assertEquals(201, $session['headers']['status-code']);

        $delete = $this->client->call(Client::METHOD_DELETE, '/account', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-session' => $session['body']['secret'],
            'x-appwrite-impersonate-user-id' => $targetId,
        ]);
        $this->assertEquals(403, $delete['headers']['status-code']);
        $this->assertEquals('user_impersonation_read_only', $delete['body']['type']);

        $stillThere = $this->client->call(Client::METHOD_GET, '/users/' . $targetId, $headers);
        $this->assertEquals(200, $stillThere['headers']['status-code']);
    }

    /**
     * Test that an impersonator with incomplete MFA cannot skip it by naming a target without MFA
     */
    public function testImpersonationRequiresImpersonatorFactors(): void
    {
        $projectId = $this->getProject()['$id'];
        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders());

        $suffix = Id::unique();

        $impersonator = $this->client->call(Client::METHOD_POST, '/users', $headers, [
            'userId' => Id::unique(),
            'email' => 'factors-impersonator-' . $suffix . '@appwrite.io',
            'password' => 'password',
            'name' => 'Factors Impersonator',
        ]);
        $this->assertEquals(201, $impersonator['headers']['status-code']);
        $impersonatorId = $impersonator['body']['$id'];

        $target = $this->client->call(Client::METHOD_POST, '/users', $headers, [
            'userId' => Id::unique(),
            'email' => 'factors-target-' . $suffix . '@appwrite.io',
            'password' => 'password',
            'name' => 'Factors Target',
        ]);
        $this->assertEquals(201, $target['headers']['status-code']);
        $targetId = $target['body']['$id'];

        $patch = $this->client->call(Client::METHOD_PATCH, '/users/' . $impersonatorId . '/impersonator', $headers, ['impersonator' => true]);
        $this->assertEquals(200, $patch['headers']['status-code']);

        $verification = $this->client->call(Client::METHOD_PATCH, '/users/' . $impersonatorId . '/verification', $headers, ['emailVerification' => true]);
        $this->assertEquals(200, $verification['headers']['status-code']);

        $mfa = $this->client->call(Client::METHOD_PATCH, '/users/' . $impersonatorId . '/mfa', $headers, ['mfa' => true]);
        $this->assertEquals(200, $mfa['headers']['status-code']);

        // A server-created session carries a single factor.
        $session = $this->client->call(Client::METHOD_POST, '/users/' . $impersonatorId . '/sessions', $headers);
        $this->assertEquals(201, $session['headers']['status-code']);

        $sessionHeaders = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-session' => $session['body']['secret'],
        ];

        $account = $this->client->call(Client::METHOD_GET, '/account', $sessionHeaders);
        $this->assertEquals(401, $account['headers']['status-code']);
        $this->assertEquals('user_more_factors_required', $account['body']['type']);

        $account = $this->client->call(Client::METHOD_GET, '/account', array_merge($sessionHeaders, [
            'x-appwrite-impersonate-user-id' => $targetId,
        ]));
        $this->assertEquals(401, $account['headers']['status-code']);
        $this->assertEquals('user_more_factors_required', $account['body']['type']);

        // A JWT bound to the incomplete session, and one bound to no session, are refused too.
        $jwts = [
            $this->client->call(Client::METHOD_POST, '/users/' . $impersonatorId . '/jwts', $headers, ['sessionId' => $session['body']['$id']]),
            $this->client->call(Client::METHOD_POST, '/users/' . $impersonatorId . '/jwts', $headers, ['sessionId' => Id::unique()]),
        ];
        foreach ($jwts as $jwt) {
            $this->assertEquals(201, $jwt['headers']['status-code']);

            $account = $this->client->call(Client::METHOD_GET, '/account', [
                'content-type' => 'application/json',
                'x-appwrite-project' => $projectId,
                'x-appwrite-jwt' => $jwt['body']['jwt'],
                'x-appwrite-impersonate-user-id' => $targetId,
            ]);
            $this->assertEquals(401, $account['headers']['status-code']);
            $this->assertEquals('user_more_factors_required', $account['body']['type']);
        }
    }

    /**
     * Test that the target's MFA is not asked of an impersonator whose own session is complete
     */
    public function testImpersonationIgnoresTargetFactors(): void
    {
        $projectId = $this->getProject()['$id'];
        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders());

        $suffix = Id::unique();

        $impersonator = $this->client->call(Client::METHOD_POST, '/users', $headers, [
            'userId' => Id::unique(),
            'email' => 'target-factors-impersonator-' . $suffix . '@appwrite.io',
            'password' => 'password',
            'name' => 'Target Factors Impersonator',
        ]);
        $this->assertEquals(201, $impersonator['headers']['status-code']);
        $impersonatorId = $impersonator['body']['$id'];

        $target = $this->client->call(Client::METHOD_POST, '/users', $headers, [
            'userId' => Id::unique(),
            'email' => 'target-factors-target-' . $suffix . '@appwrite.io',
            'password' => 'password',
            'name' => 'Target Factors Target',
        ]);
        $this->assertEquals(201, $target['headers']['status-code']);
        $targetId = $target['body']['$id'];

        $patch = $this->client->call(Client::METHOD_PATCH, '/users/' . $impersonatorId . '/impersonator', $headers, ['impersonator' => true]);
        $this->assertEquals(200, $patch['headers']['status-code']);

        $verification = $this->client->call(Client::METHOD_PATCH, '/users/' . $targetId . '/verification', $headers, ['emailVerification' => true]);
        $this->assertEquals(200, $verification['headers']['status-code']);

        $mfa = $this->client->call(Client::METHOD_PATCH, '/users/' . $targetId . '/mfa', $headers, ['mfa' => true]);
        $this->assertEquals(200, $mfa['headers']['status-code']);

        $session = $this->client->call(Client::METHOD_POST, '/users/' . $impersonatorId . '/sessions', $headers);
        $this->assertEquals(201, $session['headers']['status-code']);

        $account = $this->client->call(Client::METHOD_GET, '/account', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-session' => $session['body']['secret'],
            'x-appwrite-impersonate-user-id' => $targetId,
        ]);
        $this->assertEquals(200, $account['headers']['status-code']);
        $this->assertEquals($targetId, $account['body']['$id']);
        $this->assertEquals($impersonatorId, $account['body']['impersonatorUserId']);
    }

    /**
     * Test that the implicit users.read grant an impersonator gets does not reach another
     * user's MFA recovery codes
     */
    public function testImpersonatorUsersReadCoversDiscoveryOnly(): void
    {
        $projectId = $this->getProject()['$id'];
        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders());

        $suffix = Id::unique();

        $impersonator = $this->client->call(Client::METHOD_POST, '/users', $headers, [
            'userId' => Id::unique(),
            'email' => 'discovery-impersonator-' . $suffix . '@appwrite.io',
            'password' => 'password',
            'name' => 'Discovery Impersonator',
        ]);
        $this->assertEquals(201, $impersonator['headers']['status-code']);
        $impersonatorId = $impersonator['body']['$id'];

        $other = $this->client->call(Client::METHOD_POST, '/users', $headers, [
            'userId' => Id::unique(),
            'email' => 'discovery-other-' . $suffix . '@appwrite.io',
            'password' => 'password',
            'name' => 'Discovery Other',
        ]);
        $this->assertEquals(201, $other['headers']['status-code']);
        $otherId = $other['body']['$id'];

        $this->client->call(Client::METHOD_PATCH, '/users/' . $impersonatorId . '/impersonator', $headers, ['impersonator' => true]);
        $this->client->call(Client::METHOD_PATCH, '/users/' . $otherId . '/mfa/recovery-codes', $headers);

        $session = $this->client->call(Client::METHOD_POST, '/users/' . $impersonatorId . '/sessions', $headers);
        $this->assertEquals(201, $session['headers']['status-code']);

        $sessionHeaders = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-session' => $session['body']['secret'],
        ];

        $recoveryCodes = $this->client->call(Client::METHOD_GET, '/users/' . $otherId . '/mfa/recovery-codes', $sessionHeaders);
        $this->assertEquals(401, $recoveryCodes['headers']['status-code']);

        // Discovery, which the grant exists for, still works.
        $get = $this->client->call(Client::METHOD_GET, '/users/' . $otherId, $sessionHeaders);
        $this->assertEquals(200, $get['headers']['status-code']);
    }

    /**
     * Test that the impersonator users.read grant never exposes password hashes
     */
    public function testImpersonatorUsersReadHidesPasswordHashes(): void
    {
        $projectId = $this->getProject()['$id'];
        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders());

        $suffix = Id::unique();

        $impersonator = $this->client->call(Client::METHOD_POST, '/users', $headers, [
            'userId' => Id::unique(),
            'email' => 'hashes-impersonator-' . $suffix . '@appwrite.io',
            'password' => 'password',
            'name' => 'Hashes Impersonator',
        ]);
        $this->assertSame(201, $impersonator['headers']['status-code']);
        $impersonatorId = $impersonator['body']['$id'];

        $other = $this->client->call(Client::METHOD_POST, '/users', $headers, [
            'userId' => Id::unique(),
            'email' => 'hashes-other-' . $suffix . '@appwrite.io',
            'password' => 'password',
            'name' => 'Hashes Other',
        ]);
        $this->assertSame(201, $other['headers']['status-code']);
        $otherId = $other['body']['$id'];

        $this->client->call(Client::METHOD_PATCH, '/users/' . $impersonatorId . '/impersonator', $headers, ['impersonator' => true]);

        $session = $this->client->call(Client::METHOD_POST, '/users/' . $impersonatorId . '/sessions', $headers);
        $this->assertSame(201, $session['headers']['status-code']);

        $sessionHeaders = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-session' => $session['body']['secret'],
        ];
        $impersonationHeaders = array_merge($sessionHeaders, [
            'x-appwrite-impersonate-user-id' => $otherId,
        ]);

        /**
         * Test for SUCCESS
         */
        $get = $this->client->call(Client::METHOD_GET, '/users/' . $otherId, $headers);
        $this->assertSame(200, $get['headers']['status-code']);
        $this->assertNotEmpty($get['body']['password']);
        $this->assertSame('argon2', $get['body']['hash']);
        $this->assertNotEmpty($get['body']['hashOptions']);

        /**
         * Test for FAILURE
         */
        foreach ([$sessionHeaders, $impersonationHeaders] as $callerHeaders) {
            $get = $this->client->call(Client::METHOD_GET, '/users/' . $otherId, $callerHeaders);
            $this->assertSame(200, $get['headers']['status-code']);
            $this->assertSame('', $get['body']['password']);
            $this->assertSame('', $get['body']['hash']);
            $this->assertEmpty($get['body']['hashOptions']);

            $list = $this->client->call(Client::METHOD_GET, '/users', $callerHeaders, [
                'queries' => [
                    Query::equal('$id', [$otherId])->toString(),
                ],
            ]);
            $this->assertSame(200, $list['headers']['status-code']);
            $this->assertSame(1, $list['body']['total']);
            $this->assertSame('', $list['body']['users'][0]['password']);
            $this->assertSame('', $list['body']['users'][0]['hash']);
            $this->assertEmpty($list['body']['users'][0]['hashOptions']);
        }
    }

    public function testUpdateUserImpersonatorNotFound(): void
    {
        $projectId = $this->getProject()['$id'];
        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders());

        $response = $this->client->call(Client::METHOD_PATCH, '/users/nonexistentuserid123/impersonator', $headers, [
            'impersonator' => true,
        ]);
        $this->assertEquals(404, $response['headers']['status-code']);
    }

    public function testListMFAFactorsRecoveryCode(): void
    {
        $projectId = $this->getProject()['$id'];
        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders());

        $user = $this->client->call(Client::METHOD_POST, '/users', $headers, [
            'userId' => Id::unique(),
            'email' => \uniqid() . '@appwrite.io',
            'password' => 'password',
            'name' => 'MFA Recovery Code User',
        ]);

        $this->assertEquals(201, $user['headers']['status-code']);
        $userId = $user['body']['$id'];

        $session = $this->client->call(Client::METHOD_POST, '/users/' . $userId . '/sessions', $headers);

        $this->assertEquals(201, $session['headers']['status-code']);
        $sessionHeaders = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-session' => $session['body']['secret'],
        ];

        /**
         * Test for SUCCESS: both endpoints report no recovery codes before any are generated
         */
        $factors = $this->client->call(Client::METHOD_GET, '/users/' . $userId . '/mfa/factors', $headers);

        $this->assertEquals(200, $factors['headers']['status-code']);
        $this->assertFalse($factors['body']['recoveryCode']);

        $accountFactors = $this->client->call(Client::METHOD_GET, '/account/mfa/factors', $sessionHeaders);

        $this->assertEquals(200, $accountFactors['headers']['status-code']);
        $this->assertFalse($accountFactors['body']['recoveryCode']);

        $recoveryCodes = $this->client->call(Client::METHOD_PATCH, '/users/' . $userId . '/mfa/recovery-codes', $headers);

        $this->assertEquals(201, $recoveryCodes['headers']['status-code']);
        $this->assertNotEmpty($recoveryCodes['body']['recoveryCodes']);

        /**
         * Test for SUCCESS: both endpoints agree once recovery codes exist
         */
        $factors = $this->client->call(Client::METHOD_GET, '/users/' . $userId . '/mfa/factors', $headers);

        $this->assertEquals(200, $factors['headers']['status-code']);
        $this->assertTrue($factors['body']['recoveryCode']);

        $accountFactors = $this->client->call(Client::METHOD_GET, '/account/mfa/factors', $sessionHeaders);

        $this->assertEquals(200, $accountFactors['headers']['status-code']);
        $this->assertTrue($accountFactors['body']['recoveryCode']);
    }

    public function testCreateUserDuplicate(): void
    {
        $projectId = $this->getProject()['$id'];
        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders());

        $suffix = Id::unique();
        $email = 'duplicate-' . $suffix . '@appwrite.io';
        $phone = '+1' . rand(2000000000, 2999999999);

        $user = $this->client->call(Client::METHOD_POST, '/users', $headers, [
            'userId' => Id::unique(),
            'email' => $email,
            'phone' => $phone,
            'password' => 'password',
            'name' => 'Duplicate User',
        ]);
        $this->assertEquals(201, $user['headers']['status-code']);
        $userId = $user['body']['$id'];

        /**
         * Test for FAILURE
         */
        $duplicates = [
            'userId' => ['userId' => $userId, 'email' => 'duplicate-id-' . $suffix . '@appwrite.io'],
            'email' => ['userId' => Id::unique(), 'email' => $email],
            'email in another case' => ['userId' => Id::unique(), 'email' => \strtoupper($email)],
            'phone' => ['userId' => Id::unique(), 'phone' => $phone],
        ];

        foreach ($duplicates as $field => $params) {
            $response = $this->client->call(Client::METHOD_POST, '/users', $headers, array_merge([
                'password' => 'password',
                'name' => 'Duplicate User',
            ], $params));
            $this->assertEquals(409, $response['headers']['status-code'], 'Duplicate ' . $field . ' should be refused');
            $this->assertEquals('user_already_exists', $response['body']['type'], 'Duplicate ' . $field . ' should be refused');
        }

        // The refused requests left nothing behind
        $response = $this->client->call(Client::METHOD_GET, '/users', $headers, [
            'queries' => [
                Query::equal('email', [$email, 'duplicate-id-' . $suffix . '@appwrite.io'])->toString(),
            ],
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals(1, $response['body']['total']);
        $this->assertEquals($userId, $response['body']['users'][0]['$id']);

        $response = $this->client->call(Client::METHOD_GET, '/users/' . $userId . '/targets', $headers);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals(2, $response['body']['total']);
    }

    public function testListUsersInvalidCursor(): void
    {
        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders());

        /**
         * Test for FAILURE
         */
        $cursors = [
            '{"method":"cursorAfter","values":[]}',
            '{"method":"cursorAfter","values":[""]}',
            '{"method":"cursorAfter","values":[123]}',
            '{"method":"cursorBefore","values":[{"id":"user1"}]}',
        ];

        foreach ($cursors as $cursor) {
            $response = $this->client->call(Client::METHOD_GET, '/users', $headers, [
                'queries' => [$cursor],
            ]);
            $this->assertEquals(400, $response['headers']['status-code'], $cursor);
            $this->assertEquals('general_argument_invalid', $response['body']['type'], $cursor);
            $this->assertStringStartsWith('Invalid `queries` param: Invalid query: Invalid cursor', $response['body']['message'], $cursor);
        }
    }

    public function testListUserMembershipsSearch(): void
    {
        [$userId, $membershipIds] = $this->createUserWithMemberships(2);
        $headers = $this->getUserMembershipsHeaders();

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_GET, '/users/' . $userId . '/memberships', $headers, [
            'search' => $membershipIds[1],
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals(1, $response['body']['total']);
        $this->assertCount(1, $response['body']['memberships']);
        $this->assertEquals($membershipIds[1], $response['body']['memberships'][0]['$id']);
        $this->assertEquals($userId, $response['body']['memberships'][0]['userId']);

        $response = $this->client->call(Client::METHOD_GET, '/users/' . $userId . '/memberships', $headers, [
            'search' => $userId,
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals(2, $response['body']['total']);
        $this->assertEqualsCanonicalizing($membershipIds, array_column($response['body']['memberships'], '$id'));

        $response = $this->client->call(Client::METHOD_GET, '/users/' . $userId . '/memberships', $headers, [
            'search' => $userId,
            'queries' => [
                Query::limit(1)->toString(),
            ],
            'total' => false,
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals(0, $response['body']['total']);
        $this->assertCount(1, $response['body']['memberships']);

        $response = $this->client->call(Client::METHOD_GET, '/users/' . $userId . '/memberships', $headers, [
            'search' => 'unmatchedsearchterm',
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals(0, $response['body']['total']);
        $this->assertEmpty($response['body']['memberships']);
    }

    public function testUpdateUserEmailAlreadyExists(): void
    {
        $projectId = $this->getProject()['$id'];
        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders());

        $suffix = Id::unique();
        $takenEmail = 'email-taken-' . $suffix . '@appwrite.io';
        $ownEmail = 'email-own-' . $suffix . '@appwrite.io';

        $taken = $this->client->call(Client::METHOD_POST, '/users', $headers, [
            'userId' => Id::unique(),
            'email' => $takenEmail,
            'password' => 'password',
            'name' => 'Email Taken',
        ]);
        $this->assertEquals(201, $taken['headers']['status-code']);
        $this->assertCount(1, $taken['body']['targets']);
        $takenId = $taken['body']['$id'];

        $user = $this->client->call(Client::METHOD_POST, '/users', $headers, [
            'userId' => Id::unique(),
            'email' => $ownEmail,
            'password' => 'password',
            'name' => 'Email Own',
        ]);
        $this->assertEquals(201, $user['headers']['status-code']);
        $userId = $user['body']['$id'];

        /**
         * Test for FAILURE
         */
        // Another user's target holds the address
        foreach ([$takenEmail, \strtoupper($takenEmail)] as $email) {
            $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $userId . '/email', $headers, [
                'email' => $email,
            ]);
            $this->assertEquals(409, $response['headers']['status-code']);
            $this->assertEquals('user_target_already_exists', $response['body']['type']);
        }

        // Without that target, the address is still unique among users
        $response = $this->client->call(Client::METHOD_DELETE, '/users/' . $takenId . '/targets/' . $taken['body']['targets'][0]['$id'], $headers);
        $this->assertEquals(204, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $userId . '/email', $headers, [
            'email' => $takenEmail,
        ]);
        $this->assertEquals(409, $response['headers']['status-code']);
        $this->assertEquals('user_email_already_exists', $response['body']['type']);

        $response = $this->client->call(Client::METHOD_PATCH, '/users/unknown/email', $headers, [
            'email' => 'email-unknown-' . $suffix . '@appwrite.io',
        ]);
        $this->assertEquals(404, $response['headers']['status-code']);
        $this->assertEquals('user_not_found', $response['body']['type']);

        // The refused updates changed nothing
        $response = $this->client->call(Client::METHOD_GET, '/users/' . $userId, $headers);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals($ownEmail, $response['body']['email']);
        $this->assertCount(1, $response['body']['targets']);
        $this->assertEquals($ownEmail, $response['body']['targets'][0]['identifier']);
    }

    public function testUpdateUserEmailMovesTarget(): void
    {
        $projectId = $this->getProject()['$id'];
        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders());

        $suffix = Id::unique();
        $email = 'email-target-' . $suffix . '@appwrite.io';
        $newEmail = 'email-target-new-' . $suffix . '@appwrite.io';

        // A user with no email has no email target
        $user = $this->client->call(Client::METHOD_POST, '/users', $headers, [
            'userId' => Id::unique(),
            'name' => 'Email Target',
        ]);
        $this->assertEquals(201, $user['headers']['status-code']);
        $this->assertEmpty($user['body']['targets']);
        $userId = $user['body']['$id'];

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $userId . '/email', $headers, [
            'email' => '',
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals($userId, $response['body']['$id']);
        $this->assertEmpty($response['body']['email']);
        $this->assertEmpty($response['body']['targets']);

        // The first address creates the target
        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $userId . '/email', $headers, [
            'email' => $email,
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals($email, $response['body']['email']);
        $this->assertFalse($response['body']['emailVerification']);
        $this->assertCount(1, $response['body']['targets']);
        $this->assertEquals('email', $response['body']['targets'][0]['providerType']);
        $this->assertEquals($email, $response['body']['targets'][0]['identifier']);
        $targetId = $response['body']['targets'][0]['$id'];

        // A new address moves the same target
        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $userId . '/email', $headers, [
            'email' => $newEmail,
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals($newEmail, $response['body']['email']);

        $response = $this->client->call(Client::METHOD_GET, '/users/' . $userId . '/targets', $headers);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals(1, $response['body']['total']);
        $this->assertEquals($targetId, $response['body']['targets'][0]['$id']);
        $this->assertEquals($newEmail, $response['body']['targets'][0]['identifier']);

        // Clearing the address removes the target
        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $userId . '/email', $headers, [
            'email' => '',
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEmpty($response['body']['email']);

        $response = $this->client->call(Client::METHOD_GET, '/users/' . $userId . '/targets', $headers);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals(0, $response['body']['total']);
        $this->assertEmpty($response['body']['targets']);

        $response = $this->client->call(Client::METHOD_GET, '/users/' . $userId, $headers);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEmpty($response['body']['email']);
        $this->assertEmpty($response['body']['targets']);
    }

    public function testUpdateUserEmailUnchanged(): void
    {
        $projectId = $this->getProject()['$id'];
        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders());

        $email = 'email-unchanged-' . Id::unique() . '@appwrite.io';

        $user = $this->client->call(Client::METHOD_POST, '/users', $headers, [
            'userId' => Id::unique(),
            'email' => $email,
            'password' => 'password',
            'name' => 'Email Unchanged',
        ]);
        $this->assertEquals(201, $user['headers']['status-code']);
        $userId = $user['body']['$id'];
        $targetId = $user['body']['targets'][0]['$id'];

        /**
         * Test for SUCCESS
         */
        // The user's own address, in any case, is not taken
        foreach ([$email, \strtoupper($email)] as $value) {
            $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $userId . '/email', $headers, [
                'email' => $value,
            ]);
            $this->assertEquals(200, $response['headers']['status-code']);
            $this->assertEquals($email, $response['body']['email']);
        }

        $response = $this->client->call(Client::METHOD_GET, '/users/' . $userId . '/targets', $headers);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals(1, $response['body']['total']);
        $this->assertEquals($targetId, $response['body']['targets'][0]['$id']);
        $this->assertEquals($email, $response['body']['targets'][0]['identifier']);
    }

    public function testUpdateUserNumberUnchanged(): void
    {
        $projectId = $this->getProject()['$id'];
        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders());

        $number = '+1' . rand(4000000000, 4999999999);

        $user = $this->client->call(Client::METHOD_POST, '/users', $headers, [
            'userId' => Id::unique(),
            'phone' => $number,
            'name' => 'Phone Unchanged',
        ]);
        $this->assertEquals(201, $user['headers']['status-code']);
        $userId = $user['body']['$id'];
        $targetId = $user['body']['targets'][0]['$id'];

        /**
         * Test for SUCCESS
         */
        // The user's own number is not taken
        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $userId . '/phone', $headers, [
            'number' => $number,
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals($number, $response['body']['phone']);

        $response = $this->client->call(Client::METHOD_GET, '/users/' . $userId . '/targets', $headers);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals(1, $response['body']['total']);
        $this->assertEquals($targetId, $response['body']['targets'][0]['$id']);
        $this->assertEquals($number, $response['body']['targets'][0]['identifier']);
    }

    public function testUpdateUserNumberMovesTarget(): void
    {
        $projectId = $this->getProject()['$id'];
        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders());

        $number = '+1' . rand(2000000000, 2999999999);
        $newNumber = '+1' . rand(3000000000, 3999999999);

        $user = $this->client->call(Client::METHOD_POST, '/users', $headers, [
            'userId' => Id::unique(),
            'phone' => $number,
            'name' => 'Phone Target',
        ]);
        $this->assertEquals(201, $user['headers']['status-code']);
        $this->assertCount(1, $user['body']['targets']);
        $this->assertEquals('sms', $user['body']['targets'][0]['providerType']);
        $userId = $user['body']['$id'];
        $targetId = $user['body']['targets'][0]['$id'];

        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $userId . '/verification/phone', $headers, [
            'phoneVerification' => true,
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);

        /**
         * Test for SUCCESS
         */
        // A new number moves the same target and is unverified
        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $userId . '/phone', $headers, [
            'number' => $newNumber,
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals($newNumber, $response['body']['phone']);
        $this->assertFalse($response['body']['phoneVerification']);

        $response = $this->client->call(Client::METHOD_GET, '/users/' . $userId . '/targets', $headers);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals(1, $response['body']['total']);
        $this->assertEquals($targetId, $response['body']['targets'][0]['$id']);
        $this->assertEquals('sms', $response['body']['targets'][0]['providerType']);
        $this->assertEquals($newNumber, $response['body']['targets'][0]['identifier']);

        // Clearing the number removes the target
        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $userId . '/phone', $headers, [
            'number' => '',
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEmpty($response['body']['phone'] ?? '');

        $response = $this->client->call(Client::METHOD_GET, '/users/' . $userId . '/targets', $headers);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals(0, $response['body']['total']);

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_PATCH, '/users/unknown/phone', $headers, [
            'number' => $number,
        ]);
        $this->assertEquals(404, $response['headers']['status-code']);
        $this->assertEquals('user_not_found', $response['body']['type']);
    }

    public function testUpdateUserNumberAlreadyExists(): void
    {
        $projectId = $this->getProject()['$id'];
        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders());

        $takenNumber = '+1' . rand(4000000000, 4999999999);
        $ownNumber = '+1' . rand(5000000000, 5999999999);

        $taken = $this->client->call(Client::METHOD_POST, '/users', $headers, [
            'userId' => Id::unique(),
            'phone' => $takenNumber,
            'name' => 'Phone Taken',
        ]);
        $this->assertEquals(201, $taken['headers']['status-code']);
        $this->assertCount(1, $taken['body']['targets']);
        $takenId = $taken['body']['$id'];

        $user = $this->client->call(Client::METHOD_POST, '/users', $headers, [
            'userId' => Id::unique(),
            'phone' => $ownNumber,
            'name' => 'Phone Own',
        ]);
        $this->assertEquals(201, $user['headers']['status-code']);
        $userId = $user['body']['$id'];

        /**
         * Test for FAILURE
         */
        // Another user's target holds the number
        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $userId . '/phone', $headers, [
            'number' => $takenNumber,
        ]);
        $this->assertEquals(409, $response['headers']['status-code']);
        $this->assertEquals('user_target_already_exists', $response['body']['type']);

        // Without that target, the number is still unique among users
        $response = $this->client->call(Client::METHOD_DELETE, '/users/' . $takenId . '/targets/' . $taken['body']['targets'][0]['$id'], $headers);
        $this->assertEquals(204, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $userId . '/phone', $headers, [
            'number' => $takenNumber,
        ]);
        $this->assertEquals(409, $response['headers']['status-code']);
        $this->assertEquals('user_phone_already_exists', $response['body']['type']);

        // The refused updates changed nothing
        $response = $this->client->call(Client::METHOD_GET, '/users/' . $userId, $headers);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals($ownNumber, $response['body']['phone']);
        $this->assertCount(1, $response['body']['targets']);
        $this->assertEquals($ownNumber, $response['body']['targets'][0]['identifier']);
    }

    public function testUpdatePhoneVerification(): void
    {
        $projectId = $this->getProject()['$id'];
        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders());

        $user = $this->client->call(Client::METHOD_POST, '/users', $headers, [
            'userId' => Id::unique(),
            'phone' => '+1' . rand(6000000000, 6999999999),
            'name' => 'Phone Verification',
        ]);
        $this->assertEquals(201, $user['headers']['status-code']);
        $this->assertFalse($user['body']['phoneVerification']);
        $userId = $user['body']['$id'];

        /**
         * Test for SUCCESS
         */
        foreach ([true, false] as $phoneVerification) {
            $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $userId . '/verification/phone', $headers, [
                'phoneVerification' => $phoneVerification,
            ]);
            $this->assertEquals(200, $response['headers']['status-code']);
            $this->assertEquals($userId, $response['body']['$id']);
            $this->assertEquals($user['body']['phone'], $response['body']['phone']);
            $this->assertSame($phoneVerification, $response['body']['phoneVerification']);
            $this->assertFalse($response['body']['emailVerification']);

            $response = $this->client->call(Client::METHOD_GET, '/users/' . $userId, $headers);
            $this->assertEquals(200, $response['headers']['status-code']);
            $this->assertSame($phoneVerification, $response['body']['phoneVerification']);
        }

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $userId . '/verification/phone', $headers);
        $this->assertEquals(400, $response['headers']['status-code']);
        $this->assertEquals('general_argument_invalid', $response['body']['type']);

        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $userId . '/verification/phone', $headers, [
            'phoneVerification' => 'verified',
        ]);
        $this->assertEquals(400, $response['headers']['status-code']);
        $this->assertEquals('general_argument_invalid', $response['body']['type']);

        $response = $this->client->call(Client::METHOD_PATCH, '/users/unknown/verification/phone', $headers, [
            'phoneVerification' => true,
        ]);
        $this->assertEquals(404, $response['headers']['status-code']);
        $this->assertEquals('user_not_found', $response['body']['type']);
    }

    public function testUpdateUserPrefsEmpty(): void
    {
        $projectId = $this->getProject()['$id'];
        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders());

        $user = $this->client->call(Client::METHOD_POST, '/users', $headers, [
            'userId' => Id::unique(),
            'email' => 'prefs-empty-' . Id::unique() . '@appwrite.io',
            'password' => 'password',
            'name' => 'Prefs Empty',
        ]);
        $this->assertEquals(201, $user['headers']['status-code']);
        $userId = $user['body']['$id'];

        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $userId . '/prefs', $headers, [
            'prefs' => [
                'funcKey1' => 'funcValue1',
            ],
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals(['funcKey1' => 'funcValue1'], $response['body']);

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $userId . '/prefs', $headers, [
            'prefs' => new \stdClass(),
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertSame([], $response['body']);

        $response = $this->client->call(Client::METHOD_GET, '/users/' . $userId . '/prefs', $headers);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertSame([], $response['body']);

        $response = $this->client->call(Client::METHOD_GET, '/users/' . $userId, $headers);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertSame([], $response['body']['prefs']);

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_PATCH, '/users/unknown/prefs', $headers, [
            'prefs' => new \stdClass(),
        ]);
        $this->assertEquals(404, $response['headers']['status-code']);
        $this->assertEquals('user_not_found', $response['body']['type']);
    }

    public function testUpdateUserPrefsKeepsDollarKeys(): void
    {
        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders());

        $user = $this->client->call(Client::METHOD_POST, '/users', $headers, [
            'userId' => Id::unique(),
            'name' => 'Prefs Dollar Keys',
        ]);
        $this->assertEquals(201, $user['headers']['status-code']);
        $userId = $user['body']['$id'];

        // The prefs come back as stored, `$` keys and all
        $prefs = ['$permissions' => ['a', 'a'], 'theme' => 'dark'];

        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $userId . '/prefs', $headers, [
            'prefs' => $prefs,
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertSame($prefs, $response['body']);

        $response = $this->client->call(Client::METHOD_GET, '/users/' . $userId . '/prefs', $headers);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertSame($prefs, $response['body']);
    }

    public function testUpdateUserTargetIdentifierTaken(): void
    {
        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders());

        $suffix = Id::unique();

        $user = $this->client->call(Client::METHOD_POST, '/users', $headers, [
            'userId' => Id::unique(),
            'name' => 'Target Identifier Taken',
        ]);
        $this->assertEquals(201, $user['headers']['status-code']);
        $userId = $user['body']['$id'];

        $targets = [];
        foreach (['one', 'two'] as $name) {
            $target = $this->client->call(Client::METHOD_POST, '/users/' . $userId . '/targets', $headers, [
                'targetId' => Id::unique(),
                'providerType' => 'push',
                'identifier' => 'push-token-' . $name . '-' . $suffix,
            ]);
            $this->assertEquals(201, $target['headers']['status-code']);
            $targets[$name] = $target['body'];
        }

        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $userId . '/targets/' . $targets['two']['$id'], $headers, [
            'identifier' => $targets['one']['identifier'],
        ]);
        $this->assertEquals(409, $response['headers']['status-code']);
        $this->assertEquals('user_target_already_exists', $response['body']['type']);

        $response = $this->client->call(Client::METHOD_GET, '/users/' . $userId . '/targets/' . $targets['two']['$id'], $headers);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals($targets['two']['identifier'], $response['body']['identifier']);
    }

    public function testListUsersSearchZero(): void
    {
        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders());

        // Nothing this user is searched by holds a 0
        $userId = 'searchnozero' . \str_replace(['0'], 'x', \uniqid());
        $user = $this->client->call(Client::METHOD_POST, '/users', $headers, [
            'userId' => $userId,
            'email' => $userId . '@appwrite.io',
            'name' => 'No Zero',
        ]);
        $this->assertEquals(201, $user['headers']['status-code']);

        $ids = function (array $response): array {
            $this->assertEquals(200, $response['headers']['status-code']);
            return \array_column($response['body']['users'], '$id');
        };

        $all = $this->client->call(Client::METHOD_GET, '/users', $headers, [
            'queries' => [Query::equal('$id', [$userId])->toString()],
        ]);
        $this->assertSame([$userId], $ids($all));

        // "0" is a search term like any other
        $zero = $this->client->call(Client::METHOD_GET, '/users', $headers, [
            'queries' => [Query::equal('$id', [$userId])->toString()],
            'search' => '0',
        ]);
        $this->assertSame([], $ids($zero));
    }

    public function testCreateUserTargetFailures(): void
    {
        $projectId = $this->getProject()['$id'];
        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders());

        $suffix = Id::unique();

        $user = $this->client->call(Client::METHOD_POST, '/users', $headers, [
            'userId' => Id::unique(),
            'name' => 'Target Failures',
        ]);
        $this->assertEquals(201, $user['headers']['status-code']);
        $userId = $user['body']['$id'];

        $target = $this->client->call(Client::METHOD_POST, '/users/' . $userId . '/targets', $headers, [
            'targetId' => Id::unique(),
            'providerType' => 'push',
            'identifier' => 'push-token-' . $suffix,
            'name' => 'My Device',
        ]);
        $this->assertEquals(201, $target['headers']['status-code']);
        $this->assertEquals($userId, $target['body']['userId']);
        $this->assertEquals('push', $target['body']['providerType']);
        $this->assertEquals('push-token-' . $suffix, $target['body']['identifier']);
        $this->assertEquals('My Device', $target['body']['name']);
        $this->assertEmpty($target['body']['providerId']);
        $this->assertFalse($target['body']['expired']);

        /**
         * Test for FAILURE
         */
        // The target ID is taken
        $response = $this->client->call(Client::METHOD_POST, '/users/' . $userId . '/targets', $headers, [
            'targetId' => $target['body']['$id'],
            'providerType' => 'push',
            'identifier' => 'push-token-other-' . $suffix,
        ]);
        $this->assertEquals(409, $response['headers']['status-code']);
        $this->assertEquals('user_target_already_exists', $response['body']['type']);

        // The identifier is taken
        $response = $this->client->call(Client::METHOD_POST, '/users/' . $userId . '/targets', $headers, [
            'targetId' => Id::unique(),
            'providerType' => 'push',
            'identifier' => 'push-token-' . $suffix,
        ]);
        $this->assertEquals(409, $response['headers']['status-code']);
        $this->assertEquals('user_target_already_exists', $response['body']['type']);

        $response = $this->client->call(Client::METHOD_POST, '/users/' . $userId . '/targets', $headers, [
            'targetId' => Id::unique(),
            'providerType' => 'sms',
            'identifier' => 'not-a-phone-number',
        ]);
        $this->assertEquals(400, $response['headers']['status-code']);
        $this->assertEquals('general_invalid_phone', $response['body']['type']);

        $response = $this->client->call(Client::METHOD_POST, '/users/' . $userId . '/targets', $headers, [
            'targetId' => Id::unique(),
            'providerType' => 'email',
            'identifier' => 'not-an-email',
        ]);
        $this->assertEquals(400, $response['headers']['status-code']);
        $this->assertEquals('general_invalid_email', $response['body']['type']);

        $response = $this->client->call(Client::METHOD_POST, '/users/' . $userId . '/targets', $headers, [
            'targetId' => Id::unique(),
            'providerType' => 'slack',
            'identifier' => 'slack-' . $suffix,
        ]);
        $this->assertEquals(400, $response['headers']['status-code']);
        $this->assertEquals('general_argument_invalid', $response['body']['type']);

        $response = $this->client->call(Client::METHOD_POST, '/users/unknown/targets', $headers, [
            'targetId' => Id::unique(),
            'providerType' => 'push',
            'identifier' => 'push-token-unknown-' . $suffix,
        ]);
        $this->assertEquals(404, $response['headers']['status-code']);
        $this->assertEquals('user_not_found', $response['body']['type']);

        // The refused requests left nothing behind
        $response = $this->client->call(Client::METHOD_GET, '/users/' . $userId . '/targets', $headers);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals(1, $response['body']['total']);
        $this->assertEquals($target['body']['$id'], $response['body']['targets'][0]['$id']);
    }

    public function testUpdateUserTargetProviderAndName(): void
    {
        $projectId = $this->getProject()['$id'];
        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders());

        $suffix = Id::unique();
        $identifier = 'target-provider-' . $suffix . '@appwrite.io';

        $user = $this->client->call(Client::METHOD_POST, '/users', $headers, [
            'userId' => Id::unique(),
            'phone' => '+1' . rand(7000000000, 7999999999),
            'name' => 'Target Provider',
        ]);
        $this->assertEquals(201, $user['headers']['status-code']);
        $this->assertCount(1, $user['body']['targets']);
        $userId = $user['body']['$id'];
        $smsTargetId = $user['body']['targets'][0]['$id'];

        $provider = $this->client->call(Client::METHOD_POST, '/messaging/providers/sendgrid', $headers, [
            'providerId' => Id::unique(),
            'name' => 'Sendgrid ' . $suffix,
            'apiKey' => 'my-apikey',
            'from' => 'from@domain.com',
        ]);
        $this->assertEquals(201, $provider['headers']['status-code']);
        $providerId = $provider['body']['$id'];

        $target = $this->client->call(Client::METHOD_POST, '/users/' . $userId . '/targets', $headers, [
            'targetId' => Id::unique(),
            'providerType' => 'email',
            'identifier' => $identifier,
        ]);
        $this->assertEquals(201, $target['headers']['status-code']);
        $this->assertEmpty($target['body']['providerId']);
        $this->assertEmpty($target['body']['name']);
        $targetId = $target['body']['$id'];

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $userId . '/targets/' . $targetId, $headers, [
            'providerId' => $providerId,
            'name' => 'Work Inbox',
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals($targetId, $response['body']['$id']);
        $this->assertEquals($providerId, $response['body']['providerId']);
        $this->assertEquals('Work Inbox', $response['body']['name']);
        $this->assertEquals($identifier, $response['body']['identifier']);
        $this->assertEquals('email', $response['body']['providerType']);

        // A name alone keeps the provider and the identifier
        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $userId . '/targets/' . $targetId, $headers, [
            'name' => 'Home Inbox',
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('Home Inbox', $response['body']['name']);
        $this->assertEquals($providerId, $response['body']['providerId']);
        $this->assertEquals($identifier, $response['body']['identifier']);

        // No param at all changes nothing
        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $userId . '/targets/' . $targetId, $headers);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('Home Inbox', $response['body']['name']);
        $this->assertEquals($providerId, $response['body']['providerId']);
        $this->assertEquals($identifier, $response['body']['identifier']);

        $response = $this->client->call(Client::METHOD_GET, '/users/' . $userId . '/targets/' . $targetId, $headers);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('Home Inbox', $response['body']['name']);
        $this->assertEquals($providerId, $response['body']['providerId']);
        $this->assertEquals($identifier, $response['body']['identifier']);

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $userId . '/targets/' . $targetId, $headers, [
            'providerId' => 'unknown',
        ]);
        $this->assertEquals(404, $response['headers']['status-code']);
        $this->assertEquals('provider_not_found', $response['body']['type']);

        // An email provider cannot serve an SMS target
        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $userId . '/targets/' . $smsTargetId, $headers, [
            'providerId' => $providerId,
        ]);
        $this->assertEquals(400, $response['headers']['status-code']);
        $this->assertEquals('provider_incorrect_type', $response['body']['type']);

        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $userId . '/targets/' . $smsTargetId, $headers, [
            'identifier' => 'not-a-phone-number',
        ]);
        $this->assertEquals(400, $response['headers']['status-code']);
        $this->assertEquals('general_invalid_phone', $response['body']['type']);

        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $userId . '/targets/' . $targetId, $headers, [
            'identifier' => 'not-an-email',
        ]);
        $this->assertEquals(400, $response['headers']['status-code']);
        $this->assertEquals('general_invalid_email', $response['body']['type']);

        // The refused updates changed nothing
        $response = $this->client->call(Client::METHOD_GET, '/users/' . $userId . '/targets', $headers);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals(2, $response['body']['total']);
        $targets = array_column($response['body']['targets'], null, '$id');
        $this->assertEquals($identifier, $targets[$targetId]['identifier']);
        $this->assertEquals($providerId, $targets[$targetId]['providerId']);
        $this->assertEquals($user['body']['phone'], $targets[$smsTargetId]['identifier']);
        $this->assertEmpty($targets[$smsTargetId]['providerId']);
    }

    public function testUserTargetNotFound(): void
    {
        $projectId = $this->getProject()['$id'];
        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders());

        $suffix = Id::unique();

        $owner = $this->client->call(Client::METHOD_POST, '/users', $headers, [
            'userId' => Id::unique(),
            'email' => 'target-owner-' . $suffix . '@appwrite.io',
            'password' => 'password',
            'name' => 'Target Owner',
        ]);
        $this->assertEquals(201, $owner['headers']['status-code']);
        $this->assertCount(1, $owner['body']['targets']);
        $ownerId = $owner['body']['$id'];
        $targetId = $owner['body']['targets'][0]['$id'];

        // A user with no target of their own
        $other = $this->client->call(Client::METHOD_POST, '/users', $headers, [
            'userId' => Id::unique(),
            'name' => 'Target Other',
        ]);
        $this->assertEquals(201, $other['headers']['status-code']);
        $otherId = $other['body']['$id'];

        /**
         * Test for FAILURE
         */
        // A missing target, another user's target, and the user's own ID standing in for a target
        $missing = [
            [$ownerId, 'unknown'],
            [$otherId, $targetId],
            [$otherId, $otherId],
        ];

        foreach ($missing as [$userId, $id]) {
            $response = $this->client->call(Client::METHOD_GET, '/users/' . $userId . '/targets/' . $id, $headers);
            $this->assertEquals(404, $response['headers']['status-code']);
            $this->assertEquals('user_target_not_found', $response['body']['type']);

            $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $userId . '/targets/' . $id, $headers, [
                'name' => 'Stolen',
            ]);
            $this->assertEquals(404, $response['headers']['status-code']);
            $this->assertEquals('user_target_not_found', $response['body']['type']);

            $response = $this->client->call(Client::METHOD_DELETE, '/users/' . $userId . '/targets/' . $id, $headers);
            $this->assertEquals(404, $response['headers']['status-code']);
            $this->assertEquals('user_target_not_found', $response['body']['type']);
        }

        $response = $this->client->call(Client::METHOD_GET, '/users/unknown/targets/' . $targetId, $headers);
        $this->assertEquals(404, $response['headers']['status-code']);
        $this->assertEquals('user_not_found', $response['body']['type']);

        $response = $this->client->call(Client::METHOD_PATCH, '/users/unknown/targets/' . $targetId, $headers, [
            'name' => 'Stolen',
        ]);
        $this->assertEquals(404, $response['headers']['status-code']);
        $this->assertEquals('user_not_found', $response['body']['type']);

        $response = $this->client->call(Client::METHOD_DELETE, '/users/unknown/targets/' . $targetId, $headers);
        $this->assertEquals(404, $response['headers']['status-code']);
        $this->assertEquals('user_not_found', $response['body']['type']);

        $response = $this->client->call(Client::METHOD_GET, '/users/unknown/targets', $headers);
        $this->assertEquals(404, $response['headers']['status-code']);
        $this->assertEquals('user_not_found', $response['body']['type']);

        /**
         * Test for SUCCESS
         */
        // The owner's target survived every refused request
        $response = $this->client->call(Client::METHOD_GET, '/users/' . $ownerId . '/targets/' . $targetId, $headers);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals($targetId, $response['body']['$id']);
        $this->assertEquals($ownerId, $response['body']['userId']);
        $this->assertEmpty($response['body']['name']);
        $this->assertEquals('target-owner-' . $suffix . '@appwrite.io', $response['body']['identifier']);

        $response = $this->client->call(Client::METHOD_DELETE, '/users/' . $ownerId . '/targets/' . $targetId, $headers);
        $this->assertEquals(204, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_GET, '/users/' . $ownerId . '/targets/' . $targetId, $headers);
        $this->assertEquals(404, $response['headers']['status-code']);
        $this->assertEquals('user_target_not_found', $response['body']['type']);

        $response = $this->client->call(Client::METHOD_DELETE, '/users/' . $ownerId . '/targets/' . $targetId, $headers);
        $this->assertEquals(404, $response['headers']['status-code']);
        $this->assertEquals('user_target_not_found', $response['body']['type']);
    }

    public function testDeleteUserSessions(): void
    {
        $projectId = $this->getProject()['$id'];
        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders());

        $user = $this->client->call(Client::METHOD_POST, '/users', $headers, [
            'userId' => Id::unique(),
            'email' => 'delete-sessions-' . Id::unique() . '@appwrite.io',
            'password' => 'password',
            'name' => 'Delete Sessions',
        ]);
        $this->assertEquals(201, $user['headers']['status-code']);
        $userId = $user['body']['$id'];

        $secrets = [];
        for ($index = 0; $index < 2; $index++) {
            $session = $this->client->call(Client::METHOD_POST, '/users/' . $userId . '/sessions', $headers);
            $this->assertEquals(201, $session['headers']['status-code']);
            $secrets[] = $session['body']['secret'];
        }

        $response = $this->client->call(Client::METHOD_GET, '/users/' . $userId . '/sessions', $headers);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals(2, $response['body']['total']);

        foreach ($secrets as $secret) {
            $account = $this->client->call(Client::METHOD_GET, '/account', [
                'content-type' => 'application/json',
                'x-appwrite-project' => $projectId,
                'x-appwrite-session' => $secret,
            ]);
            $this->assertEquals(200, $account['headers']['status-code']);
            $this->assertEquals($userId, $account['body']['$id']);
        }

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_DELETE, '/users/' . $userId . '/sessions', $headers);
        $this->assertEquals(204, $response['headers']['status-code']);
        $this->assertEmpty($response['body']);

        $response = $this->client->call(Client::METHOD_GET, '/users/' . $userId . '/sessions', $headers);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals(0, $response['body']['total']);
        $this->assertEmpty($response['body']['sessions']);

        foreach ($secrets as $secret) {
            $account = $this->client->call(Client::METHOD_GET, '/account', [
                'content-type' => 'application/json',
                'x-appwrite-project' => $projectId,
                'x-appwrite-session' => $secret,
            ]);
            $this->assertEquals(401, $account['headers']['status-code']);
            $this->assertEquals('general_unauthorized_scope', $account['body']['type']);
        }

        // Nothing left to delete
        $response = $this->client->call(Client::METHOD_DELETE, '/users/' . $userId . '/sessions', $headers);
        $this->assertEquals(204, $response['headers']['status-code']);

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_DELETE, '/users/unknown/sessions', $headers);
        $this->assertEquals(404, $response['headers']['status-code']);
        $this->assertEquals('user_not_found', $response['body']['type']);
    }

    public function testDeleteUserPassword(): void
    {
        $projectId = $this->getProject()['$id'];
        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders());
        $publicHeaders = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ];

        $password = 'Password123!';
        $signIn = fn (string $email, string $password): array => $this->client->call(Client::METHOD_POST, '/account/sessions/email', $publicHeaders, [
            'email' => $email,
            'password' => $password,
        ]);

        $users = [];
        for ($index = 0; $index < 2; $index++) {
            $user = $this->client->call(Client::METHOD_POST, '/users', $headers, [
                'userId' => Id::unique(),
                'email' => 'delete-password-' . Id::unique() . '@appwrite.io',
                'password' => $password,
                'name' => 'Delete Password',
            ]);
            $this->assertSame(201, $user['headers']['status-code']);
            $users[] = $user['body'];
        }
        [$user, $other] = $users;

        $session = $signIn($user['email'], $password);
        $this->assertSame(201, $session['headers']['status-code']);
        $accountHeaders = array_merge($publicHeaders, [
            'cookie' => 'a_session_' . $projectId . '=' . $session['cookies']['a_session_' . $projectId],
        ]);

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_DELETE, '/users/' . $user['$id'] . '/password', $headers);
        $this->assertSame(204, $response['headers']['status-code']);
        $this->assertEmpty($response['body']);

        $response = $signIn($user['email'], $password);
        $this->assertSame(412, $response['headers']['status-code']);
        $this->assertSame('user_password_reset_required', $response['body']['type']);
        $this->assertArrayNotHasKey('a_session_' . $projectId, $response['cookies']);

        // Only this user has to reset
        $this->assertSame(201, $signIn($other['email'], $password)['headers']['status-code']);

        // The session the user still has keeps working, and can set a new password
        $account = $this->client->call(Client::METHOD_GET, '/account', $accountHeaders);
        $this->assertSame(200, $account['headers']['status-code']);
        $changed = 'Changed-' . Id::unique();
        $response = $this->client->call(Client::METHOD_PATCH, '/account/password', $accountHeaders, [
            'password' => $changed,
            'oldPassword' => $password,
        ]);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(201, $signIn($user['email'], $changed)['headers']['status-code']);

        // A signed-out user resets through password recovery
        $response = $this->client->call(Client::METHOD_DELETE, '/users/' . $user['$id'] . '/password', $headers);
        $this->assertSame(204, $response['headers']['status-code']);
        $response = $this->client->call(Client::METHOD_POST, '/account/recovery', $publicHeaders, [
            'email' => $user['email'],
            'url' => 'http://localhost/recovery',
        ]);
        $this->assertSame(201, $response['headers']['status-code']);
        $mail = $this->getLastEmailByAddress($user['email'], function ($mail): void {
            $this->assertStringContainsString('Password Reset', (string) $mail['subject']);
        });
        $recovered = 'Recovered-' . Id::unique();
        $response = $this->client->call(Client::METHOD_PUT, '/account/recovery', $publicHeaders, [
            'userId' => $user['$id'],
            'secret' => $this->extractQueryParamsFromEmailLink($mail['html'])['secret'],
            'password' => $recovered,
        ]);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(201, $signIn($user['email'], $recovered)['headers']['status-code']);

        // A password set through the Users API counts as a reset
        $response = $this->client->call(Client::METHOD_DELETE, '/users/' . $user['$id'] . '/password', $headers);
        $this->assertSame(204, $response['headers']['status-code']);
        $assigned = 'Assigned-' . Id::unique();
        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $user['$id'] . '/password', $headers, [
            'password' => $assigned,
        ]);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(201, $signIn($user['email'], $assigned)['headers']['status-code']);

        /**
         * Test for FAILURE
         */
        // A wrong password keeps the generic error, so the reset reveals nothing
        $response = $this->client->call(Client::METHOD_DELETE, '/users/' . $user['$id'] . '/password', $headers);
        $this->assertSame(204, $response['headers']['status-code']);
        $response = $signIn($user['email'], 'Wrong-' . $password);
        $this->assertSame(401, $response['headers']['status-code']);
        $this->assertSame('user_invalid_credentials', $response['body']['type']);

        $response = $this->client->call(Client::METHOD_DELETE, '/users/unknown/password', $headers);
        $this->assertSame(404, $response['headers']['status-code']);
        $this->assertSame('user_not_found', $response['body']['type']);
    }

    public function testMFARecoveryCodes(): void
    {
        $projectId = $this->getProject()['$id'];
        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders());

        $user = $this->client->call(Client::METHOD_POST, '/users', $headers, [
            'userId' => Id::unique(),
            'email' => 'recovery-codes-' . Id::unique() . '@appwrite.io',
            'password' => 'password',
            'name' => 'Recovery Codes',
        ]);
        $this->assertEquals(201, $user['headers']['status-code']);
        $userId = $user['body']['$id'];

        /**
         * Test for FAILURE: there are no codes to read or regenerate yet
         */
        $response = $this->client->call(Client::METHOD_GET, '/users/' . $userId . '/mfa/recovery-codes', $headers);
        $this->assertEquals(404, $response['headers']['status-code']);
        $this->assertEquals('user_recovery_codes_not_found', $response['body']['type']);

        $response = $this->client->call(Client::METHOD_PUT, '/users/' . $userId . '/mfa/recovery-codes', $headers);
        $this->assertEquals(404, $response['headers']['status-code']);
        $this->assertEquals('user_recovery_codes_not_found', $response['body']['type']);

        /**
         * Test for SUCCESS
         */
        $created = $this->client->call(Client::METHOD_PATCH, '/users/' . $userId . '/mfa/recovery-codes', $headers);
        $this->assertEquals(201, $created['headers']['status-code']);
        $this->assertCount(6, $created['body']['recoveryCodes']);
        $this->assertCount(6, array_unique($created['body']['recoveryCodes']));
        foreach ($created['body']['recoveryCodes'] as $code) {
            $this->assertMatchesRegularExpression('/^[a-z0-9]{10}$/', $code);
        }

        $response = $this->client->call(Client::METHOD_GET, '/users/' . $userId . '/mfa/recovery-codes', $headers);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertSame($created['body']['recoveryCodes'], $response['body']['recoveryCodes']);

        $regenerated = $this->client->call(Client::METHOD_PUT, '/users/' . $userId . '/mfa/recovery-codes', $headers);
        $this->assertEquals(200, $regenerated['headers']['status-code']);
        $this->assertCount(6, $regenerated['body']['recoveryCodes']);
        $this->assertCount(6, array_unique($regenerated['body']['recoveryCodes']));
        $this->assertEmpty(array_intersect($created['body']['recoveryCodes'], $regenerated['body']['recoveryCodes']));
        foreach ($regenerated['body']['recoveryCodes'] as $code) {
            $this->assertMatchesRegularExpression('/^[a-z0-9]{10}$/', $code);
        }

        $response = $this->client->call(Client::METHOD_GET, '/users/' . $userId . '/mfa/recovery-codes', $headers);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertSame($regenerated['body']['recoveryCodes'], $response['body']['recoveryCodes']);

        $response = $this->client->call(Client::METHOD_GET, '/users/' . $userId . '/mfa/factors', $headers);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertTrue($response['body']['recoveryCode']);

        /**
         * Test for FAILURE
         */
        // Codes are created once, then only regenerated
        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $userId . '/mfa/recovery-codes', $headers);
        $this->assertEquals(409, $response['headers']['status-code']);
        $this->assertEquals('user_recovery_codes_already_exists', $response['body']['type']);

        $response = $this->client->call(Client::METHOD_GET, '/users/' . $userId . '/mfa/recovery-codes', $headers);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertSame($regenerated['body']['recoveryCodes'], $response['body']['recoveryCodes']);

        foreach ([Client::METHOD_GET, Client::METHOD_PATCH, Client::METHOD_PUT] as $method) {
            $response = $this->client->call($method, '/users/unknown/mfa/recovery-codes', $headers);
            $this->assertEquals(404, $response['headers']['status-code']);
            $this->assertEquals('user_not_found', $response['body']['type']);
        }
    }

    public function testDeleteMFAAuthenticator(): void
    {
        $projectId = $this->getProject()['$id'];
        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders());

        $user = $this->client->call(Client::METHOD_POST, '/users', $headers, [
            'userId' => Id::unique(),
            'email' => 'delete-authenticator-' . Id::unique() . '@appwrite.io',
            'password' => 'password',
            'name' => 'Delete Authenticator',
        ]);
        $this->assertEquals(201, $user['headers']['status-code']);
        $userId = $user['body']['$id'];

        $session = $this->client->call(Client::METHOD_POST, '/users/' . $userId . '/sessions', $headers);
        $this->assertEquals(201, $session['headers']['status-code']);
        $sessionHeaders = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-session' => $session['body']['secret'],
        ];

        /**
         * Test for FAILURE: the user has no authenticator
         */
        $response = $this->client->call(Client::METHOD_DELETE, '/users/' . $userId . '/mfa/authenticators/totp', $headers);
        $this->assertEquals(404, $response['headers']['status-code']);
        $this->assertEquals('user_authenticator_not_found', $response['body']['type']);

        $response = $this->client->call(Client::METHOD_DELETE, '/users/' . $userId . '/mfa/authenticators/email', $headers);
        $this->assertEquals(400, $response['headers']['status-code']);
        $this->assertEquals('general_argument_invalid', $response['body']['type']);

        $response = $this->client->call(Client::METHOD_DELETE, '/users/unknown/mfa/authenticators/totp', $headers);
        $this->assertEquals(404, $response['headers']['status-code']);
        $this->assertEquals('user_not_found', $response['body']['type']);

        // The user adds an authenticator; it counts as a factor once verified
        $authenticator = $this->client->call(Client::METHOD_POST, '/account/mfa/authenticators/totp', $sessionHeaders);
        $this->assertEquals(200, $authenticator['headers']['status-code']);
        $this->assertNotEmpty($authenticator['body']['secret']);

        $response = $this->client->call(Client::METHOD_GET, '/users/' . $userId . '/mfa/factors', $headers);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertFalse($response['body']['totp']);

        $totp = \OTPHP\TOTP::create($authenticator['body']['secret']);
        while ($totp->expiresIn() <= 5) {
            \sleep(1);
        }

        $verification = $this->client->call(Client::METHOD_PUT, '/account/mfa/authenticators/totp', $sessionHeaders, [
            'otp' => $totp->now(),
        ]);
        $this->assertEquals(200, $verification['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_GET, '/users/' . $userId . '/mfa/factors', $headers);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertTrue($response['body']['totp']);
        $this->assertFalse($response['body']['email']);
        $this->assertFalse($response['body']['phone']);

        /**
         * Test for FAILURE: with MFA on, the only verified factor cannot be removed
         */
        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $userId . '/mfa', $headers, [
            'mfa' => true,
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertTrue($response['body']['mfa']);

        $response = $this->client->call(Client::METHOD_DELETE, '/users/' . $userId . '/mfa/authenticators/totp', $headers);
        $this->assertEquals(400, $response['headers']['status-code']);
        $this->assertEquals('user_authenticator_last_factor', $response['body']['type']);

        $response = $this->client->call(Client::METHOD_GET, '/users/' . $userId . '/mfa/factors', $headers);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertTrue($response['body']['totp']);

        /**
         * Test for SUCCESS: a verified email is a second factor, so the authenticator can go
         */
        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $userId . '/verification', $headers, [
            'emailVerification' => true,
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_DELETE, '/users/' . $userId . '/mfa/authenticators/totp', $headers);
        $this->assertEquals(204, $response['headers']['status-code']);
        $this->assertEmpty($response['body']);

        $response = $this->client->call(Client::METHOD_GET, '/users/' . $userId . '/mfa/factors', $headers);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertFalse($response['body']['totp']);
        $this->assertTrue($response['body']['email']);

        $response = $this->client->call(Client::METHOD_DELETE, '/users/' . $userId . '/mfa/authenticators/totp', $headers);
        $this->assertEquals(404, $response['headers']['status-code']);
        $this->assertEquals('user_authenticator_not_found', $response['body']['type']);
    }

    public function testUserPasskeys(): void
    {
        // A fresh project keeps the passkey policy away from parallel tests.
        $project = $this->getProject(true);
        $projectId = $project['$id'];
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $project['apiKey'],
        ];

        $response = $this->client->call(Client::METHOD_POST, '/project/platforms/web', $headers, [
            'platformId' => Id::unique(),
            'name' => 'localhost',
            'hostname' => 'localhost',
        ]);
        $this->assertEquals(201, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/passkey', $headers, [
            'rpId' => 'localhost',
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_PATCH, '/project/auth-methods/passkey', $headers, [
            'enabled' => true,
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);

        $suffix = Id::unique();

        $user = $this->client->call(Client::METHOD_POST, '/users', $headers, [
            'userId' => Id::unique(),
            'email' => 'passkey-owner-' . $suffix . '@appwrite.io',
            'password' => 'password',
            'name' => 'Passkey Owner',
        ]);
        $this->assertEquals(201, $user['headers']['status-code']);
        $userId = $user['body']['$id'];

        $other = $this->client->call(Client::METHOD_POST, '/users', $headers, [
            'userId' => Id::unique(),
            'email' => 'passkey-other-' . $suffix . '@appwrite.io',
            'password' => 'password',
            'name' => 'Passkey Other',
        ]);
        $this->assertEquals(201, $other['headers']['status-code']);
        $otherId = $other['body']['$id'];

        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $userId . '/verification', $headers, [
            'emailVerification' => true,
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);

        $session = $this->client->call(Client::METHOD_POST, '/users/' . $userId . '/sessions', $headers);
        $this->assertEquals(201, $session['headers']['status-code']);
        $sessionHeaders = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-session' => $session['body']['secret'],
        ];

        // Before any passkey is registered
        $response = $this->client->call(Client::METHOD_GET, '/users/' . $userId . '/passkeys', $headers);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals(0, $response['body']['total']);
        $this->assertEmpty($response['body']['passkeys']);

        // The user registers two passkeys and starts a third registration without finishing it
        $passkeyIds = [];
        for ($index = 0; $index < 2; $index++) {
            $challenge = $this->client->call(Client::METHOD_POST, '/account/passkeys', $sessionHeaders);
            $this->assertEquals(201, $challenge['headers']['status-code']);

            $response = $this->client->call(Client::METHOD_PUT, '/account/passkeys/' . $challenge['body']['passkeyId'] . '/verification', $sessionHeaders, [
                'credential' => (new Authenticator())->register($challenge['body']['publicKey'], 'http://localhost:3000'),
            ]);
            $this->assertEquals(200, $response['headers']['status-code']);
            $passkeyIds[] = $challenge['body']['passkeyId'];
        }
        [$passkeyId, $secondPasskeyId] = $passkeyIds;

        $pending = $this->client->call(Client::METHOD_POST, '/account/passkeys', $sessionHeaders);
        $this->assertEquals(201, $pending['headers']['status-code']);
        $pendingId = $pending['body']['passkeyId'];

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_GET, '/users/' . $userId . '/passkeys', $headers);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals(2, $response['body']['total']);
        $this->assertCount(2, $response['body']['passkeys']);
        $this->assertEqualsCanonicalizing($passkeyIds, array_column($response['body']['passkeys'], '$id'));
        foreach ($response['body']['passkeys'] as $passkey) {
            $this->assertEqualsCanonicalizing(['$id', '$createdAt', '$updatedAt', 'name', 'accessedAt'], array_keys($passkey));
            $this->assertNotEmpty($passkey['$createdAt']);
            $this->assertNotEmpty($passkey['$updatedAt']);
        }

        $response = $this->client->call(Client::METHOD_GET, '/users/' . $userId . '/passkeys', $headers, [
            'queries' => [
                Query::limit(1)->toString(),
            ],
            'total' => false,
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals(0, $response['body']['total']);
        $this->assertCount(1, $response['body']['passkeys']);
        $firstListedId = $response['body']['passkeys'][0]['$id'];

        $response = $this->client->call(Client::METHOD_GET, '/users/' . $userId . '/passkeys', $headers, [
            'queries' => [
                Query::cursorAfter(new Document(['$id' => $firstListedId]))->toString(),
            ],
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals(2, $response['body']['total']);
        $this->assertCount(1, $response['body']['passkeys']);
        $this->assertNotEquals($firstListedId, $response['body']['passkeys'][0]['$id']);
        $this->assertContains($response['body']['passkeys'][0]['$id'], $passkeyIds);

        $response = $this->client->call(Client::METHOD_GET, '/users/' . $otherId . '/passkeys', $headers);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals(0, $response['body']['total']);
        $this->assertEmpty($response['body']['passkeys']);

        $response = $this->client->call(Client::METHOD_GET, '/users/' . $userId . '/passkeys/' . $passkeyId, $headers);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals($passkeyId, $response['body']['$id']);
        $this->assertEqualsCanonicalizing(['$id', '$createdAt', '$updatedAt', 'name', 'accessedAt'], array_keys($response['body']));

        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $userId . '/passkeys/' . $passkeyId, $headers, [
            'name' => 'Lost phone',
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals($passkeyId, $response['body']['$id']);
        $this->assertEquals('Lost phone', $response['body']['name']);

        $response = $this->client->call(Client::METHOD_GET, '/users/' . $userId . '/passkeys/' . $passkeyId, $headers);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('Lost phone', $response['body']['name']);

        // The owner sees the name an admin gave
        $response = $this->client->call(Client::METHOD_GET, '/account/passkeys/' . $passkeyId, $sessionHeaders);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('Lost phone', $response['body']['name']);

        $response = $this->client->call(Client::METHOD_GET, '/users/' . $userId . '/passkeys', $headers, [
            'queries' => [
                Query::equal('name', ['Lost phone'])->toString(),
            ],
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals(1, $response['body']['total']);
        $this->assertEquals($passkeyId, $response['body']['passkeys'][0]['$id']);

        /**
         * Test for FAILURE
         */
        // Another user's passkey, an unfinished registration, and an unknown passkey
        $missing = [
            [$otherId, $passkeyId],
            [$userId, $pendingId],
            [$userId, 'unknown'],
        ];

        foreach ($missing as [$ownerId, $id]) {
            $response = $this->client->call(Client::METHOD_GET, '/users/' . $ownerId . '/passkeys/' . $id, $headers);
            $this->assertEquals(404, $response['headers']['status-code']);
            $this->assertEquals('user_passkey_not_found', $response['body']['type']);

            $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $ownerId . '/passkeys/' . $id, $headers, [
                'name' => 'Stolen',
            ]);
            $this->assertEquals(404, $response['headers']['status-code']);
            $this->assertEquals('user_passkey_not_found', $response['body']['type']);
        }

        foreach ([[$otherId, $passkeyId], [$userId, 'unknown']] as [$ownerId, $id]) {
            $response = $this->client->call(Client::METHOD_DELETE, '/users/' . $ownerId . '/passkeys/' . $id, $headers);
            $this->assertEquals(404, $response['headers']['status-code']);
            $this->assertEquals('user_passkey_not_found', $response['body']['type']);
        }

        $response = $this->client->call(Client::METHOD_GET, '/users/unknown/passkeys', $headers);
        $this->assertEquals(404, $response['headers']['status-code']);
        $this->assertEquals('user_not_found', $response['body']['type']);

        $response = $this->client->call(Client::METHOD_GET, '/users/unknown/passkeys/' . $passkeyId, $headers);
        $this->assertEquals(404, $response['headers']['status-code']);
        $this->assertEquals('user_not_found', $response['body']['type']);

        $response = $this->client->call(Client::METHOD_PATCH, '/users/unknown/passkeys/' . $passkeyId, $headers, [
            'name' => 'Stolen',
        ]);
        $this->assertEquals(404, $response['headers']['status-code']);
        $this->assertEquals('user_not_found', $response['body']['type']);

        $response = $this->client->call(Client::METHOD_DELETE, '/users/unknown/passkeys/' . $passkeyId, $headers);
        $this->assertEquals(404, $response['headers']['status-code']);
        $this->assertEquals('user_not_found', $response['body']['type']);

        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $userId . '/passkeys/' . $passkeyId, $headers);
        $this->assertEquals(400, $response['headers']['status-code']);
        $this->assertEquals('general_argument_invalid', $response['body']['type']);

        $response = $this->client->call(Client::METHOD_GET, '/users/' . $userId . '/passkeys', $headers, [
            'queries' => [
                Query::cursorAfter(new Document(['$id' => 'unknown']))->toString(),
            ],
        ]);
        $this->assertEquals(400, $response['headers']['status-code']);
        $this->assertEquals('general_cursor_not_found', $response['body']['type']);

        $response = $this->client->call(Client::METHOD_GET, '/users/' . $otherId . '/passkeys', $headers, [
            'queries' => [
                Query::cursorAfter(new Document(['$id' => $passkeyId]))->toString(),
            ],
        ]);
        $this->assertEquals(400, $response['headers']['status-code']);
        $this->assertEquals('general_cursor_not_found', $response['body']['type']);

        $response = $this->client->call(Client::METHOD_GET, '/users/' . $userId . '/passkeys', $headers, [
            'queries' => [
                Query::equal('credentialId', ['unknown'])->toString(),
            ],
        ]);
        $this->assertEquals(400, $response['headers']['status-code']);
        $this->assertEquals('general_argument_invalid', $response['body']['type']);

        $response = $this->client->call(Client::METHOD_GET, '/users/' . $userId . '/passkeys', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ]);
        $this->assertEquals(401, $response['headers']['status-code']);
        $this->assertEquals('general_unauthorized_scope', $response['body']['type']);

        // Every refused request left the passkeys as they were
        $response = $this->client->call(Client::METHOD_GET, '/users/' . $userId . '/passkeys', $headers);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals(2, $response['body']['total']);
        $names = array_column($response['body']['passkeys'], 'name', '$id');
        $this->assertEquals('Lost phone', $names[$passkeyId]);
        $this->assertNotEquals('Stolen', $names[$secondPasskeyId]);

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_DELETE, '/users/' . $userId . '/passkeys/' . $passkeyId, $headers);
        $this->assertEquals(204, $response['headers']['status-code']);
        $this->assertEmpty($response['body']);

        $response = $this->client->call(Client::METHOD_GET, '/users/' . $userId . '/passkeys', $headers);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals(1, $response['body']['total']);
        $this->assertEquals($secondPasskeyId, $response['body']['passkeys'][0]['$id']);

        $response = $this->client->call(Client::METHOD_GET, '/users/' . $userId . '/passkeys/' . $passkeyId, $headers);
        $this->assertEquals(404, $response['headers']['status-code']);
        $this->assertEquals('user_passkey_not_found', $response['body']['type']);

        $response = $this->client->call(Client::METHOD_DELETE, '/users/' . $userId . '/passkeys/' . $passkeyId, $headers);
        $this->assertEquals(404, $response['headers']['status-code']);
        $this->assertEquals('user_passkey_not_found', $response['body']['type']);

        // The owner no longer has it either
        $response = $this->client->call(Client::METHOD_GET, '/account/passkeys', $sessionHeaders);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals(1, $response['body']['total']);
        $this->assertEquals($secondPasskeyId, $response['body']['passkeys'][0]['$id']);

        // An unfinished registration can be deleted too
        $response = $this->client->call(Client::METHOD_DELETE, '/users/' . $userId . '/passkeys/' . $pendingId, $headers);
        $this->assertEquals(204, $response['headers']['status-code']);
    }

    public function testListAndDeleteIdentities(): void
    {
        // A fresh project keeps the fixed mock OAuth email away from parallel tests.
        $project = $this->getProject(true);
        $projectId = $project['$id'];
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $project['apiKey'],
        ];

        $response = $this->client->call(Client::METHOD_GET, '/users/identities', $headers);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals(0, $response['body']['total']);
        $this->assertEmpty($response['body']['identities']);

        $session = $this->createMockOAuth2Session($projectId);

        $account = $this->client->call(Client::METHOD_GET, '/account', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ]);
        $this->assertEquals(200, $account['headers']['status-code']);
        $userId = $account['body']['$id'];
        $email = $account['body']['email'];
        $this->assertNotEmpty($email);

        $other = $this->client->call(Client::METHOD_POST, '/users', $headers, [
            'userId' => Id::unique(),
            'email' => 'identity-other-' . Id::unique() . '@appwrite.io',
            'password' => 'password',
            'name' => 'Identity Other',
        ]);
        $this->assertEquals(201, $other['headers']['status-code']);
        $otherId = $other['body']['$id'];

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_GET, '/users/identities', $headers);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals(1, $response['body']['total']);
        $this->assertCount(1, $response['body']['identities']);
        $identity = $response['body']['identities'][0];
        $this->assertNotEmpty($identity['$id']);
        $this->assertNotEmpty($identity['$createdAt']);
        $this->assertEquals($userId, $identity['userId']);
        $this->assertEquals('mock', $identity['provider']);
        $this->assertNotEmpty($identity['providerUid']);
        $this->assertEquals($email, $identity['providerEmail']);
        $identityId = $identity['$id'];

        $response = $this->client->call(Client::METHOD_GET, '/users/identities', $headers, [
            'queries' => [
                Query::equal('userId', [$userId])->toString(),
                Query::equal('provider', ['mock'])->toString(),
            ],
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals(1, $response['body']['total']);
        $this->assertEquals($identityId, $response['body']['identities'][0]['$id']);

        $response = $this->client->call(Client::METHOD_GET, '/users/identities', $headers, [
            'queries' => [
                Query::equal('userId', [$otherId])->toString(),
            ],
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals(0, $response['body']['total']);
        $this->assertEmpty($response['body']['identities']);

        $response = $this->client->call(Client::METHOD_GET, '/users/identities', $headers, [
            'total' => false,
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals(0, $response['body']['total']);
        $this->assertCount(1, $response['body']['identities']);

        $response = $this->client->call(Client::METHOD_GET, '/users/identities', $headers, [
            'queries' => [
                Query::cursorAfter(new Document(['$id' => $identityId]))->toString(),
            ],
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals(1, $response['body']['total']);
        $this->assertEmpty($response['body']['identities']);

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_GET, '/users/identities', $headers, [
            'queries' => [
                Query::cursorAfter(new Document(['$id' => 'unknown']))->toString(),
            ],
        ]);
        $this->assertEquals(400, $response['headers']['status-code']);
        $this->assertEquals('general_cursor_not_found', $response['body']['type']);

        $response = $this->client->call(Client::METHOD_GET, '/users/identities', $headers, [
            'queries' => [
                Query::equal('providerAccessToken', ['unknown'])->toString(),
            ],
        ]);
        $this->assertEquals(400, $response['headers']['status-code']);
        $this->assertEquals('general_argument_invalid', $response['body']['type']);

        // An identity holds the address, so no other user can take it
        foreach ([$email, \strtoupper($email)] as $taken) {
            $response = $this->client->call(Client::METHOD_POST, '/users', $headers, [
                'userId' => Id::unique(),
                'email' => $taken,
                'password' => 'password',
            ]);
            $this->assertEquals(409, $response['headers']['status-code']);
            $this->assertEquals('user_email_already_exists', $response['body']['type']);

            $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $otherId . '/email', $headers, [
                'email' => $taken,
            ]);
            $this->assertEquals(409, $response['headers']['status-code']);
            $this->assertEquals('user_email_already_exists', $response['body']['type']);
        }

        $response = $this->client->call(Client::METHOD_DELETE, '/users/identities/unknown', $headers);
        $this->assertEquals(404, $response['headers']['status-code']);
        $this->assertEquals('user_identity_not_found', $response['body']['type']);

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_DELETE, '/users/identities/' . $identityId, $headers);
        $this->assertEquals(204, $response['headers']['status-code']);
        $this->assertEmpty($response['body']);

        $response = $this->client->call(Client::METHOD_GET, '/users/identities', $headers);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals(0, $response['body']['total']);
        $this->assertEmpty($response['body']['identities']);

        // The user outlives the identity
        $response = $this->client->call(Client::METHOD_GET, '/users/' . $userId, $headers);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals($email, $response['body']['email']);

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_DELETE, '/users/identities/' . $identityId, $headers);
        $this->assertEquals(404, $response['headers']['status-code']);
        $this->assertEquals('user_identity_not_found', $response['body']['type']);

        // With the identity gone, the address is refused as the user's own
        $response = $this->client->call(Client::METHOD_POST, '/users', $headers, [
            'userId' => Id::unique(),
            'email' => $email,
            'password' => 'password',
        ]);
        $this->assertEquals(409, $response['headers']['status-code']);
        $this->assertEquals('user_already_exists', $response['body']['type']);

        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $otherId . '/email', $headers, [
            'email' => $email,
        ]);
        $this->assertEquals(409, $response['headers']['status-code']);
        $this->assertEquals('user_target_already_exists', $response['body']['type']);
    }

    public function testUpdateUserPasswordHistory(): void
    {
        // A fresh project keeps the password history policy away from parallel tests.
        $project = $this->getProject(true);
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $project['$id'],
            'x-appwrite-key' => $project['apiKey'],
        ];

        $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/password-history', $headers, [
            'total' => 2,
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);

        $user = $this->client->call(Client::METHOD_POST, '/users', $headers, [
            'userId' => Id::unique(),
            'email' => 'password-history-' . Id::unique() . '@appwrite.io',
            'password' => 'first-password',
            'name' => 'Password History',
        ]);
        $this->assertEquals(201, $user['headers']['status-code']);
        $userId = $user['body']['$id'];

        // A user created with a hash keeps it in the history too
        $hashed = $this->client->call(Client::METHOD_POST, '/users/md5', $headers, [
            'userId' => Id::unique(),
            'email' => 'password-history-md5-' . Id::unique() . '@appwrite.io',
            'password' => '144fa7eaa4904e8ee120651997f70dcc', // appwrite
            'name' => 'Password History MD5',
        ]);
        $this->assertEquals(201, $hashed['headers']['status-code']);
        $hashedId = $hashed['body']['$id'];

        /**
         * Test for FAILURE
         */
        // The password the user was created with counts as used
        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $userId . '/password', $headers, [
            'password' => 'first-password',
        ]);
        $this->assertEquals(400, $response['headers']['status-code']);
        $this->assertEquals('password_recently_used', $response['body']['type']);

        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $hashedId . '/password', $headers, [
            'password' => 'appwrite',
        ]);
        $this->assertEquals(400, $response['headers']['status-code']);
        $this->assertEquals('password_recently_used', $response['body']['type']);

        $response = $this->client->call(Client::METHOD_GET, '/users/' . $userId, $headers);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals($user['body']['password'], $response['body']['password']);

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $userId . '/password', $headers, [
            'password' => 'second-password',
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals($userId, $response['body']['$id']);
        $this->assertNotEquals($user['body']['password'], $response['body']['password']);
        $this->assertEquals('argon2', $response['body']['hash']);

        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $hashedId . '/password', $headers, [
            'password' => 'second-password',
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('argon2', $response['body']['hash']);

        /**
         * Test for FAILURE
         */
        // Both passwords are within the last two
        foreach (['first-password', 'second-password'] as $password) {
            $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $userId . '/password', $headers, [
                'password' => $password,
            ]);
            $this->assertEquals(400, $response['headers']['status-code']);
            $this->assertEquals('password_recently_used', $response['body']['type']);
        }

        /**
         * Test for SUCCESS
         */
        // A third password pushes the first out of the history
        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $userId . '/password', $headers, [
            'password' => 'third-password',
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $userId . '/password', $headers, [
            'password' => 'first-password',
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);

        // The history is now the third and the first
        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $userId . '/password', $headers, [
            'password' => 'third-password',
        ]);
        $this->assertEquals(400, $response['headers']['status-code']);
        $this->assertEquals('password_recently_used', $response['body']['type']);

        // With the policy off, the current password can be set again
        $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/password-history', $headers, [
            'total' => null,
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $userId . '/password', $headers, [
            'password' => 'first-password',
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
    }

    public function testPasswordPersonalData(): void
    {
        // A fresh project keeps the personal data policy away from parallel tests.
        $project = $this->getProject(true);
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $project['$id'],
            'x-appwrite-key' => $project['apiKey'],
        ];

        $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/password-personal-data', $headers, [
            'enabled' => true,
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);

        $suffix = \uniqid();
        $userId = 'personaluser' . $suffix;
        $emailLocal = 'personalmail' . $suffix;
        $email = $emailLocal . '@appwrite.io';
        $name = 'Personalname' . $suffix;
        $phone = '+1' . rand(8000000000, 8999999999);

        /**
         * Test for FAILURE
         */
        $passwords = [
            'userId' => $userId . '-extra',
            'userId in another case' => \strtoupper($userId) . '-extra',
            'email' => 'extra-' . $email,
            'email local part' => 'extra-' . $emailLocal,
            'name' => 'extra-' . $name,
            'name in another case' => 'extra-' . \strtolower($name),
            'phone' => 'extra-' . $phone,
            'phone without the plus' => 'extra-' . \ltrim($phone, '+'),
        ];

        foreach ($passwords as $field => $password) {
            $response = $this->client->call(Client::METHOD_POST, '/users', $headers, [
                'userId' => $userId,
                'email' => $email,
                'phone' => $phone,
                'password' => $password,
                'name' => $name,
            ]);
            $this->assertEquals(400, $response['headers']['status-code'], 'A password holding the ' . $field . ' should be refused');
            $this->assertEquals('password_personal_data', $response['body']['type'], 'A password holding the ' . $field . ' should be refused');
        }

        $response = $this->client->call(Client::METHOD_GET, '/users/' . $userId, $headers);
        $this->assertEquals(404, $response['headers']['status-code']);
        $this->assertEquals('user_not_found', $response['body']['type']);

        /**
         * Test for SUCCESS
         */
        $user = $this->client->call(Client::METHOD_POST, '/users', $headers, [
            'userId' => $userId,
            'email' => $email,
            'phone' => $phone,
            'password' => 'unrelated-password',
            'name' => $name,
        ]);
        $this->assertEquals(201, $user['headers']['status-code']);
        $this->assertEquals($userId, $user['body']['$id']);

        /**
         * Test for FAILURE
         */
        foreach ($passwords as $field => $password) {
            $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $userId . '/password', $headers, [
                'password' => $password,
            ]);
            $this->assertEquals(400, $response['headers']['status-code'], 'A password holding the ' . $field . ' should be refused');
            $this->assertEquals('password_personal_data', $response['body']['type'], 'A password holding the ' . $field . ' should be refused');
        }

        $response = $this->client->call(Client::METHOD_GET, '/users/' . $userId, $headers);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals($user['body']['password'], $response['body']['password']);

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $userId . '/password', $headers, [
            'password' => 'another-unrelated-password',
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertNotEquals($user['body']['password'], $response['body']['password']);

        // With the policy off, the same passwords are accepted
        $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/password-personal-data', $headers, [
            'enabled' => false,
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $userId . '/password', $headers, [
            'password' => $passwords['name'],
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
    }

    public function testPasswordPersonalDataFalsyAndUnicode(): void
    {
        $project = $this->getProject(true);
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $project['$id'],
            'x-appwrite-key' => $project['apiKey'],
        ];

        $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/password-personal-data', $headers, [
            'enabled' => true,
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);

        // A name of "0" is not personal data, or every password with a 0 in it would be refused
        $response = $this->client->call(Client::METHOD_POST, '/users', $headers, [
            'userId' => Id::unique(),
            'password' => 'password01',
            'name' => '0',
        ]);
        $this->assertEquals(201, $response['headers']['status-code']);

        // Personal data is matched without regard to case, in any script
        $response = $this->client->call(Client::METHOD_POST, '/users', $headers, [
            'userId' => Id::unique(),
            'password' => 'xxjürgen99',
            'name' => 'JÜRGEN',
        ]);
        $this->assertEquals(400, $response['headers']['status-code']);
        $this->assertEquals('password_personal_data', $response['body']['type']);
    }

    public function testPasswordStrengthSymbols(): void
    {
        $project = $this->getProject(true);
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $project['$id'],
            'x-appwrite-key' => $project['apiKey'],
        ];

        $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/password-strength', $headers, [
            'symbols' => true,
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);

        // Letters, numbers and spaces of any script are not symbols
        foreach (['abcdefgh', 'abcdefghé', 'abcdefgh٣', 'abcd efgh'] as $password) {
            $response = $this->client->call(Client::METHOD_POST, '/users', $headers, [
                'userId' => Id::unique(),
                'password' => $password,
            ]);
            $this->assertEquals(400, $response['headers']['status-code'], $password . ' has no symbol');
        }

        // Ⓐ is a symbol (So), though Unicode calls it alphabetic
        foreach (['abcdefgh!', 'abcdefghⒶ'] as $password) {
            $response = $this->client->call(Client::METHOD_POST, '/users', $headers, [
                'userId' => Id::unique(),
                'password' => $password,
            ]);
            $this->assertEquals(201, $response['headers']['status-code'], $password . ' has a symbol');
        }
    }

    /**
     * Signs a new user in through the mock OAuth2 provider, which leaves them with an identity.
     * Returns the session cookie value.
     */
    private function createMockOAuth2Session(string $projectId): string
    {
        $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $projectId . '/oauth2', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
        ], [
            'provider' => 'mock',
            'appId' => '1',
            'secret' => '123456',
            'enabled' => true,
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);

        $headers = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ];

        $response = $this->client->call(Client::METHOD_GET, '/account/sessions/oauth2/mock', $headers, [
            'success' => 'http://localhost/v1/mock/tests/general/oauth2/success',
            'failure' => 'http://localhost/v1/mock/tests/general/oauth2/failure',
        ], followRedirects: false);
        $this->assertEquals(301, $response['headers']['status-code']);

        // The cookies set when the flow started ride along on the Appwrite hops, as a browser
        // would send them; the provider never sees them.
        $appwriteHeaders = $headers;
        $appwriteHeaders['cookie'] = \implode('; ', \array_map(fn (string $name, string $value): string => $name . '=' . $value, \array_keys($response['cookies']), $response['cookies']));

        // Provider consent, Appwrite callback, Appwrite redirect
        $oauthClient = new Client();
        $oauthClient->setEndpoint('');

        for ($hop = 0; $hop < 3; $hop++) {
            $response = $oauthClient->call(Client::METHOD_GET, $response['headers']['location'], $hop === 0 ? $headers : $appwriteHeaders, followRedirects: false);
            $this->assertEquals(301, $response['headers']['status-code']);
        }

        $this->assertArrayHasKey('a_session_' . $projectId, $response['cookies']);

        return $response['cookies']['a_session_' . $projectId];
    }

    /**
     * @return array<string>
     */
    protected function listUserIdsInDefaultOrder(): array
    {
        $response = $this->client->call(Client::METHOD_GET, '/users', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::limit(100)->toString(),
            ],
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);

        return array_column($response['body']['users'], '$id');
    }
}
