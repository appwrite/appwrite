<?php

namespace Appwrite\Deployment;

use Appwrite\Platform\Modules\Compute\Validator\VariableKey;
use Utopia\Database\Document;

final class Environment
{
    public const string ATTRIBUTE = 'environment';

    /**
     * Applies the deployment's environment over the resource's variables. Call it
     * before merging platform keys, so those always win over the environment.
     *
     * @param array<string, mixed> $variables
     * @return array<string, mixed>
     */
    public static function merge(array $variables, Document $deployment): array
    {
        $environment = $deployment->getAttribute(self::ATTRIBUTE, []);

        if (!\is_array($environment)) {
            return $variables;
        }

        foreach ($environment as $key => $value) {
            $key = (string) $key;

            if (!VariableKey::isEnvVarName($key) || !\is_scalar($value)) {
                continue;
            }

            $variables[$key] = (string) $value;
        }

        return $variables;
    }
}
