<?php

declare(strict_types=1);

namespace Tests\Unit\Messaging;

use Appwrite\Event\Event;
use Appwrite\Messaging\Adapter\Realtime;
use Appwrite\Utopia\Database\RuntimeQuery;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use Utopia\Database\Document;
use Utopia\Database\Exception\Query as QueryException;
use Utopia\Database\Id;
use Utopia\Database\Permission;
use Utopia\Database\Query;
use Utopia\Database\Role;

final class MessagingTest extends TestCase
{
    public function setUp(): void
    {
    }

    public function tearDown(): void
    {
    }

    public function testUser(): void
    {
        $realtime = new Realtime();

        $realtime->subscribe(
            '1',
            1,
            Id::unique(),
            [
                Role::user(Id::custom('123'))->toString(),
                Role::users()->toString(),
                Role::team(Id::custom('abc'))->toString(),
                Role::team(Id::custom('abc'), 'administrator')->toString(),
                Role::team(Id::custom('abc'), 'moderator')->toString(),
                Role::team(Id::custom('def'))->toString(),
                Role::team(Id::custom('def'), 'guest')->toString(),
            ],
            // Pass plain channel names, Realtime::subscribe will normalize them
            ['files', 'documents', 'documents.789', 'account.123']
        );

        $event = [
            'project' => '1',
            'roles' => [Role::any()->toString()],
            'data' => [
                'channels' => [
                    0 => 'account.123',
                ]
            ]
        ];

        $receivers = array_keys($realtime->getSubscribers($event));

        $this->assertCount(1, $receivers);
        $this->assertSame(1, $receivers[0]);

        $event['roles'] = [Role::users()->toString()];

        $receivers = array_keys($realtime->getSubscribers($event));

        $this->assertCount(1, $receivers);
        $this->assertSame(1, $receivers[0]);

        $event['roles'] = [Role::user(Id::custom('123'))->toString()];

        $receivers = array_keys($realtime->getSubscribers($event));

        $this->assertCount(1, $receivers);
        $this->assertSame(1, $receivers[0]);

        $event['roles'] = [Role::team(Id::custom('abc'))->toString()];

        $receivers = array_keys($realtime->getSubscribers($event));

        $this->assertCount(1, $receivers);
        $this->assertSame(1, $receivers[0]);

        $event['roles'] = [Role::team(Id::custom('abc'), 'administrator')->toString()];

        $receivers = array_keys($realtime->getSubscribers($event));

        $this->assertCount(1, $receivers);
        $this->assertSame(1, $receivers[0]);

        $event['roles'] = [Role::team(Id::custom('abc'), 'moderator')->toString()];

        $receivers = array_keys($realtime->getSubscribers($event));

        $this->assertCount(1, $receivers);
        $this->assertSame(1, $receivers[0]);

        $event['roles'] = [Role::team(Id::custom('def'))->toString()];

        $receivers = array_keys($realtime->getSubscribers($event));

        $this->assertCount(1, $receivers);
        $this->assertSame(1, $receivers[0]);

        $event['roles'] = [Role::team(Id::custom('def'), 'guest')->toString()];

        $receivers = array_keys($realtime->getSubscribers($event));

        $this->assertCount(1, $receivers);
        $this->assertSame(1, $receivers[0]);

        $event['roles'] = [Role::user(Id::custom('456'))->toString()];

        $receivers = array_keys($realtime->getSubscribers($event));

        $this->assertEmpty($receivers);

        $event['roles'] = [Role::team(Id::custom('def'), 'member')->toString()];

        $receivers = array_keys($realtime->getSubscribers($event));

        $this->assertEmpty($receivers);

        $event['roles'] = [Role::any()->toString()];
        $event['data']['channels'] = ['documents.123'];

        $receivers = array_keys($realtime->getSubscribers($event));

        $this->assertEmpty($receivers);

        $event['data']['channels'] = ['documents.789'];

        $receivers = array_keys($realtime->getSubscribers($event));

        $this->assertCount(1, $receivers);
        $this->assertSame(1, $receivers[0]);

        $event['project'] = '2';

        $receivers = array_keys($realtime->getSubscribers($event));

        $this->assertEmpty($receivers);

        $realtime->unsubscribe(2);

        $this->assertCount(1, $realtime->connections);
        $this->assertCount(7, $realtime->subscriptions['1']);

        $realtime->unsubscribe(1);

        $this->assertEmpty($realtime->connections);
        $this->assertEmpty($realtime->subscriptions);
    }

    public function testSubscribeUnionsChannelsAndRoles(): void
    {
        $realtime = new Realtime();

        $realtime->subscribe(
            '1',
            1,
            'sub-a',
            [Role::user(Id::custom('123'))->toString()],
            ['documents'],
        );

        $realtime->subscribe(
            '1',
            1,
            'sub-b',
            [Role::users()->toString()],
            ['files'],
        );

        $connection = $realtime->connections[1];

        $this->assertContains('documents', $connection['channels']);
        $this->assertContains('files', $connection['channels']);
        $this->assertContains(Role::user(Id::custom('123'))->toString(), $connection['roles']);
        $this->assertContains(Role::users()->toString(), $connection['roles']);
        $this->assertCount(2, $connection['channels']);
        $this->assertCount(2, $connection['roles']);
    }

    public function testSubscribeRetainsPresenceHold(): void
    {
        $realtime = new Realtime();

        $realtime->subscribe(
            '1',
            1,
            'sub-a',
            [Role::user(Id::custom('123'))->toString()],
            ['documents'],
        );

        // A presence write stashes the hold on the connection entry.
        $hold = ['projectId' => '1', 'userId' => '123', 'presenceId' => 'presence-1'];
        $realtime->connections[1]['presence'] = $hold;

        // A later subscribe rebuilds the entry and must not drop the stash, or onClose
        // could never release the worker's count.
        $realtime->subscribe(
            '1',
            1,
            'sub-b',
            [Role::users()->toString()],
            ['files'],
        );

        $this->assertSame($hold, $realtime->connections[1]['presence']);
    }

    public function testUnsubscribeSubscriptionRemovesOnlyOneSubscription(): void
    {
        $realtime = new Realtime();

        $realtime->subscribe(
            '1',
            1,
            'sub-a',
            [Role::user(Id::custom('123'))->toString()],
            ['documents'],
        );

        $realtime->subscribe(
            '1',
            1,
            'sub-b',
            [Role::users()->toString()],
            ['files'],
        );

        $removed = $realtime->unsubscribeSubscription(1, 'sub-a');

        $this->assertTrue($removed);
        $this->assertArrayHasKey(1, $realtime->connections);

        // sub-a is fully cleaned from the tree
        $this->assertArrayNotHasKey(
            Role::user(Id::custom('123'))->toString(),
            $realtime->subscriptions['1']
        );

        // sub-b still delivers
        $event = [
            'project' => '1',
            'roles' => [Role::users()->toString()],
            'data' => [
                'channels' => ['files'],
            ],
        ];
        $receivers = array_keys($realtime->getSubscribers($event));
        $this->assertSame([1], $receivers);

        // Channels recomputed: sub-a's channel is gone
        $this->assertSame(['files'], $realtime->connections[1]['channels']);

        // Roles are connection-level auth context — union of both subscribe calls preserved
        $this->assertContains(Role::user(Id::custom('123'))->toString(), $realtime->connections[1]['roles']);
        $this->assertContains(Role::users()->toString(), $realtime->connections[1]['roles']);
    }

    public function testUnsubscribeSubscriptionIsIdempotent(): void
    {
        $realtime = new Realtime();

        $realtime->subscribe(
            '1',
            1,
            'sub-a',
            [Role::users()->toString()],
            ['documents'],
        );

        $this->assertFalse($realtime->unsubscribeSubscription(1, 'does-not-exist'));
        $this->assertFalse($realtime->unsubscribeSubscription(99, 'sub-a'));

        // Original sub is untouched
        $event = [
            'project' => '1',
            'roles' => [Role::users()->toString()],
            'data' => [
                'channels' => ['documents'],
            ],
        ];
        $this->assertSame([1], array_keys($realtime->getSubscribers($event)));
    }

    public function testUnsubscribeSubscriptionKeepsConnectionWhenLastSubRemoved(): void
    {
        $realtime = new Realtime();

        $realtime->subscribe(
            '1',
            1,
            'sub-a',
            [Role::users()->toString()],
            ['documents'],
        );

        $this->assertTrue($realtime->unsubscribeSubscription(1, 'sub-a'));

        $this->assertArrayHasKey(1, $realtime->connections);
        $this->assertSame([], $realtime->connections[1]['channels']);
        // Roles preserved so a later resubscribe on the same connection still has auth context
        $this->assertSame([Role::users()->toString()], $realtime->connections[1]['roles']);
        $this->assertArrayNotHasKey('1', $realtime->subscriptions);
    }

    public function testResubscribeAfterUnsubscribingLastSubDelivers(): void
    {
        $realtime = new Realtime();

        $realtime->subscribe(
            '1',
            1,
            'sub-a',
            [Role::users()->toString()],
            ['documents'],
        );

        $this->assertTrue($realtime->unsubscribeSubscription(1, 'sub-a'));

        // Simulate the message-based subscribe path reading stored roles
        $storedRoles = $realtime->connections[1]['roles'];
        $this->assertNotEmpty($storedRoles, 'connection roles must survive per-subscription removal');

        $realtime->subscribe('1', 1, 'sub-b', $storedRoles, ['files']);

        $event = [
            'project' => '1',
            'roles' => [Role::users()->toString()],
            'data' => [
                'channels' => ['files'],
            ],
        ];
        $this->assertSame([1], array_keys($realtime->getSubscribers($event)));
    }

