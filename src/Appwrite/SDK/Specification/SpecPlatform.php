<?php

namespace Appwrite\SDK\Specification;

use Appwrite\Abuse\Limit;
use Appwrite\Auth\Validator\Hash\Argon2;
use Appwrite\Auth\Validator\Hash\Bcrypt;
use Appwrite\Auth\Validator\Hash\PHPass;
use Appwrite\Auth\Validator\Password;
use Appwrite\Auth\Validator\Phone;
use Appwrite\Platform\Appwrite;
use Appwrite\Platform\Modules\Databases\Services\Http as DatabasesService;
use Appwrite\SDK\AuthType;
use Appwrite\SDK\ContentType;
use Appwrite\SDK\Deprecated;
use Appwrite\SDK\Method;
use Appwrite\SDK\MethodType;
use Appwrite\SDK\Parameter;
use Appwrite\SDK\Response;
use Appwrite\SDK\Specification\Validator\PasswordFormat;
use Appwrite\Utopia\Database\Validator\CompoundUID;
use Appwrite\Utopia\Database\Validator\CustomId;
use Appwrite\Utopia\Database\Validator\KeywordId;
use Appwrite\Utopia\Database\Validator\Operation;
use Appwrite\Utopia\Database\Validator\Queries\Collections;
use Appwrite\Utopia\Database\Validator\Queries\ConsoleOAuth2Providers;
use Appwrite\Utopia\Database\Validator\Queries\Continents;
use Appwrite\Utopia\Database\Validator\Queries\Countries;
use Appwrite\Utopia\Database\Validator\Queries\Currencies;
use Appwrite\Utopia\Database\Validator\Queries\Databases;
use Appwrite\Utopia\Database\Validator\Queries\FileTokens;
use Appwrite\Utopia\Database\Validator\Queries\Identities;
use Appwrite\Utopia\Database\Validator\Queries\Indexes;
use Appwrite\Utopia\Database\Validator\Queries\Languages;
use Appwrite\Utopia\Database\Validator\Queries\LocaleCodes;
use Appwrite\Utopia\Database\Validator\Queries\Memberships;
use Appwrite\Utopia\Database\Validator\Queries\Messages;
use Appwrite\Utopia\Database\Validator\Queries\Notifications;
use Appwrite\Utopia\Database\Validator\Queries\Passkeys;
use Appwrite\Utopia\Database\Validator\Queries\Phones;
use Appwrite\Utopia\Database\Validator\Queries\Providers;
use Appwrite\Utopia\Database\Validator\Queries\Rules;
use Appwrite\Utopia\Database\Validator\Queries\Scopes;
use Appwrite\Utopia\Database\Validator\Queries\Subscribers;
use Appwrite\Utopia\Database\Validator\Queries\Targets;
use Appwrite\Utopia\Database\Validator\Queries\Teams;
use Appwrite\Utopia\Database\Validator\Queries\Topics;
use Appwrite\Utopia\Database\Validator\Queries\Transactions;
use Appwrite\Utopia\Database\Validator\Queries\Users;
use Utopia\Database\Database;
use Utopia\Database\PermissionType;
use Utopia\Database\Validator\Datetime;
use Utopia\Database\Validator\Key;
use Utopia\Database\Validator\Permissions;
use Utopia\Database\Validator\Roles;
use Utopia\Database\Validator\UID;
use Utopia\Emails\Validator\Email;
use Utopia\Platform\Action;
use Utopia\Platform\Enum;
use Utopia\Platform\Service;
use Utopia\System\System;
use Utopia\Validator\ArrayList;
use Utopia\Validator\Assoc;
use Utopia\Validator\Boolean;
use Utopia\Validator\Domain;
use Utopia\Validator\Integer;
use Utopia\Validator\IP;
use Utopia\Validator\JSON\FCM;
use Utopia\Validator\JSON\ObjectValidator;
use Utopia\Validator\Nullable;
use Utopia\Validator\Numeric;
use Utopia\Validator\Range;
use Utopia\Validator\Text;
use Utopia\Validator\URL;
use Utopia\Validator\WhiteList;

