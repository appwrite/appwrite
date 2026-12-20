<?php

declare(strict_types=1);

namespace Tests\E2E\Services;

use Tests\E2E\Client;
use Tests\E2E\Scopes\ProjectCustom;
use Tests\E2E\Scopes\Scope;
use Tests\E2E\Scopes\SideServer;
use Utopia\Database\Id;
use Utopia\Database\Query;
use Utopia\System\System;

final class SerializerRustCustomServerTest extends Scope
{
    use ProjectCustom;
    use SideServer;

    private Client $php;
    private Client $rust;
    private array $headers;

    protected function setUp(): void
    {
        parent::setUp();

        $endpoint = System::getEnv('_APP_E2E_RUST_ENDPOINT', '');
        if ($endpoint === '') {
            $this->markTestSkipped('Requires the Rust API');
        }

        $this->php = (new Client())->setEndpoint('http://appwrite/v1');
        $this->rust = (new Client())->setEndpoint($endpoint);
        $this->headers = [
            'host' => \parse_url($this->endpoint, PHP_URL_HOST),
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ];
    }

    private function compare(array $headers, string $route, array $params = []): mixed
    {
        // Compare before decoding so key order, number spelling and escaping stay observable.
        $reference = $this->php->call(Client::METHOD_GET, $route, $headers, $params, decode: false, followRedirects: false);
        $actual = $this->rust->call(Client::METHOD_GET, $route, $headers + ['x-appwrite-fallback' => '1'], $params, decode: false, followRedirects: false);
        $this->assertSame(200, $reference['headers']['status-code'], $route);
        $this->assertSame(200, $actual['headers']['status-code'], $route);
        $this->assertSame(0, \strcmp($reference['body'], $actual['body']), "Response bytes differ for $route");

        return \json_decode($reference['body'], flags: JSON_THROW_ON_ERROR);
    }

    /** Users has no PHP routes to compare with: its bytes are the Users suite's to check. */
    public function testTeamBytes(): void
    {
        $headers = $this->headers + $this->getHeaders();
        $id = Id::unique();
        $path = "/teams/$id";
        $create = $this->php->call(Client::METHOD_POST, '/teams', $headers, ['teamId' => $id, 'name' => 'Café / "test"']);
        $this->assertSame(201, $create['headers']['status-code']);

        $empty = $this->compare($headers, "$path/prefs");
        $this->assertTrue($empty instanceof \stdClass && (array) $empty === []);
        $prefs = ['z' => 7, 'a' => 1.25, 'missing' => null, 'items' => [], 'text' => "Café / \"test\"\\\n"];
        $write = $this->php->call(Client::METHOD_PUT, "$path/prefs", $headers, ['prefs' => $prefs]);
        $this->assertSame(200, $write['headers']['status-code']);
        $stored = $this->compare($headers, "$path/prefs");
        foreach ($prefs as $name => $value) {
            $this->assertTrue(\property_exists($stored, $name) && $stored->{$name} === $value, "Fixture changed at $name");
        }
        $this->assertSame($id, $this->compare($headers, $path)->{'$id'});
        $list = $this->compare($headers, '/teams', ['queries' => [Query::equal('$id', [$id])->toString()]]);
        $this->assertSame([$id], \array_column($list->teams, '$id'));
    }

    public function testAccountBytes(): void
    {
        $user = $this->getUser(true);
        $project = $this->headers['x-appwrite-project'];
        $headers = $this->headers + ['cookie' => "a_session_$project=" . $user['session']];

        $this->assertSame($user['$id'], $this->compare($headers, '/account')->{'$id'});
        $this->assertInstanceOf(\stdClass::class, $this->compare($headers, '/account/prefs'));
        $current = $this->compare($headers, '/account/sessions/current');
        $this->assertSame($user['sessionId'], $current->{'$id'});
        $sessions = $this->compare($headers, '/account/sessions');
        $this->assertSame([$user['sessionId']], \array_column($sessions->sessions, '$id'));
    }

