<?php

declare(strict_types=1);

namespace Tests\E2E\Services;

use PHPUnit\Framework\Attributes\DataProvider;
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

    public static function models(): \Generator
    {
        yield 'team' => ['teams', 'teamId', Client::METHOD_PUT];
        yield 'user' => ['users', 'userId', Client::METHOD_PATCH];
    }

    #[DataProvider('models')]
    public function testModelBytes(string $collection, string $key, string $update): void
    {
        $endpoint = System::getEnv('_APP_E2E_RUST_ENDPOINT', '');
        if ($endpoint === '') {
            $this->markTestSkipped('Requires the Rust API');
        }

        $php = (new Client())->setEndpoint('http://appwrite/v1');
        $rust = (new Client())->setEndpoint($endpoint);
        $headers = $this->getHeaders() + [
            'host' => \parse_url($this->endpoint, PHP_URL_HOST),
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ];
        $id = Id::unique();
        $path = "/$collection/$id";
        $create = $php->call(Client::METHOD_POST, "/$collection", $headers, [$key => $id, 'name' => 'Café / "test"']);
        $this->assertSame(201, $create['headers']['status-code']);

        // Compare before decoding so key order, number spelling and escaping stay observable.
        $compare = function (string $route, array $params = []) use ($php, $rust, $headers): mixed {
            $reference = $php->call(Client::METHOD_GET, $route, $headers, $params, decode: false, followRedirects: false);
            $actual = $rust->call(Client::METHOD_GET, $route, $headers + ['x-appwrite-fallback' => '1'], $params, decode: false, followRedirects: false);
            $this->assertSame(200, $reference['headers']['status-code'], $route);
            $this->assertSame(200, $actual['headers']['status-code'], $route);
            $this->assertSame(0, \strcmp($reference['body'], $actual['body']), "Response bytes differ for $route");

            return \json_decode($reference['body'], flags: JSON_THROW_ON_ERROR);
        };

        $empty = $compare("$path/prefs");
        $this->assertTrue($empty instanceof \stdClass && (array) $empty === []);
        $prefs = ['z' => 7, 'a' => 1.25, 'missing' => null, 'items' => [], 'text' => "Café / \"test\"\\\n"];
        $write = $php->call($update, "$path/prefs", $headers, ['prefs' => $prefs]);
        $this->assertSame(200, $write['headers']['status-code']);
        $stored = $compare("$path/prefs");
        foreach ($prefs as $name => $value) {
            $this->assertTrue(\property_exists($stored, $name) && $stored->{$name} === $value, "Fixture changed at $name");
        }
        $this->assertSame($id, $compare($path)->{'$id'});
        $list = $compare("/$collection", ['queries' => [Query::equal('$id', [$id])->toString()]]);
        $this->assertSame([$id], \array_column($list->{$collection}, '$id'));
    }
}