/** Register documentation in service order without constructing the corresponding HTTP actions. */
final class SpecPlatform extends Appwrite
{
    /** @param array<string, list<array<string, mixed>>> $routes */
    public function __construct(private readonly array $routes)
    {
        parent::__construct();
    }

    protected function initHttp(array $services): void
    {
        foreach ($services as $service) {
            // Match the module slot, independent of the SDK namespaces it publishes.
            $prefix = 'Appwrite\\Platform\\Modules\\';
            $suffix = '\\Services\\Http';
            $class = $service::class;
            $module = \strtolower(\substr($class, \strlen($prefix), -\strlen($suffix)));
            if (!\str_starts_with($class, $prefix) || !\str_ends_with($class, $suffix)) {
                parent::initHttp([$service]);
                continue;
            }

            if (empty($this->routes[$module])) {
                // A dropped export must never fall back to PHP for a migrated module.
                if (\in_array($module, ['account', 'databases', 'messaging', 'teams', 'users'], true)) {
                    throw new \LogicException("Missing Rust $module declarations");
                }
                parent::initHttp([$service]);
                continue;
            }

            // Database actions not yet declared are still documented by PHP, in registration order.
            if (!$service instanceof DatabasesService) {
                $service = new class () extends Service {
                };
                $service->setType(Service::TYPE_HTTP);
            }
            foreach ($this->routes[$module] as $definition) {
                $service->addAction($definition['name'], $this->declaration($definition));
            }
            parent::initHttp([$service]);
        }
    }

