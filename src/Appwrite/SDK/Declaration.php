<?php

namespace Appwrite\SDK;

use Appwrite\Alert\Severity;
use Appwrite\Auth\Validator\Hash\Argon2;
use Appwrite\Auth\Validator\Hash\Bcrypt;
use Appwrite\Auth\Validator\Hash\PHPass;
use Appwrite\Auth\Validator\Password;
use Appwrite\Auth\Validator\Phone;
use Appwrite\Event\Validator\Event;
use Appwrite\Event\Validator\FunctionEvent;
use Appwrite\Network\Validator\Fingerprint;
use Appwrite\Network\Validator\PublicURL;
use Appwrite\Platform\Modules\Compute\Validator\Specification as ComputeSpecification;
use Appwrite\Platform\Modules\Compute\Validator\VariableKey;
use Appwrite\Reviews\Strength;
use Appwrite\SDK\Specification\Validator\PasswordFormat;
use Appwrite\Task\Validator\Cron;
use Appwrite\Utopia\Database\Validator\CompoundUID;
use Appwrite\Utopia\Database\Validator\CustomId;
use Appwrite\Utopia\Database\Validator\Filename;
use Appwrite\Utopia\Database\Validator\Folder;
use Appwrite\Utopia\Database\Validator\KeywordId;
use Appwrite\Utopia\Database\Validator\Operation;
use Appwrite\Utopia\Database\Validator\ProjectId;
use Appwrite\Utopia\Database\Validator\Queries\Alerts;
use Appwrite\Utopia\Database\Validator\Queries\Attributes;
use Appwrite\Utopia\Database\Validator\Queries\Branches;
use Appwrite\Utopia\Database\Validator\Queries\Buckets;
use Appwrite\Utopia\Database\Validator\Queries\Collections;
use Appwrite\Utopia\Database\Validator\Queries\Columns;
use Appwrite\Utopia\Database\Validator\Queries\ConsoleOAuth2Providers;
use Appwrite\Utopia\Database\Validator\Queries\Continents;
use Appwrite\Utopia\Database\Validator\Queries\Countries;
use Appwrite\Utopia\Database\Validator\Queries\Currencies;
use Appwrite\Utopia\Database\Validator\Queries\Databases;
use Appwrite\Utopia\Database\Validator\Queries\Deployments;
use Appwrite\Utopia\Database\Validator\Queries\Escalations;
use Appwrite\Utopia\Database\Validator\Queries\Executions;
use Appwrite\Utopia\Database\Validator\Queries\Files;
use Appwrite\Utopia\Database\Validator\Queries\FileTokens;
use Appwrite\Utopia\Database\Validator\Queries\FunctionFrameworks;
use Appwrite\Utopia\Database\Validator\Queries\FunctionRuntimes;
use Appwrite\Utopia\Database\Validator\Queries\Functions;
use Appwrite\Utopia\Database\Validator\Queries\FunctionTemplates;
use Appwrite\Utopia\Database\Validator\Queries\Identities;
use Appwrite\Utopia\Database\Validator\Queries\Indexes;
use Appwrite\Utopia\Database\Validator\Queries\Insights;
use Appwrite\Utopia\Database\Validator\Queries\Installations;
use Appwrite\Utopia\Database\Validator\Queries\Keys;
use Appwrite\Utopia\Database\Validator\Queries\Languages;
use Appwrite\Utopia\Database\Validator\Queries\LocaleCodes;
use Appwrite\Utopia\Database\Validator\Queries\Logs;
use Appwrite\Utopia\Database\Validator\Queries\Memberships;
use Appwrite\Utopia\Database\Validator\Queries\Messages;
use Appwrite\Utopia\Database\Validator\Queries\Migrations;
use Appwrite\Utopia\Database\Validator\Queries\Monitors;
use Appwrite\Utopia\Database\Validator\Queries\Notifications;
use Appwrite\Utopia\Database\Validator\Queries\OAuth2Providers;
use Appwrite\Utopia\Database\Validator\Queries\Passkeys;
use Appwrite\Utopia\Database\Validator\Queries\Phones;
use Appwrite\Utopia\Database\Validator\Queries\Platforms;
use Appwrite\Utopia\Database\Validator\Queries\Policies;
use Appwrite\Utopia\Database\Validator\Queries\Presences;
use Appwrite\Utopia\Database\Validator\Queries\Projects;
use Appwrite\Utopia\Database\Validator\Queries\Providers;
use Appwrite\Utopia\Database\Validator\Queries\Reports;
use Appwrite\Utopia\Database\Validator\Queries\ReviewEvents;
use Appwrite\Utopia\Database\Validator\Queries\ReviewLearnings;
use Appwrite\Utopia\Database\Validator\Queries\ReviewRepositories;
use Appwrite\Utopia\Database\Validator\Queries\Reviews;
use Appwrite\Utopia\Database\Validator\Queries\Rules;
use Appwrite\Utopia\Database\Validator\Queries\Schedules;
use Appwrite\Utopia\Database\Validator\Queries\Scopes;
use Appwrite\Utopia\Database\Validator\Queries\SiteFrameworks;
use Appwrite\Utopia\Database\Validator\Queries\Sites;
use Appwrite\Utopia\Database\Validator\Queries\SiteTemplates;
use Appwrite\Utopia\Database\Validator\Queries\Subscribers;
use Appwrite\Utopia\Database\Validator\Queries\Tables;
use Appwrite\Utopia\Database\Validator\Queries\Targets;
use Appwrite\Utopia\Database\Validator\Queries\Teams;
use Appwrite\Utopia\Database\Validator\Queries\Topics;
use Appwrite\Utopia\Database\Validator\Queries\Transactions;
use Appwrite\Utopia\Database\Validator\Queries\Transfers;
use Appwrite\Utopia\Database\Validator\Queries\Users;
use Appwrite\Utopia\Database\Validator\Queries\Variables;
use Appwrite\Utopia\Database\Validator\Queries\VcsRepositories;
use Appwrite\Utopia\Database\Validator\Queries\VideoCaptions;
use Appwrite\Utopia\Database\Validator\Queries\VideoCodecs;
use Appwrite\Utopia\Database\Validator\Queries\VideoProfiles;
use Appwrite\Utopia\Database\Validator\Queries\VideoRenditions;
use Appwrite\Utopia\Database\Validator\Queries\Videos;
use Appwrite\Utopia\Database\Validator\Queries\Webhooks;
use Appwrite\Utopia\Request;
use Appwrite\Utopia\Request\Validator\File;
use Appwrite\Vcs\Validator\Directory;
use Utopia\Config\Config;
use Utopia\Database\Database;
use Utopia\Database\PermissionType;
use Utopia\Database\Validator\Datetime;
use Utopia\Database\Validator\Key;
use Utopia\Database\Validator\Permissions;
use Utopia\Database\Validator\Queries\Base;
use Utopia\Database\Validator\Query\Limit as QueryLimit;
use Utopia\Database\Validator\Query\Offset;
use Utopia\Database\Validator\Roles;
use Utopia\Database\Validator\Spatial;
use Utopia\Database\Validator\UID;
use Utopia\Domains\Validator\PublicDomain;
use Utopia\Emails\Validator\Email;
use Utopia\Query\Schema\ColumnType;
use Utopia\System\System;
use Utopia\Validator\AnyOf;
use Utopia\Validator\ArrayList;
use Utopia\Validator\Assoc;
use Utopia\Validator\Boolean;
use Utopia\Validator\Domain;
use Utopia\Validator\FloatValidator;
use Utopia\Validator\HexColor;
use Utopia\Validator\Hostname;
use Utopia\Validator\Identifier;
use Utopia\Validator\Integer;
use Utopia\Validator\IP;
use Utopia\Validator\JSON;
use Utopia\Validator\JSON\FCM;
use Utopia\Validator\JSON\ObjectValidator;
use Utopia\Validator\Label;
use Utopia\Validator\Multiple;
use Utopia\Validator\Nullable;
use Utopia\Validator\Numeric;
use Utopia\Validator\Range;
use Utopia\Validator\Text;
use Utopia\Validator\URL;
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
     * Resolve code choices and SDK enum names from the same configured icons.
     *
     * @param array<string, mixed> $param
     * @return array<string, mixed>
     */
    public static function avatarCode(array $param): array
    {
        $icons = Config::getParam(match ($param['enum']['name']) {
            'Browser' => 'avatar-browsers',
            'CreditCard' => 'avatar-credit-cards',
            'Flag' => 'avatar-flags',
            default => throw new \LogicException('Unknown avatar code enum'),
        });
        $param['validator'] = 'WhiteList';
        $param['values'] = \array_keys($icons);
        $param['strict'] = false;
        $param['enum']['map'] = \array_map(static fn (array $icon) => $icon['name'], $icons);
        $param['description'] = \str_replace('{codes}', \implode(', ', $param['values']), $param['description']);
        return $param;
    }

    /**
     * @param array<string, mixed> $param
     * @return Validator|\Closure
     */
    public static function validator(array $param): Validator|\Closure
    {
        $validator = match ($param['validator']) {
            'PasswordFormat' => new PasswordFormat(new Text($param['max'] ?? 256, $param['min'] ?? 0)),
            'FloatRange' => new Range($param['min'], $param['max'], Range::TYPE_FLOAT),
            'InjectedPublicURL' => static fn (PublicURL $publicURL) => $publicURL,
            'PhotoUserId' => static fn (Database $dbForProject) => new KeywordId('current()', $dbForProject->getMaxUidLength()),
            'HexColor' => new HexColor(),
            'Buckets' => new Buckets(),
            'Files' => new Files(),
            'Extensions' => new ArrayList(new Text(64), APP_LIMIT_ARRAY_PARAMS_SIZE),
            'Filename' => new Filename(128),
            'Folder' => new Folder(),
            'FileSize' => static fn (array $plan) => new Range(0, empty($plan['fileSize']) ? (int) System::getEnv('_APP_STORAGE_LIMIT', 0) : $plan['fileSize'] * 1000 * 1000),
            'File' => new File(),
            'Timezone' => new WhiteList(\timezone_identifiers_list()),
            'CaptionLanguage' => new WhiteList(\array_column(Config::getParam('locale-languages'), 'code2')),
            'ThumbnailFormat' => new WhiteList(\array_keys(Config::getParam('storage-outputs')), true),
            'ImageFormat' => new WhiteList([...\array_keys(Config::getParam('storage-outputs')), Request::NEGOTIATE_AUTO], true),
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
            'Point' => new Spatial(ColumnType::Point->value),
            'Line' => new Spatial(ColumnType::Linestring->value),
            'Polygon' => new Spatial(ColumnType::Polygon->value),
            'Int64' => new Integer(false, 64),
            'Float' => new FloatValidator(),
            'IP' => new IP(),
            'URL' => new URL(allowEmpty: $param['allowEmpty'] ?? false),
            'Numeric' => new Numeric(),
            'JSONObject' => new ObjectValidator(),
            'EmbeddingTexts' => static fn (array $plan) => new ArrayList(new Text(0, requireNonBlank: true), $plan['databasesMaxEmbeddingTexts'] ?? APP_LIMIT_DATABASE_BATCH),
            'Permissions' => new Permissions($param['max'], array_map(PermissionType::from(...), $param['allowed'])),
            'DocumentBatch' => static fn (array $plan) => new ArrayList(new ObjectValidator(), $plan['databasesBatchSize'] ?? APP_LIMIT_DATABASE_BATCH),
            'FCM' => new FCM(),
            'Email' => new Email(allowEmpty: $param['allowEmpty'] ?? false),
            'Phone' => new Phone(allowEmpty: $param['allowEmpty'] ?? false, normalize: $param['normalize'] ?? false),
            'SubscriptionRoles' => new Roles($param['max']),
            'Datetime' => new Datetime(requireDateInFuture: $param['future'] ?? false),
            'Domain' => new Domain(allowEmpty: $param['allowEmpty'] ?? false),
            'Roles' => new ArrayList(new Key(maxLength: $param['length']), $param['max']),
            'Redirect' => static fn ($redirectValidator) => $redirectValidator,
            'UserLabels' => new ArrayList(new Text($param['length'], allowList: [...Text::NUMBERS, ...Text::ALPHABET_UPPER, ...Text::ALPHABET_LOWER]), $param['max']),
            'Text' => new Text(
                $param['max'],
                $param['min'] ?? 1,
                allowList: match ($param['alphabet'] ?? null) {
                    'caption' => [...Text::ALPHABET_UPPER, ...Text::ALPHABET_LOWER, ...Text::NUMBERS, ' ', '-', '.', ',', '(', ')', '_', "'"],
                    'hex' => [...Text::NUMBERS, ...\range('a', 'f'), ...\range('A', 'F')],
                    'digits' => Text::NUMBERS,
                    'alphanumeric' => [...Text::NUMBERS, ...Text::ALPHABET_UPPER, ...Text::ALPHABET_LOWER],
                    null => [],
                    default => throw new \LogicException('Unknown SDK parameter alphabet'),
                },
                requireNonBlank: $param['requireNonBlank'] ?? false,
            ),
            'LocaleCodes' => static fn ($localeCodes) => new WhiteList($localeCodes),
            'Notifications' => new Notifications(),
            'Boolean' => new Boolean($param['loose'] ?? true),
            'Collections' => new Collections(),
            'Tables' => new Tables(),
            'Attributes' => new Attributes(),
            'Columns' => new Columns(),
            'Databases' => new Databases(),
            'Deployments' => new Deployments(),
            'DocumentOperations' => new ArrayList(new Operation(type: 'documentsdb')),
            'TransactionOperations' => new ArrayList(new Operation(type: $param['type'])),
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
            'Sites' => new Sites(),
            'Functions' => new Functions(),
            'FunctionFrameworks' => new FunctionFrameworks(),
            'FunctionRuntimes' => new FunctionRuntimes(),
            'FunctionTemplates' => new FunctionTemplates(),
            'SiteFrameworks' => new SiteFrameworks(),
            'SiteTemplates' => new SiteTemplates(),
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
            'Directory' => new Directory($param['max']),
            'ProjectId' => new ProjectId(),
            'Region' => new WhiteList(array_keys(array_filter(Config::getParam('regions'), static fn ($region) => !$region['disabled']))),
            'Hostname' => new Hostname(),
            'Fingerprint' => new Fingerprint(),
            'VariableKey' => new VariableKey($param['max']),
            'Platforms' => new Platforms(),
            'Executions' => new Executions(),
            'Logs' => new Logs(),
            'Variables' => new Variables(),
            'VideosQueries' => new Videos(),
            'VideoCaptionsQueries' => new VideoCaptions(),
            'VideoCodecsQueries' => new VideoCodecs(),
            'VideoRenditionsQueries' => new VideoRenditions(),
            'VideoProfiles' => new VideoProfiles(),
            'Protocols' => new WhiteList(array_keys(Config::getParam('protocols')), $param['strict']),
            'OptionalServices' => new WhiteList(array_keys(array_filter(Config::getParam('services'), static fn ($service) => $service['optional'])), $param['strict']),
            'EmailTemplates' => new WhiteList(Config::getParam('locale-templates')['email'] ?? [], $param['strict']),
            'AuthMethods' => new WhiteList(array_keys(Config::getParam('auth')), $param['strict']),
            'OAuthProviders' => new WhiteList(array_keys(Config::getParam('oAuthProviders', [])), $param['strict']),
            'OAuth2ProvidersQueries' => new OAuth2Providers(),
            'ReviewsQueries' => new Reviews(),
            'ReviewRepositoriesQueries' => new ReviewRepositories(),
            'ReviewEventsQueries' => new ReviewEvents(),
            'ReviewLearningsQueries' => new ReviewLearnings(),
            'AlertsQueries' => new Alerts(),
            'MonitorsQueries' => new Monitors(),
            'EscalationsQueries' => new Escalations(),
            'ReviewStrength' => new WhiteList(Strength::values(), true),
            'MonitorSeverity' => new WhiteList(Severity::values(), true),
            'AlertRoles' => new WhiteList(Config::getParam('alerts', [])['roles'] ?? [], true),
            'EscalationReference' => static fn (Database $dbForPlatform) => new AnyOf([new WhiteList([''], true), new UID($dbForPlatform->getMaxUidLength())], AnyOf::TYPE_STRING),
            'JSON' => new JSON(),
            'PresencesQueries' => new Presences(),
            'PresenceExpiry' => static fn () => new Datetime(new \DateTime(), (new \DateTime())->modify('+30 days'), requireDateInFuture: true),
            'PoliciesQueries' => new Policies(),
            'ProjectScopes' => new WhiteList(array_keys(Config::getParam('projectScopes')), $param['strict']),
            'SchedulesQueries' => new Schedules(),
            'Cron' => new Cron(),
            'FunctionEvent' => new FunctionEvent(),
            'ComputeRuntime' => new WhiteList(\array_keys(Config::getParam('runtimes')), true),
            'FunctionFramework' => new WhiteList(['', ...\array_keys(Config::getParam('functionFrameworks'))], true),
            'SiteFramework' => new WhiteList(\array_keys(Config::getParam('frameworks')), true),
            'FunctionTimeout' => new Range(1, (int) System::getEnv('_APP_FUNCTIONS_TIMEOUT', 900)),
            'SiteTimeout' => new Range(1, (int) System::getEnv('_APP_SITES_TIMEOUT', 30)),
            'ComputeSpecification' => static fn (array $plan) => new ComputeSpecification(
                $plan,
                Config::getParam('specifications', []),
                System::getEnv('_APP_COMPUTE_CPUS', 0),
                System::getEnv('_APP_COMPUTE_MEMORY', 0),
                $param['planKey']
            ),
            'Projects' => new Projects(),
            'Keys' => new Keys(),
            'Transfers' => new Transfers(),
            'IdentifierOrLabel' => new AnyOf([new Identifier($param['max']), new Label()], AnyOf::TYPE_STRING),
            'Label' => new Label(),
            'PublicURL' => static fn () => new Multiple([new URL($param['schemes']), new PublicDomain()], Multiple::TYPE_STRING),
            'Event' => new Event(),
            'Migrations' => new Migrations(),
            'Branches' => new Branches(),
            'Insights' => new Insights(),
            'Installations' => new Installations(),
            'LimitOffset' => new Base([new QueryLimit(), new Offset()]),
            'VcsRepositories' => new VcsRepositories(),
            'Webhooks' => new Webhooks(),
            'Reports' => new Reports(),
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
