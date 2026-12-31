<?php

namespace Appwrite\Platform\Modules\Project\Http\Project\OAuth2\Google;

use Appwrite\Auth\OAuth2\Google;
use Appwrite\Event\Event as QueueEvent;
use Appwrite\Extend\Exception;
use Appwrite\Platform\Action;
use Appwrite\Platform\Modules\Project\Http\Project\OAuth2\Base;
use Appwrite\SDK\AuthType;
use Appwrite\SDK\Method;
use Appwrite\SDK\Response as SDKResponse;
use Appwrite\Utopia\Response;
use Utopia\Client\Client;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Validator\Authorization;
use Utopia\Validator\ArrayList;
use Utopia\Validator\Boolean;
use Utopia\Validator\Nullable;
use Utopia\Validator\Text;

class Update extends Base
{
    public static function getProviderId(): string
    {
        return 'google';
    }

    public static function getProviderClass(): string
    {
        return Google::class;
    }

    public static function getProviderLabel(): string
    {
        return 'Google';
    }

    public static function getProviderSDKMethod(): string
    {
        return 'updateOAuth2Google';
    }

    public static function getResponseModel(): string
    {
        return Response::MODEL_OAUTH2_GOOGLE;
    }

    public static function getClientIdName(): string
    {
        return 'Client ID';
    }

    public static function getClientIdExample(): string
    {
        return '120000000095-92ifjb00000000000000000000g7ijfb.apps.googleusercontent.com';
    }

    public static function getClientSecretName(): string
    {
        return 'Client Secret';
    }

    public static function getClientSecretExample(): string
    {
        return 'GOCSPX-2k8gsR0000000000000000VNahJj';
    }

    public static function getPromptValues(): array
    {
        return ['none', 'consent', 'select_account'];
    }

    public static function getPromptDefault(): array
    {
        return ['consent'];
    }

    public static function getPromptDescription(): string
    {
        return 'Array of Google OAuth2 prompt values. If "none" is included, it must be the only element. "none" means: don\'t display any authentication or consent screens. Must not be specified with other values. "consent" means: prompt the user for consent. "select_account" means: prompt the user to select an account.';
    }

    public static function getParameters(): array
    {
        return \array_merge(parent::getParameters(), [
            [
                '$id' => 'nativeClientIds',
                'name' => 'Native client IDs',
                'example' => '["YOUR_ANDROID_CLIENT_ID.apps.googleusercontent.com"]',
                'hint' => 'Additional OAuth2 client IDs accepted as ID token audiences for native sign-in. The Client ID is always accepted.',
                'max' => self::NATIVE_CLIENT_IDS_MAX,
            ],
        ]);
    }

