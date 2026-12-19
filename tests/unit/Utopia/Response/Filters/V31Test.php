<?php

declare(strict_types=1);

namespace Tests\Unit\Utopia\Response\Filters;

use Appwrite\Enums\ProjectAuthMethodId;
use Appwrite\Utopia\Response;
use Appwrite\Utopia\Response\Filters\V31;
use PHPUnit\Framework\TestCase;

final class V31Test extends TestCase
{
    public function testHidesQrFromProject(): void
    {
        $result = (new V31())->parse([
            '$id' => 'project',
            'authMethods' => [
                ['$id' => 'email-password', 'enabled' => true],
                ['$id' => 'qr', 'enabled' => true],
                ['$id' => 'ldap', 'enabled' => false],
            ],
        ], Response::MODEL_PROJECT);

        $this->assertSame([
            '$id' => 'project',
            'authMethods' => [
                ['$id' => 'email-password', 'enabled' => true],
                ['$id' => 'ldap', 'enabled' => false],
            ],
        ], $result);
    }

    public function testHidesQrFromProjectList(): void
    {
        $result = (new V31())->parse([
            'total' => 1,
            'projects' => [['$id' => 'project', 'authMethods' => [['$id' => 'qr', 'enabled' => true], ['$id' => 'passkey', 'enabled' => true]]]],
        ], Response::MODEL_PROJECT_LIST);

        $this->assertSame([['$id' => 'passkey', 'enabled' => true]], $result['projects'][0]['authMethods']);
    }

    /**
     * Migrations read the source project through the bundled PHP SDK, which throws on an ID it does not know.
     */
    public function testKeepsOnlyIdsTheBundledSdkKnows(): void
    {
        $auth = require __DIR__ . '/../../../../../app/config/auth.php';
        $methods = \array_map(fn ($key) => ['$id' => $key, 'enabled' => true], \array_keys($auth));

        $result = (new V31())->parse(['authMethods' => $methods], Response::MODEL_PROJECT);

        $this->assertNotEmpty($result['authMethods']);
        foreach ($result['authMethods'] as $method) {
            $this->assertSame($method['$id'], (string) ProjectAuthMethodId::from($method['$id']));
        }
    }

    public function testLeavesOtherModelsAlone(): void
    {
        $content = ['$id' => 'user', 'authMethods' => [['$id' => 'qr']]];

        $this->assertSame($content, (new V31())->parse($content, Response::MODEL_USER));
    }
}
