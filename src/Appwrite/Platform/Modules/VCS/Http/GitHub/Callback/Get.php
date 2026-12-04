<?php

namespace Appwrite\Platform\Modules\VCS\Http\GitHub\Callback;

use Appwrite\Auth\EncryptionKey;
use Appwrite\Auth\OAuth2\Github as OAuth2Github;
use Appwrite\Extend\Exception;
use Appwrite\Platform\Permission as AppwritePermission;
use Appwrite\Utopia\Database\Documents\User;
use Appwrite\Utopia\Request;
use Appwrite\Utopia\Response;
use Appwrite\Vcs\Factory as VcsFactory;
use Appwrite\Vcs\State;
use Psr\Http\Client\ClientExceptionInterface;
use Utopia\Client\Client;
use Utopia\Database\Database;
use Utopia\Database\DateTime;
use Utopia\Database\Document;
use Utopia\Database\Exception\Duplicate;
use Utopia\Database\Id;
use Utopia\Database\Query;
use Utopia\Database\Validator\Authorization;
use Utopia\Domains\Domain;
use Utopia\Platform\Action;
use Utopia\Platform\Scope\HTTP;
use Utopia\Psr7\Header;
use Utopia\Psr7\Method;
use Utopia\Psr7\Request\Factory as RequestFactory;
use Utopia\System\System;
use Utopia\Validator\Text;
use Utopia\VCS\Adapter\Git\GitHub;

class Get extends Action
{
    use HTTP;
    use AppwritePermission;

