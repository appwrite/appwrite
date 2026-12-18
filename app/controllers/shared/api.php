<?php

use Appwrite\Abuse\Limit;
use Appwrite\Auth\Key;
use Appwrite\Bus\Events\RequestCompleted;
use Appwrite\Event\Context\Audit as AuditContext;
use Appwrite\Event\Event;
use Appwrite\Event\Message\Audit as AuditMessage;
use Appwrite\Event\Message\Func as FunctionMessage;
use Appwrite\Event\Message\Usage as UsageMessage;
use Appwrite\Event\Publisher\Audit;
use Appwrite\Event\Publisher\Func as FunctionPublisher;
use Appwrite\Event\Publisher\Usage as UsagePublisher;
use Appwrite\Event\Realtime;
use Appwrite\Event\Validator\Reason;
use Appwrite\Extend\Exception;
use Appwrite\Extend\Exception as AppwriteException;
use Appwrite\Functions\EventProcessor;
use Appwrite\Integrity\Mode;
use Appwrite\Integrity\Provider;
use Appwrite\Integrity\Token as IntegrityToken;
use Appwrite\Locking\Lock;
use Appwrite\Messaging\Adapter\Mqtt;
use Appwrite\Platform\Modules\Storage\Config\CacheControl;
use Appwrite\Platform\Modules\Storage\Config\StorageCacheControl;
use Appwrite\Platform\Modules\Videos\Base as VideosBase;
use Appwrite\Reference\Renderer;
use Appwrite\SDK\Method;
use Appwrite\SDK\MethodType;
use Appwrite\Usage\Context;
use Appwrite\Utopia\Database\Documents\User;
use Appwrite\Utopia\Request;
use Appwrite\Utopia\Response;
use Utopia\Abuse\Adapter\TimeLimit;
use Utopia\Bus\Bus;
use Utopia\Config\Config;
use Utopia\Console\Console;
use Utopia\Database\Database;
use Utopia\Database\DateTime;
use Utopia\Database\Document;
use Utopia\Database\Exception\Conflict as ConflictException;
use Utopia\Database\Exception\Duplicate as DuplicateException;
use Utopia\Database\PermissionType;
use Utopia\Database\Query;
use Utopia\Database\Role;
use Utopia\Database\Validator\Authorization;
use Utopia\Database\Validator\Authorization\Input;
use Utopia\Database\Validator\Roles;
use Utopia\Http\Http;
use Utopia\Http\Route;
use Utopia\Span\Span;
use Utopia\System\System;
use Utopia\Telemetry\Adapter as Telemetry;
use Utopia\Validator\WhiteList;

