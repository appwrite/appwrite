<?php

declare(strict_types=1);

namespace Tests\E2E\Services\GraphQL;

use Tests\E2E\Client;
use Tests\E2E\Scopes\ProjectCustom;
use Tests\E2E\Scopes\Scope;
use Tests\E2E\Scopes\SideClient;
use Utopia\Database\Id;

final class AccountTest extends Scope
{
    use ProjectCustom;
    use SideClient;
    use Base;

    public function testCreateAccount(): array
    {
        $projectId = $this->getProject()['$id'];
        $query = $this->getQuery(self::CREATE_ACCOUNT);
        $email = 'test' . \rand() . '@test.com';
        $graphQLPayload = [
            'query' => $query,
            'variables' => [
                'userId' => Id::unique(),
                'name' => 'User Name',
                'email' => $email,
                'password' => 'password',
            ],
        ];
        $account = $this->client->call(Client::METHOD_POST, '/graphql', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $graphQLPayload);

        $this->assertIsArray($account['body']['data']);
        $this->assertArrayNotHasKey('errors', $account['body']);
        $account = $account['body']['data']['accountCreate'];
        $this->assertEquals('User Name', $account['name']);
        $this->assertEquals($email, $account['email']);

        return $account;
    }

    public function testCreateAccountSession()
    {
        $projectId = $this->getProject()['$id'];
        $query = $this->getQuery(self::CREATE_ACCOUNT_SESSION);
        $graphQLPayload = [
            'query' => $query,
            'variables' => [
                'email' => $this->getUser()['email'],
                'password' => 'password',
            ]
        ];

        $session = $this->client->call(Client::METHOD_POST, '/graphql', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $graphQLPayload);

        $this->assertArrayNotHasKey('errors', $session['body']);
        $this->assertIsArray($session['body']['data']);
        $this->assertIsArray($session['body']['data']['accountCreateEmailPasswordSession']);

        $cookie = $session['cookies']['a_session_' . $this->getProject()['$id']];
        $this->assertNotEmpty($cookie);
    }

    public function testCreateMagicURLSession(): array
    {
        $projectId = $this->getProject()['$id'];
        $query = $this->getQuery(self::CREATE_MAGIC_URL);
        $email = 'test' . \rand() . '@test.com';
        $graphQLPayload = [
            'query' => $query,
            'variables' => [
                'userId' => Id::unique(),
                'email' => $email,
            ]
        ];

        $session = $this->client->call(Client::METHOD_POST, '/graphql', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $graphQLPayload);

        $this->assertArrayNotHasKey('errors', $session['body']);
        $this->assertIsArray($session['body']['data']);
        $this->assertIsArray($session['body']['data']['accountCreateMagicURLToken']);

        return $session['body']['data']['accountCreateMagicURLToken'];
    }

    public function testCreateEmailTokenHidesAccountIdentity(): void
    {
        $projectId = $this->getProject()['$id'];
        $email = 'recipient' . \uniqid() . '@test.com';
        $headers = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ];

        $recipient = $this->client->call(Client::METHOD_POST, '/account', $headers, [
            'userId' => Id::unique(),
            'email' => $email,
            'password' => 'password',
            'name' => 'Recipient',
        ]);
        $this->assertSame(201, $recipient['headers']['status-code']);

