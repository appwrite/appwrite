<?php

namespace Appwrite\Platform\Modules\Project\Http\Project\OAuth2;

use Appwrite\Extend\Exception;
use Appwrite\SDK\AuthType;
use Appwrite\SDK\Method;
use Appwrite\SDK\Response as SDKResponse;
use Appwrite\Utopia\Response;
use Utopia\Config\Config;
use Utopia\Database\Document;
use Utopia\Platform\Action;
use Utopia\Platform\Enum;
use Utopia\Platform\Scope\HTTP;
use Utopia\Validator\WhiteList;

class Get extends Action
{
    use HTTP;

    public static function getName()
    {
        return 'getProjectOAuth2';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_GET)
            ->setHttpPath('/v1/project/oauth2/:provider')
            ->desc('Get project OAuth2 provider')
            ->groups(['api', 'project'])
            ->label('scope', 'project.oauth2.read')
            ->label('sdk', new Method(
                namespace: 'project',
                group: 'oauth2',
                name: 'getOAuth2Provider',
                description: <<<EOT
                Get a single OAuth2 provider configuration. Credential fields (client secret, p8 file, key/team IDs) are write-only and always returned empty.
                EOT,
                auth: [AuthType::ADMIN, AuthType::KEY],
                responses: [
                    new SDKResponse(
                        code: Response::STATUS_CODE_OK,
                        model: [
                            Response::MODEL_OAUTH2_GITHUB,
                            Response::MODEL_OAUTH2_DISCORD,
                            Response::MODEL_OAUTH2_FIGMA,
                            Response::MODEL_OAUTH2_DROPBOX,
                            Response::MODEL_OAUTH2_DAILYMOTION,
                            Response::MODEL_OAUTH2_BITBUCKET,
                            Response::MODEL_OAUTH2_BITLY,
                            Response::MODEL_OAUTH2_BOX,
                            Response::MODEL_OAUTH2_AUTODESK,
                            Response::MODEL_OAUTH2_GOOGLE,
                            Response::MODEL_OAUTH2_ZOOM,
                            Response::MODEL_OAUTH2_ZOHO,
                            Response::MODEL_OAUTH2_YANDEX,
                            Response::MODEL_OAUTH2_X,
                            Response::MODEL_OAUTH2_WORDPRESS,
                            Response::MODEL_OAUTH2_WEBFLOW,
                            Response::MODEL_OAUTH2_TWITCH,
                            Response::MODEL_OAUTH2_STRIPE,
                            Response::MODEL_OAUTH2_SPOTIFY,
                            Response::MODEL_OAUTH2_SLACK,
                            Response::MODEL_OAUTH2_PODIO,
                            Response::MODEL_OAUTH2_NOTION,
                            Response::MODEL_OAUTH2_SALESFORCE,
                            Response::MODEL_OAUTH2_YAHOO,
                            Response::MODEL_OAUTH2_HUGGINGFACE,
                            Response::MODEL_OAUTH2_INSTAGRAM,
                            Response::MODEL_OAUTH2_PATREON,
                            Response::MODEL_OAUTH2_STRAVA,
                            Response::MODEL_OAUTH2_VK,
                            Response::MODEL_OAUTH2_NETLIFY,
                            Response::MODEL_OAUTH2_CLERK,
                            Response::MODEL_OAUTH2_SUPABASE,
                            Response::MODEL_OAUTH2_RAILWAY,
                            Response::MODEL_OAUTH2_REDDIT,
                            Response::MODEL_OAUTH2_VERCEL,
                            Response::MODEL_OAUTH2_ATLASSIAN,
                            Response::MODEL_OAUTH2_LINE,
                            Response::MODEL_OAUTH2_LINEAR,
                            Response::MODEL_OAUTH2_ROBLOX,
                            Response::MODEL_OAUTH2_WORKOS,
                            Response::MODEL_OAUTH2_RESEND,
                            Response::MODEL_OAUTH2_BIRD,
                            Response::MODEL_OAUTH2_CLOUDFLARE,
                            Response::MODEL_OAUTH2_LINKEDIN,
                            Response::MODEL_OAUTH2_DISQUS,
                            Response::MODEL_OAUTH2_AMAZON,
                            Response::MODEL_OAUTH2_ETSY,
                            Response::MODEL_OAUTH2_FACEBOOK,
                            Response::MODEL_OAUTH2_TRADESHIFT,
                            Response::MODEL_OAUTH2_PAYPAL,
                            Response::MODEL_OAUTH2_GITLAB,
                            Response::MODEL_OAUTH2_AUTHENTIK,
                            Response::MODEL_OAUTH2_AUTH0,
                            Response::MODEL_OAUTH2_FUSIONAUTH,
                            Response::MODEL_OAUTH2_KEYCLOAK,
                            Response::MODEL_OAUTH2_OIDC,
                            Response::MODEL_OAUTH2_APPLE,
                            Response::MODEL_OAUTH2_OKTA,
                            Response::MODEL_OAUTH2_KICK,
                            Response::MODEL_OAUTH2_MICROSOFT,
                            Response::MODEL_OAUTH2_TIKTOK,
                            Response::MODEL_OAUTH2_KAKAO,
                            Response::MODEL_OAUTH2_NAVER,
                            Response::MODEL_OAUTH2_VIPPS,
                        ],
                    )
                ]
            ))
            ->param('providerId', '', new WhiteList(\array_keys(\array_filter(Config::getParam('oAuthProviders', []), fn ($node) => empty($node['console']))), true), 'OAuth2 provider key. For example: github, google, apple.', aliases: ['provider'], enum: new Enum(name: 'ProjectOAuthProviderId', exclude: ['mock', 'mock-unverified', 'mock-no-email', 'mock-link-only', 'chatgpt']))
            ->inject('response')
            ->inject('project')
            ->callback($this->action(...));
    }

    public function action(
        string $providerId,
        Response $response,
        Document $project,
    ): void {
        $providers = Config::getParam('oAuthProviders', []);
        if (!\array_key_exists($providerId, $providers) || !($providers[$providerId]['enabled'] ?? false)) {
            throw new Exception(Exception::PROJECT_PROVIDER_UNSUPPORTED);
        }

        $actions = Base::getProviderActions();
        if (!isset($actions[$providerId])) {
            throw new Exception(Exception::PROJECT_PROVIDER_UNSUPPORTED);
        }

        $updateClass = $actions[$providerId];
        $action = new $updateClass();

        $response->dynamic($action->buildReadResponse($project), $updateClass::getResponseModel());
    }
}
