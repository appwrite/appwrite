<?php

declare(strict_types=1);

namespace Tests\Unit\Deployment;

use Appwrite\Deployment\Environment;
use Executor\Exception as ExecutorException;
use Executor\Executor;
use PHPUnit\Framework\TestCase;
use Utopia\Database\Database;
use Utopia\Database\Document;

final class EnvironmentTest extends TestCase
{
    private const string DELETE = 'deleteRuntime';

    private const string FAILURE = 'executor unavailable';

    private const array PREVIEW = ['DATABASE_URL' => 'postgres://preview'];

    /** @var list<string|array<string, string>> */
    private array $calls = [];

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

    public function testClearLeavesADeploymentWithoutAnEnvironmentAndItsRuntimeUntouched(): void
    {
        $deployment = new Document(['$id' => 'deployment1', 'environment' => []]);

        Environment::clear($this->database($deployment), $this->executor(), 'project1', $deployment);

        $this->assertSame([], $this->calls);
    }

    public function testClearDropsTheRuntimeOnBothSidesOfASparseUpdate(): void
    {
        $deployment = new Document(['$id' => 'deployment1', 'environment' => self::PREVIEW]);

        Environment::clear($this->database($deployment), $this->executor(), 'project1', $deployment);

        $this->assertSame([self::DELETE, [], self::DELETE], $this->calls, 'A runtime started before or during the clear must not keep the preview credentials');
        $this->assertSame([], $deployment->getAttribute('environment'));
    }

    public function testAFailedFirstDeleteLeavesTheEnvironmentForARetry(): void
    {
        $deployment = new Document(['$id' => 'deployment1', 'environment' => self::PREVIEW]);
        $database = $this->database($deployment);

        $this->assertFailure(fn () => Environment::clear($database, $this->executor([1]), 'project1', $deployment));
        $this->assertSame([self::DELETE], $this->calls);
        $this->assertSame(self::PREVIEW, $deployment->getAttribute('environment'), 'A retry must still see the environment, or it skips dropping the runtime');

        $this->calls = [];
        Environment::clear($database, $this->executor(), 'project1', $deployment);

        $this->assertSame([self::DELETE, [], self::DELETE], $this->calls);
    }

    public function testAFailedSecondDeleteRestoresTheEnvironmentForARetry(): void
    {
        $deployment = new Document(['$id' => 'deployment1', 'environment' => self::PREVIEW]);
        $database = $this->database($deployment);

        $this->assertFailure(fn () => Environment::clear($database, $this->executor([2]), 'project1', $deployment));
        $this->assertSame([self::DELETE, [], self::DELETE, self::PREVIEW], $this->calls);
        $this->assertSame(self::PREVIEW, $deployment->getAttribute('environment'), 'A retry must still see the environment, or it skips dropping the runtime');

        $this->calls = [];
        Environment::clear($database, $this->executor(), 'project1', $deployment);

        $this->assertSame([self::DELETE, [], self::DELETE], $this->calls);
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

    private function assertFailure(callable $clear): void
    {
        try {
            $clear();
            $this->fail('The executor failure was expected to propagate');
        } catch (ExecutorException $error) {
            $this->assertSame(self::FAILURE, $error->getMessage());
        }
    }

    /**
     * @param list<int> $failures 1-based indexes of the deleteRuntime calls that throw
     */
    private function executor(array $failures = []): Executor
    {
        $executor = $this->createStub(Executor::class);
        $count = 0;
        $executor->method('deleteRuntime')->willReturnCallback(function (string $projectId, string $deploymentId) use ($failures, &$count): bool {
            $this->assertSame(['project1', 'deployment1'], [$projectId, $deploymentId]);
            $this->calls[] = self::DELETE;
            $count++;

            if (\in_array($count, $failures, true)) {
                throw new ExecutorException(self::FAILURE, 500);
            }

            return true;
        });

        return $executor;
    }

    private function database(Document $deployment): Database
    {
        $database = $this->createStub(Database::class);
        $database->method('updateDocument')->willReturnCallback(function (string $collection, string $id, Document $update) use ($deployment): Document {
            $this->assertSame(['deployments', 'deployment1', ['environment']], [$collection, $id, \array_keys($update->getArrayCopy())], 'Only the environment may be written');
            $this->calls[] = $update->getAttribute('environment');

            return new Document([...$deployment->getArrayCopy(), ...$update->getArrayCopy()]);
        });

        return $database;
    }
}