Http::init()
    ->groups(['api'])
    ->inject('route')
    ->inject('request')
    ->inject('response')
    ->inject('dbForPlatform')
    ->inject('dbForProject')
    ->inject('auditContext')
    ->inject('project')
    ->inject('projectIdFromPath')
    ->inject('user')
    ->inject('session')
    ->inject('servers')
    ->inject('mode')
    ->inject('team')
    ->inject('apiKey')
    ->inject('authorization')
    ->inject('lock')
    ->inject('impersonatorUser')
    ->inject('targetUser')
    ->inject('usage')
    ->inject('publisherForUsage')
    ->action(function (Route $route, Request $request, Response $response, Database $dbForPlatform, Database $dbForProject, AuditContext $auditContext, Document $project, string $projectIdFromPath, User $user, ?Document $session, array $servers, string $mode, Document $team, ?Key $apiKey, Authorization $authorization, Lock $lock, Document $impersonatorUser, User $targetUser, Context $usage, UsagePublisher $publisherForUsage) {

        /**
         * Handle user authentication and session validation.
         *
         * This function follows a series of steps to determine the appropriate user session
         * based on cookies, headers, and JWT tokens.
         *
         * Process:
         *
         * Project & Role Validation:
         * 1. Check if the project is empty. If so, throw an exception.
         * 2. Get the roles configuration.
         * 3. Determine the role for the user based on the user document.
         * 4. Get the scopes for the role.
         *
         * API Key Authentication:
         * 5. If there is an API key:
         *    - Verify no user session exists simultaneously
         *    - Check if key is expired
         *    - Set role and scopes from API key
         *    - Handle special app role case
         *    - For standard keys, update last accessed time
         *
         * User Activity:
         * 6. If the project is not the console and user is not admin:
         *    - Update user's last activity timestamp
         *
         * Access Control:
         * 7. Get the method from the route
         * 8. Validate namespace permissions
         * 9. Validate scope permissions
         * 10. Check if user is blocked
         *
         * Security Checks:
         * 11. Verify password status (check if reset required)
         * 12. Validate MFA requirements:
         *     - Check if MFA is enabled
         *     - Verify email status
         *     - Verify phone status
         *     - Verify authenticator status
         * 13. Handle Multi-Factor Authentication:
         *     - Check remaining required factors
         *     - Validate factor completion
         *     - Throw exception if factors incomplete
         */

        // Bind project management authorization to the project in the path.
        if ($projectIdFromPath !== '') {
            $headerProjectId = $request->getHeaderLine('x-appwrite-project', '');

            foreach ([$headerProjectId, $project->getId()] as $contextProjectId) {
                if ($contextProjectId !== '' && $contextProjectId !== 'console' && $contextProjectId !== $projectIdFromPath) {
                    throw new Exception(Exception::USER_UNAUTHORIZED);
                }
            }
        }

        // Step 1: Check if project is empty
        if ($project->isEmpty()) {
            throw new Exception(Exception::PROJECT_NOT_FOUND);
        }

        // Step 2: Get roles configuration
        $roles = Config::getParam('roles', []);

        // Step 3: Determine role for user
        // TODO get scopes from the identity instead of the user roles config. The identity will containn the scopes the user authorized for the access token.

        $role = $user->isEmpty()
            ? Role::guests()->toString()
            : Role::users()->toString();

        // Step 4: Get scopes for the role
        $scopes = $roles[$role]['scopes'];

        // Step 5: API Key Authentication
        if ($request->getHeaderLine('x-appwrite-key') !== '' && $apiKey === null) {
            throw new Exception(Exception::USER_UNAUTHORIZED);
        }

        if (! empty($apiKey)) {
            // Check if key is expired
            if ($apiKey->isExpired()) {
                throw new Exception(Exception::PROJECT_KEY_EXPIRED);
            }

            // Organization and account keys act through the Console API only, so refuse them before the key is touched or audited.
            // Organization scopes name organization resources, and some share a name with a project scope (monitors.*, keys.*):
            // on any other project they would reach that project's own routes in every project of the organization.
            if ($apiKey->getType() === API_KEY_ORGANIZATION && $project->getId() !== 'console') {
                throw new Exception(Exception::USER_UNAUTHORIZED, 'Organization API keys can only be used with the console project.');
            }

            // Account keys would inject the console user's roles (user:{id}, users, team:{orgId}) into that project's data plane,
            // where caller-chosen console user and organization IDs can collide with the project's own users and teams.
            if ($apiKey->getType() === API_KEY_ACCOUNT && $project->getId() !== 'console') {
                throw new Exception(Exception::USER_UNAUTHORIZED, 'Account API keys can only be used with the console project.');
            }

            // Set role and scopes from API key. Every key also holds 'public', which guests already have, so endpoints open to anyone stay open to keys.
            $role = $apiKey->getRole();
            $scopes = [...$apiKey->getScopes(), 'public'];

            // Handle special key role case
            if ($apiKey->getRole() === User::ROLE_KEYS) {
                // Disable authorization checks for project API keys
                // Dynamic supported for backwards compatibility
                if (($apiKey->getType() === API_KEY_STANDARD || $apiKey->getType() === API_KEY_EPHEMERAL || $apiKey->getType() === 'dynamic') && $apiKey->getProjectId() === $project->getId()) {
                    $authorization->setStatus(false);
                }

                $user = new User([
                    '$id' => '',
                    'status' => true,
                    'type' => ACTOR_TYPE_KEY_PROJECT,
                    'email' => 'app.' . $project->getId() . '@service.' . $request->getHostname(),
                    'password' => '',
                    'name' => $apiKey->getName(),
                ]);

                $auditContext->user = $user;
            }

            // For standard keys, update last accessed time
            if (\in_array($apiKey->getType(), [API_KEY_STANDARD, API_KEY_ORGANIZATION, API_KEY_ACCOUNT])) {
                $dbKey = null;
                $keyOwnerInternalId = '';
                $secret = $request->getHeaderLine('x-appwrite-key', '');
                if (! empty($apiKey->getProjectId())) {
                    $dbKey = Key::find($project->getAttribute('keys', []), $secret);
                    $keyOwnerInternalId = (string) ($project->getSequence() ?: $project->getId());
                } elseif (! empty($apiKey->getUserId())) {
                    $dbKey = Key::find($user->getAttribute('keys', []), $secret);
                    $keyOwnerInternalId = (string) ($user->getSequence() ?: $user->getId());
                } elseif (! empty($apiKey->getTeamId())) {
                    $dbKey = Key::find($team->getAttribute('keys', []), $secret);
                    $keyOwnerInternalId = (string) ($team->getSequence() ?: $team->getId());
                }

                if (!$dbKey) {
                    throw new Exception(Exception::USER_UNAUTHORIZED);
                }

                $updates = new Document();

                $accessedAt = $dbKey->getAttribute('accessedAt', 0);

                if (DateTime::formatTz(DateTime::addSeconds(new \DateTime(), -APP_KEY_ACCESS)) > $accessedAt) {
                    $updates->setAttribute('accessedAt', DateTime::now());
                }

                // SDKs send display names such as "Go" or "Node.js"; the allowlist is lowercase.
                $sdkValidator = new WhiteList($servers, true);
                $sdk = \strtolower($request->getHeaderLine('x-sdk-name', ''));

                if ($sdk !== '' && $sdkValidator->isValid($sdk)) {
                    $sdks = $dbKey->getAttribute('sdks', []);

                    if (! in_array($sdk, $sdks)) {
                        $sdks[] = $sdk;

                        $updates->setAttribute('sdks', $sdks);
                        $updates->setAttribute('accessedAt', DateTime::now());
                    }
                }

                $updatedKey = $updates->isEmpty()
                    ? null
                    : $lock->tryWithKey(
                        'lock:platform:'.$keyOwnerInternalId.':keys:'.$dbKey->getId(),
                        fn () => $authorization->skip(fn () => $dbForPlatform->updateDocument('keys', $dbKey->getId(), $updates)),
                        target: 'keys'
                    );

                if ($updatedKey instanceof Document) {
                    if (! empty($apiKey->getProjectId())) {
                        $dbForPlatform->getAuthorization()->skip(fn () => $dbForPlatform->purgeCachedDocument('projects', $project->getId()));
                    } elseif (! empty($apiKey->getUserId())) {
                        $dbForPlatform->getAuthorization()->skip(fn () => $dbForPlatform->purgeCachedDocument('users', $user->getId()));
                    } elseif (! empty($apiKey->getTeamId())) {
                        $dbForPlatform->getAuthorization()->skip(fn () => $dbForPlatform->purgeCachedDocument('teams', $team->getId()));
                    }
                }

                // Audit only reads these attributes, avoid cloning the whole user with its sessions, memberships and tokens
                $auditUser = new Document([
                    '$id' => $user->getId(),
                    '$sequence' => $user->getSequence(),
                    'name' => $user->getAttribute('name', ''),
                    'email' => $user->getAttribute('email', ''),
                    'type' => match ($apiKey->getType()) {
                        API_KEY_STANDARD => ACTOR_TYPE_KEY_PROJECT,
                        API_KEY_ACCOUNT => ACTOR_TYPE_KEY_ACCOUNT,
                        default => ACTOR_TYPE_KEY_ORGANIZATION,
                    },
                ]);

                if ($apiKey->getType() === API_KEY_STANDARD || $apiKey->getType() === API_KEY_ORGANIZATION) {
                    $auditUser
                        ->setAttribute('$id', $dbKey->getId())
                        ->setAttribute('$sequence', $dbKey->getSequence());
                }

                $auditContext->user = $auditUser;
            }

            // Apply permission
            if ($apiKey->getType() === API_KEY_ORGANIZATION) {
                $authorization->addRole(Role::team($team->getId())->toString());
                $authorization->addRole(Role::team($team->getId(), 'owner')->toString());
            } elseif ($apiKey->getType() === API_KEY_ACCOUNT) {
                $authorization->addRole(Role::user($user->getId())->toString());
                $authorization->addRole(Role::users()->toString());

                if ($user->getAttribute('emailVerification', false) || $user->getAttribute('phoneVerification', false)) {
                    $authorization->addRole(Role::user($user->getId(), Roles::DIMENSION_VERIFIED)->toString());
                    $authorization->addRole(Role::users(Roles::DIMENSION_VERIFIED)->toString());
                } else {
                    $authorization->addRole(Role::user($user->getId(), Roles::DIMENSION_UNVERIFIED)->toString());
                    $authorization->addRole(Role::users(Roles::DIMENSION_UNVERIFIED)->toString());
                }

                foreach (\array_filter($user->getAttribute('memberships', []), fn ($membership) => ($membership['confirm'] ?? false) === true) as $nodeMembership) {
                    $authorization->addRole(Role::team($nodeMembership['teamId'])->toString());
                    $authorization->addRole(Role::member($nodeMembership->getId())->toString());
                    foreach (($nodeMembership['roles'] ?? []) as $nodeRole) {
                        $authorization->addRole(Role::team($nodeMembership['teamId'], $nodeRole)->toString());
                    }
                }

                foreach ($user->getAttribute('labels', []) as $nodeLabel) {
                    $authorization->addRole('label:' . $nodeLabel);
                }
            }
        } // Admin User Authentication
        elseif (($project->getId() === 'console' && ! $team->isEmpty() && ! $user->isEmpty()) || ($project->getId() !== 'console' && ! $user->isEmpty() && $mode === APP_MODE_ADMIN)) {
            // On the console project, $team is the organization the route itself acts on (see the
            // team resource), which is what lets its membership roles become the bare
            // owner/developer/admin roles below.
            $teamId = $team->getId();
            $adminRoles = [];
            $membershipSource = !$impersonatorUser->isEmpty() ? $targetUser : $user;
            $memberships = $membershipSource->getAttribute('memberships', []);
            foreach ($memberships as $membership) {
                if ($membership->getAttribute('confirm', false) === true && $membership->getAttribute('teamId') === $teamId) {
                    $adminRoles = $membership->getAttribute('roles', []);
                    break;
                }
            }

            if (empty($adminRoles)) {
                throw new Exception(Exception::USER_UNAUTHORIZED);
            }

            $projectId = $project->getId();
            if (str_starts_with($route->getPath(), '/v1/organization/projects')) {
                // Organization routes act on the project in the path; without one they act on the whole organization.
                $projectId = $projectIdFromPath !== '' ? $projectIdFromPath : 'console';
            } elseif ($projectId === 'console' && str_starts_with($route->getPath(), '/v1/projects/:projectId')) {
                $projectId = $projectIdFromPath;
            }

            // Base scopes for admin users to allow listing teams and projects.
            // Useful for those who have project-specific roles but don't have team-wide role.
            $scopes = ['teams.read', 'projects.read'];
            foreach ($adminRoles as $adminRole) {
                $isTeamWideRole = ! str_starts_with($adminRole, 'project-');
                // Role names carry no '-', so everything before the last '-' must be exactly
                // 'project-{projectId}': a prefix match would leak a grant on project 'app2' to project 'app'.
                $isProjectSpecificRole = $projectId !== 'console'
                    && ! $isTeamWideRole
                    && \substr($adminRole, 0, (int) \strrpos($adminRole, '-')) === 'project-' . $projectId;

                if ($isTeamWideRole || $isProjectSpecificRole) {
                    $role = match (str_starts_with($adminRole, 'project-')) {
                        true => substr($adminRole, strrpos($adminRole, '-') + 1),
                        false => $adminRole,
                    };
                    $roleScopes = $roles[$role]['scopes'] ?? [];
                    $scopes = \array_merge($scopes, $roleScopes);
                    $authorization->addRole($role);
                }
            }

            /**
             * For console projects resource, we use platform DB.
             * Enabling authorization restricts admin user to the projects they have access to.
             */
            $isProjectsRead = $project->getId() === 'console' && \in_array($route->getPath(), ['/v1/projects', '/v1/projects/:projectId'], true);
            $isOrganizationProjectsRead = $request->getMethod() === Request::METHOD_GET && \in_array($route->getPath(), ['/v1/organization/projects', '/v1/organization/projects/:projectId'], true);
            if ($isProjectsRead || $isOrganizationProjectsRead) {
                $authorization->setStatus(true);
            } else {
                // Otherwise, disable authorization checks.
                $authorization->setStatus(false);
            }
        }

        $scopes = \array_unique($scopes);

        // Intentional: impersonators get users.read so they can discover a target user
        // before impersonation starts, and keep that access while impersonating. Discovery
        // is all it covers -- listing users and reading one user document -- because
        // users.read also reaches another user's MFA recovery codes and challenge secrets,
        // which are enough to pass that user's second factor. An impersonator holds the
        // flag on their own account, not a role on the project, so they get the browse
        // they need and nothing that reads someone else's credentials.
        $isUserDiscovery = $request->getMethod() === Request::METHOD_GET
            && \in_array($route->getPath(), ['/v1/users', '/v1/users/:userId'], true);

        if (
            $isUserDiscovery
            && !$user->isEmpty()
            && !\in_array('users.read', $scopes, true)
            && (
                $user->getAttribute('impersonator', false)
                || !$impersonatorUser->isEmpty()
            )
        ) {
            $scopes[] = 'users.read';
            $response->setHideCredentials(true);
        }

        // Reading users is not authority over their credentials. Minted keys are exempt, as their minter could grant users.write
        // and user migrations read hashes with users.read; OAuth2 tokens only delegate their holder's role
        $isMintedKey = ! empty($apiKey) && $apiKey->getType() !== API_KEY_OAUTH2;
        if (\in_array('users.read', $scopes, true) && ! \in_array('users.write', $scopes, true) && ! $isMintedKey) {
            $response->setHideCredentials(true);
        }

        $authorization->addRole($role);
        $rolesSource = $impersonatorUser->isEmpty() ? $user : $targetUser;
        foreach ($rolesSource->getRoles($authorization) as $authRole) {
            $authorization->addRole($authRole);
        }

        $isAdminProjectRequest = ! $user->isEmpty()
            && $project->getId() !== 'console'
            && $mode === APP_MODE_ADMIN;
        $isOAuthAdminKey = ! empty($apiKey)
            && $apiKey->getType() === API_KEY_OAUTH2
            && $apiKey->getRole() === User::ROLE_OWNER;

        if ($isAdminProjectRequest && $isOAuthAdminKey) {
            $authorization->setStatus(false);
        }

        if (!$impersonatorUser->isEmpty() && !$targetUser->isEmpty()) {
            $dbForProject->setMetadata('user', $targetUser->getId());
            $dbForPlatform->setMetadata('user', $targetUser->getId());
        }

        /**
         * We disable authorization checks above to ensure other endpoints (list teams, members, etc.) will continue working.
         * But, for actions on resources (sites, functions, etc.) in a non-console project, we explicitly check
         * whether the admin user has necessary permission on the project (sites, functions, etc. don't have permissions associated to them).
         */
        if (empty($apiKey) && ! $user->isEmpty() && $project->getId() !== 'console' && $mode === APP_MODE_ADMIN) {
            $input = new Input(PermissionType::Read, $project->getPermissionsByType(PermissionType::Read));
            $initialStatus = $authorization->getStatus();
            $authorization->enable();
            if (! $authorization->isValid($input)) {
                throw new Exception(Exception::PROJECT_NOT_FOUND);
            }
            $authorization->setStatus($initialStatus);
        }

        // Step 6: Update project and user last activity
        if ($project->getId() !== 'console') {
            $accessedAt = $project->getAttribute('accessedAt', 0);
            if (DateTime::formatTz(DateTime::addSeconds(new \DateTime(), -APP_PROJECT_ACCESS)) > $accessedAt) {
                $lock->tryWithKey(
                    'lock:platform:projects:'.$project->getId().':accessedAt',
                    // updateDocument never uses cache, so skip the subqueries.
                    fn () => $authorization->skip(fn () => $dbForPlatform->skipFilters(
                        fn () => $dbForPlatform->updateDocument(
                            'projects',
                            $project->getId(),
                            new Document(['accessedAt' => DateTime::now()])
                        ),
                        APP_PROJECTS_SUBQUERIES
                    )),
                    target: 'projects'
                );
            }
        }

        if (! empty($user->getId())) {
            $accessedAt = $user->getAttribute('accessedAt', 0);

            // Skip updating accessedAt for impersonated requests so we don't attribute activity to the target user.
            if ($impersonatorUser->isEmpty() && DateTime::formatTz(DateTime::addSeconds(new \DateTime(), -APP_USER_ACCESS)) > $accessedAt) {
                $user->setAttribute('accessedAt', DateTime::now());

                if ($project->getId() !== 'console' && $mode !== APP_MODE_ADMIN) {
                    $lock->tryWithKey(
                        'lock:project:'.$project->getSequence().':users:'.$user->getSequence().':accessedAt',
                        // updateDocument never uses cache, so skip the subqueries.
                        fn () => $dbForProject->skipFilters(
                            fn () => $dbForProject->updateDocument('users', $user->getId(), new Document([
                                'accessedAt' => $user->getAttribute('accessedAt')
                            ])),
                            APP_USERS_SUBQUERIES
                        ),
                        target: 'users'
                    );

                    // A team is active when one of its members is. Only stale teams are written, so each team costs at most one write a day.
                    $teamIds = [];
                    foreach ($user->getAttribute('memberships', []) as $membership) {
                        if (($membership['confirm'] ?? false) === true) {
                            $teamIds[] = $membership['teamId'];
                        }
                    }
                    if (! empty($teamIds)) {
                        $authorization->skip(fn () => $dbForProject->updateDocuments('teams', new Document([
                            'accessedAt' => $user->getAttribute('accessedAt'),
                        ]), [
                            Query::equal('$id', $teamIds),
                            Query::or([
                                Query::lessThan('accessedAt', DateTime::addSeconds(new \DateTime(), -APP_USER_ACCESS)),
                                Query::isNull('accessedAt'),
                            ]),
                        ]));
                    }
                } else {
                    $lock->tryWithKey(
                        'lock:platform:'.$user->getSequence().':users:'.$user->getId().':accessedAt',
                        // updateDocument never uses cache, so skip the subqueries.
                        fn () => $authorization->skip(fn () => $dbForPlatform->skipFilters(
                            fn () => $dbForPlatform->updateDocument(
                                'users',
                                $user->getId(),
                                new Document(['accessedAt' => $user->getAttribute('accessedAt')])
                            ),
                            APP_USERS_SUBQUERIES
                        )),
                        target: 'users'
                    );
                }
            }
        }

        $rolesSource = $impersonatorUser->isEmpty() ? $user : $targetUser;

        // Steps 7-9: Access Control - Method, Namespace and Scope Validation
        $method = $route->getLabel('sdk', false);

        // Take the first method if there's more than one,
        // namespace can not differ between methods on the same route
        if (\is_array($method)) {
            $method = $method[0];
        }

        if (! empty($method)) {
            $namespace = \strtolower($method->getNamespace());

            // Impersonation shows the target's account without letting the impersonator change
            // it, so account writes are refused. The `impersonation` label decides per route:
            // 'allow' for a write aimed at the impersonator's own session rather than the
            // target's account -- their JWT, their MFA challenge, deleting their own session --
            // and 'deny' to refuse a route on any method, which is how a GET of the target's
            // recovery codes stays closed.
            if (! $impersonatorUser->isEmpty()) {
                $impersonation = $route->getLabel('impersonation', null);
                $isAccountWrite = $namespace === 'account' && $request->getMethod() !== Request::METHOD_GET;

                if ($impersonation === 'deny' || ($isAccountWrite && $impersonation !== 'allow')) {
                    throw new Exception(Exception::USER_IMPERSONATION_READ_ONLY);
                }
            }

            // DocumentsDB runs only on MongoDB and VectorsDB only on PostgreSQL, while an
            // installation deploys just the engine backing the platform, so neither is on
            // until an operator provisions that engine and says so. Closed to everyone --
            // keys and privileged roles included -- rather than answering and then failing
            // against an absent service with the reason only in the logs. Embeddings ran
            // on every installation before it had a switch, so it stays on unless an
            // operator turns it off; the resource-heavy container is what sits behind a
            // Compose profile.
            $products = [
                'documentsdb' => ['_APP_DOCUMENTSDB', 'disabled'],
                'vectorsdb' => ['_APP_VECTORSDB', 'disabled'],
                'embeddings' => ['_APP_EMBEDDING', 'enabled'],
            ];
            if (
                isset($products[$namespace])
                && System::getEnv(...$products[$namespace]) !== 'enabled'
            ) {
                throw new Exception(Exception::GENERAL_SERVICE_DISABLED);
            }

            // A route served under one SDK namespace can also belong to another service, such as team
            // photos under avatars; its `services` label names the other switches it must respect.
            $switches = $project->getAttribute('services', []);
            foreach (\array_unique([$namespace, ...$route->getLabel('services', [])]) as $service) {
                if (
                    array_key_exists($service, $switches)
                    && ! $switches[$service]
                    && ! ($rolesSource->isPrivileged($authorization->getRoles()) || $rolesSource->isKey($authorization->getRoles()))
                ) {
                    throw new Exception(Exception::GENERAL_SERVICE_DISABLED);
                }
            }
        }

        // Step 8b: Check REST protocol status
        if (
            array_key_exists('rest', $project->getAttribute('apis', []))
            && ! $project->getAttribute('apis', [])['rest']
            && ! ($rolesSource->isPrivileged($authorization->getRoles()) || $rolesSource->isKey($authorization->getRoles()))
        ) {
            throw new AppwriteException(AppwriteException::GENERAL_API_DISABLED);
        }

        // Step 8c: Check app integrity
        // One mode covers every platform: a client picks its own Origin, so a switch per platform would
        // let it claim one without a check. Keys, privileged users and JWTs that sign a user of this
        // project in (minted from a session that was itself checked) are trusted, as are routes a browser
        // opens without headers: OAuth2 redirects and file or avatar URLs, and routes outside the SDKs.
        // A JWT that signs nobody in, such as one from another project, is not trusted.
        $integrity = Mode::tryFrom($project->getAttribute('auths', [])['integrity'] ?? '') ?? Mode::Disabled;
        if (
            $integrity !== Mode::Disabled
            && $method instanceof Method
            && ! \in_array($method->getType(), [MethodType::WEBAUTH, MethodType::LOCATION], true)
            && $route->getLabel('integrity', true) !== false
            && ($request->getHeaderLine('x-appwrite-jwt') === '' || $user->isEmpty())
            && ! ($rolesSource->isPrivileged($authorization->getRoles()) || $rolesSource->isKey($authorization->getRoles()))
        ) {
            $provider = IntegrityToken::verify($request->getHeaderLine('x-appwrite-integrity'), $project->getId());
            if ($provider === null && $integrity === Mode::Enforced) {
                throw new Exception(Exception::INTEGRITY_TOKEN_INVALID);
            }

            // Published now, from a copy that keeps the request's path, method, IP and hostname (web
            // domain or Android package): the shutdown hook that publishes request usage is skipped
            // when the request fails, and both counts must cover the same requests to give each
            // platform's share of verified ones. Debug tokens pass but are counted apart.
            $metric = match ($provider) {
                null => METRIC_INTEGRITY_UNVERIFIED,
                Provider::Debug => METRIC_INTEGRITY_DEBUG,
                default => METRIC_INTEGRITY_VERIFIED,
            };
            $metrics = (clone $usage)->addMetric($metric, 1)->getMetrics();
            $publisherForUsage->enqueue(new UsageMessage(
                project: $project,
                metrics: [\end($metrics)],
            ));
        }

        // Step 9: Validate scope permissions
        $allowed = (array) $route->getLabel('scope', 'none');
        if (empty(\array_intersect($allowed, $scopes))) {
            throw new Exception(Exception::GENERAL_UNAUTHORIZED_SCOPE, $user->getAttribute('email', 'User') . ' (role: ' . \strtolower($roles[$role]['label']) . ') missing scopes (' . \json_encode($allowed) . ')');
        }
        $request->setScopes($scopes);

        // Step 10: Check if user is blocked
        if ($rolesSource->getAttribute('status') === false) { // Account is blocked
            throw new Exception(Exception::USER_BLOCKED);
        }

        // Step 11: Verify password status
        if ($rolesSource->getAttribute('reset')) {
            throw new Exception(Exception::USER_PASSWORD_RESET_REQUIRED);
        }

        // Step 12: Validate MFA requirements
        // $session belongs to $user, who stays the impersonator while impersonating, so the
        // impersonator's MFA applies and the target's is never asked of them.
        $minimumFactors = $user->getMinimumFactors();

        // Step 13: Handle Multi-Factor Authentication
        if (! in_array('mfa', $route->getGroups())) {
            // Impersonating needs a session to count the impersonator's factors on.
            if (
                (! $impersonatorUser->isEmpty() && ! $session)
                || ($session && \count($session->getAttribute('factors', [])) < $minimumFactors)
            ) {
                throw new Exception(Exception::USER_MORE_FACTORS_REQUIRED);
            }
        }
    });

