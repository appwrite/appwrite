<?php

declare(strict_types=1);

namespace Tests\Unit\Deployment;

use Appwrite\Deployment\Environment;
use PHPUnit\Framework\TestCase;
use Utopia\Database\Database;
use Utopia\Database\Document;

final class EnvironmentTest extends TestCase
{
    public function testEnvironmentOverridesVariables(): void
    {
        $variables = Environment::merge(
            ['DATABASE_URL' => 'user', 'KEPT' => 'user'],
            new Document(['environment' => ['DATABASE_URL' => 'preview', 'APPWRITE_DATABASE_HOST' => 'branch.internal']]),
        );

        $this->assertSame([
            'DATABASE_URL' => 'preview',
            'KEPT' => 'user',
            'APPWRITE_DATABASE_HOST' => 'branch.internal',
        ], $variables);
    }

    public function testPlatformKeysMergedAfterwardsOverrideEnvironment(): void
    {
        $variables = \array_merge(
            Environment::merge([], new Document(['environment' => ['APPWRITE_FUNCTION_API_KEY' => 'forged', 'DATABASE_URL' => 'preview']])),
            ['APPWRITE_FUNCTION_API_KEY' => 'platform'],
        );

        $this->assertSame('platform', $variables['APPWRITE_FUNCTION_API_KEY']);
        $this->assertSame('preview', $variables['DATABASE_URL']);
    }

    public function testPlatformKeysPassedToMergeOverrideEnvironmentAndVariables(): void
    {
        $variables = Environment::merge(
            ['APPWRITE_FUNCTION_DATA' => 'user', 'KEPT' => 'user'],
            new Document(['environment' => ['APPWRITE_FUNCTION_TRIGGER' => 'forged', 'APPWRITE_FUNCTION_JWT' => 'forged', 'DATABASE_URL' => 'preview']]),
            ['APPWRITE_FUNCTION_TRIGGER' => 'http', 'APPWRITE_FUNCTION_DATA' => 'body', 'APPWRITE_FUNCTION_JWT' => ''],
        );

        $this->assertSame([
            'APPWRITE_FUNCTION_DATA' => 'body',
            'KEPT' => 'user',
            'APPWRITE_FUNCTION_TRIGGER' => 'http',
            'APPWRITE_FUNCTION_JWT' => '',
            'DATABASE_URL' => 'preview',
        ], $variables);
    }

    public function testPlatformKeysApplyWithoutAnEnvironment(): void
    {
        $this->assertSame(
            ['KEPT' => 'user', 'APPWRITE_FUNCTION_TRIGGER' => 'http'],
            Environment::merge(['KEPT' => 'user'], new Document(['environment' => null]), ['APPWRITE_FUNCTION_TRIGGER' => 'http']),
        );
    }

    public function testClearEmptiesTheEnvironmentWithASparseUpdate(): void
    {
        $dbForProject = $this->createMock(Database::class);
        $dbForProject->expects($this->once())
            ->method('updateDocument')
            ->with('deployments', 'deployment1', $this->callback(function (Document $update): bool {
                $this->assertSame(['environment' => []], $update->getArrayCopy());

                return true;
            }))
            ->willReturn(new Document(['$id' => 'deployment1', 'environment' => []]));

        $deployment = new Document(['$id' => 'deployment1', 'environment' => ['DATABASE_URL' => 'preview']]);

        $this->assertTrue(Environment::clear($dbForProject, $deployment), 'Clearing a populated environment must report a change');
        $this->assertSame([], $deployment->getAttribute('environment'));
    }

    public function testClearSkipsADeploymentWithoutAnEnvironment(): void
    {
        $dbForProject = $this->createMock(Database::class);
        $dbForProject->expects($this->never())->method('updateDocument');

        $deployment = new Document(['$id' => 'deployment1', 'environment' => []]);

        $this->assertFalse(Environment::clear($dbForProject, $deployment), 'An empty environment must report no change');
    }

    public function testInvalidNamesAreDropped(): void
    {
        $variables = Environment::merge(['KEPT' => 'user'], new Document(['environment' => [
            "TAB\tKEY" => 'value',
            '..HIDDEN' => 'value',
            '1START' => 'value',
            '' => 'value',
            'VALID-NAME.1' => 'value',
        ]]));

        $this->assertSame(['KEPT' => 'user', 'VALID-NAME.1' => 'value'], $variables);
    }

    public function testNonScalarValuesAreDropped(): void
    {
        $variables = Environment::merge([], new Document(['environment' => [
            'NESTED' => ['value'],
            'NUMBER' => 5432,
        ]]));

        $this->assertSame(['NUMBER' => '5432'], $variables);
    }

    public function testMissingEnvironmentLeavesVariablesUntouched(): void
    {
        $this->assertSame(['KEPT' => 'user'], Environment::merge(['KEPT' => 'user'], new Document()));
        $this->assertSame(['KEPT' => 'user'], Environment::merge(['KEPT' => 'user'], new Document(['environment' => null])));
    }
}
