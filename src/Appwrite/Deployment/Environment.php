<?php

namespace Appwrite\Deployment;

use Appwrite\Platform\Modules\Compute\Validator\VariableKey;
use Utopia\Database\Database;
use Utopia\Database\Document;

final class Environment
{
    public const string ATTRIBUTE = 'environment';

    /**
     * @param array<string, mixed> $variables
     * @param array<string, mixed> $platform
     * @return array<string, mixed>
     */
    public static function merge(array $variables, Document $deployment, array $platform = []): array
    {
        $environment = $deployment->getAttribute(self::ATTRIBUTE, []);

        if (!\is_array($environment)) {
            return \array_merge($variables, $platform);
        }

        foreach ($environment as $key => $value) {
            $key = (string) $key;

            if (!VariableKey::isEnvVarName($key) || !\is_scalar($value)) {
                continue;
            }

            $variables[$key] = (string) $value;
        }

        return \array_merge($variables, $platform);
    }

    public static function clear(Database $dbForProject, Document $deployment): bool
    {
        if (empty($deployment->getAttribute(self::ATTRIBUTE, []))) {
            return false;
        }

        $dbForProject->updateDocument('deployments', $deployment->getId(), new Document([
            self::ATTRIBUTE => [],
        ]));
        $deployment->setAttribute(self::ATTRIBUTE, []);

        return true;
    }
}