// GraphQL routes are not in the api group, but declare limits of their own: one request carries a batch of operations
Http::init()
    ->groups(['api', 'graphql'])
    ->inject('route')
    ->inject('request')
    ->inject('response')
    ->inject('project')
    ->inject('user')
    ->inject('timelimit')
    ->inject('authorization')
    ->inject('params')
    ->action(function (Route $route, Request $request, Response $response, Document $project, User $user, callable $timelimit, Authorization $authorization, array $pathParams) {
        $response->setUser($user);
        $request->setUser($user);

        $roles = $authorization->getRoles();
        $abuseEnabled = System::getEnv('_APP_OPTIONS_ABUSE', 'enabled') !== 'disabled';
        // A key or a privileged console caller is trusted with throughput, so the limits that only pace legitimate
        // work are read for its headers and never counted. A limit declared for everyone still counts for it:
        // being trusted to call an endpoint is not the same as being trusted to guess the secret it takes.
        $trusted = $user->isKey($roles) || $user->isPrivileged($roles);

        $increasedLimitProjects = \array_filter(\array_map('trim', \explode(',', System::getEnv('_APP_OPTIONS_ABUSE_INCREASED_LIMIT_PROJECTS', ''))));
        $multiplier = \in_array($project->getId(), $increasedLimitProjects, true) ? 100 : 1;

        /** @var list<Limit> $limits */
        $limits = $route->getLabel('abuse', []);
        $values = $limits === [] ? [] : Limit::values($route, $request, $project, $user, $pathParams);
        $closestLimit = null;
        $reserved = [];

        foreach ($limits as $limit) {
            $max = $limit->limit * $multiplier;
            $shouldCheckAbuse = $abuseEnabled && $limit->counts($trusted);

            try {
                $isRateLimited = $timelimit($limit->key($values), $max, $limit->seconds, function (TimeLimit $timeLimit) use ($response, $shouldCheckAbuse, &$closestLimit): bool {
                    // A failure limit's hit is reserved here too, atomically, and given back if the request succeeds.
                    $result = $shouldCheckAbuse ? $timeLimit->check() : $timeLimit->peek();
                    if ($result->limit && ($result->remaining < $closestLimit || is_null($closestLimit))) {
                        $closestLimit = $result->remaining;
                        $response->addHeader('X-RateLimit-Limit', (string) $result->limit)
                            ->addHeader('X-RateLimit-Remaining', (string) $result->remaining)
                            ->addHeader('X-RateLimit-Reset', (string) $result->reset);
                    }

                    return $shouldCheckAbuse && $result->limited;
                });
            } catch (\Throwable $th) {
                // A limiter outage fails open.
                \error_log((string) $th);

                continue;
            }

            if ($isRateLimited) {
                // A refused request is not a failed attempt. Without this, an IP over its cap would keep spending
                // the per-account quota of every account it tries, locking those accounts out from everywhere.
                foreach ($reserved as $hit) {
                    try {
                        $timelimit($hit->key($values), $hit->limit, $hit->seconds, fn (TimeLimit $timeLimit) => $timeLimit->release());
                    } catch (\Throwable $th) {
                        \error_log((string) $th);
                    }
                }

                throw new Exception(Exception::GENERAL_RATE_LIMIT_EXCEEDED);
            }

            if ($shouldCheckAbuse && $limit->failures) {
                $reserved[] = $limit;
            }
        }
    });

