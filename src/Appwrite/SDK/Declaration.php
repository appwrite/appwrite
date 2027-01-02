<?php

namespace Appwrite\SDK;

use Appwrite\Auth\Validator\Hash\Argon2;
use Appwrite\Auth\Validator\Hash\Bcrypt;
use Appwrite\Auth\Validator\Hash\PHPass;
use Appwrite\Auth\Validator\Password;
use Appwrite\Auth\Validator\Phone;
use Appwrite\Network\Validator\PublicURL;
use Appwrite\Utopia\Database\Validator\CompoundUID;
use Appwrite\Utopia\Database\Validator\CustomId;
use Appwrite\Utopia\Database\Validator\Filename;
use Appwrite\Utopia\Database\Validator\Folder;
use Appwrite\Utopia\Database\Validator\KeywordId;
use Appwrite\Utopia\Database\Validator\Queries\Buckets;
use Appwrite\Utopia\Database\Validator\Queries\Continents;
use Appwrite\Utopia\Database\Validator\Queries\Countries;
use Appwrite\Utopia\Database\Validator\Queries\Currencies;
use Appwrite\Utopia\Database\Validator\Queries\Files;
use Appwrite\Utopia\Database\Validator\Queries\FileTokens;
use Appwrite\Utopia\Database\Validator\Queries\Identities;
use Appwrite\Utopia\Database\Validator\Queries\Languages;
use Appwrite\Utopia\Database\Validator\Queries\LocaleCodes;
use Appwrite\Utopia\Database\Validator\Queries\Memberships;
use Appwrite\Utopia\Database\Validator\Queries\Messages;
use Appwrite\Utopia\Database\Validator\Queries\Notifications;
use Appwrite\Utopia\Database\Validator\Queries\Passkeys;
use Appwrite\Utopia\Database\Validator\Queries\Phones;
use Appwrite\Utopia\Database\Validator\Queries\Presences;
use Appwrite\Utopia\Database\Validator\Queries\Providers;
use Appwrite\Utopia\Database\Validator\Queries\Subscribers;
use Appwrite\Utopia\Database\Validator\Queries\Targets;
use Appwrite\Utopia\Database\Validator\Queries\Teams;
use Appwrite\Utopia\Database\Validator\Queries\Topics;
use Appwrite\Utopia\Database\Validator\Queries\Users;
use Appwrite\Utopia\Database\Validator\Queries\VideoCaptions;
use Appwrite\Utopia\Database\Validator\Queries\VideoCodecs;
use Appwrite\Utopia\Database\Validator\Queries\VideoRenditions;
use Appwrite\Utopia\Database\Validator\Queries\Videos;
use Appwrite\Utopia\Request;
use Appwrite\Utopia\Request\Validator\File;
use Utopia\Config\Config;
use Utopia\Database\Database;
use Utopia\Database\PermissionType;
use Utopia\Database\Validator\Datetime as DatetimeValidator;
use Utopia\Database\Validator\Key;
use Utopia\Database\Validator\Permissions;
use Utopia\Database\Validator\Roles;
use Utopia\Database\Validator\UID;
use Utopia\Emails\Validator\Email;
use Utopia\System\System;
use Utopia\Validator\ArrayList;
use Utopia\Validator\Assoc;
use Utopia\Validator\Boolean;
use Utopia\Validator\HexColor;
use Utopia\Validator\Integer;
use Utopia\Validator\JSON\FCM as FCMValidator;
use Utopia\Validator\JSON\ObjectValidator as JSONObject;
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

    /**
     * Rebuild validators for retired Rust routes loaded by GraphQL.
     *
     * @param array<string, mixed> $param
     * @return Validator|\Closure
     */
    public static function validator(array $param): Validator|\Closure
    {
        $validator = match ($param['validator']) {
            'Range' => new Range($param['min'], $param['max']),
            'FloatRange' => new Range($param['min'], $param['max'], Range::TYPE_FLOAT),
            'WhiteList' => isset($param['arrayMax'])
                ? new ArrayList(new WhiteList($param['values'], $param['strict'] ?? true), $param['arrayMax'])
                : new WhiteList($param['values'], $param['strict'] ?? true),
            'KeywordId' => new KeywordId($param['keyword']),
            // The Rust API checks the code against the set's catalog.
            'AvatarCode' => new Text(32),
            'PhotoUserId' => new KeywordId('current()'),
            'UID' => ($param['injections'] ?? []) === ['dbForProject']
                ? static fn (Database $dbForProject) => new UID($dbForProject->getMaxUidLength())
                : new UID(),
            'CustomId' => ($param['injections'] ?? []) === ['dbForProject']
                ? static fn (Database $dbForProject) => new CustomId(false, $dbForProject->getMaxUidLength())
                : new CustomId(),
            'CompoundUID' => new CompoundUID(),
            'FCM' => new FCMValidator(),
            'Datetime' => new DatetimeValidator(requireDateInFuture: $param['future'] ?? false),
            'FutureDatetime' => new DatetimeValidator(requireDateInFuture: true),
            'PresenceExpiry' => static fn () => new DatetimeValidator(
                new \DateTime(),
                (new \DateTime())->modify('+30 days'),
                requireDateInFuture: true,
            ),
            'Integer' => new Integer(),
            'JSONObject' => new JSONObject(),
            'Messages' => new Messages(),
            'PasswordFormat' => new Text($param['max'] ?? 256),
            'Providers' => new Providers(),
            'Subscribers' => new Subscribers(),
            'SubscriptionRoles' => new Roles($param['max']),
            'Topics' => new Topics(),
            'Assoc' => new Assoc(),
            'Argon2' => new Argon2(),
            'Bcrypt' => new Bcrypt(),
            'PHPass' => new PHPass(),
            'Password' => new Password(allowEmpty: $param['allowEmpty'] ?? false),
            'Email' => new Email(allowEmpty: $param['allowEmpty'] ?? false),
            'Phone' => new Phone(allowEmpty: $param['allowEmpty'] ?? false, normalize: $param['normalize'] ?? false),
            'UserLabels' => new ArrayList(new Text($param['length'], allowList: [...Text::NUMBERS, ...Text::ALPHABET_UPPER, ...Text::ALPHABET_LOWER]), $param['max']),
            'Boolean' => new Boolean($param['loose'] ?? true),
            'Teams' => new Teams(),
            'Roles' => new ArrayList(new Key(maxLength: $param['length']), $param['max']),
            'Redirect' => static fn ($redirectValidator) => $redirectValidator,
            'Users' => new Users(),
            'Passkeys' => new Passkeys(),
            'Targets' => new Targets(),
            'Identities' => new Identities(),
            'Memberships' => new Memberships(),
            'LocaleCodesQueries' => new LocaleCodes(),
            'ContinentsQueries' => new Continents(),
            'CountriesQueries' => new Countries(),
            'PhonesQueries' => new Phones(),
            'CurrenciesQueries' => new Currencies(),
            'LanguagesQueries' => new Languages(),
            'Buckets' => new Buckets(),
            'Files' => new Files(),
            'FileTokens' => new FileTokens(),
            'PresencesQueries' => new Presences(),
            'Notifications' => new Notifications(),
            'VideosQueries' => new Videos(),
            'VideoCaptionsQueries' => new VideoCaptions(),
            'VideoCodecsQueries' => new VideoCodecs(),
            'VideoRenditionsQueries' => new VideoRenditions(),
            'CaptionLanguage' => new WhiteList(\array_column(Config::getParam('locale-languages'), 'code2')),
            'ThumbnailFormat' => new WhiteList(\array_keys(Config::getParam('storage-outputs')), true),
            'Extensions' => new ArrayList(new Text(64), APP_LIMIT_ARRAY_PARAMS_SIZE),
            'Filename' => new Filename(128),
            'Folder' => new Folder(),
            'FileSize' => static fn (array $plan) => new Range(0, empty($plan['fileSize']) ? (int) System::getEnv('_APP_STORAGE_LIMIT', 0) : $plan['fileSize'] * 1000 * 1000),
            'File' => new File(),
            'HexColor' => new HexColor(),
            'InjectedPublicURL' => static fn (PublicURL $publicURL) => $publicURL,
            'Timezone' => new WhiteList(\timezone_identifiers_list()),
            'ImageFormat' => new WhiteList([...\array_keys(Config::getParam('storage-outputs')), Request::NEGOTIATE_AUTO], true),
            'Permissions' => new Permissions($param['max'], \array_map(PermissionType::from(...), $param['allowed'])),
            'Text' => new Text($param['max'], $param['min'] ?? 1),
            default => throw new \LogicException('Unknown GraphQL parameter validator: ' . (string) $param['validator']),
        };
        if (isset($param['arrayMax']) && \in_array($param['validator'], ['UID', 'CompoundUID', 'Email'], true)) {
            $validator = $validator instanceof \Closure
                ? static fn (...$resources) => new ArrayList($validator(...$resources), $param['arrayMax'])
                : new ArrayList($validator, $param['arrayMax']);
        }
        if ($param['nullable'] ?? false) {
            return $validator instanceof \Closure
                ? static fn (...$resources) => new Nullable($validator(...$resources))
                : new Nullable($validator);
        }

        return $validator;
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