    public function testSubscribeAfterOnOpenEmptySentinelPreservesUnion(): void
    {
        $realtime = new Realtime();

        // Mirrors the onOpen empty-channels path: subscribe with '' id, empty channels
        $realtime->subscribe(
            '1',
            1,
            '',
            [Role::users()->toString()],
            [],
            [],
            'user-123',
        );

        // Now a real subscription comes in via the subscribe message type
        $realtime->subscribe(
            '1',
            1,
            'sub-a',
            [Role::user(Id::custom('user-123'))->toString()],
            ['documents'],
        );

        $this->assertSame('user-123', $realtime->connections[1]['userId']);
        $this->assertContains('documents', $realtime->connections[1]['channels']);
        $this->assertContains(Role::users()->toString(), $realtime->connections[1]['roles']);
        $this->assertContains(Role::user(Id::custom('user-123'))->toString(), $realtime->connections[1]['roles']);
    }

    public function testConvertChannelsGuest(): void
    {
        $user = new Document([
            '$id' => ''
        ]);

        $channels = [
            0 => 'files',
            1 => 'documents',
            2 => 'documents.789',
            3 => 'account',
            4 => 'account.456'
        ];

        $channels = Realtime::convertChannels($channels, $user->getId());
        $this->assertCount(4, $channels);
        $this->assertArrayHasKey('files', $channels);
        $this->assertArrayHasKey('documents', $channels);
        $this->assertArrayHasKey('documents.789', $channels);
        $this->assertArrayHasKey('account', $channels);
        $this->assertArrayNotHasKey('account.456', $channels);
    }

    public function testConvertChannelsUser(): void
    {
        $user  = new Document([
            '$id' => Id::custom('123'),
            'memberships' => [
                [
                    'teamId' => Id::custom('abc'),
                    'roles' => [
                        'administrator',
                        'moderator'
                    ]
                ],
                [
                    'teamId' => Id::custom('def'),
                    'roles' => [
                        'guest'
                    ]
                ]
            ]
        ]);
        $channels = [
            0 => 'files',
            1 => 'documents',
            2 => 'documents.789',
            3 => 'account',
            4 => 'account.456'
        ];

        $channels = Realtime::convertChannels($channels, $user->getId());

        $this->assertCount(5, $channels);
        $this->assertArrayHasKey('files', $channels);
        $this->assertArrayHasKey('documents', $channels);
        $this->assertArrayHasKey('documents.789', $channels);
        $this->assertArrayHasKey('account.123', $channels);
        $this->assertArrayHasKey('account', $channels);
        $this->assertArrayNotHasKey('account.456', $channels);
    }

    public function testConvertChannelsRewritesAccountActionSuffixes(): void
    {
        // Authenticated subscriber to `account.{action}` is translated to the
        // user-scoped `account.{userId}.{action}` form so events from other
        // users' accounts don't leak through the literal channel.
        $channels = Realtime::convertChannels(
            ['account.create', 'account.update', 'account.upsert', 'account.delete'],
            '123',
        );

        $this->assertArrayHasKey('account.123.create', $channels);
        $this->assertArrayHasKey('account.123.update', $channels);
        $this->assertArrayHasKey('account.123.upsert', $channels);
        $this->assertArrayHasKey('account.123.delete', $channels);
        $this->assertArrayNotHasKey('account.create', $channels);
        $this->assertArrayNotHasKey('account.update', $channels);
        $this->assertArrayNotHasKey('account.upsert', $channels);
        $this->assertArrayNotHasKey('account.delete', $channels);

        // Other-user channels and unknown action-like suffixes still get stripped.
        $channels = Realtime::convertChannels(
            ['account.other_id', 'account.bogus', 'account.123', 'account.create'],
            '123',
        );
        $this->assertArrayNotHasKey('account.other_id', $channels);
        $this->assertArrayNotHasKey('account.bogus', $channels);
        $this->assertArrayNotHasKey('account.123', $channels);
        $this->assertArrayHasKey('account.123.create', $channels);
    }

    public function testConvertChannelsPreservesAccountActionsForGuest(): void
    {
        // Guests can't scope an action filter to a userId yet, so `account.{action}`
        // is preserved verbatim. fromPayload publishes the unscoped `account.{action}`
        // channel for top-level user events, so the guest's stored form matches and
        // delivers correctly. After the connection authenticates,
        // rebindAccountChannels rewrites the literal to `account.{userId}.{action}`
        // so the action filter survives the auth transition.
        $channels = Realtime::convertChannels(
            ['account.create', 'account.update', 'account.upsert', 'account.delete', 'account'],
            '',
        );

        $this->assertArrayHasKey('account.create', $channels);
        $this->assertArrayHasKey('account.update', $channels);
        $this->assertArrayHasKey('account.upsert', $channels);
        $this->assertArrayHasKey('account.delete', $channels);
        $this->assertArrayHasKey('account', $channels);
    }

    public function testRebindAccountChannelsRemapsAfterReauth(): void
    {
        // Reauth as a different user must remap the user-scoped channels so the
        // connection no longer receives the previous user's account events.
        $rebound = Realtime::rebindAccountChannels(
            ['account.A', 'account.A.create', 'account.A.update', 'documents', 'documents.A.something'],
            'A',
            'B',
        );

        $this->assertContains('account.B', $rebound);
        $this->assertContains('account.B.create', $rebound);
        $this->assertContains('account.B.update', $rebound);
        $this->assertNotContains('account.A', $rebound);
        $this->assertNotContains('account.A.create', $rebound);
        $this->assertNotContains('account.A.update', $rebound);

        // Non-account channels left alone — the rewrite is precise.
        $this->assertContains('documents', $rebound);
        $this->assertContains('documents.A.something', $rebound);
    }

    public function testRebindAccountChannelsIsNoopForUnchangedUser(): void
    {
        // Same user → nothing to rewrite. Avoids unnecessary churn when the
        // permissionsChanged path fires (roles change, userId is constant).
        $channels = ['account.A', 'account.A.create', 'documents'];
        $this->assertSame($channels, Realtime::rebindAccountChannels($channels, 'A', 'A'));
    }

    public function testRebindAccountChannelsIsNoopForEmptyTarget(): void
    {
        // Defensive: if a caller ever passes an empty $newUserId (e.g. a
        // hypothetical in-band logout), we leave channels untouched rather than
        // producing malformed `account.` strings.
        $channels = ['account.A', 'account.A.create', 'account.create', 'documents'];
        $this->assertSame($channels, Realtime::rebindAccountChannels($channels, 'A', ''));
        $this->assertSame($channels, Realtime::rebindAccountChannels($channels, '', ''));
    }

    public function testRebindAccountChannelsPromotesGuestActionFilters(): void
    {
        // Guest connections store `account.{action}` literally (convertChannels
        // preserves the form when userId is empty). On in-band authentication,
        // rebindAccountChannels promotes those literals to user-scoped form so
        // the action filter survives.
        $rebound = Realtime::rebindAccountChannels(
            ['account', 'account.create', 'account.update', 'documents'],
            '',
            'B',
        );

        $this->assertContains('account.B.create', $rebound);
        $this->assertContains('account.B.update', $rebound);
        $this->assertNotContains('account.create', $rebound);
        $this->assertNotContains('account.update', $rebound);

        // Plain `account` and unrelated channels are left alone.
        $this->assertContains('account', $rebound);
        $this->assertContains('documents', $rebound);
    }

    public function testRebindAccountChannelsOnlyRemapsKnownActions(): void
    {
        // Defensive: only suffixes in SUPPORTED_ACTIONS are rewritten, so a
        // channel like `account.A.bogus` stays intact rather than being
        // silently rebound.
        $rebound = Realtime::rebindAccountChannels(
            ['account.A.bogus', 'account.A.create'],
            'A',
            'B',
        );

        $this->assertContains('account.A.bogus', $rebound);
        $this->assertContains('account.B.create', $rebound);
        $this->assertNotContains('account.B.bogus', $rebound);
        $this->assertNotContains('account.A.create', $rebound);
    }

    public function testReauthThenPermissionsChangeThenReauthPreservesAccountAction(): void
    {
        // Full lifecycle, mirrors the auth + permissionsChanged handler logic in
        // app/realtime.php:
        //   1. user A subscribes to account.create (stored as account.A.create)
        //   2. in-band reauth as B → rebound to account.B.create, userId=B
        //   3. permissions-change for B → userId on connection MUST stay 'B'
        //      so a subsequent reauth as C still has previousUserId='B'.
        //   4. reauth as C → rebound to account.C.create, userId=C
        $realtime = new Realtime();

        // Step 1.
        $aChannels = \array_keys(Realtime::convertChannels(['account.create'], 'A'));
        $this->assertSame(['account.A.create'], $aChannels);
        $realtime->subscribe('1', 1, 'sub-1', [Role::user(Id::custom('A'))->toString()], $aChannels, [], 'A');
        $this->assertSame('A', $realtime->connections[1]['userId']);

        // Step 2: A → B.
        $previousUserId = $realtime->connections[1]['userId'];
        $meta = $realtime->getSubscriptionMetadata(1);
        $realtime->unsubscribe(1);
        foreach ($meta as $subId => $sub) {
            $rebound = Realtime::rebindAccountChannels($sub['channels'], $previousUserId, 'B');
            $realtime->subscribe('1', 1, $subId, [Role::user(Id::custom('B'))->toString()], $rebound, [], 'B');
        }
        $this->assertSame('B', $realtime->connections[1]['userId']);
        $this->assertContains('account.B.create', $realtime->connections[1]['channels']);

        // Step 3: permissions-change for B (userId stays 'B').
        $previousUserId = $realtime->connections[1]['userId'];
        $meta = $realtime->getSubscriptionMetadata(1);
        $realtime->unsubscribe(1);
        foreach ($meta as $subId => $sub) {
            $rebound = Realtime::rebindAccountChannels($sub['channels'], $previousUserId, 'B');
            $realtime->subscribe('1', 1, $subId, [Role::user(Id::custom('B'))->toString()], $rebound, [], 'B');
        }
        $this->assertSame('B', $realtime->connections[1]['userId']);
        $this->assertContains('account.B.create', $realtime->connections[1]['channels']);

        // Step 4: B → C.
        $previousUserId = $realtime->connections[1]['userId'];
        $meta = $realtime->getSubscriptionMetadata(1);
        $realtime->unsubscribe(1);
        foreach ($meta as $subId => $sub) {
            $rebound = Realtime::rebindAccountChannels($sub['channels'], $previousUserId, 'C');
            $realtime->subscribe('1', 1, $subId, [Role::user(Id::custom('C'))->toString()], $rebound, [], 'C');
        }
        $this->assertSame('C', $realtime->connections[1]['userId']);
        $this->assertContains('account.C.create', $realtime->connections[1]['channels']);
        $this->assertNotContains('account.B.create', $realtime->connections[1]['channels']);
        $this->assertNotContains('account.A.create', $realtime->connections[1]['channels']);
    }

