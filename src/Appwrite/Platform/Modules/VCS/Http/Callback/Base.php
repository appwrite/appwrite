<?php

namespace Appwrite\Platform\Modules\VCS\Http\Callback;

use Appwrite\Auth\EncryptionKey;
use Appwrite\Auth\OAuth2;
use Appwrite\Extend\Exception;
use Appwrite\Platform\Action;
use Appwrite\Platform\Permission as AppwritePermission;
use Appwrite\Utopia\Database\Documents\User;
use Appwrite\Utopia\Response;
use Appwrite\Vcs\State;
use Utopia\Client\Adapter\Curl\Client as CurlAdapter;
use Utopia\Client\Client;
use Utopia\Database\Database;
use Utopia\Database\DateTime;
use Utopia\Database\Document;
use Utopia\Database\Exception\Duplicate;
use Utopia\Database\Id;
use Utopia\Database\Query;
use Utopia\Database\Validator\Authorization;
use Utopia\Platform\Scope\HTTP;
use Utopia\System\System;
use Utopia\Validator\Text;

/**
 * OAuth2 callback for OAuth2-based VCS providers. Exchanges the authorization
 * code for tokens and upserts a personal installation for the project carried
 * in the state parameter.
 */
abstract class Base extends Action
{
    use HTTP;
    use AppwritePermission;
    use Ownership;

    /**
     * Provider key in the `vcs` config registry.
     */
    abstract public static function getProvider(): string;

    /**
     * Provider display name, used in error messages.
     */
    abstract public static function getProviderName(): string;

    /**
     * Builds this provider's OAuth2 client, pointed at the server-side API
     * endpoint (token exchange is a server-to-server call, unlike Authorize's
     * browser-facing endpoint).
     */
    abstract protected function createOAuth2(Client $client, string $callback): OAuth2;