    public static function getName()
    {
        return 'getVCSGitHubCallback';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_GET)
            ->setHttpPath('/v1/vcs/github/callback')
            ->desc('Get installation and authorization from GitHub app')
            ->groups(['api', 'vcs'])
            ->label('scope', 'public')
            ->label('error', APP_VIEWS_DIR . '/general/error.phtml')
            ->param('installation_id', '', new Text(256, 0), 'GitHub installation ID', true)
            ->param('setup_action', '', new Text(256, 0), 'GitHub setup action type', true)
            ->param('state', '', new Text(APP_LIMIT_VCS_STATE, 0), 'GitHub state. Contains info sent when starting authorization flow.', true)
            ->param('code', '', new Text(2048, 0), 'OAuth2 code. This is a temporary code that the will be later exchanged for an access token.', true)
            ->inject('vcsFactory')
            ->inject('project')
            ->inject('request')
            ->inject('response')
            ->inject('dbForPlatform')
            ->inject('platform')
            ->inject('user')
            ->inject('authorization')
            ->inject('clientForOAuth2')
            ->callback($this->action(...));
    }

    public function action(
        string $providerInstallationId,
        string $setupAction,
        string $state,
        string $code,
        VcsFactory $vcsFactory,
        Document $project,
        Request $request,
        Response $response,
        Database $dbForPlatform,
        array $platform,
        User $user,
        Authorization $authorization,
        Client $clientForOAuth2
    ) {
        $protocol = System::getEnv('_APP_OPTIONS_FORCE_HTTPS') === 'disabled' ? 'http' : 'https';
        $host = \parse_url('//' . ($platform['consoleHostname'] ?? ''), PHP_URL_HOST) ?: '';
        $domain = match (true) {
            \in_array($host, ['', 'localhost'], true), \filter_var($host, FILTER_VALIDATE_IP) !== false => null,
            System::getEnv('_APP_CONSOLE_ROOT_SESSION', 'disabled') === 'enabled' => '.' . ((new Domain($host))->getRegisterable() ?: $host),
            default => '.' . $host,
        };

        $pending = \array_filter(
            $request->getCookieParams(),
            fn (string $name) => \str_starts_with($name, COOKIE_NAME_GITHUB_STATE . '_'),
            ARRAY_FILTER_USE_KEY
        );

        // GitHub drops state when the flow ends on an existing installation's
        // settings page (setup_action=update), so fall back to the copy
        // Authorize left in a cookie. The signature below still applies.
        $fromCookie = empty($state) && $setupAction === 'update' && !empty($pending);
        $readable = false;
        $linkedTeams = [];

        if ($fromCookie) {
            // The cookie is sent on any top-level navigation to this URL, so it
            // cannot vouch for the installation_id and code beside it. It may
            // only relink an installation already linked to a project this user
            // can read, or to one in the cookie project's organization. Members
            // scoped to one project cannot read its siblings, hence the skips.
            $linkedIds = \array_map(
                fn (Document $installation) => $installation->getAttribute('projectId'),
                $authorization->skip(fn () => $dbForPlatform->find('installations', [
                    Query::equal('providerInstallationId', [$providerInstallationId]),
                    Query::equal('provider', ['github']),
                    Query::select(['projectId']),
                    Query::limit(APP_DATABASE_QUERY_MAX_VALUES),
                ]))
            );

            if (!empty($linkedIds)) {
                $readable = !$dbForPlatform->findOne('projects', [
                    Query::equal('$id', $linkedIds),
                ])->isEmpty();
                $linkedTeams = \array_map(
                    fn (Document $linked) => $linked->getAttribute('teamInternalId'),
                    $authorization->skip(fn () => $dbForPlatform->find('projects', [
                        Query::equal('$id', $linkedIds),
                        Query::select(['teamInternalId']),
                        Query::limit(APP_DATABASE_QUERY_MAX_VALUES),
                    ]))
                );
            }

            // GitHub returns nothing to tell pending connections apart by, so
            // with several, keep those this installation could be relinked into
            if (\count($pending) > 1) {
                $pending = \array_filter($pending, fn (string $cookie) => $readable || \in_array(
                    $dbForPlatform->getDocument('projects', (string) (\json_decode($cookie, true)['projectId'] ?? ''))->getAttribute('teamInternalId'),
                    $linkedTeams,
                    true
                ));
            }

            $fromCookie = \count($pending) === 1;
        }

        if ($fromCookie) {
            $state = \reset($pending);
        }

        if (empty($state)) {
            $ambiguous = $setupAction === 'update' && \count($pending) > 1;

            // Clear them so the next attempt finds a single pending connection
            if ($ambiguous) {
                foreach (\array_keys($pending) as $name) {
                    $response->addCookie(
                        $name,
                        '',
                        \time() - 3600,
                        COOKIE_PATH_GITHUB_STATE,
                        $domain,
                        $protocol === 'https',
                        true,
                        Response::COOKIE_SAMESITE_LAX
                    );
                }
            }

            throw new Exception(Exception::GENERAL_ARGUMENT_INVALID, match (true) {
                $setupAction === 'request' => 'Your request was sent to the organization owners. An owner must complete the installation from the Appwrite Console; approving the request on GitHub is not enough.',
                $ambiguous => 'GitHub connections were started for more than one project in this browser, so this one could not be matched to a project. Connect GitHub again from the project you want.',
                default => 'GitHub did not say which project this installation is for, so it could not be connected. Open your project\'s settings in the Appwrite Console and connect GitHub again.',
            });
        }

        // This endpoint is public -- without verifying the signature the
        // Authorize action put in state, anyone could pass an arbitrary
        // projectId here and attach an installation to another project.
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

        // One shot: once this project's flow ends, its cookie must not carry a
        // later one. Other projects' pending cookies are left alone.
        $name = COOKIE_NAME_GITHUB_STATE . '_' . $project->getSequence();

        if (isset($pending[$name])) {
            $response->addCookie(
                $name,
                '',
                \time() - 3600,
                COOKIE_PATH_GITHUB_STATE,
                $domain,
                $protocol === 'https',
                true,
                Response::COOKIE_SAMESITE_LAX
            );
        }

        // Create / Update installation
        if (!empty($providerInstallationId)) {
            if (empty($code)) {
                $this->failure($response, $redirectFailure, 'GitHub did not return an authorization code, so the installation could not be verified. Please restart the installation from the Appwrite Console.');
                return;
            }

            if ($fromCookie && !$readable && !\in_array($project->getAttribute('teamInternalId'), $linkedTeams, true)) {
                $this->failure($response, $redirectFailure, 'This GitHub installation is not connected to any project you can access, so it could not be linked. Ask someone who already uses it in one of their projects to connect GitHub for this project.');
                return;
            }

            $oauth2 = new OAuth2Github($clientForOAuth2, System::getEnv('_APP_VCS_GITHUB_CLIENT_ID', ''), System::getEnv('_APP_VCS_GITHUB_CLIENT_SECRET', ''), '');

            try {
                $accessToken = $oauth2->getAccessToken($code);
                $refreshToken = $oauth2->getRefreshToken($code);
                $accessTokenExpiry = DateTime::addSeconds(new \DateTime(), \intval($oauth2->getAccessTokenExpiry($code)));
            } catch (Exception) {
                $this->failure($response, $redirectFailure, 'Failed to exchange the GitHub authorization code. Please restart the installation from the Appwrite Console.');
                return;
            }

            if (!$this->canAccess($clientForOAuth2, $accessToken, $providerInstallationId)) {
                $this->failure($response, $redirectFailure, 'Your GitHub account does not have access to this installation. Please restart the installation from the Appwrite Console.');
                return;
            }

            try {
                $vcs = $vcsFactory->fromInstallation(new Document([
                    'provider' => 'github',
                    'providerInstallationId' => $providerInstallationId,
                ]));
                $owner = $vcs->getOwnerName($providerInstallationId);
                $personal = $oauth2->getUserSlug($accessToken) === $owner;
                $repositoryCount = $vcs instanceof GitHub ? $vcs->getInstallationRepositoryCount() : 0;
            } catch (\Throwable) {
                $this->failure($response, $redirectFailure, 'Failed to read the installation details from GitHub. Please restart the installation from the Appwrite Console.');
                return;
            }

            // The installation token reaches every repository the installation covers, so a user
            // who does not own the account must administer all of them, as organization owners do.
            if (!$personal && !$this->administersAll($clientForOAuth2, $accessToken, $providerInstallationId, $repositoryCount)) {
                $this->failure($response, $redirectFailure, 'Only the owner of this GitHub installation\'s account, or an organization owner, can connect it. Please ask them to connect GitHub from the Appwrite Console.');
                return;
            }

            $projectInternalId = $project->getSequence();

            $installation = $dbForPlatform->findOne('installations', [
                Query::equal('providerInstallationId', [$providerInstallationId]),
                Query::equal('projectInternalId', [$projectInternalId]),
                Query::equal('provider', ['github'])
            ]);

            if ($installation->isEmpty()) {
                $teamId = $project->getAttribute('teamId', '');

                $installation = new Document([
                    '$id' => Id::unique(),
                    '$permissions' => $this->getPermissions($teamId, $projectId),
                    'providerInstallationId' => $providerInstallationId,
                    'projectId' => $projectId,
                    'projectInternalId' => $projectInternalId,
                    'provider' => 'github',
                    'organization' => $owner,
                    'personal' => $personal,
                    'personalRefreshToken' => $refreshToken,
                    'personalAccessToken' => $accessToken,
                    'personalAccessTokenExpiry' => $accessTokenExpiry,
                ]);

                $installation = $dbForPlatform->createDocument('installations', $installation);
            } else {
                $installation = $dbForPlatform->updateDocument('installations', $installation->getId(), new Document([
                    'organization' => $owner,
                    'personal' => $personal,
                    'personalRefreshToken' => $refreshToken,
                    'personalAccessToken' => $accessToken,
                    'personalAccessTokenExpiry' => $accessTokenExpiry,
                ]));
            }
        } else {
            // GitHub sends setup_action=install on a completed installation,
            // update from the app's Configure page, and request when a member
            // asked the owners for approval. install and update should always
            // carry an installation_id, so without one they mean the caller
            // lacked permission to install.
            $error = match ($setupAction) {
                'request' => 'Your request was sent to the organization owners. An owner must complete the installation from the Appwrite Console; approving the request on GitHub is not enough.',
                'install', 'update', '' => 'Installation of the Appwrite GitHub App on organization accounts is restricted to organization owners. As a member of the organization, you do not have the necessary permissions to install this GitHub App. Please contact the organization owner to create the installation from the Appwrite Console.',
                default => 'Unexpected setup action "' . $setupAction . '" received from GitHub. Please restart the installation from the Appwrite Console.',
            };

            $this->failure($response, $redirectFailure, $error);
            return;
        }

        $response
            ->addHeader('Cache-Control', 'no-store, no-cache, must-revalidate, max-age=0')
            ->addHeader('Pragma', 'no-cache')
            ->redirect($redirectSuccess);
    }

    /**
     * Whether the installation is one the authorizing GitHub user can access.
     */
    private function canAccess(Client $client, string $accessToken, string $providerInstallationId): bool
    {
        $factory = new RequestFactory();
        $page = 1;

        do {
            try {
                $response = $client->sendRequest($factory->query(Method::GET, 'https://api.github.com/user/installations', [
                    'per_page' => 100,
                    'page' => $page,
                ], [
                    Header::ACCEPT => 'application/vnd.github+json',
                    Header::AUTHORIZATION => 'Bearer ' . $accessToken,
                    Header::USER_AGENT => 'Appwrite',
                ]));
            } catch (ClientExceptionInterface) {
                return false;
            }

            if ($response->getStatusCode() !== 200) {
                return false;
            }

            $body = \json_decode((string) $response->getBody(), true);
            $installations = \is_array($body['installations'] ?? null) ? $body['installations'] : [];

            foreach ($installations as $installation) {
                if ((string) ($installation['id'] ?? '') === $providerInstallationId) {
                    return true;
                }
            }

            $page++;
        } while (\count($installations) === 100);

        return false;
    }

    /**
     * Whether the authorizing GitHub user holds admin on every repository the installation covers.
     */
    private function administersAll(Client $client, string $accessToken, string $providerInstallationId, int $repositoryCount): bool
    {
        if ($repositoryCount < 1) {
            return false;
        }

        $factory = new RequestFactory();
        $seen = 0;
        $page = 1;

        do {
            try {
                $response = $client->sendRequest($factory->query(Method::GET, 'https://api.github.com/user/installations/' . \rawurlencode($providerInstallationId) . '/repositories', [
                    'per_page' => 100,
                    'page' => $page,
                ], [
                    Header::ACCEPT => 'application/vnd.github+json',
                    Header::AUTHORIZATION => 'Bearer ' . $accessToken,
                    Header::USER_AGENT => 'Appwrite',
                ]));
            } catch (ClientExceptionInterface) {
                return false;
            }

            if ($response->getStatusCode() !== 200) {
                return false;
            }

            $body = \json_decode((string) $response->getBody(), true);

            // The user sees only the repositories they can access, so a smaller total means some are hidden from them
            if (!\is_array($body) || ($body['total_count'] ?? null) !== $repositoryCount) {
                return false;
            }

            $repositories = \is_array($body['repositories'] ?? null) ? $body['repositories'] : [];

            foreach ($repositories as $repository) {
                if (($repository['permissions']['admin'] ?? false) !== true) {
                    return false;
                }
                $seen++;
            }

            $page++;
        } while (\count($repositories) === 100 && $seen < $repositoryCount);

        return $seen === $repositoryCount;
    }

    /**
     * Redirect back to the console with an error, or throw when no redirect is available.
     */
    private function failure(Response $response, string $redirect, string $error, string $type = Exception::GENERAL_ARGUMENT_INVALID): void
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