    public function __construct()
    {
        $providerId = static::getProviderId();
        $providerLabel = static::getProviderLabel();

        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_PATCH)
            ->setHttpPath('/v1/project/oauth2/' . $providerId)
            ->desc('Update project OAuth2 ' . $providerLabel)
            ->groups(['api', 'project'])
            ->label('scope', 'project.oauth2.write')
            ->label('event', 'oauth2.[providerId].update')
            ->label('audits.event', 'project.oauth2.[providerId].update')
            ->label('audits.resource', 'project.oauth2/{response.$id}')
            ->label('sdk', new Method(
                namespace: 'project',
                group: 'oauth2',
                name: static::getProviderSDKMethod(),
                description: 'Update the project OAuth2 ' . $providerLabel . ' configuration.',
                auth: [AuthType::ADMIN, AuthType::KEY],
                responses: [
                    new SDKResponse(
                        code: Response::STATUS_CODE_OK,
                        model: static::getResponseModel(),
                    )
                ],
            ))
            ->param(static::getClientIdParamName(), null, new Nullable(new Text(256, 0)), static::getClientIdDescription(), optional: true)
            ->param(static::getClientSecretParamName(), null, new Nullable(new Text(512, 0)), static::getClientSecretDescription(), optional: true)
            ->param('prompt', null, static::getPromptValidator(), static::getPromptDescription(), optional: true, enum: static::getPromptEnum())
            ->param('enabled', null, new Nullable(new Boolean()), 'Browser-based OAuth2 sign-in status. Set to true to enable new session creation through the redirect flow. Setting to true will trigger end-to-end credentials validation, and will throw if the credentials are invalid. Has no effect on native sign-in, which is controlled by nativeEnabled only.', true)
            ->param('nativeClientIds', null, new Nullable(new ArrayList(new Text(256, 0), self::NATIVE_CLIENT_IDS_MAX)), 'Additional OAuth2 client IDs accepted as ID token audiences for native sign-in (Android and iOS client IDs). Together with the client ID, which is always accepted, these are the only client IDs whose tokens are trusted. Pass an empty array to clear the list.', optional: true)
            ->param('nativeEnabled', null, new Nullable(new Boolean()), 'Native Google sign-in status. This is the only switch for creating sessions from ID tokens obtained on device and is independent of enabled. Needs a client ID or at least one native client ID to match tokens against, but no client secret: this method verifies a signature rather than redeeming an authorization code.', true)
            ->inject('response')
            ->inject('dbForPlatform')
            ->inject('project')
            ->inject('authorization')
            ->inject('queueForEvents')
            ->inject('clientForOAuth2')
            ->callback($this->handle(...));
    }

    public function buildReadResponse(Document $project): Document
    {
        $providerId = static::getProviderId();
        $oAuthProviders = $project->getAttribute('oAuthProviders', []);
        $decoded = $this->decodeStoredSecret($project);

        return new Document([
            '$id' => $providerId,
            'enabled' => $oAuthProviders[$providerId . 'Enabled'] ?? false,
            static::getClientIdParamName() => $oAuthProviders[$providerId . 'Appid'] ?? '',
            static::getClientSecretParamName() => '',
            'prompt' => $decoded['prompt'] ?? static::getPromptDefault(),
            'nativeClientIds' => $oAuthProviders[$providerId . 'ClientIds'] ?? [],
            'nativeEnabled' => $oAuthProviders[$providerId . 'NativeEnabled'] ?? false,
        ]);
    }

    /**
     * Custom callback used instead of the parent's `action()` because Google
     * takes an additional optional `prompt` parameter. The method is named
     * differently to avoid an LSP-incompatible override of Base::action().
     */
    public function handle(
        ?string $clientId,
        ?string $clientSecret,
        ?array $prompt,
        ?bool $enabled,
        ?array $nativeClientIds,
        ?bool $nativeEnabled,
        Response $response,
        Database $dbForPlatform,
        Document $project,
        Authorization $authorization,
        QueueEvent $queueForEvents,
        Client $clientForOAuth2
    ): void {
        $providerId = static::getProviderId();
        $queueForEvents->setParam('providerId', $providerId);

        if ($prompt === []) {
            throw new Exception(Exception::GENERAL_ARGUMENT_INVALID, 'Prompt array cannot be empty.');
        }

        $this->validatePrompt($prompt);

        $encodeSecret = function (Document $project) use ($providerId, $clientSecret, $prompt): ?string {
            $storedRaw = $project->getAttribute('oAuthProviders', [])[$providerId . 'Secret'] ?? '';
            $existing = $this->decodeStoredSecret($project);

            // Backwards compatibility: secrets stored before the prompt feature
            // were saved as plain strings. Treat the raw value as clientSecret.
            if (!empty($storedRaw) && empty($existing)) {
                $existing = ['clientSecret' => $storedRaw];
            }

            $encodedSecret = \json_encode([
                'clientSecret' => $clientSecret ?? ($existing['clientSecret'] ?? ''),
                'prompt' => $prompt ?? ($existing['prompt'] ?? static::getPromptDefault()),
            ]);

            return $encodedSecret;
        };

        $project = $this->persistCredentials($project, $dbForPlatform, $authorization, $clientForOAuth2, $clientId, $encodeSecret, $enabled, $nativeClientIds, $nativeEnabled);

        $response->dynamic($this->buildReadResponse($project), static::getResponseModel());
    }
}
