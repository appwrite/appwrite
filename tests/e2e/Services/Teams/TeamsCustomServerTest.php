<?php

declare(strict_types=1);

namespace Tests\E2E\Services\Teams;

use Tests\E2E\Client;
use Tests\E2E\Scopes\ProjectCustom;
use Tests\E2E\Scopes\Scope;
use Tests\E2E\Scopes\SideServer;
use Utopia\Database\Id;
use Utopia\Database\Query;
use Utopia\Database\Validator\Datetime as DatetimeValidator;

final class TeamsCustomServerTest extends Scope
{
    // Membership tests that need a user session; the server variants are below.
    use TeamsBase {
        testCreateTeamMembershipLocale as private;
        testNonOwnerMemberCannotInviteAndLeavesNoAccountBehind as private;
        testListTeamMemberships as private;
        testUpdateTeamMembership as private;
        testUpdateMembershipWithSession as private;
        testUpdateTeamMembershipRoles as private;
        testDeleteTeamMembership as private;
    }
    use ProjectCustom;
    use SideServer;

    public function testCreateMembershipWithNullOptionals(): void
    {
        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders());
        $teamId = Id::unique();
        $team = $this->client->call(Client::METHOD_POST, '/teams', $headers, [
            'teamId' => $teamId,
            'name' => 'Nullable membership fields',
        ]);
        $this->assertEquals(201, $team['headers']['status-code']);

