<?php

declare(strict_types=1);

namespace Tests\E2E\Services\Account;

use Tests\E2E\Client;
use Tests\E2E\Scopes\ProjectCustom;
use Tests\E2E\Scopes\Scope;
use Tests\E2E\Scopes\SideClient;
use Tests\E2E\Services\Realtime\RealtimeBase;
use Utopia\Database\Id;
use WebSocket\TimeoutException;

final class QRTokensCustomClientTest extends Scope
{
    use ProjectCustom;
    // Only the websocket helpers are wanted here; the trait's own connection tests belong to the Realtime suite
    use RealtimeBase {
        testConnection as protected;
        testConnectionSuccessMissingChannels as protected;
        testConnectionFailureUnknownProject as protected;
        testConnectionFailureInvalidChannels as protected;
        testConnectionFailureWrongRegion as protected;
        testConnectionRegionCheck as protected;
    }
    use SideClient;

    private const string URL = 'http://localhost/approve';

    /**
     * The browser that asks to be signed in, as the user who approves reads it.
     */
    private const string USER_AGENT = 'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36';

    public function testCreateQRToken(): void
    {
        $project = $this->getProject(true);

        /**
         * Test for SUCCESS
         */
        $token = $this->client->call(Client::METHOD_POST, '/account/tokens/qr', $this->getGuestHeaders($project), [
            'url' => self::URL . '?source=desktop',
        ]);

        $this->assertSame(201, $token['headers']['status-code'], \json_encode($token['body']));
        $this->assertNotEmpty($token['body']['$id']);
        $this->assertSame(64, \strlen($token['body']['secret']));
        $this->assertSame(self::URL . '?source=desktop&tokenId=' . $token['body']['$id'], $token['body']['url']);
        $this->assertSame('', $token['body']['phrase']);
        $this->assertSame('pending', $token['body']['status']);

        // The token lives for 5 minutes
        $lifetime = (new \DateTime($token['body']['expire']))->getTimestamp() - \time();
        $this->assertGreaterThan(290, $lifetime);
        $this->assertLessThanOrEqual(300, $lifetime);

        $phrased = $this->client->call(Client::METHOD_POST, '/account/tokens/qr', $this->getGuestHeaders($project), [
            'url' => self::URL,
            'phrase' => true,
        ]);

        $this->assertSame(201, $phrased['headers']['status-code']);
        $this->assertNotEmpty($phrased['body']['phrase']);
        $this->assertSame(self::URL . '?tokenId=' . $phrased['body']['$id'], $phrased['body']['url']);
        $this->assertNotSame($token['body']['$id'], $phrased['body']['$id']);
        $this->assertNotSame($token['body']['secret'], $phrased['body']['secret']);

        // A mobile app is opened through the project's callback scheme, which needs no platform
        $scheme = 'appwrite-callback-' . $project['$id'];
        $app = $this->client->call(Client::METHOD_POST, '/account/tokens/qr', $this->getGuestHeaders($project), [
            'url' => $scheme . '://approve',
        ]);

        $this->assertSame(201, $app['headers']['status-code'], \json_encode($app['body']));
        $this->assertSame($scheme . '://approve?tokenId=' . $app['body']['$id'], $app['body']['url']);

        // A token ID the given URL already carries is replaced, never kept
        $replaced = $this->client->call(Client::METHOD_POST, '/account/tokens/qr', $this->getGuestHeaders($project), [
            'url' => self::URL . '?tokenId=' . $token['body']['$id'],
        ]);

        $this->assertSame(201, $replaced['headers']['status-code']);
        $this->assertSame(self::URL . '?tokenId=' . $replaced['body']['$id'], $replaced['body']['url']);

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_POST, '/account/tokens/qr', $this->getGuestHeaders($project));

        $this->assertSame(400, $response['headers']['status-code']);
        $this->assertSame('general_argument_invalid', $response['body']['type']);

        $invalid = [
            'not a URL' => 'approve',
            'unregistered hostname' => 'https://evil.example.com/approve',
            'unregistered scheme' => 'mymobileapp://approve',
            'another project scheme' => 'appwrite-callback-other://approve',
            'no host or path' => $scheme . '://',
            'too long' => self::URL . '?padding=' . \str_repeat('a', 512),
        ];
        foreach ($invalid as $case => $url) {
            $response = $this->client->call(Client::METHOD_POST, '/account/tokens/qr', $this->getGuestHeaders($project), [
                'url' => $url,
            ]);

            $this->assertSame(400, $response['headers']['status-code'], $case);
            $this->assertSame('general_argument_invalid', $response['body']['type'], $case);
        }

        // Bytes that are no text are refused: stored, they would blank the details the approver decides on
        $response = $this->client->call(Client::METHOD_POST, '/account/tokens/qr', \array_merge($this->getGuestHeaders($project), [
            'content-type' => 'application/x-www-form-urlencoded',
        ]), ['url' => self::URL . "/\xFF"]);

        $this->assertSame(400, $response['headers']['status-code']);
        $this->assertSame('general_argument_invalid', $response['body']['type']);

        $response = $this->client->call(Client::METHOD_POST, '/account/tokens/qr', $this->getGuestHeaders($project), [
            'url' => self::URL,
            'phrase' => 'yes',
        ]);