    public function testGuestAccountActionFilterSurvivesAuthenticationEndToEnd(): void
    {
        // Full lifecycle:
        //   1. Guest connects, subscribes to `account.create`.
        //   2. fromPayload publishes a top-level `users.B.create` event — guest
        //      receives it via the unscoped `account.create` broadcast channel.
        //   3. Guest authenticates as B. Resubscribe goes through
        //      rebindAccountChannels so the same subscription is now scoped to
        //      `account.B.create` and only matches B's events.
        $realtime = new Realtime();

        // Step 1: guest subscribes. convertChannels preserves the literal form.
        $guestChannels = \array_keys(Realtime::convertChannels(['account.create'], ''));
        $this->assertSame(['account.create'], $guestChannels);
        $realtime->subscribe('1', 1, 'sub-1', [Role::guests()->toString()], $guestChannels, [], '');

        // Step 2: fromPayload publishes account.create alongside the user-scoped form.
        $publish = Realtime::fromPayload(
            event: 'users.B.create',
            payload: new Document(['$id' => Id::custom('B')]),
        );
        $this->assertContains('account.create', $publish['channels']);
        $this->assertContains('account.B.create', $publish['channels']);

        // Guest receives the unscoped channel.
        $event = [
            'project' => '1',
            'roles' => [Role::guests()->toString()],
            'data' => [
                'channels' => $publish['channels'],
                'payload' => ['$id' => 'B'],
            ],
        ];
        $this->assertArrayHasKey(1, $realtime->getSubscribers($event));

        // Step 3: in-band auth promotes the guest to user 'B'.
        $previousUserId = $realtime->connections[1]['userId'] ?? '';
        $meta = $realtime->getSubscriptionMetadata(1);
        $realtime->unsubscribe(1);
        foreach ($meta as $subId => $sub) {
            $rebound = Realtime::rebindAccountChannels($sub['channels'], $previousUserId, 'B');
            $realtime->subscribe('1', 1, $subId, [Role::user(Id::custom('B'))->toString()], $rebound, [], 'B');
        }

        // Literal channel is gone; user-scoped form is in place.
        $this->assertNotContains('account.create', $realtime->connections[1]['channels']);
        $this->assertContains('account.B.create', $realtime->connections[1]['channels']);

        // B-scoped event delivers via the user-scoped channel.
        $bEvent = [
            'project' => '1',
            'roles' => [Role::user(Id::custom('B'))->toString()],
            'data' => [
                'channels' => $publish['channels'],
                'payload' => ['$id' => 'B'],
            ],
        ];
        $this->assertArrayHasKey(1, $realtime->getSubscribers($bEvent));
    }

    public function testFromPayloadUserEventsChangePermissions(): void
    {
        // Everything that shapes a user's roles lives on the user document, so any
        // change to it must re-resolve that user's open connections.
        foreach ([
            'users.A.update.status',
            'users.A.update.labels',
            'users.A.update.email',
            'users.A.update.phone',
            'users.A.update.password',
            'users.A.update.verification',
            'users.A.verification.V.update',
            'users.A.recovery.R.update',
            'users.A.sessions.S.create',
            'users.A.sessions.S.update',
            'users.A.sessions.S.delete',
            'users.A.sessions.delete',
            'users.A.delete',
            // Enabling MFA or verifying a factor can leave other sessions short of factors.
            'users.A.update.mfa',
        ] as $event) {
            $result = Realtime::fromPayload(
                event: $event,
                payload: new Document(['$id' => Id::custom('A')]),
            );

            $this->assertTrue($result['permissionsChanged'], $event);
            $this->assertSame([Role::user(Id::custom('A'))->toString()], $result['roles'], $event);
        }
    }

    public function testFromPayloadUserEventsWithoutAccessChange(): void
    {
        // These neither shape roles nor end a session, so open connections are left alone.
        foreach ([
            'users.A.create',
            'users.A.update.prefs',
            'users.A.update.name',
            'users.A.update.avatar',
            'users.A.update.mfa.recovery-codes',
            'users.A.create.mfa.recovery-codes',
            'users.A.delete.mfa',
            'users.A.recovery.R.create',
            'users.A.verification.V.create',
            'users.A.targets.T.create',
            'users.A.tokens.T.create',
            'users.A.challenges.C.create',
            'users.A.identities.I.delete',
        ] as $event) {
            $result = Realtime::fromPayload(
                event: $event,
                payload: new Document(['$id' => Id::custom('A')]),
            );

            $this->assertFalse($result['permissionsChanged'], $event);
        }
    }

    public function testSubscribeKeepsConnectionAuthorizationState(): void
    {
        $realtime = new Realtime();
        $role = Role::user(Id::custom('A'))->toString();

        $realtime->subscribe('1', 1, 'sub-1', [$role], ['documents'], [], 'A');
        $realtime->connections[1]['authorization'] = 'authorization';
        $realtime->connections[1]['sessionId'] = 'session';
        $realtime->connections[1]['impersonatedUserId'] = 'A';
        $realtime->connections[1]['impersonator'] = ['projectId' => 'console', 'userId' => 'C', 'sessionId' => 'other'];
        $realtime->connections[1]['expire'] = 100;
        $realtime->connections[1]['jwtExpire'] = 50;

        // A later subscribe on the same connection unions its channels and must not
        // drop what the connection handler recorded about how it was opened.
        $realtime->subscribe('1', 1, 'sub-2', [$role], ['files'], [], 'A');

        $this->assertSame('authorization', $realtime->connections[1]['authorization']);
        $this->assertSame('session', $realtime->connections[1]['sessionId']);
        $this->assertSame('A', $realtime->connections[1]['impersonatedUserId']);
        $this->assertSame(['projectId' => 'console', 'userId' => 'C', 'sessionId' => 'other'], $realtime->connections[1]['impersonator']);
        $this->assertSame(100, $realtime->connections[1]['expire']);
        $this->assertSame(50, $realtime->connections[1]['jwtExpire']);
        $this->assertEqualsCanonicalizing(['documents', 'files'], $realtime->connections[1]['channels']);

        // A full unsubscribe forgets the connection entirely.
        $realtime->unsubscribe(1);
        $this->assertArrayNotHasKey(1, $realtime->connections);
    }

    public function testIsExpired(): void
    {
        $realtime = new Realtime();
        $role = Role::user(Id::custom('A'))->toString();

        // 1: session only. 2: session and a JWT that ends sooner. 3: neither (guest).
        $realtime->subscribe('1', 1, 'sub-1', [$role], ['documents'], [], 'A');
        $realtime->connections[1]['expire'] = 100;
        $realtime->subscribe('1', 2, 'sub-2', [$role], ['documents'], [], 'A');
        $realtime->connections[2]['expire'] = 100;
        $realtime->connections[2]['jwtExpire'] = 50;
        $realtime->subscribe('1', 3, 'sub-3', [Role::guests()->toString()], ['documents']);

        $this->assertFalse($realtime->isExpired(1, 49));
        $this->assertFalse($realtime->isExpired(2, 49));

        // The JWT has expired; the session behind it has not.
        $this->assertFalse($realtime->isExpired(1, 50));
        $this->assertTrue($realtime->isExpired(2, 50));

        $this->assertTrue($realtime->isExpired(1, 100));
        $this->assertFalse($realtime->isExpired(3, \PHP_INT_MAX));
        $this->assertFalse($realtime->isExpired(4, \PHP_INT_MAX));
    }

    public function testGetUserConnectionsIncludesConnectionsWithoutSubscriptions(): void
    {
        $realtime = new Realtime();
        $roleA = Role::user(Id::custom('A'))->toString();
        $roleB = Role::user(Id::custom('B'))->toString();

        // A subscribes in project 1; opens a second connection there with no channels
        // (message mode); and has a third connection in project 2.
        $realtime->subscribe('1', 1, 'sub-1', [$roleA], ['documents'], [], 'A');
        $realtime->subscribe('1', 2, '', [$roleA], [], [], 'A');
        $realtime->subscribe('2', 3, 'sub-3', [$roleA], ['documents'], [], 'A');
        // B in project 1, and a guest.
        $realtime->subscribe('1', 4, 'sub-4', [$roleB], ['documents'], [], 'B');
        $realtime->subscribe('1', 5, 'sub-5', [Role::guests()->toString()], ['documents'], [], '');

        $this->assertEqualsCanonicalizing([1, 2], $realtime->getUserConnections('1', 'A'));
        $this->assertSame([3], $realtime->getUserConnections('2', 'A'));
        $this->assertSame([4], $realtime->getUserConnections('1', 'B'));
        $this->assertSame([], $realtime->getUserConnections('1', ''));

        // Dropping the last subscription keeps the connection, and so its user.
        $realtime->unsubscribeSubscription(1, 'sub-1');
        $this->assertEqualsCanonicalizing([1, 2], $realtime->getUserConnections('1', 'A'));

        // Closing forgets it.
        $realtime->unsubscribe(1);
        $this->assertSame([2], $realtime->getUserConnections('1', 'A'));
    }

