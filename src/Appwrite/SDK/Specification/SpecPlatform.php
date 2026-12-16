<?php

namespace Appwrite\SDK\Specification;

use Appwrite\Abuse\Limit;
use Appwrite\Auth\MFA\Type;
use Appwrite\Auth\Validator\Hash\Argon2;
use Appwrite\Auth\Validator\Hash\Bcrypt;
use Appwrite\Auth\Validator\Hash\PHPass;
use Appwrite\Auth\Validator\Password;
use Appwrite\Auth\Validator\PasswordDictionary;
use Appwrite\Auth\Validator\PasswordStrength;
use Appwrite\Auth\Validator\Phone;
use Appwrite\Platform\Appwrite;
use Appwrite\Platform\Modules\Account\Services\Http as AccountService;
use Appwrite\Platform\Modules\Messaging\Services\Http as MessagingService;
use Appwrite\Platform\Modules\Storage\Services\Http as StorageService;
use Appwrite\Platform\Modules\Teams\Services\Http as TeamsService;
use Appwrite\Platform\Modules\Users\Services\Http as UsersService;
use Appwrite\SDK\AuthType;
use Appwrite\SDK\ContentType;
use Appwrite\SDK\Deprecated;
use Appwrite\SDK\Method;
use Appwrite\SDK\MethodType;
use Appwrite\SDK\Response;
use Appwrite\SDK\Specification\Validator\PasswordFormat;
use Appwrite\Storage\Bytes;
use Appwrite\Utopia\Database\Validator\CompoundUID;
use Appwrite\Utopia\Database\Validator\CustomId;
use Appwrite\Utopia\Database\Validator\Filename;
use Appwrite\Utopia\Database\Validator\Folder;
use Appwrite\Utopia\Database\Validator\KeywordId;
use Appwrite\Utopia\Database\Validator\Queries\Buckets;
use Appwrite\Utopia\Database\Validator\Queries\Files;
use Appwrite\Utopia\Database\Validator\Queries\Identities;
use Appwrite\Utopia\Database\Validator\Queries\Memberships;
use Appwrite\Utopia\Database\Validator\Queries\Messages;
use Appwrite\Utopia\Database\Validator\Queries\Passkeys;
use Appwrite\Utopia\Database\Validator\Queries\Providers;
use Appwrite\Utopia\Database\Validator\Queries\Subscribers;
use Appwrite\Utopia\Database\Validator\Queries\Targets;
use Appwrite\Utopia\Database\Validator\Queries\Teams;
use Appwrite\Utopia\Database\Validator\Queries\Topics;
use Appwrite\Utopia\Database\Validator\Queries\Users;
use Appwrite\Utopia\Request;
use Appwrite\Utopia\Request\Validator\File;
use Utopia\Compression\Compression;
use Utopia\Config\Config;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\PermissionType;
use Utopia\Database\Validator\Datetime;
use Utopia\Database\Validator\Key;
use Utopia\Database\Validator\Permissions;
use Utopia\Database\Validator\Roles;
use Utopia\Database\Validator\UID;
use Utopia\Emails\Validator\Email;
use Utopia\Http\Http;
use Utopia\Image\Gravity;
use Utopia\Platform\Enum;
use Utopia\System\System;
use Utopia\Validator\AllOf;
use Utopia\Validator\ArrayList;
use Utopia\Validator\Assoc;
use Utopia\Validator\Boolean;
use Utopia\Validator\HexColor;
use Utopia\Validator\Integer;
use Utopia\Validator\JSON\FCM;
use Utopia\Validator\JSON\ObjectValidator;
use Utopia\Validator\Nullable;
use Utopia\Validator\Range;
use Utopia\Validator\Text;
use Utopia\Validator\Validator;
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
            $module = match ($service::class) {
                AccountService::class => 'account',
                MessagingService::class => 'messaging',
                StorageService::class => 'storage',
                TeamsService::class => 'teams',
                UsersService::class => 'users',
                default => null,
            };
            if ($module === null) {
                parent::initHttp([$service]);
                continue;
            }

            if (empty($this->routes[$module])) {
                throw new \LogicException("Missing Rust declarations for $module");
            }

            foreach ($this->routes[$module] as $definition) {
                if ($definition['docs'] ?? true) {
                    $this->register($definition);
                }
            }
        }
    }

    /** @param array<string, mixed> $definition */
    private function register(array $definition): void
    {
        $limits = [];
        foreach ($definition['limits'] as $limit) {
            $limits[] = $limit['failures']
                ? Limit::failures($limit['by'], $limit['limit'], $limit['seconds'], $limit['everyone'])
                : Limit::attempts($limit['by'], $limit['limit'], $limit['seconds'], $limit['everyone']);
        }

        $methods = [];
        foreach ($definition['methods'] ?? [$definition] as $sdk) {
            // Map ordering depends on serde_json features. Keep example fields in SDK order.
            $examples = $sdk['requestExamples'] ?? [];
            foreach ($examples as $name => $example) {
                $examples[$name]['value'] = array_column($example['value'], 'value', 'name');
            }

            $methods[] = new Method(
                namespace: $definition['namespace'],
                group: $sdk['group'],
                name: $sdk['sdk'],
                description: $sdk['description'],
                auth: array_map(AuthType::from(...), $sdk['auth']),
                responses: array_map(fn (array $response) => new Response(...$response), $sdk['responses']),
                contentType: ContentType::from($sdk['contentType'] ?? ContentType::JSON->value),
                type: isset($sdk['type']) ? MethodType::from($sdk['type']) : null,
                deprecated: isset($sdk['deprecated']) ? new Deprecated(...$sdk['deprecated']) : null,
                // OAuth session creation is available to server SDKs in preview.
                hide: !empty($sdk['previewServer']) && System::getEnv('_APP_SDK_PREVIEW', 'disabled') !== 'enabled' ? [APP_SDK_PLATFORM_SERVER] : false,
                packaging: $sdk['packaging'] ?? false,
                requestType: ContentType::from($sdk['requestType'] ?? ContentType::JSON->value),
                public: $sdk['public'] ?? true,
                locationAuth: $sdk['locationAuth'] ?? [],
                requestExamples: $examples,
                additionalDescription: $sdk['additionalDescription'] ?? $sdk['description'],
            );
        }

        $scopes = $definition['scopes'];
        $route = Http::routes($definition['method'], $definition['path'])
            ->desc($definition['summary'])
            ->label('scope', count($scopes) === 1 ? $scopes[0] : $scopes)
            ->label('abuse', $limits)
            ->label('sdk', isset($definition['methods']) ? $methods : $methods[0]);

        foreach ($definition['aliases'] as $alias) {
            $route->alias($alias);
        }

        foreach ($definition['params'] as $param) {
            $default = $param['default'];
            $description = $param['description'];
            if (in_array($param['validator'], ['FileSize', 'NullableFileSize'], true)) {
                $limit = (int) System::getEnv('_APP_STORAGE_LIMIT', 0);
                $description = str_replace('{storageLimit}', Bytes::human($limit, 0), $description);
                if ($param['storageDefault'] ?? false) {
                    $default = fn (array $plan) => empty($plan['fileSize']) ? $limit : $plan['fileSize'] * 1000 * 1000;
                }
            }

            $route->param(
                $param['name'],
                $default,
                $this->validator($param),
                $description,
                $param['optional'] ?? false,
                $param['injections'] ?? [],
                skipValidation: $param['skipValidation'] ?? false,
                deprecated: $param['deprecated'] ?? false,
                example: $param['example'] ?? '',
                aliases: $param['aliases'] ?? [],
                enum: isset($param['enum']) ? new Enum(...$param['enum']) : null,
            );
        }
    }

    /** @param array<string, mixed> $param */
    private function validator(array $param): Validator|callable
    {
        return match ($param['validator']) {
            'CustomId' => new CustomId(),
            'UID' => new UID(),
            'Roles' => new ArrayList(new Key(maxLength: $param['length']), $param['max']),
            'Teams' => new Teams(),
            'Memberships' => new Memberships(),
            'Assoc' => new Assoc(),
            'Email' => new Email(),
            'Phone' => new Phone(),
            'Redirect' => fn ($redirectValidator) => $redirectValidator,
            'Argon2' => new Argon2(),
            'Attachments' => new Nullable(new ArrayList(new CompoundUID())),
            'AuthenticatorTypes' => new WhiteList([Type::TOTP]),
            'Bcrypt' => new Bcrypt(),
            'Boolean' => new Boolean(),
            'BucketPermissions' => new Nullable(new Permissions(APP_LIMIT_ARRAY_PARAMS_SIZE)),
            'Buckets' => new Buckets(),
            'CompoundUID' => new CompoundUID(),
            'Compression' => new WhiteList([Compression::NONE, Compression::GZIP, Compression::ZSTD], true),
            'Emails' => new ArrayList(new Email()),
            'EmptyEmail' => new Email(allowEmpty: true),
            'EmptyPhone' => new Phone(allowEmpty: true),
            'Encryption' => new WhiteList(['none', 'ssl', 'tls']),
            'Environments' => new WhiteList(['sandbox', 'production'], true),
            'Extensions' => new ArrayList(new Text(64), APP_LIMIT_ARRAY_PARAMS_SIZE),
            'Factors' => new WhiteList([Type::EMAIL, Type::PHONE, Type::TOTP, Type::RECOVERY_CODE, Type::CUSTOM]),
            'File' => new File(),
            'FilePermissions' => new Nullable(new Permissions(APP_LIMIT_ARRAY_PARAMS_SIZE, [PermissionType::Read, PermissionType::Update, PermissionType::Delete, PermissionType::Write])),
            'FileSize' => fn (array $plan) => new Range(0, empty($plan['fileSize']) ? (int) System::getEnv('_APP_STORAGE_LIMIT', 0) : $plan['fileSize'] * 1000 * 1000),
            'Filename' => new Filename(128),
            'Files' => new Files(),
            'Folder' => new Folder(),
            'FutureDatetime' => new Nullable(new Datetime(requireDateInFuture: true)),
            'Gravity' => new WhiteList(['auto', ...\array_column(Gravity::cases(), 'value')]),
            'HashVersions' => new WhiteList(['sha1', 'sha224', 'sha256', 'sha384', 'sha512/224', 'sha512/256', 'sha512', 'sha3-224', 'sha3-256', 'sha3-384', 'sha3-512']),
            'HexColor' => new HexColor(),
            'IdTokenProviders' => new WhiteList(array_keys(array_filter(Config::getParam('oAuthProviders', []), fn ($provider) => !empty($provider['idToken']))), true),
            'Identities' => new Identities(),
            'Integer' => new Integer(),
            'JsonObject' => new Nullable(new ObjectValidator()),
            'KeyText' => new Text(Database::LENGTH_KEY),
            'Labels' => new ArrayList(new Text(36, allowList: [...Text::NUMBERS, ...Text::ALPHABET_UPPER, ...Text::ALPHABET_LOWER]), APP_LIMIT_ARRAY_LABELS_SIZE),
            'LoginLifetime' => new Range(60, TOKEN_EXPIRATION_LOGIN_LONG),
            'LooseBoolean' => new Boolean(true),
            'MessageRoles' => new Roles(APP_LIMIT_ARRAY_PARAMS_SIZE),
            'Messages' => new Messages(),
            'NullableBoolean' => new Nullable(new Boolean()),
            'NullableCompoundUID' => new Nullable(new CompoundUID()),
            'NullableCompression' => new Nullable(new WhiteList([Compression::NONE, Compression::GZIP, Compression::ZSTD], true)),
            'NullableEmail' => new Nullable(new Email()),
            'NullableEmails' => new Nullable(new ArrayList(new Email())),
            'NullableEmptyEmail' => new Nullable(new Email(allowEmpty: true)),
            'NullableExtensions' => new Nullable(new ArrayList(new Text(64), APP_LIMIT_ARRAY_PARAMS_SIZE)),
            'NullableFCM' => new Nullable(new FCM()),
            'NullableFileSize' => fn (array $plan) => new Nullable(new Range(0, empty($plan['fileSize']) ? (int) System::getEnv('_APP_STORAGE_LIMIT', 0) : $plan['fileSize'] * 1000 * 1000)),
            'NullableInteger' => new Nullable(new Integer()),
            'NullableLoginLifetime' => new Nullable(new Range(60, TOKEN_EXPIRATION_LOGIN_LONG)),
            'NullableLooseBoolean' => new Nullable(new Boolean(true)),
            'NullableMessageRoles' => new Nullable(new Roles(APP_LIMIT_ARRAY_PARAMS_SIZE)),
            'NullablePasswordFormat' => fn ($project, $passwordsDictionary) => new Nullable($this->password($project, $passwordsDictionary)),
            'NullablePhone' => new Nullable(new Phone()),
            'NullablePriorities' => new Nullable(new WhiteList(['normal', 'high'])),
            'NullableProjectIds' => fn (Database $dbForProject) => new Nullable(new ArrayList(new UID($dbForProject->getMaxUidLength()))),
            'NullableRange' => new Nullable(new Range($param['min'], $param['max'])),
            'NullableRetention' => new Nullable(new Range(0, APP_PUSH_LEDGER_RETENTION)),
            'NullableText' => new Nullable(new Text($param['max'], $param['min'] ?? 1)),
            'OAuthProviders' => new WhiteList(\array_keys(Config::getParam('oAuthProviders')), true),
            'Opacity' => new Range(0, 1, Range::TYPE_FLOAT),
            'OptionalPasswordFormat' => fn ($project, $passwordsDictionary) => $this->password($project, $passwordsDictionary, true),
            'Output' => new WhiteList([...\array_keys(Config::getParam('storage-outputs')), Request::NEGOTIATE_AUTO], true),
            'PHPass' => new PHPass(),
            'Passkeys' => new Passkeys(),
            'Password' => new Password(),
            'PasswordFormat' => fn ($project, $passwordsDictionary) => $this->password($project, $passwordsDictionary),
            'PasswordText' => new PasswordFormat(new Text(256, 0)),
            'PrintableText' => new Text(256, 0, \array_map(\chr(...), \range(0x20, 0x7e))),
            'Priorities' => new WhiteList(['normal', 'high']),
            'ProjectCustomId' => fn (Database $dbForProject) => new CustomId(false, $dbForProject->getMaxUidLength()),
            'ProjectIds' => fn (Database $dbForProject) => new ArrayList(new UID($dbForProject->getMaxUidLength())),
            'ProjectUID' => fn (Database $dbForProject) => new UID($dbForProject->getMaxUidLength()),
            'ProviderTypes' => new WhiteList([MESSAGE_TYPE_EMAIL, MESSAGE_TYPE_SMS, MESSAGE_TYPE_PUSH]),
            'Providers' => new Providers(),
            'Range' => new Range($param['min'], $param['max']),
            'RecentId' => fn (Database $dbForProject) => new KeywordId('recent()', $dbForProject->getMaxUidLength()),
            'Scopes' => new ArrayList(new Text(APP_LIMIT_ARRAY_ELEMENT_SIZE), APP_LIMIT_ARRAY_PARAMS_SIZE),
            'Subscribers' => new Subscribers(),
            'Targets' => new Targets(),
            'Text' => new Text($param['max'], $param['min'] ?? 1),
            'TokenStatuses' => new WhiteList([QR_TOKEN_STATUS_APPROVED, QR_TOKEN_STATUS_REJECTED], true),
            'Topics' => new Topics(),
            'UnlimitedPasswordText' => new PasswordFormat(new Text(0)),
            'Users' => new Users(),
            default => throw new \LogicException('Unknown SDK parameter validator'),
        };
    }

    /** @param array<mixed> $passwordsDictionary */
    private function password(Document $project, array $passwordsDictionary, bool $allowEmpty = false): PasswordFormat
    {
        $auth = $project->getAttribute('auths', []);
        return new PasswordFormat(new AllOf([
            new PasswordStrength($auth['passwordStrength'] ?? [], allowEmpty: $allowEmpty),
            new PasswordDictionary(
                $passwordsDictionary,
                enabled: $auth['passwordDictionary'] ?? false,
                allowEmpty: $allowEmpty,
                denyList: $auth['passwordDictionaryDenyList'] ?? [],
            ),
        ], Validator::TYPE_STRING));
    }
}