Http::init()
    ->groups(['api'])
    ->inject('route')
    ->inject('request')
    ->inject('response')
    ->inject('project')
    ->inject('user')
    ->inject('queueForEvents')
    ->inject('auditContext')
    ->inject('usage')
    ->inject('publisherForFunctions')
    ->inject('dbForProject')
    ->inject('resourceToken')
    ->inject('mode')
    ->inject('apiKey')
    ->inject('plan')
    ->inject('telemetry')
    ->inject('platform')
    ->inject('authorization')
    ->inject('cacheControlForStorage')
    ->inject('responseCache')
    ->inject('impersonatorUser')
    ->inject('targetUser')
    ->action(function (Route $route, Request $request, Response $response, Document $project, User $user, Event $queueForEvents, AuditContext $auditContext, Context $usage, FunctionPublisher $publisherForFunctions, Database $dbForProject, Document $resourceToken, string $mode, ?Key $apiKey, array $plan, Telemetry $telemetry, array $platform, Authorization $authorization, callable $cacheControlForStorage, callable $responseCache, Document $impersonatorUser, User $targetUser) {

        $response->setUser($targetUser);
        $response->setImpersonatorUser($impersonatorUser);
        $request->setUser($targetUser);

        $path = $route->getPath();
        $databaseType = match (true) {
            str_contains($path, '/documentsdb') => DATABASE_TYPE_DOCUMENTSDB,
            str_contains($path, '/vectorsdb') => DATABASE_TYPE_VECTORSDB,
            default => '',
        };

        /**
         *  TODO: (@loks0n)
         *  Avoid mutating the message across file boundaries - it's difficult to reason about at scale.
         */
        /*
        * Background Jobs
        */
        $queueForEvents
            ->setEvent($route->getLabel('event', ''))
            ->setProject($project)
            ->setUser($targetUser);

        $auditContext->mode = $mode;
        $auditContext->userAgent = $request->getUserAgent('');
        $auditContext->ip = $request->getIP();
        $auditContext->hostname = $request->getHostname();
        $auditContext->sdk = \strtolower($request->getHeaderLine('x-sdk-name', ''));
        $auditContext->sdkVersion = $request->getHeaderLine('x-sdk-version', '');

        // Why the caller made this request, shown next to it in Activity. Always percent-decoded, like a W3C Baggage value,
        // so clients that cannot send non-ASCII header bytes (browsers, Node) can send any language; a literal % goes as %25.
        // Validated before trimming, so an encoded line break or NUL at either end is refused rather than dropped.
        $reason = \rawurldecode($request->getHeaderLine('x-appwrite-reason', ''));
        $reasonValidator = new Reason(APP_LIMIT_AUDIT_REASON_LENGTH);
        if (! $reasonValidator->isValid($reason)) {
            throw new Exception(Exception::GENERAL_ARGUMENT_INVALID, 'Invalid X-Appwrite-Reason header value: ' . $reasonValidator->getDescription() . ' Percent-encode it with encodeURIComponent.');
        }
        $auditContext->reason = \trim($reason);

        $auditContext->event = $route->getLabel('audits.event', '');
        $auditContext->project = $project;
        $auditContext->impersonatorUser = $impersonatorUser->isEmpty() ? null : $impersonatorUser;

        /* If a session exists, use the target user (impersonated target or actor) for audit */
        if (! $targetUser->isEmpty()) {
            // Audit only reads these attributes, avoid cloning the whole user with its sessions, memberships and tokens
            $auditContext->user = new Document([
                '$id' => $targetUser->getId(),
                '$sequence' => $targetUser->getSequence(),
                'name' => $targetUser->getAttribute('name', ''),
                'email' => $targetUser->getAttribute('email', ''),
                'type' => $targetUser->getAttribute('type') ?: ($mode === APP_MODE_ADMIN ? ACTOR_TYPE_ADMIN : ACTOR_TYPE_USER),
            ]);
        }

        $rolesSource = $impersonatorUser->isEmpty() ? $user : $targetUser;

        $useCache = $route->getLabel('cache', false);
        $storageCacheOperationsCounter = $telemetry->createCounter('storage.cache.operations.load');
        if ($useCache) {
            $roles = $authorization->getRoles();
            $isAppUser = $rolesSource->isKey($roles);
            $isImageTransformation = $route->getPath() === '/v1/storage/buckets/:bucketId/files/:fileId/preview';
            $isDisabled = isset($plan['imageTransformations']) && $plan['imageTransformations'] === -1 && ! $rolesSource->isPrivileged($roles);

            $key = $request->cacheIdentifier();
            // `auto` params resolved from the Accept header: the response varies by Accept
            $negotiated = ! empty($request->getNegotiatedParams());
            Span::add('storage.cache.key', $key);
            $cacheLog = $authorization->skip(fn () => $dbForProject->getDocument('cache', $key));
            [$cache, $fallback] = $responseCache($key);
            Span::add('storage.cache.device', $fallback !== null);
            $timestamp = 60 * 60 * 24 * 180; // Temporarily increase the TTL to 180 day to ensure files in the cache are still fetched.
            $data = $cache->load($key, $timestamp);

            // A key that just moved to the device: copy it across instead of regenerating it.
            if (empty($data) && $fallback !== null) {
                $data = $fallback->load($key, $timestamp);
                if (! empty($data)) {
                    $cache->save($key, $data);
                    Span::add('storage.cache.copied', true);
                }
            }

            $miss = static function () use ($response, $storageCacheOperationsCounter): void {
                $storageCacheOperationsCounter->add(1, ['result' => 'miss']);
                Span::add('storage.cache.hit', false);
                $response
                    ->addHeader('Cache-Control', 'no-cache, no-store, must-revalidate')
                    ->addHeader('Pragma', 'no-cache')
                    ->addHeader('Expires', '0')
                    ->addHeader('X-Appwrite-Cache', 'miss');
            };

            if (! empty($data) && ! $cacheLog->isEmpty()) {
                $cacheControl = \sprintf('private, max-age=%d', $timestamp);
                $parts = explode('/', $cacheLog->getAttribute('resourceType', ''));
                $type = $parts[0];

                if ($type === 'bucket' && (! $isImageTransformation || ! $isDisabled)) {
                    $bucketId = $parts[1] ?? null;
                    $bucket = $authorization->skip(fn () => $dbForProject->getDocument('buckets', $bucketId));

                    $isToken = ! $resourceToken->isEmpty() && $resourceToken->getAttribute('bucketInternalId') === $bucket->getSequence();
                    $isPrivilegedUser = $user->isPrivileged($roles);

                    if ($bucket->isEmpty() || (! $bucket->getAttribute('enabled') && ! $isAppUser && ! $isPrivilegedUser)) {
                        throw new Exception(Exception::STORAGE_BUCKET_NOT_FOUND);
                    }

                    if (! $bucket->getAttribute('transformations', true) && ! $isAppUser && ! $isPrivilegedUser) {
                        throw new Exception(Exception::STORAGE_BUCKET_TRANSFORMATIONS_DISABLED);
                    }

                    $fileSecurity = $bucket->getAttribute('fileSecurity', false);
                    $valid = $authorization->isValid(new Input(PermissionType::Read, $bucket->getPermissionsByType(PermissionType::Read)));
                    if (! $fileSecurity && ! $valid && ! $isToken) {
                        throw new Exception(Exception::USER_UNAUTHORIZED);
                    }

                    $parts = explode('/', $cacheLog->getAttribute('resource'));
                    $fileId = $parts[1] ?? null;

                    if ($fileSecurity && ! $valid && ! $isToken) {
                        $file = $dbForProject->getDocument('bucket_' . $bucket->getSequence(), $fileId);
                    } else {
                        $file = $authorization->skip(fn () => $dbForProject->getDocument('bucket_' . $bucket->getSequence(), $fileId));
                    }

                    if (! $resourceToken->isEmpty() && $resourceToken->getAttribute('fileInternalId') !== $file->getSequence()) {
                        throw new Exception(Exception::USER_UNAUTHORIZED);
                    }

                    if ($file->isEmpty()) {
                        throw new Exception(Exception::STORAGE_FILE_NOT_FOUND);
                    }

                    // Cached before this file existed: a deleted file with the same ID, whose
                    // entries the deletes worker has not purged yet.
                    if ($cacheLog->getCreatedAt() < $file->getCreatedAt()) {
                        $authorization->skip(fn () => $dbForProject->deleteDocument('cache', $cacheLog->getId()));
                        $cache->purge($key);
                        $fallback?->purge($key);
                        Span::add('storage.cache.superseded', true);
                        $miss();

                        return;
                    }

                    Span::add('storage.bucket.id', $bucketId);
                    Span::add('storage.file.id', $fileId);
                    // Do not update transformedAt if it's a console user
                    if (! $user->isPrivileged($authorization->getRoles())) {
                        $transformedAt = $file->getAttribute('transformedAt', '');
                        if (DateTime::formatTz(DateTime::addSeconds(new \DateTime(), -APP_PROJECT_ACCESS)) > $transformedAt) {
                            $file->setAttribute('transformedAt', DateTime::now());
                            $authorization->skip(fn () => $dbForProject->updateDocument('bucket_' . $file->getAttribute('bucketInternalId'), $file->getId(), new Document([
                                'transformedAt' => $file->getAttribute('transformedAt')
                            ])));
                        }
                    }

                    if ($isImageTransformation) {
                        $cacheControl = $cacheControlForStorage(new StorageCacheControl(
                            source: CacheControl::SOURCE_CACHE,
                            user: $user,
                            maxAge: $timestamp,
                            project: $project,
                            bucket: $bucket,
                            file: $file,
                            resourceToken: $resourceToken,
                            fileSecurity: $fileSecurity,
                            cacheLog: $cacheLog,
                            route: $route,
                            negotiated: $negotiated,
                        ));
                    }
                } elseif ($type === 'video') {
                    // Thumbnail previews inherit access from the video document's
                    // `$permissions` — re-check that before serving cached bytes.
                    $videoId = $parts[1] ?? null;
                    $video = VideosBase::getAuthorizedVideo($dbForProject, $authorization, $user, $videoId);

                    // Cached before this video existed: a deleted video with the same
                    // ID. Its thumbnails must not be served for the new one.
                    if ($cacheLog->getCreatedAt() < $video->getCreatedAt()) {
                        $authorization->skip(fn () => $dbForProject->deleteDocument('cache', $cacheLog->getId()));
                        $cache->purge($key);
                        $fallback?->purge($key);
                        Span::add('video.cache.superseded', true);
                        $miss();

                        return;
                    }

                    Span::add('video.id', $videoId);
                }

                $accessedAt = $cacheLog->getAttribute('accessedAt', '');
                if (DateTime::formatTz(DateTime::addSeconds(new \DateTime(), -APP_CACHE_UPDATE)) > $accessedAt) {
                    $authorization->skip(fn () => $dbForProject->updateDocument('cache', $cacheLog->getId(), new Document([
                        'accessedAt' => DateTime::now(),
                    ])));
                    // Refresh the file's mtime so TTL-based expiry in cache->load() stays valid.
                    // A device entry isn't rewritten: if it expires, it misses and refills once.
                    if ($fallback === null) {
                        $cache->save($key, $data);
                    }
                }

                $response
                    ->addHeader('Cache-Control', $cacheControl)
                    ->addHeader('X-Appwrite-Cache', 'hit')
                    ->setContentType($cacheLog->getAttribute('mimeType'));

                // The action that sets Vary never runs on a hit. Repeat the
                // route's cache.vary headers so a private cache does not reuse
                // negotiated bytes for a different Accept. Negotiated `auto`
                // params vary on Accept even when the route lists no headers.
                $vary = $route->getLabel('cache.vary', []);
                if (! \is_array($vary)) {
                    $vary = [];
                }
                if ($negotiated && ! \in_array('accept', \array_map('strtolower', $vary), true)) {
                    $vary[] = 'accept';
                }
                if ($vary !== []) {
                    $response->addHeader('Vary', \implode(', ', \array_map(
                        static fn (string $header): string => \ucwords($header, '-'),
                        $vary
                    )));
                }
                $storageCacheOperationsCounter->add(1, ['result' => 'hit']);
                if (! $isImageTransformation || ! $isDisabled) {
                    Span::add('storage.cache.hit', true);
                    $response->send($data);
                }
            } else {
                $miss();
            }
        }
    });