    public function testConstructSubscriptionsLimitsSubscriptions(): void
    {
        $select = Query::select(['*'])->toString();
        $slots = \array_fill(0, APP_LIMIT_REALTIME_SUBSCRIPTIONS, [$select]);

        $subscriptions = Realtime::constructSubscriptions(['documents'], fn () => $slots);
        $this->assertCount(APP_LIMIT_REALTIME_SUBSCRIPTIONS, $subscriptions);

        // A channel without queries joins slot 0, which already exists.
        $subscriptions = Realtime::constructSubscriptions(['documents', 'files'], fn (string $key) => $key === 'documents' ? \array_slice($slots, 1) : null);
        $this->assertCount(APP_LIMIT_REALTIME_SUBSCRIPTIONS - 1, $subscriptions);
        $this->assertSame(['documents', 'files'], $subscriptions[0]['channels']);

        // ...but cannot add a slot past the limit.
        $offset = \array_combine(\range(1, APP_LIMIT_REALTIME_SUBSCRIPTIONS), $slots);
        try {
            Realtime::constructSubscriptions(['documents', 'files'], fn (string $key) => $key === 'documents' ? $offset : null);
            $this->fail('Expected the subscription limit to be enforced.');
        } catch (QueryException $e) {
            $this->assertSame('Connection must have at most ' . APP_LIMIT_REALTIME_SUBSCRIPTIONS . ' subscriptions.', $e->getMessage());
        }

        $this->expectException(QueryException::class);
        $this->expectExceptionMessage('Connection must have at most ' . APP_LIMIT_REALTIME_SUBSCRIPTIONS . ' subscriptions.');
        Realtime::constructSubscriptions(['documents'], fn () => [...$slots, [$select]]);
    }

    public function testConstructSubscriptionsLimitsTotals(): void
    {
        $select = Query::select(['*'])->toString();
        $channels = ['documents.1', 'documents.2', 'documents.3'];

        // One channel can appear in every slot, so channels are counted per subscription.
        $this->assertCount(3, Realtime::constructSubscriptions($channels, fn () => \array_fill(0, 3, [$select]), maxChannels: 9));

        try {
            Realtime::constructSubscriptions($channels, fn () => \array_fill(0, 4, [$select]), maxChannels: 9);
            $this->fail('Expected the channel total to be enforced.');
        } catch (QueryException $e) {
            $this->assertSame('Connection must have at most 9 channels across its subscriptions.', $e->getMessage());
        }

        // Queries are counted across subscriptions.
        $this->expectException(QueryException::class);
        $this->expectExceptionMessage('Connection must have at most 5 queries across its subscriptions.');
        Realtime::constructSubscriptions(['documents'], fn () => \array_fill(0, 2, \array_fill(0, 3, $select)), maxQueries: 5);
    }

    public function testConstructSubscriptionsUsesConnectionLimits(): void
    {
        $select = Query::select(['*'])->toString();
        $this->assertCount(2, Realtime::constructSubscriptions(['documents'], fn () => [[$select], [$select]], 2, 3, 4));

        foreach ([
            'Connection must have at most 2 subscriptions.' => fn () => Realtime::constructSubscriptions(['documents'], fn () => [[$select], [$select], [$select]], 2, 3, 4),
            'Connection must have at most 3 channels across its subscriptions.' => fn () => Realtime::constructSubscriptions(['a', 'b'], fn () => [[$select], [$select]], 2, 3, 4),
            'Connection must have at most 4 queries across its subscriptions.' => fn () => Realtime::constructSubscriptions(['documents'], fn () => [[$select, $select], [$select, $select, $select]], 2, 3, 4),
        ] as $message => $construct) {
            try {
                $construct();
                $this->fail('Expected: ' . $message);
            } catch (QueryException $e) {
                $this->assertSame($message, $e->getMessage());
            }
        }
    }

    public function testSubscribeKeepsLimits(): void
    {
        $realtime = new Realtime();
        $role = Role::user(Id::custom('A'))->toString();
        $limits = ['subscriptions' => 5, 'channels' => 100, 'queries' => 100];

        $realtime->subscribe('1', 1, '', [$role], [], [], 'A');
        $realtime->connections[1]['limits'] = $limits;
        $realtime->subscribe('1', 1, 'sub', [$role], ['documents'], [], 'A');

        $this->assertSame($limits, $realtime->connections[1]['limits']);
    }

    public function testConvertQueriesLimitsQuerySize(): void
    {
        $values = \array_map(fn (int $i) => 'v' . $i, \range(1, APP_LIMIT_ARRAY_PARAMS_SIZE));
        $this->assertCount(1, Realtime::convertQueries([Query::equal('id', $values)->toString()]));

        // Four or() of 24 equals are 100 queries once the nested ones are counted.
        $or = fn () => Query::or(\array_map(fn (int $i) => Query::equal('f' . $i, ['x']), \range(1, 24)))->toString();
        $nested = [$or(), $or(), $or(), $or()];
        $this->assertSame(APP_LIMIT_ARRAY_PARAMS_SIZE, Realtime::countQueries(Realtime::convertQueries($nested)));

        foreach ([
            'A query must have at most ' . APP_LIMIT_ARRAY_PARAMS_SIZE . ' values.' => [Query::equal('id', [...$values, 'one more'])->toString()],
            'A query must be at most ' . APP_LIMIT_ARRAY_ELEMENT_SIZE . ' characters long.' => [Query::equal('id', [\str_repeat('x', APP_LIMIT_ARRAY_ELEMENT_SIZE)])->toString()],
            'A subscription must have at most ' . APP_LIMIT_ARRAY_PARAMS_SIZE . ' queries, counting the ones nested in and/or.' => [...$nested, Query::equal('a', ['b'])->toString()],
            'A query must be a string.' => [['equal', 'x']],
        ] as $message => $queries) {
            try {
                Realtime::convertQueries($queries);
                $this->fail('Expected: ' . $message);
            } catch (QueryException $e) {
                $this->assertSame($message, $e->getMessage());
            }
        }
    }

    public function testConvertQueriesRejectsSelectOtherThanAll(): void
    {
        $this->expectException(QueryException::class);
        $this->expectExceptionMessage('Only select("*") is allowed in Realtime queries.');
        Realtime::convertQueries([Query::select(['name'])->toString()]);
    }

    public function testCountQueriesIncludesNested(): void
    {
        $this->assertSame(0, Realtime::countQueries([]));
        $this->assertSame(2, Realtime::countQueries([Query::equal('a', ['x']), Query::equal('b', ['y'])]));
        $this->assertSame(4, Realtime::countQueries([
            Query::and([Query::equal('a', ['x']), Query::or([Query::equal('b', ['y'])])]),
        ]));
    }

    public function testSubscribeAgainReplacesQueriesOnEveryChannel(): void
    {
        $realtime = new Realtime();
        $role = Role::user(Id::custom('A'))->toString();

        $realtime->subscribe('1', 1, 'sub', [$role], ['documents'], [Query::equal('status', ['old'])], 'A');
        $realtime->subscribe('1', 1, 'sub', [$role], ['files'], [Query::equal('status', ['new'])], 'A');

        $meta = $realtime->getSubscriptionMetadata(1);
        $this->assertEqualsCanonicalizing(['documents', 'files'], $meta['sub']['channels']);
        $this->assertSame([Query::equal('status', ['new'])->toString()], $meta['sub']['queries']);
        $this->assertSame(1, $meta['sub']['count']);

        // An event on the older channel is now matched by the new queries.
        $event = fn (string $status) => [
            'project' => '1',
            'roles' => [$role],
            'data' => ['channels' => ['documents'], 'payload' => ['status' => $status]],
        ];
        $this->assertEmpty($realtime->getSubscribers($event('old')));
        $this->assertArrayHasKey(1, $realtime->getSubscribers($event('new')));

        // Without channels, it only replaces the queries.
        $realtime->subscribe('1', 1, 'sub', [$role], [], [Query::equal('status', ['newer'])], 'A');
        $this->assertEqualsCanonicalizing(['documents', 'files'], $realtime->getSubscriptionMetadata(1)['sub']['channels']);
        $this->assertArrayHasKey(1, $realtime->getSubscribers($event('newer')));
        $this->assertEmpty($realtime->getSubscribers($event('new')));
    }

    public function testConstructSubscriptionsLimitsQueries(): void
    {
        $select = Query::select(['*'])->toString();

        $subscriptions = Realtime::constructSubscriptions(['documents'], fn () => [\array_fill(0, APP_LIMIT_ARRAY_PARAMS_SIZE, $select)], maxQueries: APP_LIMIT_ARRAY_PARAMS_SIZE);
        $this->assertCount(APP_LIMIT_ARRAY_PARAMS_SIZE, $subscriptions[0]['queries']);

        // Rejected before the queries are parsed, so even unparsable ones never reach the parser.
        $this->expectException(QueryException::class);
        $this->expectExceptionMessage('queries must contain at most ' . APP_LIMIT_ARRAY_PARAMS_SIZE . ' queries.');
        Realtime::constructSubscriptions(['documents'], fn () => [\array_fill(0, APP_LIMIT_ARRAY_PARAMS_SIZE + 1, 'not a query')]);
    }

    public function testAddConnectionLimitsUserConnections(): void
    {
        $realtime = new Realtime();

        $this->assertTrue($realtime->addConnection(1, '1', 'A', 2));
        $this->assertTrue($realtime->addConnection(2, '1', 'A', 2));
        $this->assertFalse($realtime->addConnection(3, '1', 'A', 2));

        // Counted per project user: another project or user has its own allowance.
        $this->assertTrue($realtime->addConnection(3, '2', 'A', 2));
        $this->assertTrue($realtime->addConnection(4, '1', 'B', 2));

        // Guests are not counted.
        $this->assertTrue($realtime->addConnection(5, '1', '', 2));
        $this->assertTrue($realtime->addConnection(6, '1', '', 2));
        $this->assertTrue($realtime->addConnection(7, '1', '', 2));

        // Counting a connection again for the same user does not use up the allowance.
        $this->assertTrue($realtime->addConnection(1, '1', 'A', 2));
        $this->assertFalse($realtime->addConnection(8, '1', 'A', 2));

        // Closing frees a slot, and closing twice frees only one.
        $realtime->removeConnection(1);
        $realtime->removeConnection(1);
        $this->assertTrue($realtime->addConnection(8, '1', 'A', 2));
        $this->assertFalse($realtime->addConnection(9, '1', 'A', 2));
    }