        $alias = Id::unique();
        $response = $this->client->call(Client::METHOD_POST, '/graphql', $headers, [
            'query' => 'mutation issueThenUpdate($userId: String!, $email: String!) {
                accountCreateEmailToken(userId: $userId, email: $email) {
                    _id
                    userId
                }
                accountUpdateName(name: "Renamed") {
                    _id
                }
            }',
            'variables' => [
                'userId' => $alias,
                'email' => $email,
            ],
        ]);

        // The email has an account, but a guest gets back the token's ID rather than the account's
        $token = $response['body']['data']['accountCreateEmailToken'];
        $this->assertSame($token['_id'], $token['userId']);
        $this->assertNotSame($recipient['body']['$id'], $token['userId']);
        $this->assertNotSame($alias, $token['userId']);
        $this->assertNull($response['body']['data']['accountUpdateName']);
        $this->assertArrayHasKey('errors', $response['body']);
        $this->assertSame(['accountUpdateName'], $response['body']['errors'][0]['path']);

        $session = $this->client->call(Client::METHOD_POST, '/account/sessions/email', $headers, [
            'email' => $email,
            'password' => 'password',
        ]);
        $this->assertSame(201, $session['headers']['status-code']);

        $account = $this->client->call(Client::METHOD_GET, '/account', \array_merge($headers, [
            'cookie' => 'a_session_' . $projectId . '=' . $session['cookies']['a_session_' . $projectId],
        ]));
        $this->assertSame('Recipient', $account['body']['name']);
    }

    public function testCreateEmailVerification(): array
    {
        $projectId = $this->getProject()['$id'];
        $query = $this->getQuery(self::CREATE_EMAIL_VERIFICATION);
        $graphQLPayload = [
            'query' => $query,
            'variables' => [
                'url' => 'http://localhost/verification'
            ],
        ];

        $token = $this->client->call(Client::METHOD_POST, '/graphql', \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), $graphQLPayload);

        $this->assertArrayNotHasKey('errors', $token['body']);
        $this->assertIsArray($token['body']['data']);
        $this->assertIsArray($token['body']['data']['accountCreateVerification']);

        return $token['body']['data']['accountCreateVerification'];
    }

    /**
     * @return array
     * @throws \Exception
     */
    public function testCreatePhoneVerification(): array
    {
        $projectId = $this->getProject()['$id'];

        // Ensure phone is set up for this test to be self-contained
        $phoneQuery = $this->getQuery(self::UPDATE_ACCOUNT_PHONE);
        $phonePayload = [
            'query' => $phoneQuery,
            'variables' => [
                'phone' => '+123456789',
                'password' => 'password',
            ]
        ];

        $this->client->call(Client::METHOD_POST, '/graphql', \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), $phonePayload);

        $query = $this->getQuery(self::CREATE_PHONE_VERIFICATION);
        $graphQLPayload = [
            'query' => $query,
        ];

        $token = $this->client->call(Client::METHOD_POST, '/graphql', \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), $graphQLPayload);

        $this->assertArrayNotHasKey('errors', $token['body']);
        $this->assertIsArray($token['body']['data']);
        $this->assertIsArray($token['body']['data']['accountCreatePhoneVerification']);

        return $token['body']['data']['accountCreatePhoneVerification'];
    }

    public function testCreatePasswordRecovery(): array
    {
        $projectId = $this->getProject()['$id'];
        $query = $this->getQuery(self::CREATE_PASSWORD_RECOVERY);
        $graphQLPayload = [
            'query' => $query,
            'variables' => [
                'email' => $this->getUser()['email'],
                'url' => 'http://localhost/recovery',
            ],
        ];

        $token = $this->client->call(Client::METHOD_POST, '/graphql', \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), $graphQLPayload);

        $this->assertArrayNotHasKey('errors', $token['body']);
        $this->assertIsArray($token['body']['data']);
        $this->assertIsArray($token['body']['data']['accountCreateRecovery']);

        return $token['body']['data']['accountCreateRecovery'];
    }

    public function testCreateAnonymousSession(): array
    {
        $projectId = $this->getProject()['$id'];
        $query = $this->getQuery(self::CREATE_ANONYMOUS_SESSION);
        $graphQLPayload = [
            'query' => $query,
        ];

        $session = $this->client->call(Client::METHOD_POST, '/graphql', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $graphQLPayload);

        $this->assertArrayNotHasKey('errors', $session['body']);
        $this->assertIsArray($session['body']['data']);
        $this->assertIsArray($session['body']['data']['accountCreateAnonymousSession']);

        return $session['body']['data']['accountCreateAnonymousSession'];
    }

    public function testCreateAccountJWT(): array
    {
        $projectId = $this->getProject()['$id'];
        $query = $this->getQuery(self::CREATE_ACCOUNT_JWT);
        $graphQLPayload = [
            'query' => $query,
        ];
        $jwt = $this->client->call(Client::METHOD_POST, '/graphql', \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), $graphQLPayload);

        $this->assertIsArray($jwt['body']['data']);
        $this->assertArrayNotHasKey('errors', $jwt['body']);
        $this->assertNotEmpty($jwt['body']['data']['accountCreateJWT']['jwt']);

        return $jwt;
    }

    public function testRejectMutationsOverGet(): void
    {
        $projectId = $this->getProject()['$id'];
        $headers = \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders());
        unset($headers['origin']);

        $accountDocument = '
            query getAccount {
                accountGet {
                    name
                }
            }
            mutation updateAccountName($name: String!) {
                accountUpdateName(name: $name) {
                    name
                }
            }
        ';

        $accountBefore = $this->client->call(Client::METHOD_GET, '/graphql', $headers, [
            'query' => $accountDocument,
            'operationName' => 'getAccount',
        ]);
        $this->assertEquals(200, $accountBefore['headers']['status-code']);
        $this->assertArrayNotHasKey('errors', $accountBefore['body']);

        $accountMutation = $this->client->call(Client::METHOD_GET, '/graphql', $headers, [
            'query' => $accountDocument,
            'operationName' => 'updateAccountName',
            'variables' => \json_encode(['name' => 'Changed over GET']),
        ]);
        $this->assertGetMutationRejected($accountMutation);

        $ambiguousOperation = $this->client->call(Client::METHOD_GET, '/graphql', $headers, [
            'query' => $accountDocument,
            'variables' => \json_encode(['name' => 'Changed over GET']),
        ]);
        $this->assertEquals(200, $ambiguousOperation['headers']['status-code']);
        $this->assertArrayHasKey('errors', $ambiguousOperation['body']);

        $accountAfter = $this->client->call(Client::METHOD_GET, '/graphql', $headers, [
            'query' => $accountDocument,
            'operationName' => 'getAccount',
        ]);
        $this->assertEquals(
            $accountBefore['body']['data']['accountGet']['name'],
            $accountAfter['body']['data']['accountGet']['name']
        );

        $sessionMutation = $this->client->call(Client::METHOD_GET, '/graphql', $headers, [
            'query' => $this->getQuery(self::DELETE_ACCOUNT_SESSION),
            'variables' => \json_encode(['sessionId' => 'current']),
        ]);
        $this->assertGetMutationRejected($sessionMutation);

        $session = $this->client->call(Client::METHOD_GET, '/graphql', $headers, [
            'query' => $this->getQuery(self::GET_ACCOUNT_SESSION),
            'variables' => \json_encode(['sessionId' => 'current']),
        ]);
        $this->assertEquals(200, $session['headers']['status-code']);
        $this->assertEquals(
            $this->getUser()['sessionId'],
            $session['body']['data']['accountGetSession']['_id']
        );

        $jwtMutation = $this->client->call(Client::METHOD_GET, '/graphql', $headers, [
            'query' => $this->getQuery(self::CREATE_ACCOUNT_JWT),
        ]);
        $this->assertGetMutationRejected($jwtMutation);

        $syntaxError = $this->client->call(Client::METHOD_GET, '/graphql', $headers, [
            'query' => 'mutation {',
        ]);
        $this->assertEquals(200, $syntaxError['headers']['status-code']);
        $this->assertArrayHasKey('errors', $syntaxError['body']);
    }

    public function testGetAccount(): array
    {
        $projectId = $this->getProject()['$id'];
        $query = $this->getQuery(self::GET_ACCOUNT);
        $graphQLPayload = [
            'query' => $query,
        ];

        $account = $this->client->call(Client::METHOD_POST, '/graphql', \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), $graphQLPayload);

        $this->assertArrayNotHasKey('errors', $account['body']);
        $this->assertIsArray($account['body']['data']);

        $account = $account['body']['data']['accountGet'];
        $this->assertEquals('User Name', $account['name']);
        $this->assertEquals($this->getUser()['email'], $account['email']);

        return $account;
    }

    public function testGetAccountPreferences(): array
    {
        $projectId = $this->getProject()['$id'];
        $query = $this->getQuery(self::GET_ACCOUNT_PREFS);
        $graphQLPayload = [
            'query' => $query,
        ];

        $prefs = $this->client->call(Client::METHOD_POST, '/graphql', \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), $graphQLPayload);

        $this->assertArrayNotHasKey('errors', $prefs['body']);
        $this->assertIsArray($prefs['body']['data']);
        $this->assertEquals('{}', $prefs['body']['data']['accountGetPrefs']['data']);

        return $prefs;
    }

    public function testGetAccountSessions(): array
    {
        $projectId = $this->getProject()['$id'];
        $query = $this->getQuery(self::GET_ACCOUNT_SESSIONS);
        $graphQLPayload = [
            'query' => $query,
        ];

        $sessions = $this->client->call(Client::METHOD_POST, '/graphql', \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), $graphQLPayload);

        $this->assertArrayNotHasKey('errors', $sessions['body']);
        $this->assertIsArray($sessions['body']['data']);
        $this->assertIsArray($sessions['body']['data']['accountListSessions']);

        return $sessions;
    }

    public function testGetAccountSession(): array
    {
        $projectId = $this->getProject()['$id'];
        $query = $this->getQuery(self::GET_ACCOUNT_SESSION);
        $graphQLPayload = [
            'query' => $query,
            'variables' => [
                'sessionId' => 'current',
            ]
        ];

        $session = $this->client->call(Client::METHOD_POST, '/graphql', \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), $graphQLPayload);

        $this->assertArrayNotHasKey('errors', $session['body']);
        $this->assertIsArray($session['body']['data']);
        $this->assertIsArray($session['body']['data']['accountGetSession']);
        $this->assertEquals($this->getUser()['sessionId'], $session['body']['data']['accountGetSession']['_id']);

        return $session;
    }

    public function testUpdateAccountName(): array
    {
        $projectId = $this->getProject()['$id'];
        $query = $this->getQuery(self::UPDATE_ACCOUNT_NAME);
        $graphQLPayload = [
            'query' => $query,
            'variables' => [
                'name' => 'Tester Updated'
            ]
        ];

        $account = $this->client->call(Client::METHOD_POST, '/graphql', \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), $graphQLPayload);

        $this->assertArrayNotHasKey('errors', $account['body']);
        $this->assertIsArray($account['body']['data']);
        $this->assertIsArray($account['body']['data']['accountUpdateName']);
        $this->assertEquals('Tester Updated', $account['body']['data']['accountUpdateName']['name']);

        return $account;
    }

    public function testUpdateAccountEmail(): array
    {
        $projectId = $this->getProject()['$id'];
        $query = $this->getQuery(self::UPDATE_ACCOUNT_EMAIL);
        $graphQLPayload = [
            'query' => $query,
            'variables' => [
                'email' => 'newemail@appwrite.io',
                'password' => 'password',
            ]
        ];

        $account = $this->client->call(Client::METHOD_POST, '/graphql', \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), $graphQLPayload);

        $this->assertArrayNotHasKey('errors', $account['body']);
        $this->assertIsArray($account['body']['data']);
        $this->assertIsArray($account['body']['data']['accountUpdateEmail']);
        $this->assertEquals('newemail@appwrite.io', $account['body']['data']['accountUpdateEmail']['email']);

        return $account;
    }

    public function testUpdateAccountPassword(): array
    {
        $projectId = $this->getProject()['$id'];
        $query = $this->getQuery(self::UPDATE_ACCOUNT_PASSWORD);
        $graphQLPayload = [
            'query' => $query,
            'variables' => [
                'oldPassword' => 'password',
                'password' => 'password',
            ]
        ];

        $account = $this->client->call(Client::METHOD_POST, '/graphql', \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), $graphQLPayload);

        $this->assertArrayNotHasKey('errors', $account['body']);
        $this->assertIsArray($account['body']['data']);
        $this->assertIsArray($account['body']['data']['accountUpdatePassword']);

        return $account;
    }

    public function testUpdateAccountPhone(): array
    {
        $projectId = $this->getProject()['$id'];
        $query = $this->getQuery(self::UPDATE_ACCOUNT_PHONE);
        $graphQLPayload = [
            'query' => $query,
            'variables' => [
                'phone' => '+123456789',
                'password' => 'password',
            ]
        ];

        $account = $this->client->call(Client::METHOD_POST, '/graphql', \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), $graphQLPayload);

        $this->assertArrayNotHasKey('errors', $account['body']);
        $this->assertIsArray($account['body']['data']);
        $this->assertIsArray($account['body']['data']['accountUpdatePhone']);
        $this->assertEquals('+123456789', $account['body']['data']['accountUpdatePhone']['phone']);

        return $account;
    }

    public function testUpdateAccountStatus(): array
    {
        $projectId = $this->getProject()['$id'];
        $query = $this->getQuery(self::UPDATE_ACCOUNT_STATUS);
        $graphQLPayload = [
            'query' => $query,
        ];

        $account = $this->client->call(Client::METHOD_POST, '/graphql', \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), $graphQLPayload);

        $this->assertArrayNotHasKey('errors', $account['body']);
        $this->assertIsArray($account['body']['data']);
        $this->assertIsArray($account['body']['data']['accountUpdateStatus']);
        $this->assertEquals(false, $account['body']['data']['accountUpdateStatus']['status']);

        unset(self::$user[$this->getProject()['$id']]);
        $this->getUser();

        return $account;
    }

    public function testUpdateAccountPrefs(): array
    {
        $projectId = $this->getProject()['$id'];
        $query = $this->getQuery(self::UPDATE_ACCOUNT_PREFS);
        $graphQLPayload = [
            'query' => $query,
            'variables' => [
                'prefs' => [
                    'key' => 'value'
                ]
            ]
        ];

        $account = $this->client->call(Client::METHOD_POST, '/graphql', \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), $graphQLPayload);

        $this->assertArrayNotHasKey('errors', $account['body']);
        $this->assertIsArray($account['body']['data']);
        $this->assertIsArray($account['body']['data']['accountUpdatePrefs']);
        $this->assertEquals(['data' => \json_encode(['key' => 'value'])], $account['body']['data']['accountUpdatePrefs']['prefs']);

        return $account;
    }

    public function testUpdateAccountPrefsWithLiterals(): void
    {
        $headers = \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders());
        $original = $this->client->call(Client::METHOD_GET, '/account/prefs', $headers);
        $this->assertEquals(200, $original['headers']['status-code']);
        $payload = [
            'query' => <<<'GRAPHQL'
                mutation ($name: String!) {
                    accountUpdatePrefs(prefs: {
                        name: $name,
                        count: 9007199254740993,
                        values: [0, false, null, "text", {name: $name}]
                    }) {
                        prefs { data }
                    }
                }
                GRAPHQL,
            'variables' => ['name' => 'Literal preferences'],
        ];
        $expected = [
            'name' => 'Literal preferences',
            'count' => 9007199254740993,
            'values' => [0, false, null, 'text', ['name' => 'Literal preferences']],
        ];

        try {
            /**
             * Test for SUCCESS
             */
            $response = $this->client->call(Client::METHOD_POST, '/graphql', $headers, $payload);
            $this->assertEquals(200, $response['headers']['status-code']);
            $this->assertArrayNotHasKey('errors', $response['body']);
            $this->assertSame($expected, \json_decode($response['body']['data']['accountUpdatePrefs']['prefs']['data'], true));

            $response = $this->client->call(Client::METHOD_GET, '/account/prefs', $headers);
            $this->assertEquals(200, $response['headers']['status-code']);
            $this->assertSame($expected, $response['body']);

            /**
             * Test for FAILURE
             */
            $payload['variables'] = [];
            $response = $this->client->call(Client::METHOD_POST, '/graphql', $headers, $payload);
            $this->assertEquals(200, $response['headers']['status-code']);
            $this->assertArrayHasKey('errors', $response['body']);
            $this->assertStringContainsString('$name', (string) $response['body']['errors'][0]['message']);
            $response = $this->client->call(Client::METHOD_GET, '/account/prefs', $headers);
            $this->assertSame($expected, $response['body']);
        } finally {
            $this->client->call(Client::METHOD_PATCH, '/account/prefs', $headers, ['prefs' => $original['body']]);
        }
    }

    public function testDeleteAccountSessions(): array
    {
        $projectId = $this->getProject()['$id'];
        $query = $this->getQuery(self::DELETE_ACCOUNT_SESSIONS);
        $graphQLPayload = [
            'query' => $query
        ];

        $account = $this->client->call(Client::METHOD_POST, '/graphql', \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), $graphQLPayload);

        $this->assertIsNotArray($account['body']);
        $this->assertEquals(204, $account['headers']['status-code']);

        unset(self::$user[$this->getProject()['$id']]);
        $this->getUser();

        return $account;
    }

    public function testDeleteAccountSession(): array
    {
        $projectId = $this->getProject()['$id'];
        $query = $this->getQuery(self::DELETE_ACCOUNT_SESSION);
        $graphQLPayload = [
            'query' => $query,
            'variables' => [
                'sessionId' => 'current',
            ]
        ];

        $account = $this->client->call(Client::METHOD_POST, '/graphql', \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), $graphQLPayload);

        $this->assertIsNotArray($account['body']);
        $this->assertEquals(204, $account['headers']['status-code']);

        unset(self::$user[$this->getProject()['$id']]);
        $this->getUser();

        return $account;
    }

    private function assertGetMutationRejected(array $response): void
    {
        $this->assertEquals(405, $response['headers']['status-code']);
        $this->assertEquals('POST', $response['headers']['allow']);
        $this->assertEquals('graphql_method_unsupported', $response['body']['type']);
        $this->assertEquals('GET requests only support GraphQL query operations.', $response['body']['message']);
    }
}
