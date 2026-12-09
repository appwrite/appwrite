<?php

declare(strict_types=1);

namespace Tests\Unit\Platform\Modules\Databases;

use Appwrite\Extend\Exception;
use Appwrite\Platform\Modules\Databases\Pool;
use PHPUnit\Framework\TestCase;
use Utopia\Config\Config;

final class PoolTest extends TestCase
{
    private const array VARIABLES = [
        '_APP_DATABASE_DOCUMENTSDB_KEYS',
        '_APP_DATABASE_DOCUMENTSDB_OVERRIDE',
        '_APP_DATABASE_SHARED_NAMESPACE',
        '_APP_DATABASE_VECTORSDB_KEYS',
        '_APP_DATABASE_VECTORSDB_OVERRIDE',
    ];

    /** @var array<string, mixed> */
    private array $params;

    /** @var array<string, string|false> */
    private array $variables = [];

    protected function setUp(): void
    {
        $this->params = Config::$params;

        foreach (self::VARIABLES as $variable) {
            $this->variables[$variable] = \getenv($variable);
            \putenv($variable);
        }
    }

    protected function tearDown(): void
    {
        Config::$params = $this->params;

        foreach ($this->variables as $variable => $value) {
            \putenv($value === false ? $variable : $variable . '=' . $value);
        }
    }

    public function testReturnsProjectDatabaseForTablesDB(): void
    {
        $dsn = 'mysql://project?database=appwrite';

        $this->assertSame($dsn, Pool::dsn('tablesdb', 'default', $dsn));
    }

    public function testRejectsEmptyProjectDatabaseForTablesDB(): void
    {
        $this->expectException(Exception::class);
        $this->expectExceptionMessage('Project database DSN is required for tablesdb databases');

        Pool::dsn('tablesdb', 'default', null);
    }

    public function testSelectsDocumentsDatabasePool(): void
    {
        Config::setParam('pools-documentsdb', ['documents']);

        $this->assertSame(
            'appwrite://documents?database=appwrite&namespace=_projects',
            Pool::dsn('documentsdb', 'default', 'appwrite://project?database=appwrite&namespace=_projects')
        );
    }

    public function testSelectsVectorsDatabasePool(): void
    {
        Config::setParam('pools-vectorsdb', ['vectors']);

        $this->assertSame(
            'appwrite://vectors?database=appwrite&namespace=_projects',
            Pool::dsn('vectorsdb', 'default', null)
        );
    }

    public function testSelectsPoolRegardlessOfProjectDatabase(): void
    {
        Config::setParam('pools-documentsdb', ['documents']);

        $this->assertSame(
            'appwrite://documents?database=appwrite&namespace=_projects',
            Pool::dsn('documentsdb', 'default', 'mysql://project')
        );
    }

    public function testHonoursNamespaceOverride(): void
    {
        Config::setParam('pools-vectorsdb', ['vectors']);
        \putenv('_APP_DATABASE_SHARED_NAMESPACE=tenant');

        $this->assertSame(
            'appwrite://vectors?database=appwrite&namespace=tenant',
            Pool::dsn('vectorsdb', 'default', null)
        );
    }

    public function testSelectsPoolForRegion(): void
    {
        Config::setParam('pools-documentsdb', ['default-documents']);
        \putenv('_APP_DATABASE_DOCUMENTSDB_KEYS=fra-documents,nyc-documents');

        $this->assertSame(
            'appwrite://fra-documents?database=appwrite&namespace=_projects',
            Pool::dsn('documentsdb', 'fra', null)
        );
    }

    public function testOverrideTakesPrecedence(): void
    {
        Config::setParam('pools-documentsdb', ['documents-default', 'documents-override']);
        \putenv('_APP_DATABASE_DOCUMENTSDB_OVERRIDE=documents-override');

        $this->assertSame(
            'appwrite://documents-override?database=appwrite&namespace=_projects',
            Pool::dsn('documentsdb', 'default', null)
        );
    }

    public function testRejectsMissingPool(): void
    {
        Config::setParam('pools-vectorsdb', []);

        $this->expectException(Exception::class);
        $this->expectExceptionMessage('No vectorsdb database pool available');

        Pool::dsn('vectorsdb', 'default', null);
    }
}