    /**
     * @return \Iterator<string, array{string, string}>
     */
    public static function guestOwners(): \Iterator
    {
        yield 'IPv4' => ['203.0.113.7', 'ip:203.0.113.7'];
        yield 'IPv6 is grouped by /64' => ['2001:db8:1:2:3:4:5:6', 'ip:2001:db8:1:2::/64'];
        yield 'another address in the same /64' => ['2001:db8:1:2:ffff::1', 'ip:2001:db8:1:2::/64'];
        yield 'IPv4 through a dual-stack socket' => ['::ffff:203.0.113.7', 'ip:203.0.113.7'];
        yield 'unknown address' => ['', ''];
        yield 'not an address' => ['localhost', ''];
    }

    #[DataProvider('guestOwners')]
    public function testGetGuestOwner(string $ip, string $expected): void
    {
        $this->assertSame($expected, Realtime::getGuestOwner($ip));
    }

    public function testAddConnectionCountsGuestsByAddress(): void
    {
        $realtime = new Realtime();
        $guest = Realtime::getGuestOwner('2001:db8:1:2::1');

        $this->assertTrue($realtime->addConnection(1, '1', $guest, 2));
        $this->assertTrue($realtime->addConnection(2, '1', Realtime::getGuestOwner('2001:db8:1:2::2'), 2));
        $this->assertFalse($realtime->addConnection(3, '1', Realtime::getGuestOwner('2001:db8:1:2::3'), 2));

        // Another network has its own allowance.
        $this->assertTrue($realtime->addConnection(3, '1', Realtime::getGuestOwner('2001:db8:1:3::1'), 2));

        // Signing in moves the connection from its address to its user, freeing the guest slot.
        $this->assertTrue($realtime->addConnection(1, '1', 'A', 2));
        $this->assertTrue($realtime->addConnection(4, '1', $guest, 2));
    }

    public function testAddConnectionMovesConnectionBetweenUsers(): void
    {
        $realtime = new Realtime();

        $this->assertTrue($realtime->addConnection(1, '1', 'A', 1));
        $this->assertTrue($realtime->addConnection(2, '1', 'B', 1));

        // Switching to a user with no slot left is refused, and the connection stays with A.
        $this->assertFalse($realtime->addConnection(1, '1', 'B', 1));
        $this->assertFalse($realtime->addConnection(3, '1', 'A', 1));

        // Switching to a user with room frees the slot it held.
        $this->assertTrue($realtime->addConnection(1, '1', 'C', 1));
        $this->assertTrue($realtime->addConnection(3, '1', 'A', 1));

        // Becoming a guest frees it too.
        $this->assertTrue($realtime->addConnection(1, '1', '', 1));
        $this->assertTrue($realtime->addConnection(4, '1', 'C', 1));
    }

    public function testGetImpersonatorConnections(): void
    {
        $realtime = new Realtime();
        $roleA = Role::user(Id::custom('A'))->toString();

        // Console user C impersonates A in projects 1 and 2; A also connects directly.
        $realtime->subscribe('1', 1, 'sub-1', [$roleA], ['documents'], [], 'A');
        $realtime->connections[1]['impersonatedUserId'] = 'A';
        $realtime->connections[1]['impersonator'] = ['projectId' => 'console', 'userId' => 'C', 'sessionId' => 's1'];
        $realtime->subscribe('2', 2, 'sub-2', [$roleA], ['documents'], [], 'A');
        $realtime->connections[2]['impersonatedUserId'] = 'A';
        $realtime->connections[2]['impersonator'] = ['projectId' => 'console', 'userId' => 'C', 'sessionId' => 's2'];
        $realtime->subscribe('1', 3, 'sub-3', [$roleA], ['documents'], [], 'A');
        $realtime->connections[3]['impersonator'] = null;

        // C's own events reach both impersonated connections, across projects.
        $this->assertEqualsCanonicalizing([1, 2], $realtime->getImpersonatorConnections('console', 'C'));
        // A project user with the same ID is someone else.
        $this->assertSame([], $realtime->getImpersonatorConnections('1', 'C'));
        $this->assertSame([], $realtime->getImpersonatorConnections('console', ''));

        // A's own events still reach every connection carrying A, impersonated or not.
        $this->assertEqualsCanonicalizing([1, 3], $realtime->getUserConnections('1', 'A'));

        // A later subscribe on an impersonated connection keeps the binding.
        $realtime->subscribe('1', 1, 'sub-1b', [$roleA], ['files'], []);
        $this->assertEqualsCanonicalizing([1, 2], $realtime->getImpersonatorConnections('console', 'C'));
    }

    public function testFromPayloadPermissions(): void
    {
        /**
         * Test Collection Level Permissions
         */
        $result = Realtime::fromPayload(
            event: 'databases.database_id.collections.collection_id.documents.document_id.create',
            payload: new Document([
                '$id' => Id::custom('test'),
                '$collection' => Id::custom('collection'),
                '$permissions' => [
                    Permission::read(Role::team('123abc')),
                    Permission::update(Role::team('123abc')),
                    Permission::delete(Role::team('123abc')),
                ],
            ]),
            database: new Document([
                '$id' => Id::custom('database'),
            ]),
            collection: new Document([
                '$id' => Id::custom('collection'),
                '$permissions' => [
                    Permission::read(Role::any()),
                    Permission::update(Role::any()),
                    Permission::delete(Role::any()),
                ],
            ])
        );

        $this->assertContains(Role::any()->toString(), $result['roles']);
        $this->assertNotContains(Role::team('123abc')->toString(), $result['roles']);

        /**
         * Test Document Level Permissions
         */
        $result = Realtime::fromPayload(
            event: 'databases.database_id.collections.collection_id.documents.document_id.create',
            payload: new Document([
                '$id' => Id::custom('test'),
                '$collection' => Id::custom('collection'),
                '$permissions' => [
                    Permission::read(Role::any()),
                    Permission::update(Role::any()),
                    Permission::delete(Role::any()),
                ],
            ]),
            database: new Document([
                '$id' => Id::custom('database'),
            ]),
            collection: new Document([
                '$id' => Id::custom('collection'),
                '$permissions' => [
                    Permission::read(Role::team('123abc')),
                    Permission::update(Role::team('123abc')),
                    Permission::delete(Role::team('123abc')),
                ],
                'documentSecurity' => true,
            ])
        );

        $this->assertContains(Role::any()->toString(), $result['roles']);
        $this->assertContains(Role::team('123abc')->toString(), $result['roles']);
    }

    public function testFromPayloadBucketLevelPermissions(): void
    {
        /**
         * Test Bucket Level Permissions
         */
        $result = Realtime::fromPayload(
            event: 'buckets.bucket_id.files.file_id.create',
            payload: new Document([
                '$id' => Id::custom('test'),
                '$collection' => Id::custom('bucket'),
                '$permissions' => [
                    Permission::read(Role::team('123abc')),
                    Permission::update(Role::team('123abc')),
                    Permission::delete(Role::team('123abc')),
                ],
            ]),
            bucket: new Document([
                '$id' => Id::custom('bucket'),
                '$permissions' => [
                    Permission::read(Role::any()),
                    Permission::update(Role::any()),
                    Permission::delete(Role::any()),
                ],
            ])
        );

        $this->assertContains(Role::any()->toString(), $result['roles']);
        $this->assertNotContains(Role::team('123abc')->toString(), $result['roles']);

        /**
         * Test File Level Permissions
         */
        $result = Realtime::fromPayload(
            event: 'buckets.bucket_id.files.file_id.create',
            payload: new Document([
                '$id' => Id::custom('test'),
                '$collection' => Id::custom('bucket'),
                '$permissions' => [
                    Permission::read(Role::any()),
                    Permission::update(Role::any()),
                    Permission::delete(Role::any()),
                ],
            ]),
            bucket: new Document([
                '$id' => Id::custom('bucket'),
                '$permissions' => [
                    Permission::read(Role::team('123abc')),
                    Permission::update(Role::team('123abc')),
                    Permission::delete(Role::team('123abc')),
                ],
                'fileSecurity' => true
            ])
        );

        $this->assertContains(Role::any()->toString(), $result['roles']);
        $this->assertContains(Role::team('123abc')->toString(), $result['roles']);
    }
    public function testFromPayloadEmitsActionSuffixedChannels(): void
    {
        $result = Realtime::fromPayload(
            event: 'databases.database_id.collections.collection_id.documents.document_id.create',
            payload: new Document([
                '$id' => Id::custom('document_id'),
                '$collection' => Id::custom('collection_id'),
                '$collectionId' => 'collection_id',
                '$permissions' => [Permission::read(Role::any())],
            ]),
            database: new Document(['$id' => Id::custom('database_id')]),
            collection: new Document([
                '$id' => Id::custom('collection_id'),
                '$permissions' => [Permission::read(Role::any())],
            ])
        );

        // Base channels remain.
        $this->assertContains('documents', $result['channels']);
        $this->assertContains('databases.database_id.collections.collection_id.documents', $result['channels']);
        $this->assertContains('databases.database_id.collections.collection_id.documents.document_id', $result['channels']);

        // Action-suffixed variants are appended for every base channel.
        $this->assertContains('documents.create', $result['channels']);
        $this->assertContains('databases.database_id.collections.collection_id.documents.create', $result['channels']);
        $this->assertContains('databases.database_id.collections.collection_id.documents.document_id.create', $result['channels']);

        // No mismatched action suffixes leak in.
        $this->assertNotContains('documents.update', $result['channels']);
        $this->assertNotContains('documents.delete', $result['channels']);
    }