    public function __construct()
    {
        $key = static::getProvider();

        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_GET)
            ->setHttpPath('/v1/vcs/' . $key . '/callback')
            ->desc('Get installation and authorization from ' . $key)
            ->groups(['api', 'vcs'])
            ->label('scope', 'public')
            ->label('error', APP_VIEWS_DIR . '/general/error.phtml')
            ->param('code', '', new Text(2048, 0), 'OAuth2 code. This is a temporary code that the will be later exchanged for an access token.', true)
            ->param('state', '', new Text(APP_LIMIT_VCS_STATE, 0), 'OAuth2 state. Contains info sent when starting authorization flow.', true)
            ->inject('response')
            ->inject('dbForPlatform')
            ->inject('platform')
            ->inject('user')
            ->inject('authorization')
            ->callback($this->action(...));
    }

    public function action(
        string $code,
        string $state,
        Response $response,
        Database $dbForPlatform,
        array $platform,
        User $user,
        Authorization $authorization
    ) {
        $key = static::getProvider();

        if (empty($state)) {
            throw new Exception(Exception::GENERAL_ARGUMENT_INVALID, 'Missing state parameter. Please restart the installation from the Appwrite Console.');
        }

        // This endpoint is public -- without verifying the signature the
        // Authorize action put in state, anyone with their own valid
        // authorization code could pass an arbitrary projectId here and
        // attach their VCS account as an installation on another project.
        $state = State::verify($state, ...EncryptionKey::accepted());

        if ($state === null) {
            throw new Exception(Exception::GENERAL_ARGUMENT_INVALID, 'Invalid state parameter. Please restart the installation from the Appwrite Console.');
        }

        $projectId = $state->projectId;
        $settings = ($platform['consoleUrl'] ?? '') . "/projects/$projectId/settings";
        $redirectSuccess = $state->success ?: $settings;
        $redirectFailure = $state->failure ?: $settings;

        if ($state->isExpired()) {
            $this->failure($response, $redirectFailure, 'The installation request has expired. Please restart the installation from the Appwrite Console.');
            return;
        }

        if ($user->isEmpty() || $user->getId() !== $state->userId) {
            $this->failure($response, $redirectFailure, 'The installation was started by a different Appwrite account. Please sign in with that account, or restart the installation from the Appwrite Console.');
            return;
        }

        // Each state completes one installation; ids are capped at 36 characters
        try {
            $authorization->skip(fn () => $dbForPlatform->createDocument('vcsCommentLocks', new Document([
                '$id' => 'vcs-state-' . \substr(\hash('sha256', $state->nonce), 0, 26),
            ])));
        } catch (Duplicate) {
            $this->failure($response, $redirectFailure, 'This installation request was already used. Please restart the installation from the Appwrite Console.');
            return;
        }

        $project = $dbForPlatform->getDocument('projects', $projectId);

        if ($project->isEmpty()) {
            $this->failure($response, $state->failure, 'Project with the ID from state could not be found.', Exception::PROJECT_NOT_FOUND);
            return;
        }

        // The state was signed for whoever could reach the project when the installation started. The project may
        // have moved to another organization since, by a claimed transfer that removed its Git connections, so
        // only a member of the organization that owns it now may connect one
        if (!$authorization->skip(fn () => $user->isMember($dbForPlatform, (string) $project->getAttribute('teamInternalId', '')))) {
            $this->failure($response, $redirectFailure, 'You are no longer a member of the organization that owns this project. Please restart the installation from the Appwrite Console.', Exception::USER_UNAUTHORIZED);
            return;
        }

        $protocol = System::getEnv('_APP_OPTIONS_FORCE_HTTPS') === 'disabled' ? 'http' : 'https';
        $hostname = $platform['consoleHostname'] ?? '';

        if (empty($code)) {
            $this->failure($response, $redirectFailure, 'OAuth2 authorization code is missing.');
            return;
        }

        $callback = $protocol . '://' . $hostname . '/v1/vcs/' . $key . '/callback';
        // The VCS endpoints are the operator's own (_APP_VCS_*), which may be on a private network
        $oauth2 = $this->createOAuth2(new Client(new CurlAdapter()), $callback);

        $accessToken = $oauth2->getAccessToken($code);
        $refreshToken = $oauth2->getRefreshToken($code);
        $accessTokenExpiry = DateTime::addSeconds(new \DateTime(), \intval($oauth2->getAccessTokenExpiry($code)));

        if (empty($accessToken)) {
            $this->failure($response, $redirectFailure, 'Failed to exchange authorization code for an access token.');
            return;
        }

        $providerInstallationId = $oauth2->getUserID($accessToken);
        $owner = \method_exists($oauth2, 'getUserSlug') ? $oauth2->getUserSlug($accessToken) : '';

        if (empty($providerInstallationId) || empty($owner)) {
            $this->failure($response, $redirectFailure, 'Failed to get user information from ' . static::getProviderName() . '.');
            return;
        }

        $installation = $this->writeInstallationAsMember($dbForPlatform, $authorization, $user, $projectId, function (Document $project) use ($dbForPlatform, $providerInstallationId, $key, $projectId, $owner, $refreshToken, $accessToken, $accessTokenExpiry): Document {
            $projectInternalId = $project->getSequence();

            $installation = $dbForPlatform->findOne('installations', [
                Query::equal('providerInstallationId', [$providerInstallationId]),
                Query::equal('projectInternalId', [$projectInternalId]),
                Query::equal('provider', [$key]),
            ]);

            if ($installation->isEmpty()) {
                $teamId = $project->getAttribute('teamId', '');

                $installation = $dbForPlatform->createDocument('installations', new Document([
                    '$id' => Id::unique(),
                    '$permissions' => $this->getPermissions($teamId, $projectId),
                    'providerInstallationId' => $providerInstallationId,
                    'projectId' => $projectId,
                    'projectInternalId' => $projectInternalId,
                    'provider' => $key,
                    'organization' => $owner,
                    'personal' => true,
                    'personalRefreshToken' => $refreshToken,
                    'personalAccessToken' => $accessToken,
                    'personalAccessTokenExpiry' => $accessTokenExpiry,
                ]));
            } else {
                $installation = $dbForPlatform->updateDocument('installations', $installation->getId(), new Document([
                    'organization' => $owner,
                    'personal' => true,
                    'personalRefreshToken' => $refreshToken,
                    'personalAccessToken' => $accessToken,
                    'personalAccessTokenExpiry' => $accessTokenExpiry,
                ]));
            }

            return $installation;
        });

        if ($installation === null) {
            $this->failure($response, $redirectFailure, 'You are no longer a member of the organization that owns this project. Please restart the installation from the Appwrite Console.', Exception::USER_UNAUTHORIZED);
            return;
        }

        $response
            ->addHeader('Cache-Control', 'no-store, no-cache, must-revalidate, max-age=0')
            ->addHeader('Pragma', 'no-cache')
            ->redirect($redirectSuccess);
    }

    /**
     * Redirect back to the console with an error, or throw when no redirect is available.
     */
    protected function failure(Response $response, string $redirect, string $error, string $type = Exception::GENERAL_ARGUMENT_INVALID): void
    {
        if (empty($redirect)) {
            throw new Exception($type, $error);
        }

        $separator = \str_contains($redirect, '?') ? '&' : '?';
        $response
            ->addHeader('Cache-Control', 'no-store, no-cache, must-revalidate, max-age=0')
            ->addHeader('Pragma', 'no-cache')
            ->redirect($redirect . $separator . \http_build_query(['error' => $error]));
    }
}