Http::init()
    ->groups(['session'])
    ->inject('route')
    ->inject('user')
    ->inject('authDevice')
    ->action(function (Route $route, User $user, ?Document $authDevice) {
        // Sign-ins that link to or upgrade the current account accept a caller
        // who is already logged in (e.g. converting an anonymous account)
        if ($route->getLabel('session.allowActive', false)) {
            return;
        }

        // An account switching device may hold several accounts at once: creating another
        // session adds it to the device instead of being refused. The create action attaches
        // the new session and makes it the active one (see AuthDevice::attach).
        if ($authDevice !== null) {
            return;
        }

        if (! $user->isEmpty()) {
            throw new Exception(Exception::USER_SESSION_ALREADY_EXISTS);
        }
    });

/**
 * Limit user session
 *
 * Delete older sessions if the number of sessions have crossed
 * the session limit set for the project
 */
Http::shutdown()
    ->groups(['session'])
    ->inject('request')
    ->inject('response')
    ->inject('project')
    ->inject('dbForProject')
    ->inject('mqtt')
    ->action(function (Request $request, Response $response, Document $project, Database $dbForProject, Mqtt $mqtt) {
        $sessionLimit = $project->getAttribute('auths', [])['maxSessions'] ?? APP_LIMIT_USER_SESSIONS_DEFAULT;

        if ($sessionLimit === 0) {
            return;
        }

        $session = $response->getPayload();
        $userId = $session['userId'] ?? '';
        if (empty($userId)) {
            return;
        }

        $user = $dbForProject->getDocument('users', $userId);
        if ($user->isEmpty()) {
            return;
        }

        $sessions = $user->getAttribute('sessions', []);
        $count = \count($sessions);
        if ($count <= $sessionLimit) {
            return;
        }

        for ($i = 0; $i < ($count - $sessionLimit); $i++) {
            $session = array_shift($sessions);
            $dbForProject->deleteDocument('sessions', $session->getId());
        }

        $dbForProject->purgeCachedDocument('users', $userId);

        try {
            $mqtt->revoke($project->getId(), $userId);
        } catch (\Throwable $error) {
            Console::error('Failed to revoke MQTT connections: ' . $error->getMessage());
        }
    });