    /** @param array<string, mixed> $definition */
    private function method(array $definition): Method
    {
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
            type: isset($definition['type']) ? MethodType::from($definition['type']) : null,
            hide: System::getEnv('_APP_SDK_PREVIEW', 'disabled') === 'enabled' ? false : ($definition['previewOnlyPlatforms'] ?? false),
            public: $definition['public'] ?? true,
        );
    }

    /** @param array<string, mixed> $definition */
    private function declaration(array $definition): Action
    {
        $limits = [];
        foreach ($definition['limits'] as $limit) {
            $limits[] = $limit['failures']
                ? Limit::failures($limit['by'], $limit['limit'], $limit['seconds'], $limit['everyone'])
                : Limit::attempts($limit['by'], $limit['limit'], $limit['seconds'], $limit['everyone']);
        }

        // A list label preserves the SDK order, including deprecated spellings.
        if (isset($definition['sdkMethods'])) {
            $sdk = array_map(fn (array $method) => $this->method($method + $definition), $definition['sdkMethods']);
        } elseif (isset($definition['sdkAliases'])) {
            $sdk = [];
            foreach ($definition['sdkAliases'] as $alias) {
                $sdk[] = $this->method($alias + $definition);
            }
            if ($definition['currentFirst'] ?? false) {
                \array_unshift($sdk, $this->method($definition));
            } else {
                $sdk[] = $this->method($definition);
            }
        } else {
            $sdk = $this->method($definition);
        }

        $route = new class () extends Action {
        };
        $route->setHttpMethod($definition['method'])
            ->setHttpPath($definition['path'])
            ->callback(static fn () => throw new \LogicException('Documentation only'))
            ->desc($definition['summary'])
            ->label('scope', count($definition['scopes']) === 1 ? $definition['scopes'][0] : $definition['scopes'])
            ->label('abuse', $limits)
            ->label('sdk', $sdk);

        foreach ($definition['aliases'] as $alias) {
            $route->httpAlias($alias);
        }

        foreach ($definition['params'] as $param) {
            $validator = match ($param['validator']) {
                'PasswordFormat' => new PasswordFormat(new Text($param['max'] ?? 256, 0)),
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
                'CompoundUID' => new CompoundUID(),
                'FutureDatetime' => new Datetime(requireDateInFuture: true),
                'ProjectDatetime' => static function (Database $dbForProject): Datetime {
                    $limits = $dbForProject->getAdapter()->limits();
                    return new Datetime($limits->minDateTime, $limits->maxDateTime);
                },
                'Integer' => new Integer(),
                'IP' => new IP(),
                'URL' => new URL(),
                'Numeric' => new Numeric(),
                'JSONObject' => new ObjectValidator(),
                'EmbeddingTexts' => static fn (array $plan) => new ArrayList(new Text(0, requireNonBlank: true), $plan['databasesMaxEmbeddingTexts'] ?? APP_LIMIT_DATABASE_BATCH),
                'Permissions' => new Permissions($param['max'], array_map(PermissionType::from(...), $param['allowed'])),
                'DocumentBatch' => static fn (array $plan) => new ArrayList(new ObjectValidator(), $plan['databasesBatchSize'] ?? APP_LIMIT_DATABASE_BATCH),
                'FCM' => new FCM(),
                'Email' => new Email(allowEmpty: $param['allowEmpty'] ?? false),
                'Phone' => new Phone(allowEmpty: $param['allowEmpty'] ?? false),
                'SubscriptionRoles' => new Roles($param['max']),
                'Datetime' => new Datetime(requireDateInFuture: $param['future'] ?? false),
                'Domain' => new Domain(),
                'Roles' => new ArrayList(new Key(maxLength: $param['length']), $param['max']),
                'Redirect' => static fn ($redirectValidator) => $redirectValidator,
                'UserLabels' => new ArrayList(new Text($param['length'], allowList: [...Text::NUMBERS, ...Text::ALPHABET_UPPER, ...Text::ALPHABET_LOWER]), $param['max']),
                'Text' => new Text($param['max'], $param['min'] ?? 1),
                'LocaleCodes' => static fn ($localeCodes) => new WhiteList($localeCodes),
                'Notifications' => new Notifications(),
                'Boolean' => new Boolean($param['loose'] ?? true),
                'Collections' => new Collections(),
                'Databases' => new Databases(),
                'DocumentOperations' => new ArrayList(new Operation(type: 'documentsdb')),
                'Indexes' => new Indexes(),
                'Key' => new Key(),
                'IndexAttribute' => new Key(true),
                'IndexLength' => new Nullable(new Integer()),
                'Teams' => new Teams(),
                'Topics' => new Topics(),
                'Transactions' => new Transactions(),
                'Users' => new Users(),
                'Messages' => new Messages(),
                'Passkeys' => new Passkeys(),
                'Providers' => new Providers(),
                'Rules' => new Rules(),
                'FileTokens' => new FileTokens(),
                'ConsoleOAuth2ProvidersQueries' => new ConsoleOAuth2Providers(),
                'ContinentsQueries' => new Continents(),
                'CountriesQueries' => new Countries(),
                'CurrenciesQueries' => new Currencies(),
                'LanguagesQueries' => new Languages(),
                'LocaleCodesQueries' => new LocaleCodes(),
                'PhonesQueries' => new Phones(),
                'ScopesQueries' => new Scopes(),
                'Subscribers' => new Subscribers(),
                'Targets' => new Targets(),
                'Identities' => new Identities(),
                'Memberships' => new Memberships(),
                default => throw new \LogicException('Unknown SDK parameter validator'),
            };
            if (isset($param['arrayMax'])) {
                $validator = new ArrayList($validator, $param['arrayMax']);
            }
            if ($param['nullable'] ?? false) {
                $validator = $validator instanceof \Closure
                    ? static fn (...$resources) => new Nullable($validator(...$resources))
                    : new Nullable($validator);
            }
            $route->param(
                $param['name'],
                $param['default'],
                $validator,
                $param['description'],
                $param['optional'] ?? false,
                $param['injections'] ?? [],
                enum: isset($param['enum']) ? new Enum(...$param['enum']) : null,
                deprecated: $param['deprecated'] ?? false,
                example: $param['example'] ?? '',
            );
        }

        return $route;
    }
}