    public function testMembershipBytes(): void
    {
        $headers = $this->headers + $this->getHeaders();
        $teamId = Id::unique();
        $team = $this->php->call(Client::METHOD_POST, '/teams', $headers, [
            'teamId' => $teamId,
            'name' => 'Member fixtures',
        ]);
        $this->assertSame(201, $team['headers']['status-code']);
        $path = "/teams/$teamId/memberships";
        $member = $this->php->call(Client::METHOD_POST, $path, $headers, [
            'email' => Id::unique() . '@localhost.test',
            'roles' => ['admin', 'editor'],
        ]);
        $this->assertSame(201, $member['headers']['status-code']);
        $id = $member['body']['$id'];
        $this->assertSame($id, $this->compare($headers, "$path/$id")->{'$id'});
        $list = $this->compare($headers, $path);
        $this->assertSame([$id], \array_column($list->memberships, '$id'));
    }

    public function testTopicBytes(): void
    {
        $headers = $this->headers + $this->getHeaders();
        $id = Id::unique();
        $create = $this->php->call(Client::METHOD_POST, '/messaging/topics', $headers, [
            'topicId' => $id,
            'name' => 'Café / "test"',
        ]);
        $this->assertSame(201, $create['headers']['status-code']);
        $this->assertSame($id, $this->compare($headers, "/messaging/topics/$id")->{'$id'});
        $list = $this->compare($headers, '/messaging/topics', ['queries' => [Query::equal('$id', [$id])->toString()]]);
        $this->assertSame([$id], \array_column($list->topics, '$id'));
        $subscribers = $this->compare($headers, "/messaging/topics/$id/subscribers");
        $this->assertSame([], $subscribers->subscribers);

        $targetId = $this->emailTarget($headers);

        $subscriberId = Id::unique();
        $path = "/messaging/topics/$id/subscribers";
        $subscriber = $this->php->call(Client::METHOD_POST, $path, $headers, [
            'subscriberId' => $subscriberId,
            'targetId' => $targetId,
        ]);
        $this->assertSame(201, $subscriber['headers']['status-code']);
        $this->assertSame($subscriberId, $this->compare($headers, "$path/$subscriberId")->{'$id'});
        $populated = $this->compare($headers, $path);
        $this->assertSame([$subscriberId], \array_column($populated->subscribers, '$id'));
    }

    public function testDraftBytes(): void
    {
        $headers = $this->headers + $this->getHeaders();
        $targetId = $this->emailTarget($headers);
        $id = Id::unique();
        $draft = $this->php->call(Client::METHOD_POST, '/messaging/messages/email', $headers, [
            'messageId' => $id,
            'targets' => [$targetId],
            'subject' => 'Draft "example"',
            'content' => "Café / draft\n",
            'draft' => true,
        ]);
        $this->assertSame(201, $draft['headers']['status-code']);
        $this->assertSame('draft', $this->compare($headers, "/messaging/messages/$id")->status);
        $list = $this->compare($headers, '/messaging/messages', ['queries' => [Query::equal('$id', [$id])->toString()]]);
        $this->assertSame([$id], \array_column($list->messages, '$id'));
        $targets = $this->compare($headers, "/messaging/messages/$id/targets");
        $this->assertSame([$targetId], \array_column($targets->targets, '$id'));
    }

    public function testProviderBytes(): void
    {
        $headers = $this->headers + $this->getHeaders();
        $id = Id::unique();
        $provider = $this->php->call(Client::METHOD_POST, '/messaging/providers/smtp', $headers, [
            'providerId' => $id,
            'name' => 'Disabled fixture',
            'host' => 'smtp.example.invalid',
            'port' => 587,
            'fromEmail' => 'sender@example.com',
            'enabled' => false,
        ]);
        $this->assertSame(201, $provider['headers']['status-code']);
        $this->assertFalse($this->compare($headers, "/messaging/providers/$id")->enabled);
        $list = $this->compare($headers, '/messaging/providers', ['queries' => [Query::equal('$id', [$id])->toString()]]);
        $this->assertSame([$id], \array_column($list->providers, '$id'));
    }

    /** The email target of a new user, created on the Rust API: Users has no PHP routes. */
    private function emailTarget(array $headers): string
    {
        $userId = Id::unique();
        $user = $this->rust->call(Client::METHOD_POST, '/users', $headers, [
            'userId' => $userId,
            'email' => $userId . '@localhost.test',
            'name' => 'Topic subscriber',
        ]);
        $this->assertSame(201, $user['headers']['status-code']);

        return $user['body']['targets'][0]['$id'];
    }
}