Http::shutdown()
    ->groups(['api'])
    ->inject('route')
    ->inject('response')
    ->inject('project')
    ->inject('queueForEvents')
    ->inject('publisherForFunctions')
    ->inject('queueForWebhooks')
    ->inject('queueForRealtime')
    ->inject('dbForProject')
    ->inject('eventProcessor')
    ->action(function (Route $route, Response $response, Document $project, Event $queueForEvents, FunctionPublisher $publisherForFunctions, Event $queueForWebhooks, Realtime $queueForRealtime, Database $dbForProject, EventProcessor $eventProcessor) {
        if (empty($queueForEvents->getEvent())) {
            return;
        }

        if (empty($queueForEvents->getPayload())) {
            $queueForEvents->setPayload($response->getPayload());
        }

        // Get project and function/webhook events (cached)
        $functionsEvents = $eventProcessor->getFunctionsEvents($project, $dbForProject);
        $webhooksEvents = $eventProcessor->getWebhooksEvents($project);

        // Generate events for this operation
        $generatedEvents = Event::generateEvents(
            $queueForEvents->getEvent(),
            $queueForEvents->getParams(),
            $queueForEvents->getContext('database')
        );

        $allowedOnConsole = !empty(\array_intersect($route->getGroups(), Realtime::CONSOLE_ALLOWLIST));
        if ($project->getId() !== 'console' || $allowedOnConsole) {
            $queueForRealtime
                ->from($queueForEvents)
                ->trigger();
        }

        // Only trigger functions if there are matching function events
        if (! empty($functionsEvents)) {
            foreach ($generatedEvents as $event) {
                if (isset($functionsEvents[$event])) {
                    $publisherForFunctions->enqueue(FunctionMessage::fromEvent(
                        event: $queueForEvents->getEvent(),
                        params: $queueForEvents->getParams(),
                        project: $queueForEvents->getProject(),
                        user: $queueForEvents->getUser(),
                        userId: $queueForEvents->getUserId(),
                        payload: $queueForEvents->getPayload(),
                        platform: $queueForEvents->getPlatform(),
                        database: $queueForEvents->getContext('database'),
                    ));
                    break;
                }
            }
        }

        // Only trigger webhooks if there are matching webhook events
        if (! empty($webhooksEvents)) {
            foreach ($generatedEvents as $event) {
                if (isset($webhooksEvents[$event])) {
                    $queueForWebhooks
                        ->from($queueForEvents)
                        ->trigger();
                    break;
                }
            }
        }
    });