    public function testFromPayloadEmitsActionSuffixForEveryAction(): void
    {
        foreach (['create', 'update', 'upsert', 'delete'] as $action) {
            $result = Realtime::fromPayload(
                event: "databases.database_id.collections.collection_id.documents.document_id.{$action}",
                payload: new Document([
                    '$id' => Id::custom('document_id'),
                    '$collection' => Id::custom('collection_id'),
                    '$collectionId' => 'collection_id',
                    '$permissions' => [Permission::read(Role::any())],
                ]),
                database: new Document(['$id' => Id::custom('database_id')]),
                collection: new Document([
                    '$id' => Id::custom('collection_id'),
                    '$permissions' => [Permission::read(Role::any())],
                ])
            );

            $this->assertContains("documents.{$action}", $result['channels'], "documents.{$action} missing");
            $this->assertContains(
                "databases.database_id.collections.collection_id.documents.document_id.{$action}",
                $result['channels'],
                "specific-doc {$action} channel missing"
            );
        }
    }

    public function testFromPayloadDoesNotSuffixWhenNoAction(): void
    {
        // Synthetic event without an action segment: e.g. an attribute event whose
        // last segment is not a known action and whose second-to-last segment is
        // also not a known action.
        $result = Realtime::fromPayload(
            event: 'buckets.bucket_id.files.file_id.update',
            payload: new Document([
                '$id' => Id::custom('file_id'),
                'bucketId' => 'bucket_id',
                '$permissions' => [Permission::read(Role::any())],
            ]),
            bucket: new Document([
                '$id' => Id::custom('bucket_id'),
                '$permissions' => [Permission::read(Role::any())],
            ])
        );

        // Action-suffixed variants for the file event.
        $this->assertContains('files.update', $result['channels']);
        $this->assertContains('buckets.bucket_id.files.update', $result['channels']);
        $this->assertContains('buckets.bucket_id.files.file_id.update', $result['channels']);

        // Base channels remain.
        $this->assertContains('files', $result['channels']);
        $this->assertContains('buckets.bucket_id.files', $result['channels']);
        $this->assertContains('buckets.bucket_id.files.file_id', $result['channels']);
    }

    public function testFromPayloadDoesNotSuffixAdminChannels(): void
    {
        // Function execution event emits resource-leaf channels (executions / functions)
        // alongside admin channels (console / projects.X). Admin channels must NOT
        // get an action suffix — only the resource-leaf channels do.
        $result = Realtime::fromPayload(
            event: 'functions.function_id.executions.execution_id.create',
            payload: new Document([
                '$id' => Id::custom('execution_id'),
                'resourceId' => 'function_id',
                '$read' => [Role::any()->toString()],
                '$permissions' => [Permission::read(Role::any())],
            ]),
            project: new Document([
                '$id' => Id::custom('project_id'),
                'teamId' => '123abc',
            ])
        );

        // Resource-leaf channels are suffixed.
        $this->assertContains('executions', $result['channels']);
        $this->assertContains('executions.create', $result['channels']);
        $this->assertContains('executions.execution_id', $result['channels']);
        $this->assertContains('executions.execution_id.create', $result['channels']);
        $this->assertContains('functions.function_id', $result['channels']);
        $this->assertContains('functions.function_id.create', $result['channels']);

        // Admin channels are NOT suffixed.
        $this->assertContains('console', $result['channels']);
        $this->assertNotContains('console.create', $result['channels']);
        $this->assertContains('projects.project_id', $result['channels']);
        $this->assertNotContains('projects.project_id.create', $result['channels']);

        // The bare `functions` channel is never emitted by fromPayload (only
        // `functions.{functionId}` is). The per-function action variant
        // (`functions.{functionId}.create`) is the supported subscription
        // form — bare `functions.create` would be a silent no-op and must
        // therefore NOT appear in the published channel set either.
        $this->assertNotContains('functions', $result['channels']);
        $this->assertNotContains('functions.create', $result['channels']);
    }

    public function testFromPayloadHandlesAttributeTrailingActionEvents(): void
    {
        // `users.[userId].update.{attr}` (e.g. .email, .prefs, .name) — action is the
        // second-to-last segment, not the last one. The suffix must still be `.update`.
        $userResult = Realtime::fromPayload(
            event: 'users.user_id.update.email',
            payload: new Document(['$id' => Id::custom('user_id')])
        );

        $this->assertContains('account', $userResult['channels']);
        $this->assertContains('account.user_id', $userResult['channels']);
        $this->assertContains('account.update', $userResult['channels']);
        $this->assertContains('account.user_id.update', $userResult['channels']);
        // The attribute name must NOT leak into the channel namespace.
        $this->assertNotContains('account.email', $userResult['channels']);
        $this->assertNotContains('account.user_id.email', $userResult['channels']);

        // `teams.[teamId].update.prefs` — same shape at the team level.
        $teamResult = Realtime::fromPayload(
            event: 'teams.team_id.update.prefs',
            payload: new Document(['$id' => Id::custom('team_id')])
        );

        $this->assertContains('teams', $teamResult['channels']);
        $this->assertContains('teams.team_id', $teamResult['channels']);
        $this->assertContains('teams.update', $teamResult['channels']);
        $this->assertContains('teams.team_id.update', $teamResult['channels']);
        $this->assertNotContains('teams.prefs', $teamResult['channels']);
        $this->assertNotContains('teams.team_id.prefs', $teamResult['channels']);

        // `teams.[teamId].memberships.[membershipId].update.{attr}` — same again, deeper.
        $membershipResult = Realtime::fromPayload(
            event: 'teams.team_id.memberships.membership_id.update.status',
            payload: new Document(['$id' => Id::custom('membership_id')])
        );

        $this->assertContains('memberships', $membershipResult['channels']);
        $this->assertContains('memberships.membership_id', $membershipResult['channels']);
        $this->assertContains('memberships.update', $membershipResult['channels']);
        $this->assertContains('memberships.membership_id.update', $membershipResult['channels']);
        $this->assertNotContains('memberships.status', $membershipResult['channels']);
        $this->assertNotContains('memberships.membership_id.status', $membershipResult['channels']);
    }

    public function testFromPayloadKeepsDottedUserIdIntact(): void
    {
        // A custom user id may contain dots. The account channel and user role must carry the
        // whole id, not the part before the first dot, or the event reaches a different user.
        $result = Realtime::fromPayload(
            event: 'users.john.doe.sessions.session_id.create',
            payload: new Document(['$id' => Id::custom('session_id')]),
            userId: 'john.doe',
        );

        $this->assertContains('account.john.doe', $result['channels']);
        $this->assertContains(Role::user(Id::custom('john.doe'))->toString(), $result['roles']);

        // The truncated id must not be addressed: a user whose id is literally `john` would
        // otherwise receive john.doe's account events.
        $this->assertNotContains('account.john', $result['channels']);
        $this->assertNotContains(Role::user(Id::custom('john'))->toString(), $result['roles']);

        // The suffix (sessions.*.create) still changes access, so the resolve flag holds.
        $this->assertTrue($result['permissionsChanged']);

        // A top-level create on a dotted id must still emit the action channels, keyed on the
        // whole id — the top-level check keys off the parsed suffix, not a fixed part index.
        $create = Realtime::fromPayload(
            event: 'users.john.doe.create',
            payload: new Document(['$id' => Id::custom('john.doe')]),
            userId: 'john.doe',
        );

        $this->assertContains('account.create', $create['channels']);
        $this->assertContains('account.john.doe', $create['channels']);
        $this->assertContains('account.john.doe.create', $create['channels']);
        $this->assertNotContains('account.john.create', $create['channels']);
    }

    public function testFromPayloadKeepsDottedTeamIdIntact(): void
    {
        // A team id may contain dots. The team role must carry the whole id, or a member of
        // the team whose id is the part before the first dot receives this team's events.
        $membershipCreate = Realtime::fromPayload(
            event: 'teams.acme.eu.memberships.membership_id.create',
            payload: new Document([
                '$id' => Id::custom('membership_id'),
                'teamId' => 'acme.eu',
                'userId' => 'user_id',
            ]),
            teamId: 'acme.eu',
            membershipId: 'membership_id',
        );

        $this->assertSame([Role::team(Id::custom('acme.eu'))->toString()], $membershipCreate['roles']);
        $this->assertContains('memberships', $membershipCreate['channels']);
        $this->assertContains('memberships.membership_id', $membershipCreate['channels']);
        $this->assertContains('memberships.membership_id.create', $membershipCreate['channels']);
        $this->assertNotContains('teams', $membershipCreate['channels']);
        $this->assertNotContains('teams.acme', $membershipCreate['channels']);
        $this->assertNotEmpty($membershipCreate['permissionsChanged']);

        // A delete must re-resolve the removed member's connections and still reach them.
        $membershipDelete = Realtime::fromPayload(
            event: 'teams.acme.eu.memberships.membership_id.delete',
            payload: new Document([
                '$id' => Id::custom('membership_id'),
                'teamId' => 'acme.eu',
                'userId' => 'user_id',
            ]),
        );

        $this->assertNotEmpty($membershipDelete['permissionsChanged']);
        $this->assertContains(Role::team(Id::custom('acme.eu'))->toString(), $membershipDelete['roles']);
        $this->assertContains(Role::user(Id::custom('user_id'))->toString(), $membershipDelete['roles']);
        $this->assertNotContains(Role::team(Id::custom('acme'))->toString(), $membershipDelete['roles']);

        // A dotted membership id is kept whole as well.
        $dottedMembership = Realtime::fromPayload(
            event: 'teams.acme.eu.memberships.m.1.update.status',
            payload: new Document(['$id' => Id::custom('m.1'), 'teamId' => 'acme.eu']),
        );

        $this->assertContains('memberships.m.1', $dottedMembership['channels']);
        $this->assertContains('memberships.m.1.update', $dottedMembership['channels']);
        $this->assertNotContains('memberships.m', $dottedMembership['channels']);
        $this->assertSame([Role::team(Id::custom('acme.eu'))->toString()], $dottedMembership['roles']);

        // Team events: the id comes from the team payload, or from the param when the payload
        // is not the team (preferences).
        $teamCreate = Realtime::fromPayload(
            event: 'teams.acme.eu.create',
            payload: new Document(['$id' => Id::custom('acme.eu')]),
        );

        $this->assertSame([Role::team(Id::custom('acme.eu'))->toString()], $teamCreate['roles']);
        $this->assertContains('teams.acme.eu', $teamCreate['channels']);
        $this->assertContains('teams.acme.eu.create', $teamCreate['channels']);
        $this->assertNotContains('teams.acme', $teamCreate['channels']);
        $this->assertTrue($teamCreate['permissionsChanged']);

        $prefs = Realtime::fromPayload(
            event: 'teams.acme.eu.update.prefs',
            payload: new Document(['theme' => 'dark']),
            teamId: 'acme.eu',
        );

        $this->assertSame([Role::team(Id::custom('acme.eu'))->toString()], $prefs['roles']);
        $this->assertContains('teams.acme.eu.update', $prefs['channels']);
        $this->assertFalse($prefs['permissionsChanged']);

        // An id the event name does not start with is ignored, so a mismatched payload cannot
        // redirect the event to another team.
        $mismatch = Realtime::fromPayload(
            event: 'teams.team_id.update',
            payload: new Document(['$id' => Id::custom('other')]),
            teamId: 'other',
        );

        $this->assertSame([Role::team(Id::custom('team_id'))->toString()], $mismatch['roles']);
    }

