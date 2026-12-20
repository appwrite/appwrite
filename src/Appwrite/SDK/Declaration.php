<?php

namespace Appwrite\SDK;

use Appwrite\Auth\Validator\Hash\Argon2;
use Appwrite\Auth\Validator\Hash\Bcrypt;
use Appwrite\Auth\Validator\Hash\PHPass;
use Appwrite\Auth\Validator\Password;
use Appwrite\Auth\Validator\Phone;
use Appwrite\Utopia\Database\Validator\CustomId;
use Appwrite\Utopia\Database\Validator\KeywordId;
use Appwrite\Utopia\Database\Validator\Queries\Identities;
use Appwrite\Utopia\Database\Validator\Queries\Memberships;
use Appwrite\Utopia\Database\Validator\Queries\Passkeys;
use Appwrite\Utopia\Database\Validator\Queries\Targets;
use Appwrite\Utopia\Database\Validator\Queries\Users;
use Utopia\Database\Validator\UID;
use Utopia\Emails\Validator\Email;
use Utopia\System\System;
use Utopia\Validator\ArrayList;
use Utopia\Validator\Assoc;
use Utopia\Validator\Boolean;
use Utopia\Validator\Label;
use Utopia\Validator\Nullable;
use Utopia\Validator\Range;
use Utopia\Validator\Text;
use Utopia\Validator\Validator;
use Utopia\Validator\WhiteList;

/** Builds SDK metadata and parameter validators from a Rust route declaration. */
final class Declaration
{
    /**
     * @param array<string, mixed> $definition
     * @return Method|array<int, Method>
     */
    public static function sdk(array $definition): Method|array
    {
        // A list label preserves the SDK order, including deprecated spellings.
        if (isset($definition['sdkMethods'])) {
            $sdk = array_map(static fn (array $method) => self::method($method + $definition), $definition['sdkMethods']);
        } elseif (isset($definition['sdkAliases'])) {
            $sdk = [];
            foreach ($definition['sdkAliases'] as $alias) {
                $sdk[] = self::method($alias + $definition);
            }
            if ($definition['currentFirst'] ?? false) {
                \array_unshift($sdk, self::method($definition));
            } else {
                $sdk[] = self::method($definition);
            }
        } else {
            $sdk = self::method($definition);
        }

        return $sdk;
    }

    /** Rebuild validators for the Users routes loaded by GraphQL.
     * @param array<string, mixed> $param
     */
    public static function validator(array $param): Validator
    {
        $validator = match ($param['validator']) {
            'Range' => new Range($param['min'], $param['max']),
            'WhiteList' => new WhiteList($param['values'], $param['strict'] ?? true),
            'KeywordId' => new KeywordId($param['keyword']),
            'UID' => new UID(),
            'CustomId' => new CustomId(),
            'Assoc' => new Assoc(),
            'Argon2' => new Argon2(),
            'Bcrypt' => new Bcrypt(),
            'PHPass' => new PHPass(),
            'Password' => new Password(allowEmpty: $param['allowEmpty'] ?? false),
            'Email' => new Email(allowEmpty: $param['allowEmpty'] ?? false),
            'Phone' => new Phone(allowEmpty: $param['allowEmpty'] ?? false, normalize: $param['normalize'] ?? false),
            'UserLabels' => new ArrayList(new Text($param['length'], allowList: [...Text::NUMBERS, ...Text::ALPHABET_UPPER, ...Text::ALPHABET_LOWER]), $param['max']),
            'Boolean' => new Boolean($param['loose'] ?? true),
            'Users' => new Users(),
            'Passkeys' => new Passkeys(),
            'Targets' => new Targets(),
            'Identities' => new Identities(),
            'Memberships' => new Memberships(),
            'Text' => new Text($param['max'], $param['min'] ?? 1),
            default => throw new \LogicException('Unknown GraphQL user parameter validator'),
        };
        return ($param['nullable'] ?? false) ? new Nullable($validator) : $validator;
    }

    /** @param array<string, mixed> $definition */
    private static function method(array $definition): Method
    {
        $hide = ($definition['previewOnly'] ?? false) ? true : ($definition['previewOnlyPlatforms'] ?? false);

        return new Method(
            namespace: $definition['namespace'],
            group: $definition['group'],
            name: $definition['sdk'],
            summary: $definition['sdkSummary'] ?? '',
            parameters: array_map(static fn (array $param) => new Parameter(...$param), $definition['parameters'] ?? []),
            description: $definition['description'],
            auth: array_map(AuthType::from(...), $definition['auth']),
            responses: array_map(fn (array $response) => new Response(...$response), $definition['responses']),
            deprecated: isset($definition['deprecated']) ? new Deprecated(...$definition['deprecated']) : null,
            requestExamples: $definition['requestExamples'] ?? [],
            contentType: isset($definition['contentType']) ? ContentType::from($definition['contentType']) : ContentType::JSON,
            packaging: $definition['packaging'] ?? false,
            requestType: isset($definition['requestType']) ? ContentType::from($definition['requestType']) : ContentType::JSON,
            locationAuth: $definition['locationAuth'] ?? [],
            type: isset($definition['type']) ? MethodType::from($definition['type']) : null,
            hide: System::getEnv('_APP_SDK_PREVIEW', 'disabled') === 'enabled' ? false : $hide,
            public: $definition['public'] ?? true,
        );
    }
}