Http::shutdown()
    ->groups(['api'])
    ->inject('route')
    ->inject('request')
    ->inject('project')
    ->inject('user')
    ->inject('timelimit')
    ->inject('authorization')
    ->inject('params')
    ->action(function (Route $route, Request $request, Document $project, User $user, callable $timelimit, Authorization $authorization, array $pathParams) {
        // Shutdown hooks run only when the request did not throw, so it is not a failure: give back the hits its
        // failure limits reserved on arrival. A request that failed never gets here and keeps them.
        if (System::getEnv('_APP_OPTIONS_ABUSE', 'enabled') === 'disabled') {
            return;
        }

        $roles = $authorization->getRoles();
        $trusted = $user->isKey($roles) || $user->isPrivileged($roles);

        // Only the limits init counted for this caller reserved anything, so only those have a hit to give back.
        /** @var list<Limit> $limits */
        $limits = \array_filter($route->getLabel('abuse', []), fn (Limit $limit): bool => $limit->failures && $limit->counts($trusted));
        if ($limits === []) {
            return;
        }

        // A release takes back a hit from the current window, never below zero. It can take back one this request
        // did not reserve: when init failed open on a limiter outage, or when the window turned during the request.
        // Either costs at most one extra failure, and carrying each reservation from init to here is not worth that.
        $values = Limit::values($route, $request, $project, $user, $pathParams);
        foreach ($limits as $limit) {
            try {
                $timelimit($limit->key($values), $limit->limit, $limit->seconds, fn (TimeLimit $timeLimit) => $timeLimit->release());
            } catch (\Throwable $th) {
                // The response is already decided; a limiter outage must not turn it into a 500.
                \error_log((string) $th);
            }
        }
    });

Http::shutdown()
    ->groups(['api'])
    ->inject('route')
    ->inject('params')
    ->inject('request')
    ->inject('response')
    ->inject('project')
    ->inject('user')
    ->inject('targetUser')
    ->inject('auditContext')
    ->inject('publisherForAudits')
    ->inject('mode')
    ->action(function (Route $route, array $params, Request $request, Response $response, Document $project, User $user, User $targetUser, AuditContext $auditContext, Audit $publisherForAudits, string $mode) {
        $responsePayload = $response->getPayload();

        $pattern = $route->getLabel('audits.resource', null);
        if (! empty($pattern)) {
            $renderer = new Renderer(new Document([
                'user' => (array) $targetUser,
                'project' => $project,
                'request' => $params,
                'response' => $responsePayload,
            ]));
            $resource = $renderer->render($pattern);
            if (! empty($resource) && $resource !== $pattern) {
                $auditContext->resource = $resource;
            }
        }

        if (! $targetUser->isEmpty()) {
            // Audit only reads these attributes, avoid cloning the whole user with its sessions, memberships and tokens
            $auditContext->user = new Document([
                '$id' => $targetUser->getId(),
                '$sequence' => $targetUser->getSequence(),
                'name' => $targetUser->getAttribute('name', ''),
                'email' => $targetUser->getAttribute('email', ''),
                'type' => $targetUser->getAttribute('type') ?: ($mode === APP_MODE_ADMIN ? ACTOR_TYPE_ADMIN : ACTOR_TYPE_USER),
            ]);
        } elseif ($auditContext->user === null || $auditContext->user->isEmpty()) {
            /**
             * User in the request is empty, and no user was set for auditing previously.
             * This indicates:
             * - No API Key was used.
             * - No active session exists.
             *
             * Therefore, we consider this an anonymous request and create a relevant user.
             */
            $user = new User([
                '$id' => '',
                'status' => true,
                'type' => ACTOR_TYPE_GUEST,
                'email' => 'guest.' . $project->getId() . '@service.' . $request->getHostname(),
                'password' => '',
                'name' => 'Guest',
            ]);

            $auditContext->user = $user;
        }

        $auditUser = $auditContext->user;
        if (! empty($auditContext->resource) && ! $auditUser->isEmpty()) {
            $publisherForAudits->enqueue(AuditMessage::fromContext($auditContext));
        }
    });

Http::shutdown()
    ->groups(['api'])
    ->inject('route')
    ->inject('params')
    ->inject('request')
    ->inject('response')
    ->inject('project')
    ->inject('user')
    ->inject('dbForProject')
    ->inject('authorization')
    ->inject('responseCache')
    ->action(function (Route $route, array $params, Request $request, Response $response, Document $project, User $user, Database $dbForProject, Authorization $authorization, callable $responseCache) {
        if (! $route->getLabel('cache', false)) {
            return;
        }

        $data = $response->getPayload();
        $statusCode = $response->getStatusCode();
        if (empty($data['payload']) || $statusCode < 200 || $statusCode >= 300) {
            return;
        }

        $key = $request->cacheIdentifier();
        [$cache, $fallback] = $responseCache($key);
        $signature = md5($data['payload']);
        $now = DateTime::now();
        $cacheLog = $authorization->skip(fn () => $dbForProject->getDocument('cache', $key));

        // First request for this resource: record it and persist the payload.
        if ($cacheLog->isEmpty()) {
            // Resolve resource labels lazily — only needed when creating the entry.
            $requestParams = [];
            foreach ($route->getParams() as $paramKey => $param) {
                $requestParams[$paramKey] = $params[$paramKey] ?? $request->getParam($paramKey, $param['default']);
            }

            $resourcePattern = $route->getLabel('cache.resource', null);
            $resourceTypePattern = $route->getLabel('cache.resourceType', null);

            $renderer = new Renderer(new Document([
                'user' => (array) $user,
                'project' => $project,
                'request' => $requestParams,
                'response' => $data,
            ]));

            try {
                $authorization->skip(fn () => $dbForProject->createDocument('cache', new Document([
                    '$id' => $key,
                    'resource' => empty($resourcePattern) ? null : $renderer->render($resourcePattern),
                    'resourceType' => empty($resourceTypePattern) ? null : $renderer->render($resourceTypePattern),
                    'mimeType' => $response->getContentType(),
                    'accessedAt' => $now,
                    'signature' => $signature,
                ])));
                $cache->save($key, $data['payload']);

                return;
            } catch (DuplicateException) {
                // Race condition: another concurrent request already created the entry.
                $cacheLog = $authorization->skip(fn () => $dbForProject->getDocument('cache', $key));
            }
        }

        // Existing entry: refresh the access time once per APP_CACHE_UPDATE window
        // (on the filesystem, also the file mtime for TTL checks) and re-persist on content
        // change, or when the load missed, so an emptied store refills instead of waiting.
        $stale = DateTime::formatTz(DateTime::addSeconds(new \DateTime(), -APP_CACHE_UPDATE)) > $cacheLog->getAttribute('accessedAt', 0);
        if ($stale) {
            $authorization->skip(fn () => $dbForProject->updateDocument('cache', $cacheLog->getId(), new Document([
                'accessedAt' => $now,
            ])));
        }

        // A read entry is rewritten on the device on one day in 15, spread by key, so a bucket's
        // expiry counted from the last write doesn't take out everything copied on the same day.
        $rewrite = $stale && ($fallback === null || \crc32($key) % 15 === \intdiv(\time(), 86400) % 15);
        $missed = \in_array('miss', $response->getHeaders()['x-appwrite-cache'] ?? [], true);
        if ($rewrite || $missed || $signature !== $cacheLog->getAttribute('signature')) {
            $cache->save($key, $data['payload']);
        }
    });