    public function testEventNamesKeepIdsThatContainParamNames(): void
    {
        // An id may hold dots and the name of another param. The event name must carry it whole.
        $params = [
            'teamId' => 'acme.membershipId',
            'membershipId' => 'm.teamId',
            'userId' => 'john.membershipId',
        ];
        $events = Event::generateEvents('teams.[teamId].memberships.[membershipId].create', $params);

        $this->assertSame('teams.acme.membershipId.memberships.m.teamId.create', $events[0]);

        $result = Realtime::fromPayload(
            event: $events[0],
            payload: new Document(['$id' => 'm.teamId', 'teamId' => 'acme.membershipId']),
            teamId: 'acme.membershipId',
            membershipId: 'm.teamId',
        );

        $this->assertSame([Role::team(Id::custom('acme.membershipId'))->toString()], $result['roles']);
        $this->assertContains('memberships.m.teamId', $result['channels']);
        $this->assertNotEmpty($result['permissionsChanged']);
    }

    public function testMembershipDeleteReachesSubjectAfterTeamRoleIsRevoked(): void
    {
        // Delete is published with permissionsChanged, and the realtime worker
        // re-resolves the subject before fan-out. By then they no longer hold
        // team:{teamId}. The delete must also be addressed to user:{userId}
        // so that connection still matches. Create and update stay team-only.
        $teamId = 'team_id';
        $userId = 'user_id';
        $membershipId = 'membership_id';
        $teamRole = Role::team(Id::custom($teamId))->toString();
        $userRole = Role::user(Id::custom($userId))->toString();

        $delete = Realtime::fromPayload(
            event: "teams.{$teamId}.memberships.{$membershipId}.delete",
            payload: new Document([
                '$id' => Id::custom($membershipId),
                'userId' => $userId,
                'teamId' => $teamId,
            ])
        );

        $this->assertContains($teamRole, $delete['roles']);
        $this->assertContains($userRole, $delete['roles']);
        $this->assertContains('memberships', $delete['channels']);
        $this->assertContains('memberships.delete', $delete['channels']);
        $this->assertContains("memberships.{$membershipId}", $delete['channels']);
        $this->assertContains("memberships.{$membershipId}.delete", $delete['channels']);

        foreach (['create', 'update'] as $action) {
            $result = Realtime::fromPayload(
                event: "teams.{$teamId}.memberships.{$membershipId}.{$action}",
                payload: new Document([
                    '$id' => Id::custom($membershipId),
                    'userId' => $userId,
                    'teamId' => $teamId,
                ])
            );
            $this->assertContains($teamRole, $result['roles'], $action);
            $this->assertNotContains($userRole, $result['roles'], $action);
        }

        $realtime = new Realtime();
        // Subject after the membership is revoked: user role only.
        $realtime->subscribe('1', 1, 'subject', [$userRole], ['memberships'], [], $userId);
        // Teammate who still holds the team.
        $realtime->subscribe('1', 2, 'teammate', [$teamRole], ['memberships']);
        // Another user subscribed to the same channel.
        $realtime->subscribe('1', 3, 'other', [Role::user(Id::custom('other'))->toString()], ['memberships']);

        $event = [
            'project' => '1',
            'roles' => $delete['roles'],
            'data' => [
                'channels' => $delete['channels'],
                'payload' => ['$id' => $membershipId, 'userId' => $userId],
            ],
        ];
        $receivers = $realtime->getSubscribers($event);
        $this->assertArrayHasKey(1, $receivers);
        $this->assertArrayHasKey(2, $receivers);
        $this->assertArrayNotHasKey(3, $receivers);
    }

    public function testFromPayloadDoesNotSuffixAccountForNestedUserEvents(): void
    {
        // Nested user events (challenges/sessions/recovery/verification) emit only
        // user-level account channels in fromPayload. The trailing action belongs to
        // the nested resource, NOT to the user account. A subscriber to
        // `account.create` must not receive `users.U.challenges.C.create` or
        // `users.U.sessions.S.delete` events — that would silently leak unrelated
        // MFA / session traffic into account-level filters.
        foreach (['challenges', 'sessions', 'recovery', 'verification'] as $sub) {
            foreach (['create', 'update', 'delete'] as $action) {
                $result = Realtime::fromPayload(
                    event: "users.user_id.{$sub}.sub_id.{$action}",
                    payload: new Document(['$id' => Id::custom('sub_id')])
                );

                $this->assertContains('account', $result['channels'], "{$sub}.{$action} should still emit base account channel");
                $this->assertContains('account.user_id', $result['channels'], "{$sub}.{$action} should still emit user-scoped account channel");
                $this->assertNotContains("account.{$action}", $result['channels'], "{$sub}.{$action} must NOT leak action suffix onto account channel");
                $this->assertNotContains("account.user_id.{$action}", $result['channels'], "{$sub}.{$action} must NOT leak action suffix onto user-scoped account channel");
            }
        }

        // Top-level user events SHOULD still suffix — guard against an over-eager fix
        // that suppresses the suffix for legitimate account-level CRUD.
        $createResult = Realtime::fromPayload(
            event: 'users.user_id.create',
            payload: new Document(['$id' => Id::custom('user_id')])
        );
        $this->assertContains('account.create', $createResult['channels']);
        $this->assertContains('account.user_id.create', $createResult['channels']);

        $updateResult = Realtime::fromPayload(
            event: 'users.user_id.update.email',
            payload: new Document(['$id' => Id::custom('user_id')])
        );
        $this->assertContains('account.update', $updateResult['channels']);
        $this->assertContains('account.user_id.update', $updateResult['channels']);
    }

    public function testActionSuffixDeliversOnlyMatchingActionEndToEnd(): void
    {
        $realtime = new Realtime();

        // Subscriber A scopes to creates; Subscriber B scopes to deletes.
        $realtime->subscribe('1', 1, 'sub-create', [Role::any()->toString()], ['documents.create']);
        $realtime->subscribe('1', 2, 'sub-delete', [Role::any()->toString()], ['documents.delete']);

        // Simulate what fromPayload would publish for a create event.
        $createEvent = [
            'project' => '1',
            'roles' => [Role::any()->toString()],
            'data' => [
                'channels' => ['documents', 'documents.create'],
                'payload' => ['$id' => 'doc'],
            ],
        ];
        $createReceivers = $realtime->getSubscribers($createEvent);
        $this->assertArrayHasKey(1, $createReceivers);
        $this->assertArrayNotHasKey(2, $createReceivers);

        // Delete event.
        $deleteEvent = [
            'project' => '1',
            'roles' => [Role::any()->toString()],
            'data' => [
                'channels' => ['documents', 'documents.delete'],
                'payload' => ['$id' => 'doc'],
            ],
        ];
        $deleteReceivers = $realtime->getSubscribers($deleteEvent);
        $this->assertArrayHasKey(2, $deleteReceivers);
        $this->assertArrayNotHasKey(1, $deleteReceivers);
    }

    public function testPlainChannelStillReceivesAllActionsEndToEnd(): void
    {
        $realtime = new Realtime();

        $realtime->subscribe('1', 1, 'sub-all', [Role::any()->toString()], ['documents']);

        foreach (['create', 'update', 'upsert', 'delete'] as $action) {
            $event = [
                'project' => '1',
                'roles' => [Role::any()->toString()],
                'data' => [
                    'channels' => ['documents', "documents.{$action}"],
                    'payload' => ['$id' => 'doc'],
                ],
            ];
            $this->assertArrayHasKey(1, $realtime->getSubscribers($event), "plain `documents` should match {$action} event");
        }
    }

    public function testFromPayloadPresenceChannels(): void
    {
        $presenceId = Id::custom('presence123');

        $result = Realtime::fromPayload(
            event: 'presences.' . $presenceId . '.upsert',
            payload: new Document([
                '$id' => $presenceId,
                '$permissions' => [
                    Permission::read(Role::any()),
                    Permission::update(Role::users()),
                    Permission::delete(Role::users()),
                ],
            ]),
        );

        $this->assertContains('presences', $result['channels']);
        $this->assertContains('presences.' . $presenceId, $result['channels']);
        $this->assertContains(Role::any()->toString(), $result['roles']);
    }

    public function testFromPayloadQRTokenChannel(): void
    {
        $tokenId = Id::custom('token123');

        $result = Realtime::fromPayload(
            event: 'qrTokens.' . $tokenId . '.update',
            payload: new Document(['tokenId' => $tokenId, 'status' => 'approved']),
        );

        // Open to guests, so only the channel that names the token: never one for all of them
        $this->assertSame(['qrTokens.' . $tokenId, 'qrTokens.' . $tokenId . '.update'], $result['channels']);
        $this->assertSame([Role::any()->toString()], $result['roles']);
        $this->assertFalse($result['permissionsChanged']);
    }