        $this->assertSame(400, $response['headers']['status-code']);
        $this->assertSame('general_argument_invalid', $response['body']['type']);
    }

    public function testApproveQRToken(): void
    {
        $project = $this->getProject(true);
        [$user, $session] = $this->createUserWithSession($project);

        // The browser shows the QR code
        $token = $this->client->call(Client::METHOD_POST, '/account/tokens/qr', \array_merge($this->getGuestHeaders($project), [
            'user-agent' => self::USER_AGENT,
        ]), [
            'url' => self::URL,
            'phrase' => true,
        ]);
        $this->assertSame(201, $token['headers']['status-code'], \json_encode($token['body']));
        $tokenId = $token['body']['$id'];
        $secret = $token['body']['secret'];
        $statusPath = '/account/tokens/qr/' . $tokenId . '/status';

        /**
         * Test for SUCCESS
         */
        // The signed-in device reads who is asking, and never the secret
        $details = $this->client->call(Client::METHOD_GET, '/account/tokens/qr/' . $tokenId, $this->getSessionHeaders($project, $session));

        $this->assertSame(200, $details['headers']['status-code'], \json_encode($details['body']));
        $this->assertSame($tokenId, $details['body']['$id']);
        $this->assertSame('pending', $details['body']['status']);
        $this->assertSame($token['body']['phrase'], $details['body']['phrase']);
        $this->assertSame($token['body']['expire'], $details['body']['expire']);
        $this->assertSame($token['body']['url'], $details['body']['url']);
        $this->assertSame('', $details['body']['secret']);
        $this->assertNotFalse(\filter_var($details['body']['ip'], FILTER_VALIDATE_IP));
        $this->assertSame('browser', $details['body']['clientType']);
        $this->assertSame('Chrome', $details['body']['clientName']);
        $this->assertSame('Mac', $details['body']['osName']);
        $this->assertSame('desktop', $details['body']['deviceName']);
        $this->assertArrayHasKey('countryCode', $details['body']);
        $this->assertNotEmpty($details['body']['countryName']);
        $this->assertStringNotContainsString($secret, (string) \json_encode($details['body']));

        $status = $this->client->call(Client::METHOD_GET, $statusPath, $this->getGuestHeaders($project), ['secret' => $secret]);

        $this->assertSame(200, $status['headers']['status-code'], \json_encode($status['body']));
        $this->assertSame(['tokenId' => $tokenId, 'status' => 'pending', 'userId' => ''], $status['body']);

        // Nothing to exchange before the approval
        $early = $this->client->call(Client::METHOD_POST, '/account/sessions/token', $this->getGuestHeaders($project), [
            'tokenId' => $tokenId,
            'secret' => $secret,
        ]);
        $this->assertSame(401, $early['headers']['status-code']);
        $this->assertSame('user_invalid_token', $early['body']['type']);

        $approved = $this->client->call(Client::METHOD_PATCH, $statusPath, $this->getSessionHeaders($project, $session), [
            'status' => 'approved',
        ]);

        $this->assertSame(200, $approved['headers']['status-code'], \json_encode($approved['body']));
        $this->assertSame($tokenId, $approved['body']['$id']);
        $this->assertSame('approved', $approved['body']['status']);
        $this->assertSame('', $approved['body']['secret']);
        $this->assertStringNotContainsString($secret, (string) \json_encode($approved['body']));

        // The approval is the moment a sign-in token exists, announced without its secret
        $event = 'users.' . $user['$id'] . '.tokens.' . $tokenId . '.create';
        $delivery = $this->getLastRequestForProject($project['$id'], maxAttempts: 30, probe: function (array $request) use ($event): void {
            $this->assertContains($event, \explode(',', $request['headers']['X-Appwrite-Webhook-Events'] ?? ''));
        });

        $this->assertNotEmpty($delivery, 'Missing webhook delivery for ' . $event);
        $this->assertSame($tokenId, $delivery['data']['$id']);
        $this->assertSame($user['$id'], $delivery['data']['userId']);
        $this->assertSame('', $delivery['data']['secret']);

        $status = $this->client->call(Client::METHOD_GET, $statusPath, $this->getGuestHeaders($project), ['secret' => $secret]);

        $this->assertSame(200, $status['headers']['status-code']);
        $this->assertSame(['tokenId' => $tokenId, 'status' => 'approved', 'userId' => $user['$id']], $status['body']);

        $details = $this->client->call(Client::METHOD_GET, '/account/tokens/qr/' . $tokenId, $this->getSessionHeaders($project, $session));
        $this->assertSame('approved', $details['body']['status']);

        // The browser exchanges the secret it kept for a session of the user who approved
        $signedIn = $this->client->call(Client::METHOD_POST, '/account/sessions/token', $this->getGuestHeaders($project), [
            'tokenId' => $tokenId,
            'secret' => $secret,
        ]);

        $this->assertSame(201, $signedIn['headers']['status-code'], \json_encode($signedIn['body']));
        $this->assertSame($user['$id'], $signedIn['body']['userId']);
        $this->assertSame('qr', $signedIn['body']['provider']);
        $this->assertSame(['qr'], $signedIn['body']['factors']);

        $account = $this->client->call(Client::METHOD_GET, '/account', $this->getSessionHeaders($project, $signedIn['cookies']['a_session_' . $project['$id']]));

        $this->assertSame(200, $account['headers']['status-code']);
        $this->assertSame($user['$id'], $account['body']['$id']);
        $this->assertSame($user['email'], $account['body']['email']);

        /**
         * Test for FAILURE
         */
        // The secret signs in once
        $again = $this->client->call(Client::METHOD_POST, '/account/sessions/token', $this->getGuestHeaders($project), [
            'tokenId' => $tokenId,
            'secret' => $secret,
        ]);

        $this->assertSame(401, $again['headers']['status-code']);
        $this->assertSame('user_invalid_token', $again['body']['type']);

        $sessions = $this->client->call(Client::METHOD_GET, '/users/' . $user['$id'] . '/sessions', $this->getServerHeaders($project));
        $this->assertCount(1, \array_filter($sessions['body']['sessions'], fn (array $session) => $session['provider'] === 'qr'));
    }

    /**
     * SDKs that predate `tokenId` on create session send the account's ID, which the status carries for them.
     */
    public function testCreateSessionWithUserId(): void
    {
        $project = $this->getProject(true);
        [$user, $session] = $this->createUserWithSession($project);

        /**
         * Test for SUCCESS
         */
        [$tokenId, $secret] = $this->createToken($project);
        $this->updateStatus($project, $session, $tokenId, 'approved');
        $status = $this->client->call(Client::METHOD_GET, '/account/tokens/qr/' . $tokenId . '/status', $this->getGuestHeaders($project), ['secret' => $secret]);

        $signedIn = $this->client->call(Client::METHOD_POST, '/account/sessions/token', $this->getGuestHeaders($project), [
            'tokenId' => $status['body']['userId'],
            'secret' => $secret,
        ]);

        $this->assertSame(201, $signedIn['headers']['status-code'], \json_encode($signedIn['body']));
        $this->assertSame($user['$id'], $signedIn['body']['userId']);
        $this->assertSame('qr', $signedIn['body']['provider']);

        [$tokenId, $secret] = $this->createToken($project);
        $this->updateStatus($project, $session, $tokenId, 'approved');
        $status = $this->client->call(Client::METHOD_GET, '/account/tokens/qr/' . $tokenId . '/status', $this->getGuestHeaders($project), ['secret' => $secret]);

        $signedIn = $this->client->call(Client::METHOD_POST, '/account/sessions/token', \array_merge($this->getGuestHeaders($project), [
            'x-appwrite-response-format' => '1.8.0',
        ]), [
            'userId' => $status['body']['userId'],
            'secret' => $secret,
        ]);

        $this->assertSame(201, $signedIn['headers']['status-code'], \json_encode($signedIn['body']));
        $this->assertSame($user['$id'], $signedIn['body']['userId']);
        $this->assertSame('qr', $signedIn['body']['provider']);
    }

    public function testRejectQRToken(): void
    {
        $project = $this->getProject(true);
        [, $session] = $this->createUserWithSession($project);
        [$tokenId, $secret] = $this->createToken($project);
        $statusPath = '/account/tokens/qr/' . $tokenId . '/status';

        /**
         * Test for SUCCESS
         */
        $rejected = $this->client->call(Client::METHOD_PATCH, $statusPath, $this->getSessionHeaders($project, $session), [
            'status' => 'rejected',
        ]);

        $this->assertSame(200, $rejected['headers']['status-code'], \json_encode($rejected['body']));
        $this->assertSame($tokenId, $rejected['body']['$id']);
        $this->assertSame('rejected', $rejected['body']['status']);
        $this->assertSame('', $rejected['body']['secret']);

        $status = $this->client->call(Client::METHOD_GET, $statusPath, $this->getGuestHeaders($project), ['secret' => $secret]);

        $this->assertSame(200, $status['headers']['status-code']);
        $this->assertSame(['tokenId' => $tokenId, 'status' => 'rejected', 'userId' => ''], $status['body']);

        /**
         * Test for FAILURE
         */
        $signedIn = $this->client->call(Client::METHOD_POST, '/account/sessions/token', $this->getGuestHeaders($project), [
            'tokenId' => $tokenId,
            'secret' => $secret,
        ]);

        $this->assertSame(401, $signedIn['headers']['status-code']);
        $this->assertSame('user_invalid_token', $signedIn['body']['type']);

        // The rejection is final
        foreach (['approved', 'rejected'] as $decision) {
            $response = $this->client->call(Client::METHOD_PATCH, $statusPath, $this->getSessionHeaders($project, $session), [
                'status' => $decision,
            ]);

            $this->assertSame(401, $response['headers']['status-code'], $decision);
            $this->assertSame('user_invalid_token', $response['body']['type'], $decision);
        }

        $status = $this->client->call(Client::METHOD_GET, $statusPath, $this->getGuestHeaders($project), ['secret' => $secret]);
        $this->assertSame('rejected', $status['body']['status']);
    }

    /**
     * Instead of polling, the signed-out device can wait for the decision over Realtime.
     */
    public function testRealtimeDecision(): void
    {
        $project = $this->getProject(true);
        [$user, $session] = $this->createUserWithSession($project);
        $headers = ['origin' => 'http://localhost'];

        /**
         * Test for SUCCESS
         */
        foreach (['approved', 'rejected'] as $decision) {
            [$tokenId, $secret] = $this->createToken($project);
            [$otherTokenId] = $this->createToken($project);

            // The device shows its code and listens, as a guest
            $device = $this->getWebsocket(['qrTokens.' . $tokenId], $headers, $project['$id']);
            $connected = \json_decode($device->receive(), true);
            $this->assertSame('connected', $connected['type'], \json_encode($connected));
            $this->assertSame(['qrTokens.' . $tokenId], $connected['data']['channels']);
            $this->assertNull($connected['data']['user']);

            // The same, filtered by action like any other channel
            $filtered = $this->getWebsocket(['qrTokens.' . $tokenId . '.update'], $headers, $project['$id']);
            $connected = \json_decode($filtered->receive(), true);
            $this->assertSame('connected', $connected['type'], \json_encode($connected));

            // Another guest of the project, who does not know the token ID
            $bystander = $this->getWebsocket(['qrTokens', 'qrTokens.update', 'qrTokens.' . $otherTokenId, 'account'], $headers, $project['$id']);
            $connected = \json_decode($bystander->receive(), true);
            $this->assertSame('connected', $connected['type'], \json_encode($connected));

            $this->updateStatus($project, $session, $tokenId, $decision);

            $frame = $device->receive();
            $event = \json_decode($frame, true);
            $this->assertSame('event', $event['type'], $frame);
            $this->assertSame(['qrTokens.' . $tokenId, 'qrTokens.' . $tokenId . '.update'], $event['data']['channels']);
            $this->assertContains('qrTokens.' . $tokenId . '.update', $event['data']['events']);
            // Anyone who saw the code can listen too, so the event does not say who decided
            $this->assertSame(['tokenId' => $tokenId, 'status' => $decision], $event['data']['payload']);
            $this->assertStringNotContainsString($user['$id'], (string) $frame);
            $this->assertStringNotContainsString($secret, (string) $frame);

            $event = \json_decode($filtered->receive(), true);
            $this->assertSame('event', $event['type'], \json_encode($event));
            $this->assertSame(['tokenId' => $tokenId, 'status' => $decision], $event['data']['payload']);

            // The device acts on the event right away, without asking for the status
            $signedIn = $this->client->call(Client::METHOD_POST, '/account/sessions/token', $this->getGuestHeaders($project), [
                'tokenId' => $tokenId,
                'secret' => $secret,
            ]);
            if ($decision === 'approved') {
                $this->assertSame(201, $signedIn['headers']['status-code'], \json_encode($signedIn['body']));
                $this->assertSame($user['$id'], $signedIn['body']['userId']);
            } else {
                $this->assertSame(401, $signedIn['headers']['status-code']);
            }

            /**
             * Test for FAILURE
             */
            // A refused second decision is not announced
            $response = $this->client->call(Client::METHOD_PATCH, '/account/tokens/qr/' . $tokenId . '/status', $this->getSessionHeaders($project, $session), [
                'status' => 'approved',
            ]);
            $this->assertSame(401, $response['headers']['status-code']);

            foreach (['device' => $device, 'filtered' => $filtered, 'bystander' => $bystander] as $name => $client) {
                try {
                    $this->fail($name . ' received ' . $client->receive());
                } catch (TimeoutException) {
                    $client->close();
                }
            }
        }
    }

    public function testGetQRToken(): void
    {
        $project = $this->getProject(true);
        [, $session] = $this->createUserWithSession($project);
        [$tokenId] = $this->createToken($project);

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_GET, '/account/tokens/qr/' . $tokenId, $this->getGuestHeaders($project));

        $this->assertSame(401, $response['headers']['status-code']);
        $this->assertSame('general_unauthorized_scope', $response['body']['type']);

        $response = $this->client->call(Client::METHOD_GET, '/account/tokens/qr/' . Id::unique(), $this->getSessionHeaders($project, $session));

        $this->assertSame(401, $response['headers']['status-code']);
        $this->assertSame('user_invalid_token', $response['body']['type']);

        // A token of another project is unknown here
        $other = $this->getProject(true);
        [, $otherSession] = $this->createUserWithSession($other);
        $response = $this->client->call(Client::METHOD_GET, '/account/tokens/qr/' . $tokenId, $this->getSessionHeaders($other, $otherSession));

        $this->assertSame(401, $response['headers']['status-code']);
        $this->assertSame('user_invalid_token', $response['body']['type']);
    }

    public function testGetQRTokenStatus(): void
    {
        $project = $this->getProject(true);
        [$tokenId, $secret] = $this->createToken($project);

        /**
         * Test for FAILURE
         */
        // A wrong secret and an unknown token answer alike, so the endpoint tells nobody which token IDs exist
        $wrongSecret = $this->client->call(Client::METHOD_GET, '/account/tokens/qr/' . $tokenId . '/status', $this->getGuestHeaders($project), [
            'secret' => \strrev($secret),
        ]);
        $unknownToken = $this->client->call(Client::METHOD_GET, '/account/tokens/qr/' . Id::unique() . '/status', $this->getGuestHeaders($project), [
            'secret' => $secret,
        ]);

        $this->assertSame(401, $wrongSecret['headers']['status-code']);
        $this->assertSame('user_invalid_token', $wrongSecret['body']['type']);
        $this->assertSame($wrongSecret['headers']['status-code'], $unknownToken['headers']['status-code']);
        $this->assertSame($wrongSecret['body']['type'], $unknownToken['body']['type']);
        $this->assertSame($wrongSecret['body']['message'], $unknownToken['body']['message']);

        $response = $this->client->call(Client::METHOD_GET, '/account/tokens/qr/' . $tokenId . '/status', $this->getGuestHeaders($project));

        $this->assertSame(400, $response['headers']['status-code']);
        $this->assertSame('general_argument_invalid', $response['body']['type']);

        // The secret of one token reads no other token
        [$otherTokenId] = $this->createToken($project);
        $response = $this->client->call(Client::METHOD_GET, '/account/tokens/qr/' . $otherTokenId . '/status', $this->getGuestHeaders($project), [
            'secret' => $secret,
        ]);

        $this->assertSame(401, $response['headers']['status-code']);
        $this->assertSame('user_invalid_token', $response['body']['type']);
    }

    public function testUpdateQRTokenStatus(): void
    {
        $project = $this->getProject(true);
        [$user, $session] = $this->createUserWithSession($project);
        [$tokenId, $secret] = $this->createToken($project);
        $statusPath = '/account/tokens/qr/' . $tokenId . '/status';

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_PATCH, $statusPath, $this->getGuestHeaders($project), [
            'status' => 'approved',
        ]);

        $this->assertSame(401, $response['headers']['status-code']);
        $this->assertSame('general_unauthorized_scope', $response['body']['type']);

        // Only a decision is accepted: the other statuses are never set by a client
        foreach (['pending', 'expired', 'APPROVED', 'maybe', ''] as $value) {
            $response = $this->client->call(Client::METHOD_PATCH, $statusPath, $this->getSessionHeaders($project, $session), [
                'status' => $value,
            ]);

            $this->assertSame(400, $response['headers']['status-code'], $value);
            $this->assertSame('general_argument_invalid', $response['body']['type'], $value);
        }

        $response = $this->client->call(Client::METHOD_PATCH, $statusPath, $this->getSessionHeaders($project, $session));

        $this->assertSame(400, $response['headers']['status-code']);
        $this->assertSame('general_argument_invalid', $response['body']['type']);

        $response = $this->client->call(Client::METHOD_PATCH, '/account/tokens/qr/' . Id::unique() . '/status', $this->getSessionHeaders($project, $session), [
            'status' => 'approved',
        ]);

        $this->assertSame(401, $response['headers']['status-code']);
        $this->assertSame('user_invalid_token', $response['body']['type']);

        // None of the refused requests decided anything
        $status = $this->client->call(Client::METHOD_GET, $statusPath, $this->getGuestHeaders($project), ['secret' => $secret]);
        $this->assertSame('pending', $status['body']['status']);

        // The approval is final, for the user who approved and for everyone else
        $this->updateStatus($project, $session, $tokenId, 'approved');
        [, $otherSession] = $this->createUserWithSession($project);

        foreach ([$session, $otherSession] as $index => $cookie) {
            foreach (['approved', 'rejected'] as $decision) {
                $response = $this->client->call(Client::METHOD_PATCH, $statusPath, $this->getSessionHeaders($project, $cookie), [
                    'status' => $decision,
                ]);

                $this->assertSame(401, $response['headers']['status-code'], $index . ' ' . $decision);
                $this->assertSame('user_invalid_token', $response['body']['type'], $index . ' ' . $decision);
            }
        }

        $status = $this->client->call(Client::METHOD_GET, $statusPath, $this->getGuestHeaders($project), ['secret' => $secret]);
        $this->assertSame(['tokenId' => $tokenId, 'status' => 'approved', 'userId' => $user['$id']], $status['body']);
    }

    public function testConcurrentDecisionsDecideOnce(): void
    {
        $project = $this->getProject(true);
        [$first, $firstSession] = $this->createUserWithSession($project);
        [$second, $secondSession] = $this->createUserWithSession($project);
        [$tokenId, $secret] = $this->createToken($project);
        $statusPath = '/account/tokens/qr/' . $tokenId . '/status';

        // Two users approve and one rejects, all at once
        $responses = $this->client->callConcurrently([
            [Client::METHOD_PATCH, $statusPath, $this->getSessionHeaders($project, $firstSession), ['status' => 'approved']],
            [Client::METHOD_PATCH, $statusPath, $this->getSessionHeaders($project, $secondSession), ['status' => 'approved']],
            [Client::METHOD_PATCH, $statusPath, $this->getSessionHeaders($project, $firstSession), ['status' => 'rejected']],
            [Client::METHOD_PATCH, $statusPath, $this->getSessionHeaders($project, $secondSession), ['status' => 'approved']],
            [Client::METHOD_PATCH, $statusPath, $this->getSessionHeaders($project, $firstSession), ['status' => 'approved']],
        ]);

        $statuses = \array_map(fn (array $response) => $response['headers']['status-code'], $responses);
        $decided = \array_values(\array_filter($responses, fn (array $response) => $response['headers']['status-code'] === 200));
        $this->assertCount(1, $decided, \json_encode($statuses));
        $this->assertCount(4, \array_filter($statuses, fn (int $status) => $status === 401), \json_encode($statuses));

        // Whatever won is what everyone reads from then on
        $status = $this->client->call(Client::METHOD_GET, $statusPath, $this->getGuestHeaders($project), ['secret' => $secret]);
        $this->assertSame($decided[0]['body']['status'], $status['body']['status']);

        $signedIn = $this->client->call(Client::METHOD_POST, '/account/sessions/token', $this->getGuestHeaders($project), [
            'tokenId' => $tokenId,
            'secret' => $secret,
        ]);

        if ($status['body']['status'] === 'rejected') {
            $this->assertSame('', $status['body']['userId']);
            $this->assertSame(401, $signedIn['headers']['status-code']);

            return;
        }

        $this->assertContains($status['body']['userId'], [$first['$id'], $second['$id']]);
        $this->assertSame(201, $signedIn['headers']['status-code'], \json_encode($signedIn['body']));
        $this->assertSame($status['body']['userId'], $signedIn['body']['userId']);
    }

    public function testConcurrentTokenExchangeCreatesOneSession(): void
    {
        $project = $this->getProject(true);
        [$user, $session] = $this->createUserWithSession($project);
        [$tokenId, $secret] = $this->createToken($project);
        $this->updateStatus($project, $session, $tokenId, 'approved');

        $responses = $this->client->callConcurrently(\array_fill(0, 5, [
            Client::METHOD_POST,
            '/account/sessions/token',
            $this->getGuestHeaders($project),
            ['tokenId' => $tokenId, 'secret' => $secret],
        ]));

        $statuses = \array_map(fn (array $response) => $response['headers']['status-code'], $responses);
        $this->assertCount(1, \array_filter($statuses, fn (int $status) => $status === 201), \json_encode($statuses));

        $sessions = $this->client->call(Client::METHOD_GET, '/users/' . $user['$id'] . '/sessions', $this->getServerHeaders($project));
        $this->assertSame(200, $sessions['headers']['status-code']);
        $this->assertCount(1, \array_filter($sessions['body']['sessions'], fn (array $session) => $session['provider'] === 'qr'));
    }

    /**
     * The approving device already holds the second factor, so the new session does not owe the challenge again.
     */
    public function testQRTokenCarriesMfa(): void
    {
        $project = $this->getProject(true);
        [$user, $session] = $this->createUserWithSession($project);
        $headers = $this->getSessionHeaders($project, $session);
        $recoveryCodes = $this->enableMfa($project, $user, $session);

        [$tokenId, $secret] = $this->createToken($project);

        /**
         * Test for FAILURE
         */
        // A session that still owes its own second factor approves nothing
        $response = $this->client->call(Client::METHOD_PATCH, '/account/tokens/qr/' . $tokenId . '/status', $headers, ['status' => 'approved']);

        $this->assertSame(401, $response['headers']['status-code']);
        $this->assertSame('user_more_factors_required', $response['body']['type']);

        /**
         * Test for SUCCESS
         */
        $this->completeMfa($project, $session, $recoveryCodes[0]);
        $this->updateStatus($project, $session, $tokenId, 'approved');

        $signedIn = $this->exchange($project, $tokenId, $secret);
        $this->assertSame(['qr', 'mfa'], $signedIn['body']['factors']);
        $newHeaders = $this->getSessionHeaders($project, $signedIn['cookies']['a_session_' . $project['$id']]);

        $account = $this->client->call(Client::METHOD_GET, '/account', $newHeaders);

        $this->assertSame(200, $account['headers']['status-code'], \json_encode($account['body']));
        $this->assertSame($user['$id'], $account['body']['$id']);

        /**
         * Test for FAILURE
         */
        // Nothing was verified on this device, so it cannot change how the account is protected
        $this->assertSame('', $signedIn['body']['mfaUpdatedAt']);
        $response = $this->client->call(Client::METHOD_PATCH, '/account/mfa/recovery-codes', $newHeaders);

        $this->assertSame(401, $response['headers']['status-code']);
        $this->assertSame('user_challenge_required', $response['body']['type']);
    }

    /**
     * MFA is carried over only from a session that passed it, and only by a caller that holds that session.
     */
    public function testQRTokenDoesNotCarryMfa(): void
    {
        $project = $this->getProject(true);
        [$user, $session] = $this->createUserWithSession($project);

        // Approved before the user turned MFA on: the new session owes the challenge like the approving one
        [$tokenId, $secret] = $this->createToken($project);
        $this->updateStatus($project, $session, $tokenId, 'approved');
        $signedIn = $this->exchange($project, $tokenId, $secret);
        $this->assertSame(['qr'], $signedIn['body']['factors']);

        $recoveryCodes = $this->enableMfa($project, $user, $session);
        $this->assertOwesChallenge($project, $signedIn);

        // A JWT names the session without holding it
        $this->completeMfa($project, $session, $recoveryCodes[0]);
        $jwt = $this->client->call(Client::METHOD_POST, '/account/jwts', $this->getSessionHeaders($project, $session));
        $this->assertSame(201, $jwt['headers']['status-code'], \json_encode($jwt['body']));

        [$tokenId, $secret] = $this->createToken($project);
        $response = $this->client->call(Client::METHOD_PATCH, '/account/tokens/qr/' . $tokenId . '/status', \array_merge($this->getGuestHeaders($project), [
            'x-appwrite-jwt' => $jwt['body']['jwt'],
        ]), ['status' => 'approved']);
        $this->assertSame(200, $response['headers']['status-code'], \json_encode($response['body']));

        $signedIn = $this->exchange($project, $tokenId, $secret);
        $this->assertSame(['qr'], $signedIn['body']['factors']);
        $this->assertOwesChallenge($project, $signedIn);

        // The challenge still settles it
        $newSession = $signedIn['cookies']['a_session_' . $project['$id']];
        $this->completeMfa($project, $newSession, $recoveryCodes[1]);
        $account = $this->client->call(Client::METHOD_GET, '/account', $this->getSessionHeaders($project, $newSession));

        $this->assertSame(200, $account['headers']['status-code']);
        $this->assertSame($user['$id'], $account['body']['$id']);
    }

    /**
     * QR tokens share a collection with MFA and passkey challenges: the ID of one is worthless to the others.
     */
    public function testOtherChallenges(): void
    {
        $project = $this->getProject(true);
        [$user, $session] = $this->createUserWithSession($project);
        $headers = $this->getSessionHeaders($project, $session);
        $recoveryCodes = $this->enableMfa($project, $user, $session);
        $this->completeMfa($project, $session, $recoveryCodes[0]);

        // Passkeys need a relying party, a web platform of its domain, and the method turned on
        foreach ([
            [Client::METHOD_PATCH, '/project/policies/passkey', ['rpId' => 'localhost'], 200],
            [Client::METHOD_POST, '/project/platforms/web', ['platformId' => Id::unique(), 'name' => 'localhost', 'hostname' => 'localhost'], 201],
            [Client::METHOD_PATCH, '/project/auth-methods/passkey', ['enabled' => true], 200],
        ] as [$method, $path, $params, $code]) {
            $response = $this->client->call($method, $path, $this->getServerHeaders($project), $params);
            $this->assertSame($code, $response['headers']['status-code'], \json_encode($response['body']));
        }

        [$pendingId, $pendingSecret] = $this->createToken($project);
        [$approvedId, $approvedSecret] = $this->createToken($project);
        $this->updateStatus($project, $session, $approvedId, 'approved');

        /**
         * Test for FAILURE
         */
        // A QR token completes no MFA challenge, not even one its owner approved, and no passkey sign-in
        foreach ([[$pendingId, $pendingSecret], [$approvedId, $approvedSecret]] as [$tokenId, $secret]) {
            foreach ([$secret, $recoveryCodes[1]] as $otp) {
                $response = $this->client->call(Client::METHOD_PUT, '/account/mfa/challenges', $headers, [
                    'challengeId' => $tokenId,
                    'otp' => $otp,
                ]);

                $this->assertSame(401, $response['headers']['status-code']);
                $this->assertSame('user_invalid_token', $response['body']['type']);
            }

            $response = $this->client->call(Client::METHOD_PUT, '/account/tokens/passkey', $this->getGuestHeaders($project), [
                'challengeId' => $tokenId,
                'credential' => ['id' => 'AAAA', 'type' => 'public-key'],
            ]);

            $this->assertSame(401, $response['headers']['status-code']);
            $this->assertSame('user_invalid_token', $response['body']['type']);
        }

        // An MFA or a passkey challenge is no QR token: it answers like an unknown ID, for its owner too
        $mfa = $this->client->call(Client::METHOD_POST, '/account/mfa/challenges', $headers, ['factor' => 'recoveryCode']);
        $this->assertSame(201, $mfa['headers']['status-code'], \json_encode($mfa['body']));
        $passkey = $this->client->call(Client::METHOD_POST, '/account/tokens/passkey', $this->getGuestHeaders($project));
        $this->assertSame(201, $passkey['headers']['status-code'], \json_encode($passkey['body']));

        foreach ([$mfa['body']['$id'], $passkey['body']['$id']] as $challengeId) {
            $path = '/account/tokens/qr/' . $challengeId;
            $responses = [
                $this->client->call(Client::METHOD_GET, $path, $headers),
                $this->client->call(Client::METHOD_GET, $path . '/status', $this->getGuestHeaders($project), ['secret' => $pendingSecret]),
                $this->client->call(Client::METHOD_PATCH, $path . '/status', $headers, ['status' => 'approved']),
                $this->client->call(Client::METHOD_PATCH, $path . '/status', $headers, ['status' => 'rejected']),
            ];

            foreach ($responses as $response) {
                $this->assertSame(401, $response['headers']['status-code']);
                $this->assertSame('user_invalid_token', $response['body']['type']);
            }
        }

        /**
         * Test for SUCCESS
         */
        // Nothing above spent or decided anything
        $response = $this->client->call(Client::METHOD_PUT, '/account/mfa/challenges', $headers, [
            'challengeId' => $mfa['body']['$id'],
            'otp' => $recoveryCodes[1],
        ]);
        $this->assertSame(200, $response['headers']['status-code'], \json_encode($response['body']));

        $this->assertSame(['qr', 'mfa'], $this->exchange($project, $approvedId, $approvedSecret)['body']['factors']);
        $this->updateStatus($project, $session, $pendingId, 'approved');
        $this->exchange($project, $pendingId, $pendingSecret);
    }

    /**
     * Anyone can send any user agent: what the token has no room for, or cannot hold, is dropped.
     */
    public function testUserAgent(): void
    {
        $project = $this->getProject(true);
        [, $session] = $this->createUserWithSession($project);

        foreach ([self::USER_AGENT . \str_repeat(' Extra/1.0', 1400), self::USER_AGENT . " Caf\xE9/1.0"] as $userAgent) {
            $token = $this->client->call(Client::METHOD_POST, '/account/tokens/qr', \array_merge($this->getGuestHeaders($project), [
                'user-agent' => $userAgent,
            ]), ['url' => self::URL]);

            $this->assertSame(201, $token['headers']['status-code'], \json_encode($token['body']));
            $this->assertSame('Chrome', $token['body']['clientName']);

            $details = $this->client->call(Client::METHOD_GET, '/account/tokens/qr/' . $token['body']['$id'], $this->getSessionHeaders($project, $session));

            $this->assertSame(200, $details['headers']['status-code'], \json_encode($details['body']));
            $this->assertSame('Chrome', $details['body']['clientName']);
            $this->assertSame('Mac', $details['body']['osName']);
        }
    }

    public function testToggleOff(): void
    {
        $project = $this->getProject(true);
        [$user, $session] = $this->createUserWithSession($project);
        [$tokenId, $secret] = $this->createToken($project);
        $statusPath = '/account/tokens/qr/' . $tokenId . '/status';

        $response = $this->client->call(Client::METHOD_PATCH, '/project/auth-methods/qr', $this->getServerHeaders($project), [
            'enabled' => false,
        ]);

        $this->assertSame(200, $response['headers']['status-code'], \json_encode($response['body']));
        $methods = \array_column($response['body']['authMethods'], 'enabled', '$id');
        $this->assertFalse($methods['qr']);

        /**
         * Test for FAILURE
         */
        $requests = [
            'create' => [Client::METHOD_POST, '/account/tokens/qr', $this->getGuestHeaders($project), ['url' => self::URL]],
            'status' => [Client::METHOD_GET, $statusPath, $this->getGuestHeaders($project), ['secret' => $secret]],
            'get' => [Client::METHOD_GET, '/account/tokens/qr/' . $tokenId, $this->getSessionHeaders($project, $session), []],
            'update' => [Client::METHOD_PATCH, $statusPath, $this->getSessionHeaders($project, $session), ['status' => 'approved']],
        ];
        foreach ($requests as $case => [$method, $path, $headers, $params]) {
            $response = $this->client->call($method, $path, $headers, $params);

            $this->assertSame(501, $response['headers']['status-code'], $case);
            $this->assertSame('user_auth_method_unsupported', $response['body']['type'], $case);
            $this->assertSame('QR code authentication is disabled for this project', $response['body']['message'], $case);
        }

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_PATCH, '/project/auth-methods/qr', $this->getServerHeaders($project), [
            'enabled' => true,
        ]);

        $this->assertSame(200, $response['headers']['status-code']);
        $methods = \array_column($response['body']['authMethods'], 'enabled', '$id');
        $this->assertTrue($methods['qr']);

        // The token created before the method was turned off was not decided meanwhile
        $status = $this->client->call(Client::METHOD_GET, $statusPath, $this->getGuestHeaders($project), ['secret' => $secret]);
        $this->assertSame(200, $status['headers']['status-code']);
        $this->assertSame('pending', $status['body']['status']);

        $this->updateStatus($project, $session, $tokenId, 'approved');
        $signedIn = $this->client->call(Client::METHOD_POST, '/account/sessions/token', $this->getGuestHeaders($project), [
            'tokenId' => $tokenId,
            'secret' => $secret,
        ]);

        $this->assertSame(201, $signedIn['headers']['status-code'], \json_encode($signedIn['body']));
        $this->assertSame($user['$id'], $signedIn['body']['userId']);

        [$newTokenId] = $this->createToken($project);
        $this->assertNotSame($tokenId, $newTokenId);
    }

    /**
     * @return array{string, string} the token ID and its secret
     */
    private function createToken(array $project): array
    {
        $token = $this->client->call(Client::METHOD_POST, '/account/tokens/qr', $this->getGuestHeaders($project), [
            'url' => self::URL,
        ]);
        $this->assertSame(201, $token['headers']['status-code'], \json_encode($token['body']));

        return [$token['body']['$id'], $token['body']['secret']];
    }

    private function updateStatus(array $project, string $session, string $tokenId, string $status): void
    {
        $response = $this->client->call(Client::METHOD_PATCH, '/account/tokens/qr/' . $tokenId . '/status', $this->getSessionHeaders($project, $session), [
            'status' => $status,
        ]);
        $this->assertSame(200, $response['headers']['status-code'], \json_encode($response['body']));
        $this->assertSame($status, $response['body']['status']);
    }

    /**
     * @return array<string, mixed> the response that creates the session
     */
    private function exchange(array $project, string $tokenId, string $secret): array
    {
        $response = $this->client->call(Client::METHOD_POST, '/account/sessions/token', $this->getGuestHeaders($project), [
            'tokenId' => $tokenId,
            'secret' => $secret,
        ]);
        $this->assertSame(201, $response['headers']['status-code'], \json_encode($response['body']));

        return $response;
    }

    private function assertOwesChallenge(array $project, array $signedIn): void
    {
        $account = $this->client->call(Client::METHOD_GET, '/account', $this->getSessionHeaders($project, $signedIn['cookies']['a_session_' . $project['$id']]));
        $this->assertSame(401, $account['headers']['status-code']);
        $this->assertSame('user_more_factors_required', $account['body']['type']);
    }

    /**
     * @return array<string> recovery codes, each of which completes one challenge
     */
    private function enableMfa(array $project, array $user, string $session): array
    {
        $codes = $this->client->call(Client::METHOD_POST, '/account/mfa/recovery-codes', $this->getSessionHeaders($project, $session));
        $this->assertSame(201, $codes['headers']['status-code'], \json_encode($codes['body']));

        // A verified email is a second factor the account can be asked for
        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $user['$id'] . '/verification', $this->getServerHeaders($project), [
            'emailVerification' => true,
        ]);
        $this->assertSame(200, $response['headers']['status-code']);
        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $user['$id'] . '/mfa', $this->getServerHeaders($project), [
            'mfa' => true,
        ]);
        $this->assertSame(200, $response['headers']['status-code']);

        return $codes['body']['recoveryCodes'];
    }

    private function completeMfa(array $project, string $session, string $recoveryCode): void
    {
        $challenge = $this->client->call(Client::METHOD_POST, '/account/mfa/challenges', $this->getSessionHeaders($project, $session), [
            'factor' => 'recoveryCode',
        ]);
        $this->assertSame(201, $challenge['headers']['status-code'], \json_encode($challenge['body']));

        $response = $this->client->call(Client::METHOD_PUT, '/account/mfa/challenges', $this->getSessionHeaders($project, $session), [
            'challengeId' => $challenge['body']['$id'],
            'otp' => $recoveryCode,
        ]);
        $this->assertSame(200, $response['headers']['status-code'], \json_encode($response['body']));
    }

    /**
     * @return array{array<string, mixed>, string}
     */
    private function createUserWithSession(array $project): array
    {
        $email = \uniqid('qr.', true) . \bin2hex(\random_bytes(4)) . '@localhost.test';

        $user = $this->client->call(Client::METHOD_POST, '/account', $this->getGuestHeaders($project), [
            'userId' => Id::unique(),
            'email' => $email,
            'password' => 'password',
            'name' => 'QR User',
        ]);
        $this->assertSame(201, $user['headers']['status-code']);

        $session = $this->client->call(Client::METHOD_POST, '/account/sessions/email', $this->getGuestHeaders($project), [
            'email' => $email,
            'password' => 'password',
        ]);
        $this->assertSame(201, $session['headers']['status-code']);

        return [$user['body'], $session['cookies']['a_session_' . $project['$id']]];
    }

    /**
     * @return array<string, string>
     */
    private function getServerHeaders(array $project): array
    {
        return [
            'content-type' => 'application/json',
            'x-appwrite-project' => $project['$id'],
            'x-appwrite-key' => $project['apiKey'],
        ];
    }

    /**
     * @return array<string, string>
     */
    private function getGuestHeaders(array $project): array
    {
        return [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $project['$id'],
        ];
    }

    /**
     * @return array<string, string>
     */
    private function getSessionHeaders(array $project, string $session): array
    {
        return \array_merge($this->getGuestHeaders($project), [
            'cookie' => 'a_session_' . $project['$id'] . '=' . $session,
        ]);
    }
}
