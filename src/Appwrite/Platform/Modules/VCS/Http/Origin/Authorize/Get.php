<?php

namespace Appwrite\Platform\Modules\VCS\Http\Origin\Authorize;

use Appwrite\Auth\EncryptionKey;
use Appwrite\Auth\SigningKey;
use Appwrite\Extend\Exception;
use Appwrite\Platform\Action;
use Appwrite\SDK\AuthType;
use Appwrite\SDK\ContentType;
use Appwrite\SDK\Method;
use Appwrite\SDK\MethodType;
use Appwrite\SDK\Response as SDKResponse;
use Appwrite\Utopia\Database\Documents\User;
use Appwrite\Utopia\Response;
use Appwrite\Vcs\Factory as VcsFactory;
use Appwrite\Vcs\State;
use Utopia\Database\Document;
use Utopia\Platform\Scope\HTTP;
use Utopia\System\System;

class Get extends Action
{
    use HTTP;

    /**
     * Everything the integration touches: reading repository metadata,
     * cloning sources, pushing templates, deploying from pull requests,
     * commenting on them, and reporting build checks.
     */
    public const SCOPES = [
        'repository:contents:read',
        'repository:metadata:read',
        'repository:contents:write',
        'repository:pull_requests:read',
        'repository:pull_requests:write',
        'repository:pull_requests:reviews:read',
        'repository:pull_requests:reviews:write',
        'repository:checks:read',
        'repository:checks:write',
        // Code review reads a comment author's permission before answering them.
        'repository:members:read',
    ];

    public static function getName()
    {
        return 'getVCSOriginAuthorize';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_GET)
            ->setHttpPath('/v1/vcs/origin/authorize')
            ->desc('Create Origin app installation')
            ->groups(['api', 'vcs'])
            ->label('scope', 'vcs.write')
            ->label('error', APP_VIEWS_DIR . '/general/error.phtml')
            ->label('sdk', new Method(
                namespace: 'vcs',
                group: 'installations',
                name: 'createOriginInstallation',
                description: <<<EOT
                Begin Appwrite's Origin app installation to set up version control integration. This endpoint responds with a redirect URL to the Origin app's installation page on Cursor. The Origin app must be configured in your environment for this endpoint to work.
                EOT,
                auth: [AuthType::ADMIN],
                responses: [
                    new SDKResponse(
                        code: Response::STATUS_CODE_MOVED_PERMANENTLY,
                        model: Response::MODEL_NONE,
                    )
                ],
                contentType: ContentType::HTML,
                type: MethodType::WEBAUTH,
                // Preview SDK builds show the whole surface, so they do not hide.
                hide: System::getEnv('_APP_SDK_PREVIEW', 'disabled') !== 'enabled',
            ))
            ->param('success', '', fn ($redirectValidator) => $redirectValidator, 'URL to redirect back to console after a successful installation attempt.', true, ['redirectValidator'])
            ->param('failure', '', fn ($redirectValidator) => $redirectValidator, 'URL to redirect back to console after a failed installation attempt.', true, ['redirectValidator'])
            ->inject('response')
            ->inject('project')
            ->inject('platform')
            ->inject('user')
            ->inject('vcsConfigured')
            ->inject('vcsFactory')
            ->callback($this->action(...));
    }

    public function action(
        string $success,
        string $failure,
        Response $response,
        Document $project,
        array $platform,
        User $user,
        callable $vcsConfigured,
        VcsFactory $vcsFactory,
    ) {
        if (!$vcsConfigured('origin')) {
            throw new Exception(Exception::GENERAL_SERVER_ERROR, 'This endpoint is not implemented on this server. Please configure VCS (Version Control System) variables in .env file.');
        }

        $signingKey = SigningKey::current();
        if (empty($signingKey)) {
            throw new Exception(Exception::GENERAL_SERVER_ERROR, 'Signing key is not configured. Please configure _APP_OPENSSL_KEY_V' . EncryptionKey::version() . ' in .env file.');
        }

        // The callback is public and Origin performs no token exchange, so it
        // verifies this signature and that the console user who started the
        // flow is the one finishing it.
        $state = (string) \json_encode(State::create($project->getId(), $user->getId(), $success, $failure)->sign($signingKey));

        if (\strlen($state) > APP_LIMIT_VCS_STATE) {
            throw new Exception(Exception::GENERAL_ARGUMENT_INVALID, 'Redirect URLs are too long to complete the installation. Please use shorter success and failure URLs.');
        }

        $protocol = System::getEnv('_APP_OPTIONS_FORCE_HTTPS') === 'disabled' ? 'http' : 'https';
        $callback = $protocol . '://' . ($platform['consoleHostname'] ?? '') . '/v1/vcs/origin/callback';

        /** @var \Utopia\VCS\Adapter\Git\Origin $vcs */
        $vcs = $vcsFactory->fromProvider('origin');
        $installUrl = $vcs->getInstallUrl(
            System::getEnv('_APP_VCS_ORIGIN_CLIENT_ID', ''),
            self::SCOPES,
            $callback,
            $state
        );

        $response
            ->addHeader('Cache-Control', 'no-store, no-cache, must-revalidate, max-age=0')
            ->addHeader('Pragma', 'no-cache')
            ->redirect($installUrl);
    }
}