    public function testFromPayloadVideoRenditionChannels(): void
    {
        $result = Realtime::fromPayload(
            event: 'videos.video1.renditions.rendition1.update',
            payload: new Document([
                '$id' => 'rendition1',
                // Roles come only from the stamped payload ACL — not the project team.
                '$permissions' => [Permission::read(Role::user('user1'))],
            ]),
            project: new Document(['$id' => 'project1', 'teamId' => 'team1']),
        );

        $this->assertContains('videos.video1.renditions.rendition1', $result['channels']);
        $this->assertContains('console', $result['channels']);
        $this->assertContains('projects.project1', $result['channels']);
        $this->assertContains(Role::user('user1')->toString(), $result['roles']);
        $this->assertNotContains(Role::team('team1')->toString(), $result['roles']);
    }

    public function testFromPayloadTeamCreateSetsPermissionsChangedAndTeamRole(): void
    {
        $teamId = Id::custom('team123');
        $result = Realtime::fromPayload(
            event: 'teams.' . $teamId . '.create',
            payload: new Document(['$id' => $teamId]),
        );

        $this->assertTrue($result['permissionsChanged']);
        $this->assertSame([Role::team($teamId)->toString()], $result['roles']);
    }

    public function testFromPayloadMembershipUpdateSetsPermissionsChanged(): void
    {
        $result = Realtime::fromPayload(
            event: 'teams.team123.memberships.mem456.update',
            payload: new Document(['$id' => Id::custom('mem456')]),
        );

        $this->assertNotEmpty($result['permissionsChanged']);
        $this->assertSame([Role::team('team123')->toString()], $result['roles']);
    }

    public static function consoleProjectEvents(): \Iterator
    {
        yield 'rules' => ['rules.rule1.create'];
        yield 'projects' => ['projects.project1.update'];
        yield 'attributes' => ['databases.database1.collections.collection1.attributes.attribute1.create'];
        yield 'columns' => ['tablesdb.database1.tables.table1.columns.column1.update'];
        yield 'indexes' => ['documentsdb.database1.collections.collection1.indexes.index1.delete'];
        yield 'alerts' => ['monitors.monitor1.alerts.alert1.create'];
    }

    #[DataProvider('consoleProjectEvents')]
    public function testFromPayloadConsoleProjectEventsReachOnlyProjectReaders(string $event): void
    {
        $project = new Document([
            '$id' => Id::custom('project1'),
            'teamId' => 'org1',
            '$permissions' => [
                Permission::read(Role::team('org1', 'owner')),
                Permission::read(Role::team('org1', 'project-project1-developer')),
                Permission::update(Role::team('org1', 'owner')),
            ],
        ]);

        $result = Realtime::fromPayload(
            event: $event,
            payload: new Document(['$id' => Id::custom('resource1')]),
            project: $project,
        );

        $this->assertSame('console', $result['projectId']);
        $this->assertSame([
            Role::team('org1', 'owner')->toString(),
            Role::team('org1', 'project-project1-developer')->toString(),
        ], $result['roles']);

        $realtime = new Realtime();
        $realtime->subscribe('console', 1, 'sub', [Role::team('org1')->toString(), Role::team('org1', 'project-project2-developer')->toString()], ['console']);
        $realtime->subscribe('console', 2, 'sub', [Role::team('org1')->toString(), Role::team('org1', 'project-project1-developer')->toString()], ['console']);

        $receivers = $realtime->getSubscribers([
            'project' => 'console',
            'roles' => $result['roles'],
            'data' => [
                'channels' => $result['channels'],
                'payload' => ['$id' => 'resource1'],
            ],
        ]);

        $this->assertSame([2], \array_keys($receivers), 'A member scoped to another project received the event.');
    }

    public function testFromPayloadMigrationsReachOnlyProjectReaders(): void
    {
        $project = new Document([
            '$id' => Id::custom('project1'),
            'teamId' => 'org1',
            '$permissions' => [
                Permission::read(Role::team('org1', 'owner')),
                Permission::read(Role::team('org1', 'developer')),
                Permission::read(Role::team('org1', 'project-project1-developer')),
                Permission::update(Role::team('org1', 'owner')),
            ],
        ]);

        $result = Realtime::fromPayload(
            event: 'migrations.migration1.update',
            payload: new Document(['$id' => Id::custom('migration1')]),
            project: $project,
        );

        $this->assertSame('console', $result['projectId']);
        $this->assertSame([
            Role::team('org1', 'owner')->toString(),
            Role::team('org1', 'developer')->toString(),
            Role::team('org1', 'project-project1-developer')->toString(),
        ], $result['roles']);

        $realtime = new Realtime();
        $realtime->subscribe('console', 1, 'sub', [Role::team('org1')->toString(), Role::team('org1', 'billing')->toString()], ['console']);
        $realtime->subscribe('console', 2, 'sub', [Role::team('org1')->toString(), Role::team('org1', 'project-project2-developer')->toString()], ['console']);
        $realtime->subscribe('console', 3, 'sub', [Role::team('org1')->toString(), Role::team('org1', 'project-project1-developer')->toString()], ['console']);

        $receivers = $realtime->getSubscribers([
            'project' => 'console',
            'roles' => $result['roles'],
            'data' => [
                'channels' => $result['channels'],
                'payload' => ['$id' => 'migration1'],
            ],
        ]);

        $this->assertSame([3], \array_keys($receivers));
    }

    public static function deploymentEvents(): \Iterator
    {
        yield 'functions' => ['functions.function1.deployments.deployment1.update'];
        yield 'sites' => ['sites.site1.deployments.deployment1.update'];
    }

    #[DataProvider('deploymentEvents')]
    public function testFromPayloadDeploymentsReachOnlyProjectReaders(string $event): void
    {
        $project = new Document([
            '$id' => Id::custom('project1'),
            'teamId' => 'org1',
            '$permissions' => [
                Permission::read(Role::team('org1', 'owner')),
                Permission::read(Role::team('org1', 'project-project1-developer')),
            ],
        ]);

        $result = Realtime::fromPayload(
            event: $event,
            payload: new Document(['$id' => Id::custom('deployment1')]),
            project: $project,
        );

        $this->assertSame('console', $result['projectId']);

        $realtime = new Realtime();
        $realtime->subscribe('console', 1, 'sub', [Role::team('org1')->toString(), Role::team('org1', 'project-project2-developer')->toString()], ['console']);
        $realtime->subscribe('console', 2, 'sub', [Role::team('org1')->toString(), Role::team('org1', 'project-project1-developer')->toString()], ['console']);

        $receivers = $realtime->getSubscribers([
            'project' => 'console',
            'roles' => $result['roles'],
            'data' => [
                'channels' => $result['channels'],
                'payload' => ['$id' => 'deployment1'],
            ],
        ]);

        $this->assertSame([2], \array_keys($receivers));
    }

    public function testFromPayloadDocumentSecurityIncludesPayloadAnyRead(): void
    {
        $result = Realtime::fromPayload(
            event: 'databases.database_id.collections.collection_id.documents.document_id.create',
            payload: new Document([
                '$id' => Id::custom('test'),
                '$collection' => Id::custom('collection'),
                '$permissions' => [
                    Permission::read(Role::any()),
                ],
            ]),
            database: new Document([
                '$id' => Id::custom('database'),
            ]),
            collection: new Document([
                '$id' => Id::custom('collection'),
                '$permissions' => [
                    Permission::read(Role::team('123abc')),
                ],
                'documentSecurity' => true,
            ])
        );

        $this->assertContains(Role::any()->toString(), $result['roles']);
    }

    public function testRuntimeQueryPrepareSelectAllPassesPayload(): void
    {
        $payload = ['$id' => 'doc', 'name' => 'Arsenal'];

        $empty = RuntimeQuery::prepare([]);
        $this->assertSame('selectAll', $empty['type']);
        $this->assertSame($payload, RuntimeQuery::filter($empty, $payload));

        $selectAll = RuntimeQuery::prepare([Query::select(['*'])]);
        $this->assertSame('selectAll', $selectAll['type']);
        $this->assertSame($payload, RuntimeQuery::filter($selectAll, $payload));
    }

    public function testParseQueriesAcceptsSelectAllFromSubscriptionMetadata(): void
    {
        $realtime = new Realtime();
        $realtime->subscribe(
            '1',
            1,
            'sub-1',
            [Role::user(Id::custom('U'))->toString()],
            ['teams'],
            [],
            'U',
        );

        $meta = $realtime->getSubscriptionMetadata(1);
        $this->assertArrayHasKey('sub-1', $meta);
        $this->assertNotEmpty($meta['sub-1']['queries']);

        $parsed = Query::parseQueries($meta['sub-1']['queries']);
        $this->assertCount(\count($meta['sub-1']['queries']), $parsed);
        $this->assertTrue(RuntimeQuery::isSelectAll($parsed[0]));
    }

    public function testTeamEventDoesNotMatchUserOnlySubscription(): void
    {
        $realtime = new Realtime();
        $userRole = Role::user(Id::custom('U'))->toString();
        $teamRole = Role::team(Id::custom('T'))->toString();

        $realtime->subscribe('1', 1, 'sub-1', [$userRole], ['teams'], [], 'U');

        $event = [
            'project' => '1',
            'roles' => [$teamRole],
            'data' => [
                'channels' => ['teams', 'teams.T', 'teams.create', 'teams.T.create'],
                'payload' => ['$id' => 'T'],
            ],
        ];

        $this->assertArrayNotHasKey(1, $realtime->getSubscribers($event));

        $realtime->subscribe('1', 1, 'sub-1', [$teamRole], ['teams'], [], 'U');

        $this->assertArrayHasKey(1, $realtime->getSubscribers($event));
    }
}
