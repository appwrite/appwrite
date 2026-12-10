<?php

namespace Appwrite\Deployment;

use Appwrite\Extend\Exception;
use Appwrite\Platform\Modules\Compute\Validator\VariableKey;
use Executor\Executor;
use Utopia\Database\Database;
use Utopia\Database\Document;

final class Overrides
{
    public const string ATTRIBUTE = 'overrides';

    public const string PENDING = 'runtimeDropPending';

    /**
     * @param array<string, mixed> $variables
     * @param array<string, mixed> $platform
     * @return array<string, mixed>
     * @throws Exception When the deployment stores overrides that cannot be read.
     */
    public static function merge(array $variables, Document $deployment, array $platform = []): array
    {
        return \array_merge($variables, self::read($deployment), $platform);
    }

    /**
     * @return array<string, string>
     * @throws Exception When the deployment stores overrides that cannot be read.
     */
    public static function read(Document $deployment): array
    {
        $overrides = $deployment->getAttribute(self::ATTRIBUTE);

        if (self::isAbsent($overrides)) {
            return [];
        }

        if (!\is_array($overrides)) {
            throw new Exception(Exception::DEPLOYMENT_OVERRIDES_UNREADABLE);
        }

        $variables = [];

        foreach ($overrides as $key => $value) {
            $key = (string) $key;

            if (!VariableKey::isEnvVarName($key) || !\is_scalar($value)) {
                continue;
            }

            $variables[$key] = (string) $value;
        }

        return $variables;
    }

    /**
     * Drop the deployment's runtime before it goes live when it may hold
     * preview state, clearing its overrides first when it stores them. A
     * deployment that never carried overrides is left untouched.
     *
     * @throws Exception When the runtime could not be stopped and the cleared overrides could not be restored.
     */
    public static function promote(Database $dbForProject, Executor $executor, string $projectId, Document $deployment): void
    {
        if (! self::isStale($deployment)) {
            return;
        }

        if (! self::isEmpty($deployment->getAttribute(self::ATTRIBUTE))) {
            self::clear($dbForProject, $executor, $projectId, $deployment);

            return;
        }

        $executor->deleteRuntime($projectId, $deployment->getId());
        self::store($dbForProject, $deployment, [self::PENDING => false]);
    }

    /**
     * Whether promoting the deployment must drop its runtime first.
     */
    public static function isStale(Document $deployment): bool
    {
        return ! self::isEmpty($deployment->getAttribute(self::ATTRIBUTE)) || self::isPending($deployment);
    }

    /**
     * @throws Exception When the runtime could not be stopped and the cleared overrides could not be restored.
     */
    public static function clear(Database $dbForProject, Executor $executor, string $projectId, Document $deployment): void
    {
        $overrides = $deployment->getAttribute(self::ATTRIBUTE);

        if (self::isEmpty($overrides)) {
            return;
        }

        $pending = self::isPending($deployment);

        $executor->deleteRuntime($projectId, $deployment->getId());
        self::store($dbForProject, $deployment, [self::ATTRIBUTE => [], self::PENDING => true]);

        try {
            $executor->deleteRuntime($projectId, $deployment->getId());
        } catch (\Throwable $error) {
            self::restore($dbForProject, $deployment, [self::ATTRIBUTE => $overrides, self::PENDING => $pending]);

            throw $error;
        }

        self::store($dbForProject, $deployment, [self::PENDING => false]);
    }

    private static function isAbsent(mixed $overrides): bool
    {
        return $overrides === null || $overrides === '';
    }

    private static function isEmpty(mixed $overrides): bool
    {
        return self::isAbsent($overrides) || $overrides === [];
    }

    private static function isPending(Document $deployment): bool
    {
        return $deployment->getAttribute(self::PENDING) === true;
    }

    /**
     * @param array<string, mixed> $changes
     */
    private static function restore(Database $dbForProject, Document $deployment, array $changes): void
    {
        try {
            self::store($dbForProject, $deployment, $changes);
        } catch (\Throwable $error) {
            throw new Exception(Exception::DEPLOYMENT_OVERRIDES_REMOVED, previous: $error);
        }
    }

    /**
     * @param array<string, mixed> $changes
     */
    private static function store(Database $dbForProject, Document $deployment, array $changes): void
    {
        $dbForProject->updateDocument('deployments', $deployment->getId(), new Document($changes));
        $deployment->setAttributes($changes);
    }
}
