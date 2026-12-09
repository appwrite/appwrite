<?php

declare(strict_types=1);

namespace Tests\Unit\Deployment;

use Appwrite\Deployment\Environment;
use Appwrite\Extend\Exception;
use Executor\Exception as ExecutorException;
use Executor\Executor;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Exception as DatabaseException;

final class EnvironmentTest extends TestCase
{
    private const string DELETE = 'deleteRuntime';

    private const string FAILURE = 'executor unavailable';

    private const string RESTORE_FAILURE = 'database unavailable';

    private const array PREVIEW = ['DATABASE_URL' => 'postgres://preview'];

    private const array CLEARED = ['environment' => [], 'runtimeDropPending' => true];

    private const array RELEASED = ['runtimeDropPending' => false];

    private const array RESTORED = ['environment' => self::PREVIEW, 'runtimeDropPending' => false];

    /** @var list<mixed> */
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

        $this->assertSame([self::DELETE, self::CLEARED, self::DELETE, self::RELEASED], $this->calls, 'A runtime started before or during the clear must not keep the preview credentials');
        $this->assertSame([], $deployment->getAttribute('environment'));
        $this->assertFalse($deployment->getAttribute('runtimeDropPending'), 'A dropped runtime leaves nothing for the next activation to drop');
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

        $this->assertSame([self::DELETE, self::CLEARED, self::DELETE, self::RELEASED], $this->calls);
    }

    public function testAFailedSecondDeleteRestoresTheEnvironmentForARetry(): void
    {
        $deployment = new Document(['$id' => 'deployment1', 'environment' => self::PREVIEW]);
        $database = $this->database($deployment);

        $this->assertFailure(fn () => Environment::clear($database, $this->executor([2]), 'project1', $deployment));
        $this->assertSame([self::DELETE, self::CLEARED, self::DELETE, self::RESTORED], $this->calls);
        $this->assertSame(self::PREVIEW, $deployment->getAttribute('environment'), 'A retry must still see the environment, or it skips dropping the runtime');
        $this->assertFalse($deployment->getAttribute('runtimeDropPending'));

        $this->calls = [];
        Environment::clear($database, $this->executor(), 'project1', $deployment);

        $this->assertSame([self::DELETE, self::CLEARED, self::DELETE, self::RELEASED], $this->calls);
    }

    public function testAFailedRestoreAfterAFailedSecondDeleteReportsTheEnvironmentRemoved(): void
    {
        $deployment = new Document(['$id' => 'deployment1', 'environment' => self::PREVIEW]);
        $database = $this->database($deployment, restorable: false);

        try {
            Environment::clear($database, $this->executor([2]), 'project1', $deployment);
            $this->fail('A restore that fails must not pass for the executor failure a retry recovers from');
        } catch (Exception $error) {
            $this->assertSame(Exception::DEPLOYMENT_ENVIRONMENT_REMOVED, $error->getType());
            $this->assertSame(500, $error->getCode());
            $this->assertInstanceOf(DatabaseException::class, $error->getPrevious());
            $this->assertSame(self::RESTORE_FAILURE, $error->getPrevious()->getMessage());
        }

        $this->assertSame([self::DELETE, self::CLEARED, self::DELETE, self::RESTORED], $this->calls);
        $this->assertSame([], $deployment->getAttribute('environment'), 'The document must match what was stored: the environment is gone');
        $this->assertTrue($deployment->getAttribute('runtimeDropPending'), 'The next activation must still drop the runtime that may hold the preview credentials');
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

    #[DataProvider('absent')]
    public function testADeploymentWithoutAnEnvironmentRunsOnTheUserVariables(mixed $environment): void
    {
        $deployment = new Document(['environment' => $environment]);

        $this->assertSame([], Environment::read($deployment));
        $this->assertSame(
            ['KEPT' => 'user', 'APPWRITE_FUNCTION_TRIGGER' => 'http'],
            Environment::merge(['KEPT' => 'user'], $deployment, ['APPWRITE_FUNCTION_TRIGGER' => 'http']),
        );
    }

    #[DataProvider('unreadable')]
    public function testAnUnreadableEnvironmentIsRefusedRatherThanReadAsEmpty(mixed $environment): void
    {
        $deployment = new Document(['environment' => $environment]);

        $this->assertRefused(fn () => Environment::read($deployment));
        $this->assertRefused(fn () => Environment::merge(['DATABASE_URL' => 'postgres://production'], $deployment, ['APPWRITE_FUNCTION_TRIGGER' => 'http']));
    }

    public function testReadReturnsTheValidEntriesAsStrings(): void
    {
        $this->assertSame(
            ['DATABASE_URL' => 'postgres://preview', 'PORT' => '5432'],
            Environment::read(new Document(['environment' => ['DATABASE_URL' => 'postgres://preview', 'PORT' => 5432, '1BAD' => 'dropped', 'LIST' => []]])),
        );
    }

    #[DataProvider('absent')]
    public function testClearLeavesAnAbsentEnvironmentUntouched(mixed $environment): void
    {
        $deployment = new Document(['$id' => 'deployment1', 'environment' => $environment]);

        Environment::clear($this->database($deployment), $this->executor(), 'project1', $deployment);

        $this->assertSame([], $this->calls);
    }

    #[DataProvider('unreadable')]
    public function testClearDropsTheRuntimeAroundAnUnreadableEnvironment(mixed $environment): void
    {
        $deployment = new Document(['$id' => 'deployment1', 'environment' => $environment]);

        Environment::clear($this->database($deployment), $this->executor(), 'project1', $deployment);

        $this->assertSame([self::DELETE, self::CLEARED, self::DELETE, self::RELEASED], $this->calls, 'A runtime started while the environment was still readable must not keep the preview credentials');
        $this->assertSame([], Environment::read($deployment));
    }

    #[DataProvider('unreadable')]
    public function testAFailedSecondDeleteRestoresAnUnreadableEnvironmentForARetry(mixed $environment): void
    {
        $deployment = new Document(['$id' => 'deployment1', 'environment' => $environment]);
        $database = $this->database($deployment);

        $this->assertFailure(fn () => Environment::clear($database, $this->executor([2]), 'project1', $deployment));
        $this->assertSame([self::DELETE, self::CLEARED, self::DELETE, ['environment' => $environment, 'runtimeDropPending' => false]], $this->calls);
        $this->assertSame($environment, $deployment->getAttribute('environment'), 'A retry must still see the unreadable value, or it skips dropping the runtime');

        $this->calls = [];
        Environment::clear($database, $this->executor(), 'project1', $deployment);

        $this->assertSame([self::DELETE, self::CLEARED, self::DELETE, self::RELEASED], $this->calls);
    }

    #[DataProvider('absent')]
    public function testPromoteLeavesADeploymentThatNeverCarriedAnEnvironmentAndItsRuntimeUntouched(mixed $environment): void
    {
        $deployment = new Document(['$id' => 'deployment1', 'environment' => $environment]);

        Environment::promote($this->database($deployment), $this->executor([1]), 'project1', $deployment);

        $this->assertSame([], $this->calls, 'Activation must not depend on the executor for a deployment without preview state');
        $this->assertFalse(Environment::isStale($deployment));
    }

    public function testPromoteClearsAStoredEnvironmentBetweenTwoRuntimeDrops(): void
    {
        $deployment = new Document(['$id' => 'deployment1', 'environment' => self::PREVIEW]);

        $this->assertTrue(Environment::isStale($deployment));

        Environment::promote($this->database($deployment), $this->executor(), 'project1', $deployment);

        $this->assertSame([self::DELETE, self::CLEARED, self::DELETE, self::RELEASED], $this->calls);
        $this->assertSame([], $deployment->getAttribute('environment'));
        $this->assertFalse(Environment::isStale($deployment), 'A later activation of the same deployment must not touch the executor');
    }

    public function testPromoteAfterTheEnvironmentWasRemovedStillDropsTheRuntime(): void
    {
        $deployment = new Document(['$id' => 'deployment1', 'environment' => self::PREVIEW]);
        $database = $this->database($deployment, restorable: false);

        try {
            Environment::promote($database, $this->executor([2]), 'project1', $deployment);
            $this->fail('A restore that fails must report the environment removed');
        } catch (Exception $error) {
            $this->assertSame(Exception::DEPLOYMENT_ENVIRONMENT_REMOVED, $error->getType());
        }

        $this->assertTrue(Environment::isStale($deployment), 'The emptied environment must not hide the runtime that still needs dropping');

        $this->calls = [];
        Environment::promote($database, $this->executor(), 'project1', $deployment);

        $this->assertSame([self::DELETE, self::RELEASED], $this->calls, 'The retry must drop the runtime that may still hold the preview credentials');
        $this->assertFalse(Environment::isStale($deployment));
    }

    #[DataProvider('absent')]
    public function testPromoteOfAMarkedDeploymentKeepsTheMarkUntilTheRuntimeIsDropped(mixed $environment): void
    {
        $deployment = new Document(['$id' => 'deployment1', 'environment' => $environment, 'runtimeDropPending' => true]);
        $database = $this->database($deployment);

        $this->assertFailure(fn () => Environment::promote($database, $this->executor([1]), 'project1', $deployment));
        $this->assertSame([self::DELETE], $this->calls);
        $this->assertTrue($deployment->getAttribute('runtimeDropPending'), 'A failed drop must leave the mark for the next activation');

        $this->calls = [];
        Environment::promote($database, $this->executor(), 'project1', $deployment);

        $this->assertSame([self::DELETE, self::RELEASED], $this->calls);
        $this->assertFalse($deployment->getAttribute('runtimeDropPending'));
    }

    public function testAFailedReleaseKeepsTheMarkSoTheNextPromotionDropsTheRuntimeAgain(): void
    {
        $deployment = new Document(['$id' => 'deployment1', 'environment' => [], 'runtimeDropPending' => true]);

        try {
            Environment::promote($this->database($deployment, releasable: false), $this->executor(), 'project1', $deployment);
            $this->fail('A release that fails must propagate');
        } catch (DatabaseException $error) {
            $this->assertSame(self::RESTORE_FAILURE, $error->getMessage());
        }

        $this->assertSame([self::DELETE, self::RELEASED], $this->calls);
        $this->assertTrue(Environment::isStale($deployment), 'Only a stored release may end the extra drops');
    }

    public function testAFailedSecondDeleteRestoresTheMarkItFound(): void
    {
        $deployment = new Document(['$id' => 'deployment1', 'environment' => self::PREVIEW, 'runtimeDropPending' => true]);
        $database = $this->database($deployment);

        $this->assertFailure(fn () => Environment::clear($database, $this->executor([2]), 'project1', $deployment));

        $this->assertSame([self::DELETE, self::CLEARED, self::DELETE, ['environment' => self::PREVIEW, 'runtimeDropPending' => true]], $this->calls, 'A restore must put back the mark it found');
        $this->assertTrue($deployment->getAttribute('runtimeDropPending'));
    }

    /**
     * @return \Iterator<string, array{mixed}>
     */
    public static function absent(): \Iterator
    {
        yield 'never stored' => [null];
        yield 'empty string' => [''];
        yield 'cleared' => [[]];
    }

    /**
     * @return \Iterator<string, array{mixed}>
     */
    public static function unreadable(): \Iterator
    {
        yield 'decryption failed' => [false];
        yield 'json scalar' => [5432];
        yield 'json boolean' => [true];
        yield 'json string' => ['ciphertext'];
        yield 'json document' => [new Document(['$id' => 'forged'])];
    }

    private function assertRefused(callable $read): void
    {
        try {
            $read();
            $this->fail('An environment that cannot be read must not fall back to the user variables');
        } catch (Exception $error) {
            $this->assertSame(Exception::DEPLOYMENT_ENVIRONMENT_UNREADABLE, $error->getType());
            $this->assertSame(500, $error->getCode());
        }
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
     * @param list<int> $failures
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

    private function database(Document $deployment, bool $restorable = true, bool $releasable = true): Database
    {
        $database = $this->createStub(Database::class);
        $database->method('updateDocument')->willReturnCallback(function (string $collection, string $id, Document $update) use ($deployment, $restorable, $releasable): Document {
            $changes = $update->getArrayCopy();
            $this->assertSame(['deployments', 'deployment1'], [$collection, $id]);
            $this->assertSame([], \array_diff(\array_keys($changes), ['environment', 'runtimeDropPending']), 'Only the environment and its mark may be written');
            $this->calls[] = $changes;

            if (! $restorable && \array_key_exists('environment', $changes) && $changes['environment'] !== []) {
                throw new DatabaseException(self::RESTORE_FAILURE);
            }

            if (! $releasable && $changes === self::RELEASED) {
                throw new DatabaseException(self::RESTORE_FAILURE);
            }

            return new Document([...$deployment->getArrayCopy(), ...$update->getArrayCopy()]);
        });

        return $database;
    }
}