Http::shutdown()
    ->groups(['api'])
    ->inject('request')
    ->inject('response')
    ->inject('project')
    ->inject('user')
    ->inject('usage')
    ->inject('publisherForUsage')
    ->inject('authorization')
    ->inject('bus')
    ->inject('apiKey')
    ->action(function (Request $request, Response $response, Document $project, User $user, Context $usage, UsagePublisher $publisherForUsage, Authorization $authorization, Bus $bus, ?Key $apiKey) {
        if ($project->getId() === 'console') {
            return;
        }

        if (! $user->isPrivileged($authorization->getRoles())) {
            $bus->dispatch(new RequestCompleted(
                project: $project->getArrayCopy(),
                request: $request,
                response: $response,
            ));
        }

        // Publish usage metrics if context has data
        if (! $usage->isEmpty()) {
            $metrics = $usage->getMetrics();

            // Filter out API key disabled metrics using suffix pattern matching
            $disabledMetrics = $apiKey?->getDisabledMetrics() ?? [];
            if (! empty($disabledMetrics)) {
                $metrics = array_values(array_filter($metrics, function ($metric) use ($disabledMetrics) {
                    foreach ($disabledMetrics as $pattern) {
                        if (str_ends_with($metric['key'], $pattern)) {
                            return false;
                        }
                    }

                    return true;
                }));
            }

            $message = new UsageMessage(
                project: $project,
                metrics: $metrics,
                reduce: $usage->getReduce()
            );

            $publisherForUsage->enqueue($message);
        }
    });

Http::shutdown()
    ->groups(['api'])
    ->inject('route')
    ->inject('params')
    ->inject('request')
    ->inject('response')
    ->inject('project')
    ->inject('user')
    ->inject('dbForPlatform')
    ->inject('authorization')
    ->inject('apiKey')
    ->inject('mode')
    ->inject('lock')
    ->action(function (Route $route, array $params, Request $request, Response $response, Document $project, User $user, Database $dbForPlatform, Authorization $authorization, ?Key $apiKey, string $mode, Lock $lock) {
        /**
         * Persist completed onboarding stage after usage shutdown so a schema/write failure here
         * cannot suppress RequestCompleted or usage metrics on the same request.
         */
        $statusCode = $response->getStatusCode();
        if ($statusCode < 200 || $statusCode >= 300) {
            return;
        }

        $sdkLabel = $route->getLabel('sdk', false);
        $sdkName = $request->getHeaderLine('x-sdk-name', '');
        $sdkLanguage = $request->getHeaderLine('x-sdk-language', '');
        // A request from the project's own app or server code: the same callers that count
        // towards the project's requests (RequestCompleted above), so not the Console team.
        $appRequest = $project->getId() !== 'console' && ! $user->isPrivileged($authorization->getRoles());
        if (! $appRequest
            && ($sdkLabel === false || $sdkLabel === null)
            && ! \in_array($sdkName, ['mcp', 'cli', 'Command Line'], true)
            && $sdkLanguage !== 'cli') {
            return;
        }

        /** @var array<string, true> $onboarding */
        $onboarding = Config::getParam('onboarding', []);
        if ($onboarding === []) {
            return;
        }

        $methods = [];
        if ($sdkLabel instanceof Method) {
            $key = $sdkLabel->getNamespace() . '.' . $sdkLabel->getMethodName();
            if (isset($onboarding[$key])) {
                $methods[$key] = true;
            }
        } elseif (\is_array($sdkLabel)) {
            foreach ($sdkLabel as $sdkMethod) {
                if (! $sdkMethod instanceof Method) {
                    continue;
                }
                $key = $sdkMethod->getNamespace() . '.' . $sdkMethod->getMethodName();
                if (isset($onboarding[$key])) {
                    $methods[$key] = true;
                    break;
                }
            }
        }

        // CLI/MCP install stages are not SDK methods; match the client x-sdk-name header.
        $installKey = match ($sdkName) {
            'mcp' => 'mcp.install',
            'cli', 'Command Line' => 'cli.install',
            default => $sdkLanguage === 'cli' ? 'cli.install' : null,
        };
        if ($installKey !== null && isset($onboarding[$installKey])) {
            $methods[$installKey] = true;
        }

        if ($appRequest && isset($onboarding['app.request'])) {
            $methods['app.request'] = true;
        }

        if ($methods === []) {
            return;
        }

        // Organization routes act on the project named in the path, not on the console project.
        if ($project->getId() === 'console') {
            $projectId = (string) ($params['projectId'] ?? '');
            if ($projectId === '') {
                return;
            }

            $project = $authorization->skip(fn () => $dbForPlatform->getDocument('projects', $projectId));
            if ($project->isEmpty()) {
                return;
            }
        }

        $actorType = ($apiKey !== null && $apiKey->getRole() === User::ROLE_KEYS)
            ? match ($apiKey->getType()) {
                API_KEY_ACCOUNT => ACTOR_TYPE_KEY_ACCOUNT,
                API_KEY_ORGANIZATION => ACTOR_TYPE_KEY_ORGANIZATION,
                API_KEY_STANDARD, API_KEY_EPHEMERAL => ACTOR_TYPE_KEY_PROJECT,
                default => ACTOR_TYPE_KEY_PROJECT,
            }
        : (! $user->isEmpty()
            ? ($mode === APP_MODE_ADMIN ? ACTOR_TYPE_ADMIN : ACTOR_TYPE_USER)
            : ACTOR_TYPE_GUEST);

        $now = DateTime::now();
        // The project's stages with this request's ones completed, or null when they already are.
        $complete = function (Document $project) use ($methods, $now, $actorType): ?array {
            $byMethod = $project->getAttribute('onboarding', []);
            if (! \is_array($byMethod)) {
                $byMethod = [];
            }

            $dirty = false;
            foreach (\array_keys($methods) as $method) {
                $row = $byMethod[$method] ?? null;
                $status = \is_array($row) ? ($row['status'] ?? null) : null;
                // Skipped stages still upgrade to completed once the user actually performs the action.
                if ($status === ONBOARDING_STATUS_COMPLETED) {
                    continue;
                }
                $byMethod[$method] = [
                    'status' => ONBOARDING_STATUS_COMPLETED,
                    'at' => $now,
                    'actorType' => $actorType,
                ];
                $dirty = true;
            }

            return $dirty ? $byMethod : null;
        };

        $byMethod = $complete($project);
        if ($byMethod === null) {
            return;
        }

        try {
            // The stages are one JSON attribute, written whole. Write only if the project is unchanged
            // since it was read, so a skip or another request's stage written meanwhile is kept: on a
            // conflict, read it again and complete this request's stages there.
            $lock->tryWithKey(
                'lock:platform:' . $project->getSequence() . ':onboarding',
                function () use ($dbForPlatform, $authorization, $project, $byMethod, $complete): void {
                    for ($attempt = 0; $attempt < 3 && $byMethod !== null; $attempt++) {
                        try {
                            // updateDocument never uses cache, so skip the subqueries.
                            $authorization->skip(fn () => $dbForPlatform->withRequestTimestamp(
                                new \DateTime($project->getUpdatedAt() ?? 'now'),
                                fn () => $dbForPlatform->skipFilters(
                                    fn () => $dbForPlatform->updateDocument('projects', $project->getId(), new Document([
                                        'onboarding' => $byMethod,
                                    ])),
                                    APP_PROJECTS_SUBQUERIES
                                )
                            ));

                            return;
                        } catch (ConflictException) {
                            $project = $authorization->skip(fn () => $dbForPlatform->getDocument('projects', $project->getId()));
                            $byMethod = $complete($project);
                        }
                    }
                },
                target: 'projects',
            );
        } catch (\Throwable) {
            // Missing `onboarding` attribute on upgraded installs must not break the request lifecycle.
        }
    });
