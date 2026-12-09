<?php

namespace Appwrite\Deployment;

use Appwrite\Extend\Exception;
use Appwrite\Platform\Modules\Compute\Validator\VariableKey;
use Executor\Executor;
use Utopia\Database\Database;
use Utopia\Database\Document;

final class Environment
{
    public const string ATTRIBUTE = 'environment';

    /**
     * @param array<string, mixed> $variables
     * @param array<string, mixed> $platform
     * @return array<string, mixed>
     * @throws Exception When the deployment stores an environment that cannot be read.
     */
    public static function merge(array $variables, Document $deployment, array $platform = []): array
    {
        return \array_merge($variables, self::read($deployment), $platform);
    }

    /**
     * @return array<string, string>
     * @throws Exception When the deployment stores an environment that cannot be read.
     */
    public static function read(Document $deployment): array
    {
        $environment = $deployment->getAttribute(self::ATTRIBUTE);

        if (self::isAbsent($environment)) {
            return [];
        }

        if (!\is_array($environment)) {
            throw new Exception(Exception::DEPLOYMENT_ENVIRONMENT_UNREADABLE);
        }

        $variables = [];

        foreach ($environment as $key => $value) {
            $key = (string) $key;

            if (!VariableKey::isEnvVarName($key) || !\is_scalar($value)) {
                continue;
            }

            $variables[$key] = (string) $value;
        }

        return $variables;
    }

    /**
     * Drop the deployment's runtime before it goes live, clearing its
     * environment first when it stores one.
     *
     * @throws Exception When the runtime could not be stopped and the cleared environment could not be restored.
     */
    public static function promote(Database $dbForProject, Executor $executor, string $projectId, Document $deployment): void
    {
        if (self::isEmpty($deployment->getAttribute(self::ATTRIBUTE))) {
            $executor->deleteRuntime($projectId, $deployment->getId());

            return;
        }

        self::clear($dbForProject, $executor, $projectId, $deployment);
    }

    /**
     * @throws Exception When the runtime could not be stopped and the cleared environment could not be restored.
     */
    public static function clear(Database $dbForProject, Executor $executor, string $projectId, Document $deployment): void
    {
        $environment = $deployment->getAttribute(self::ATTRIBUTE);

        if (self::isEmpty($environment)) {
            return;
        }

        $executor->deleteRuntime($projectId, $deployment->getId());
        self::store($dbForProject, $deployment, []);

        try {
            $executor->deleteRuntime($projectId, $deployment->getId());
        } catch (\Throwable $error) {
            self::restore($dbForProject, $deployment, $environment);

            throw $error;
        }
    }

    private static function isAbsent(mixed $environment): bool
    {
        return $environment === null || $environment === '';
    }

    private static function isEmpty(mixed $environment): bool
    {
        return self::isAbsent($environment) || $environment === [];
    }

    private static function restore(Database $dbForProject, Document $deployment, mixed $environment): void
    {
        try {
            self::store($dbForProject, $deployment, $environment);
        } catch (\Throwable $error) {
            throw new Exception(Exception::DEPLOYMENT_ENVIRONMENT_REMOVED, previous: $error);
        }
    }

    private static function store(Database $dbForProject, Document $deployment, mixed $environment): void
    {
        $dbForProject->updateDocument('deployments', $deployment->getId(), new Document([
            self::ATTRIBUTE => $environment,
        ]));
        $deployment->setAttribute(self::ATTRIBUTE, $environment);
    }
}