        try {
            // Test for SUCCESS: explicit nulls behave like omitted optional fields.
            $email = Id::unique() . '@localhost.test';
            $membership = $this->client->call(Client::METHOD_POST, '/teams/' . $teamId . '/memberships', $headers, [
                'email' => $email,
                'phone' => null,
                'url' => null,
                'name' => null,
                'roles' => ['editor'],
            ]);
            $this->assertEquals(201, $membership['headers']['status-code']);
            $userId = $membership['body']['userId'];

            $this->assertEquals($email, $membership['body']['userEmail']);
            $this->assertEquals($email, $membership['body']['userName']);
            $this->assertTrue($membership['body']['confirm']);

            $membershipId = $membership['body']['$id'];
            $stored = $this->client->call(Client::METHOD_GET, '/teams/' . $teamId . '/memberships/' . $membershipId, $headers);
            $this->assertEquals(200, $stored['headers']['status-code']);
            $this->assertEquals($userId, $stored['body']['userId']);
            $this->assertEquals(['editor'], $stored['body']['roles']);

            $deleted = $this->client->call(Client::METHOD_DELETE, '/teams/' . $teamId . '/memberships/' . $membershipId, $headers);
            $this->assertEquals(204, $deleted['headers']['status-code']);

            $membership = $this->client->call(Client::METHOD_POST, '/teams/' . $teamId . '/memberships', $headers, [
                'userId' => $userId,
                'email' => null,
                'phone' => null,
                'url' => null,
                'name' => null,
                'roles' => ['reader'],
            ]);
            $this->assertEquals(201, $membership['headers']['status-code']);
            $this->assertEquals($userId, $membership['body']['userId']);
            $this->assertEquals($email, $membership['body']['userEmail']);

            // Test for FAILURE: nulls do not bypass the required identity check.
            $invalid = $this->client->call(Client::METHOD_POST, '/teams/' . $teamId . '/memberships', $headers, [
                'userId' => null,
                'email' => null,
                'phone' => null,
                'roles' => [],
            ]);
            $this->assertEquals(400, $invalid['headers']['status-code']);
            $this->assertEquals('general_argument_invalid', $invalid['body']['type']);

            $invalid = $this->client->call(Client::METHOD_POST, '/teams/' . $teamId . '/memberships', $headers, [
                'email' => $email,
                'phone' => 'not-a-phone-number',
                'roles' => [],
            ]);
            $this->assertEquals(400, $invalid['headers']['status-code']);
            $this->assertEquals('general_argument_invalid', $invalid['body']['type']);

            $memberships = $this->client->call(Client::METHOD_GET, '/teams/' . $teamId . '/memberships', $headers);
            $this->assertEquals(200, $memberships['headers']['status-code']);
            $this->assertEquals(1, $memberships['body']['total']);
            $this->assertEquals($userId, $memberships['body']['memberships'][0]['userId']);
            $this->assertEquals(['reader'], $memberships['body']['memberships'][0]['roles']);
        } finally {
            $this->client->call(Client::METHOD_DELETE, '/teams/' . $teamId, $headers);
            if (isset($userId)) {
                $this->client->call(Client::METHOD_DELETE, '/users/' . $userId, $headers);
            }
        }
    }

    public function testMembershipDeletedWhenTeamDeleted(): array
    {
        /* 1. Create Team */
        $response = $this->client->call(Client::METHOD_POST, '/teams', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'teamId' => Id::unique(),
            'name' => 'Demo'
        ]);

        $teamUid = $response['body']['$id'];

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertEquals('Demo', $response['body']['name']);
        $this->assertGreaterThan(-1, $response['body']['total']);
        $this->assertIsInt($response['body']['total']);
        $this->assertArrayHasKey('prefs', $response['body']);
        $dateValidator = new DatetimeValidator();
        $this->assertEquals(true, $dateValidator->isValid($response['body']['$createdAt']));

        /* 2. Create user. */
        $email = Id::unique() . 'friend@localhost.test';
        $name = 'Friend User';
        $password = 'password';
        $userId = Id::unique();

        // Create a user account before we create a invite so we can check if the user has permissions when it shouldn't
        $user = $this->client->call(Client::METHOD_POST, '/account', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'userId' => $userId,
            'email' => $email,
            'password' => $password,
            'name' => $name,
        ], false);

        $this->assertEquals(201, $user['headers']['status-code']);

        /* 3. Add membership to user. */
        $response = $this->client->call(Client::METHOD_POST, '/teams/' . $teamUid . '/memberships', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'userId' => $userId,
            'roles' => ['admin', 'editor'],
            'url' => 'http://localhost:5000/join-us#title'
        ]);
        $this->assertEquals(201, $response['headers']['status-code']);

        /* 4. Ensure user is a member. */
        $response = $this->client->call(Client::METHOD_GET, '/users/' . $userId . '/memberships', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], $this->getHeaders()));

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals($teamUid, $response['body']['memberships'][0]['teamId']);

        /* 5. Delete Team */
        $response = $this->client->call(Client::METHOD_DELETE, '/teams/' . $teamUid, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals(204, $response['headers']['status-code']);
        $this->assertEmpty($response['body']);

        /* 6. Ensure Team got deleted */
        $response = $this->client->call(Client::METHOD_GET, '/teams/' . $teamUid, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals(404, $response['headers']['status-code']);

        /* 7. Ensure memberships got removed from the user. */
        $response = $this->client->call(Client::METHOD_GET, '/users/' . $userId . '/memberships', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], $this->getHeaders()));

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEmpty($response['body']['memberships']);

        return [];
    }

    /**
     * Helper method to create a server-side team membership (auto-confirmed).
     * Returns membership data for tests.
     *
     * @param string $teamUid Team ID
     * @param string $teamName Team name
     * @return array{teamUid: string, userUid: string, membershipUid: string}
     */
    protected function createServerMembershipHelper(string $teamUid, string $teamName): array
    {
        $email = Id::unique() . 'friend@localhost.test';

        $response = $this->client->call(Client::METHOD_POST, '/teams/' . $teamUid . '/memberships', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'email' => $email,
            'name' => 'Friend User',
            'roles' => ['admin', 'editor'],
            'url' => 'http://localhost:5000/join-us#title'
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);

        return [
            'teamUid' => $teamUid,
            'userUid' => $response['body']['userId'],
            'membershipUid' => $response['body']['$id'],
        ];
    }

    public function testGetTeamMemberships(): void
    {
        $teamData = $this->createTeamHelper();
        $id = $teamData['teamUid'];

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_GET, '/teams/' . $id . '/memberships', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals(0, $response['body']['total']);

        /**
         * Test for FAILURE
         */
    }

    public function testGetTeamMembership(): void
    {
        $teamData = $this->createTeamHelper();
        $membershipData = $this->createServerMembershipHelper($teamData['teamUid'], $teamData['teamName']);
        $teamUid = $membershipData['teamUid'];
        $membershipUid = $membershipData['membershipUid'];

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_GET, '/teams/' . $teamUid . '/memberships/' . $membershipUid, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertNotEmpty($response['body']['userId']);
        $this->assertFalse($response['body']['mfa']);
        $this->assertNotEmpty($response['body']['userName']);
        $this->assertNotEmpty($response['body']['userEmail']);
        $this->assertNotEmpty($response['body']['teamId']);
        $this->assertNotEmpty($response['body']['teamName']);
        $this->assertCount(2, $response['body']['roles']);
        $this->assertEquals(true, (new DatetimeValidator())->isValid($response['body']['joined'])); // is null in DB
        $this->assertEquals(true, $response['body']['confirm']);

        $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $this->getProject()['$id'] . '/auth/memberships-privacy', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
        ]), [
            'userName' => false,
            'userEmail' => false,
            'mfa' => false,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);

        /**
         * Test that sensitive fields are not hidden, as we are on console
         */
        $response = $this->client->call(Client::METHOD_GET, '/teams/' . $teamUid . '/memberships', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertIsInt($response['body']['total']);
        $this->assertNotEmpty($response['body']['memberships'][0]['$id']);

        // Assert that sensitive fields are present
        $this->assertNotEmpty($response['body']['memberships'][0]['userName']);
        $this->assertNotEmpty($response['body']['memberships'][0]['userEmail']);
        $this->assertArrayHasKey('mfa', $response['body']['memberships'][0]);

        /**
         * Update project settings to show sensitive fields
         */
        $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $this->getProject()['$id'] . '/auth/memberships-privacy', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
        ]), [
            'userName' => true,
            'userEmail' => true,
            'mfa' => true,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);

        /**
         * Test that sensitive fields are shown
         */
        $response = $this->client->call(Client::METHOD_GET, '/teams/' . $teamUid . '/memberships', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertIsInt($response['body']['total']);
        $this->assertNotEmpty($response['body']['memberships'][0]['$id']);

        // Assert that sensitive fields are present
        $this->assertNotEmpty($response['body']['memberships'][0]['userName']);
        $this->assertNotEmpty($response['body']['memberships'][0]['userEmail']);
        $this->assertArrayHasKey('mfa', $response['body']['memberships'][0]);

        /**
         * Test for FAILURE
         */

        $response = $this->client->call(Client::METHOD_GET, '/teams/' . $teamUid . '/memberships/' . $membershipUid . 'dasdasd', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals(404, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_GET, '/teams/' . $teamUid . '/memberships/' . $membershipUid, [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]);

        $this->assertEquals(401, $response['headers']['status-code']);
    }

    public function testCreateTeamMembership(): void
    {
        $teamData = $this->createTeamHelper();
        $teamUid = $teamData['teamUid'];
        $email = Id::unique() . 'friend@localhost.test';

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_POST, '/teams/' . $teamUid . '/memberships', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'email' => $email,
            'name' => 'Friend User',
            'roles' => ['admin', 'editor'],
            'url' => 'http://localhost:5000/join-us#title'
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertNotEmpty($response['body']['userId']);
        $this->assertEquals('Friend User', $response['body']['userName']);
        $this->assertEquals($email, $response['body']['userEmail']);
        $this->assertNotEmpty($response['body']['teamId']);
        $this->assertCount(2, $response['body']['roles']);
        $this->assertEquals(true, (new DatetimeValidator())->isValid($response['body']['joined']));
        $this->assertEquals(true, $response['body']['confirm']);

        /**
         * Test for FAILURE
         */

        $response = $this->client->call(Client::METHOD_POST, '/teams/' . $teamUid . '/memberships', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'email' => $email,
            'name' => 'Friend User',
            'roles' => ['admin', 'editor'],
            'url' => 'http://localhost:5000/join-us#title'
        ]);

        $this->assertEquals(409, $response['headers']['status-code']); // membership already created

        $response = $this->client->call(Client::METHOD_POST, '/teams/' . $teamUid . '/memberships', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'email' => 'dasdkaskdjaskdjasjkd',
            'name' => 'Friend User',
            'roles' => ['admin', 'editor'],
            'url' => 'http://localhost:5000/join-us#title'
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_POST, '/teams/' . $teamUid . '/memberships', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'email' => $email,
            'name' => 'Friend User',
            'roles' => 'bad string',
            'url' => 'http://localhost:5000/join-us#title'
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_POST, '/teams/' . $teamUid . '/memberships', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'email' => $email,
            'name' => 'Friend User',
            'roles' => ['admin', 'editor'],
            'url' => 'http://example.com/join-us#title' // bad url
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);
    }

    public function testCreateTeamMembershipTargets(): void
    {
        $teamUid = $this->createTeamHelper()['teamUid'];
        $email = Id::unique() . 'target@localhost.test';

        /**
         * Test for SUCCESS
         */
        $membership = $this->client->call(Client::METHOD_POST, '/teams/' . $teamUid . '/memberships', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'email' => $email,
            'roles' => ['admin'],
            'url' => 'http://localhost:5000/join-us',
        ]);

        $this->assertEquals(201, $membership['headers']['status-code']);

        $targets = $this->client->call(Client::METHOD_GET, '/users/' . $membership['body']['userId'] . '/targets', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals(200, $targets['headers']['status-code']);
        $this->assertEquals($email, $targets['body']['targets'][0]['identifier']);
    }

    public function testCreateTeamMembershipCustomId(): void
    {
        $teamData = $this->createTeamHelper();
        $teamUid = $teamData['teamUid'];
        $customId = 'member-' . uniqid();

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_POST, '/teams/' . $teamUid . '/memberships', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'membershipId' => Id::custom($customId),
            'email' => Id::unique() . 'friend@localhost.test',
            'roles' => ['developer'],
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertEquals($customId, $response['body']['$id']);

        /**
         * Test for FAILURE
         * A duplicate custom membership ID must not leave the invitee behind
         */
        $email = Id::unique() . 'friend@localhost.test';
        $response = $this->client->call(Client::METHOD_POST, '/teams/' . $teamUid . '/memberships', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'membershipId' => Id::custom($customId),
            'email' => $email,
            'roles' => ['developer'],
        ]);

        $this->assertEquals(409, $response['headers']['status-code']);
        $this->assertEquals('membership_already_exists', $response['body']['type']);

        $users = $this->client->call(Client::METHOD_GET, '/users', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [Query::equal('email', [$email])->toString()],
        ]);

        $this->assertEquals(200, $users['headers']['status-code']);
        $this->assertEquals(0, $users['body']['total']);
    }

    public function testUpdateMembershipRoles(): void
    {
        $teamData = $this->createTeamHelper();
        $membershipData = $this->createServerMembershipHelper($teamData['teamUid'], $teamData['teamName']);
        $teamUid = $membershipData['teamUid'];
        $membershipUid = $membershipData['membershipUid'];

        /**
         * Test for SUCCESS
         */
        $roles = ['admin', 'editor', 'uncle'];
        $response = $this->client->call(Client::METHOD_PATCH, '/teams/' . $teamUid . '/memberships/' . $membershipUid, array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'roles' => $roles
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertNotEmpty($response['body']['userId']);
        $this->assertNotEmpty($response['body']['teamId']);
        $this->assertCount(count($roles), $response['body']['roles']);
        $this->assertEquals($roles[0], $response['body']['roles'][0]);
        $this->assertEquals($roles[1], $response['body']['roles'][1]);
        $this->assertEquals($roles[2], $response['body']['roles'][2]);


        /**
         * Test for FAILURE
         */
        $apiKey = $this->getNewKey(['teams.read']);
        $roles = ['admin', 'editor', 'uncle'];
        $response = $this->client->call(Client::METHOD_PATCH, '/teams/' . $teamUid . '/memberships/' . $membershipUid, [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $apiKey
        ], [
            'roles' => $roles
        ]);

        $this->assertEquals(401, $response['headers']['status-code']);
    }

    public function testDeleteUserUpdatesTeamMembershipCount(): void
    {
        $teamData = $this->createTeamHelper();
        $membershipData = $this->createServerMembershipHelper($teamData['teamUid'], $teamData['teamName']);
        $teamUid = $membershipData['teamUid'];
        $userUid = $membershipData['userUid'];

        /** Get Team Count */
        $response = $this->client->call(Client::METHOD_GET, '/teams/' . $teamUid, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertEquals('Arsenal', $response['body']['name']);
        $this->assertEquals(1, $response['body']['total']);
        $this->assertIsInt($response['body']['total']);
        $this->assertEquals(true, (new DatetimeValidator())->isValid($response['body']['$createdAt']));

        /** Delete User */
        $user = $this->client->call(Client::METHOD_DELETE, '/users/' . $userUid, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals(204, $user['headers']['status-code']);

        /** Wait for deletes worker to delete membership and update team membership count */
        $this->assertEventually(function () use ($teamUid) {
            $response = $this->client->call(Client::METHOD_GET, '/teams/' . $teamUid, array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getHeaders()));

            $this->assertEquals(200, $response['headers']['status-code']);
            $this->assertNotEmpty($response['body']['$id']);
            $this->assertEquals('Arsenal', $response['body']['name']);
            $this->assertEquals(0, $response['body']['total']);
            $this->assertIsInt($response['body']['total']);
            $this->assertEquals(true, (new DatetimeValidator())->isValid($response['body']['$createdAt']));
        }, 30_000, 500);
    }
}
