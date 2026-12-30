<?php

use Appwrite\Auth\SigningKey;

require_once __DIR__ . '/../init.php';

use Ahc\Jwt\JWT;
use Ahc\Jwt\JWTException;
use Appwrite\Auth\Attempt;
use Appwrite\Auth\Key;
use Appwrite\Bus\Events\ExecutionCompleted;
use Appwrite\Bus\Events\RequestCompleted;
use Appwrite\Bus\Events\RuleCreated;
use Appwrite\Deployment\Deployments;
use Appwrite\Event\Event;
use Appwrite\Event\Message\Delete as DeleteMessage;
use Appwrite\Event\Publisher\Certificate;
use Appwrite\Event\Publisher\Delete as DeletePublisher;
use Appwrite\Extend\Exception as AppwriteException;
use Appwrite\Functions\Logs;
use Appwrite\Functions\Validator\Headers;
use Appwrite\Geo\Geo;
use Appwrite\Locking\Lock;
use Appwrite\Network\Cors;
use Appwrite\Platform\Appwrite;
use Appwrite\Platform\Modules\Proxy\Action as ProxyAction;
use Appwrite\SDK\AuthType;
use Appwrite\SDK\Method;
use Appwrite\SDK\Response as SDKResponse;
use Appwrite\Security\Metrics as SecurityMetrics;
use Appwrite\Transformation\Adapter\Preview;
use Appwrite\Transformation\Transformation;
use Appwrite\Usage\Context;
use Appwrite\Utopia\Database\Documents\User as DBUser;
use Appwrite\Utopia\Request;
use Appwrite\Utopia\Request\Filters\V16 as RequestV16;
use Appwrite\Utopia\Request\Filters\V17 as RequestV17;
use Appwrite\Utopia\Request\Filters\V18 as RequestV18;
use Appwrite\Utopia\Request\Filters\V19 as RequestV19;
use Appwrite\Utopia\Request\Filters\V20 as RequestV20;
use Appwrite\Utopia\Request\Filters\V21 as RequestV21;
use Appwrite\Utopia\Request\Filters\V22 as RequestV22;
use Appwrite\Utopia\Request\Filters\V23 as RequestV23;
use Appwrite\Utopia\Request\Filters\V24 as RequestV24;
use Appwrite\Utopia\Request\Filters\V25 as RequestV25;
use Appwrite\Utopia\Request\Filters\V26 as RequestV26;
use Appwrite\Utopia\Request\Filters\V27 as RequestV27;
use Appwrite\Utopia\Request\Filters\V28 as RequestV28;
use Appwrite\Utopia\Request\Filters\V29 as RequestV29;
use Appwrite\Utopia\Response;
use Appwrite\Utopia\Response\Filters\V16 as ResponseV16;
use Appwrite\Utopia\Response\Filters\V17 as ResponseV17;
use Appwrite\Utopia\Response\Filters\V18 as ResponseV18;
use Appwrite\Utopia\Response\Filters\V19 as ResponseV19;
use Appwrite\Utopia\Response\Filters\V20 as ResponseV20;
use Appwrite\Utopia\Response\Filters\V21 as ResponseV21;
use Appwrite\Utopia\Response\Filters\V22 as ResponseV22;
use Appwrite\Utopia\Response\Filters\V23 as ResponseV23;
use Appwrite\Utopia\Response\Filters\V24 as ResponseV24;
use Appwrite\Utopia\Response\Filters\V25 as ResponseV25;
use Appwrite\Utopia\Response\Filters\V26 as ResponseV26;
use Appwrite\Utopia\Response\Filters\V27 as ResponseV27;
use Appwrite\Utopia\Response\Filters\V28 as ResponseV28;
use Appwrite\Utopia\Response\Filters\V29 as ResponseV29;
use Appwrite\Utopia\Response\Filters\V30 as ResponseV30;
use Appwrite\Utopia\Response\Filters\V31 as ResponseV31;
use Appwrite\Utopia\View;
use Executor\Exception\Timeout as ExecutorTimeout;
use Executor\Executor;
use Swoole\Http\Request as SwooleRequest;
use Swoole\Table;
use Utopia\Abuse\Adapter\TimeLimit;
use Utopia\Bus\Bus;
use Utopia\Config\Config;
use Utopia\Console\Console;
use Utopia\Database\Database;
use Utopia\Database\DateTime;
use Utopia\Database\Document;
use Utopia\Database\Exception\Duplicate;
use Utopia\Database\Id;
use Utopia\Database\PermissionType;
use Utopia\Database\Query;
use Utopia\Database\Validator\Authorization;
use Utopia\Database\Validator\Authorization\Input;
use Utopia\Domains\Domain;
use Utopia\DSN\DSN;
use Utopia\Http\Http;
use Utopia\Http\Route;
use Utopia\Locale\Locale;
use Utopia\Platform\Service;
use Utopia\Span\Span;
use Utopia\System\System;
use Utopia\Telemetry\Adapter as Telemetry;
use Utopia\Validator\Text;
use Utopia\Validator\Validator;

Config::setParam('cookieSamesite', Response::COOKIE_SAMESITE_NONE);

function router(Http $utopia, Database $dbForPlatform, callable $getProjectDB, SwooleRequest $swooleRequest, Request $request, Response $response, Event $queueForEvents, Bus $bus, Executor $executor, Geo $geo, callable $getIsResourceBlocked, array $platform, string $previewHostname, Authorization $authorization, ?Key $apiKey, DeletePublisher $publisherForDeletes, int $executionsRetentionCount, Lock $lock)
{
    $host = $request->getHostname();
    if (!empty($previewHostname)) {
        $host = $previewHostname;
    }

    // TODO: (@Meldiron) Remove after 1.7.x migration
    if (System::getEnv('_APP_RULES_FORMAT') === 'md5') {
        $rule = $authorization->skip(fn () => $dbForPlatform->getDocument('rules', md5($host)));
    } else {
        $rule = $authorization->skip(
            fn () => $dbForPlatform->find('rules', [
                Query::equal('domain', [$host]),
                Query::limit(1)
            ])
        )[0] ?? new Document();
    }

    if ($rule->getAttribute('status') !== RULE_STATUS_VERIFIED && $rule->getAttribute('owner') !== RULE_OWNER_APPWRITE && ProxyAction::isContested($rule)) {
        // A certificate is issued only once the rule's DNS passed, so an issued one keeps serving: a refused claim must not take it offline
        $certificate = $authorization->skip(fn () => $dbForPlatform->getDocument('certificates', $rule->getAttribute('certificateId') ?? ''));
        if (empty($certificate->getAttribute('issueDate'))) {
            $rule = new Document();
        }
    }

    $errorView = __DIR__ . '/../views/general/error.phtml';
    $url = $platform['consoleUrl'] ?? '';
    $platformHostnames = $platform['hostnames'] ?? [];

    $denyDomains = [];
    $denyEnvVars = [
        System::getEnv('_APP_DOMAIN_FUNCTIONS_FALLBACK', ''),
        System::getEnv('_APP_DOMAIN_FUNCTIONS', ''),
        System::getEnv('_APP_DOMAIN_SITES', ''),
    ];
    foreach ($denyEnvVars as $denyEnvVar) {
        foreach (\explode(',', $denyEnvVar) as $denyDomain) {
            if (empty($denyDomain)) {
                continue;
            }
            $denyDomains[] = $denyDomain;
        }
    }

    // Reserved base domains are never served, even by a rule that claims one
    if (\in_array($host, $denyDomains, true)) {
        throw new AppwriteException(AppwriteException::GENERAL_ACCESS_FORBIDDEN, 'This domain cannot be used for security reasons. Please use any subdomain instead.', view: $errorView);
    }

    // Fallback hosts are one level deep, so a rule saved before that limit cannot serve a deeper one
    foreach (\explode(',', System::getEnv('_APP_DOMAIN_FUNCTIONS_FALLBACK', '')) as $fallbackDomain) {
        if (!$rule->isEmpty() && !empty($fallbackDomain) && \str_ends_with($host, '.' . $fallbackDomain) && \str_contains(\substr($host, 0, -\strlen($fallbackDomain) - 1), '.')) {
            throw new AppwriteException(AppwriteException::RULE_NOT_FOUND, 'This domain is not connected to any Appwrite resources. Visit domains tab under function/site settings to configure it.', view: $errorView);
        }
    }

    if ($rule->isEmpty()) {
        foreach ($denyDomains as $denyDomain) {
            if (\str_ends_with($host, $denyDomain)) {
                $exception = new AppwriteException(AppwriteException::RULE_NOT_FOUND, 'This domain is not connected to any Appwrite resources. Visit domains tab under function/site settings to configure it.', view: $errorView);

                $exception->addCTA('Start with this domain', $url);
                throw $exception;
            }
        }

        // Default must match app/config/variables.php and .env (`disabled`). Opt in with `enabled`.
        if (!in_array($host, $platformHostnames) && System::getEnv('_APP_OPTIONS_ROUTER_PROTECTION', 'disabled') === 'enabled') {
            throw new AppwriteException(AppwriteException::GENERAL_ACCESS_FORBIDDEN, 'Router protection does not allow accessing Appwrite over this domain. Please add it as custom domain to your project or disable _APP_OPTIONS_ROUTER_PROTECTION environment variable.', view: $errorView);
        }

        // Act as API - no Proxy logic
        return false;
    }

    // Preview grants only apply to the rule the key was issued for
    if (!\is_null($apiKey) && !$apiKey->isBoundTo($rule)) {
        $apiKey = null;
    }

    $projectId = $rule->getAttribute('projectId');
    $project = $authorization->skip(
        fn () => $dbForPlatform->getDocument('projects', $projectId)
    );

    if (!$project->isEmpty() && $project->getId() !== 'console') {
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

        /**
         * Set project.id on the span, since x-appwrite-project is not available when executing custom domain function
         */
        Span::add('project.id', $project->getId());
    }

    if (array_key_exists('proxy', $project->getAttribute('services', []))) {
        $status = $project->getAttribute('services', [])['proxy'];
        if (!$status) {
            throw new AppwriteException(AppwriteException::GENERAL_SERVICE_DISABLED, view: $errorView);
        }
    }

    // Skip Appwrite Router for ACME challenge. Nessessary for certificate generation
    $path = ($swooleRequest->server['request_uri'] ?? '/');
    if (\str_starts_with($path, '/.well-known/acme-challenge')) {
        return false;
    }

    $type = $rule->getAttribute('type', '');

    if ($type === 'deployment') {
        if (System::getEnv('_APP_OPTIONS_ROUTER_FORCE_HTTPS', 'disabled') === 'enabled') { // Force HTTPS
            if ($request->getProtocol() !== 'https') {
                if ($request->getMethod() !== Request::METHOD_GET) {
                    throw new AppwriteException(AppwriteException::GENERAL_PROTOCOL_UNSUPPORTED, 'Method unsupported over HTTP. Please use HTTPS instead.', view: $errorView);
                }
                $response->redirect('https://' . $request->getHostname() . $request->getURI());
                return false;
            }
        }

        // A rule can outlive its project; an empty project would resolve to the platform database.
        if ($project->isEmpty()) {
            throw new AppwriteException(AppwriteException::RULE_NOT_FOUND, 'This domain is not connected to any Appwrite resources. Visit domains tab under function/site settings to configure it.', view: $errorView);
        }

        /** @var Database $dbForProject */
        $dbForProject = $getProjectDB($project);

        $deployment = $authorization->skip(fn () => $dbForProject->getDocument('deployments', $rule->getAttribute('deploymentId')));

        if ($deployment->isEmpty()) {
            $resourceType = $rule->getAttribute('deploymentResourceType', '');
            $resourceId = $rule->getAttribute('deploymentResourceId', '');
            $type = ($resourceType === 'site') ? 'sites' : 'functions';
            $exception = new AppwriteException(AppwriteException::DEPLOYMENT_NOT_FOUND, view: $errorView);
            $exception->addCTA('View deployments', $url . "/projects/{$projectId}/{$type}/{$resourceId}");
            throw $exception;
        }

        if ($deployment->getAttribute('resourceType', '') === 'functions') {
            $type = 'function';
        } elseif ($deployment->getAttribute('resourceType', '') === 'sites') {
            $type = 'site';
        } else {
            throw new AppwriteException(AppwriteException::GENERAL_SERVER_ERROR, 'Unknown deployment resource type', view: $errorView);
        }

        $resource = $type === 'function' ?
            $authorization->skip(fn () => $dbForProject->getDocument('functions', $deployment->getAttribute('resourceId', ''))) :
            $authorization->skip(fn () => $dbForProject->getDocument('sites', $deployment->getAttribute('resourceId', '')));

        // The builds worker repoints manual rules before the deployment turns
        // ready and becomes the resource's active one; serve the active one until then.
        if ($rule->getAttribute('trigger', '') === 'manual' && $deployment->getAttribute('status') !== 'ready') {
            $active = $authorization->skip(fn () => $dbForProject->getDocument('deployments', $resource->getAttribute('deploymentId', '')));
            if ($active->getAttribute('status') === 'ready') {
                $deployment = $active;
            }
        }

        $isPreview = $type === 'function' ? false : ($rule->getAttribute('trigger', '') !== 'manual');

        $path = ($swooleRequest->server['request_uri'] ?? '/');
        $query = ($swooleRequest->server['query_string'] ?? '');
        if (!empty($query)) {
            $path .= '?' . $query;
        }

        $protocol = $request->getProtocol();

        /**
            Ensure preview authorization
            - Authorization is skippable for tests, and build screenshot
            - If cookie is not sent by client -> not authorized
            - If JWT in cookie is invalid or expired -> not authorized
            - If user is blocked or removed -> not authorized
            - If user's session is removed or expired -> not authorized
            - If user lacks read permission on this project -> not authorized
            - If not authorized, redirect to Console redirect UI
            - If authorized, continue as if auth was not required
        */
        $requirePreview = \is_null($apiKey) || !$apiKey->isPreviewAuthDisabled();
        if ($isPreview && $requirePreview) {
            $cookie = $request->getCookie(COOKIE_NAME_PREVIEW, '');
            $authorized = false;
            $user = new DBUser();

            // Security checks to mark authorized true
            if (!empty($cookie)) {
                $payload = [];
                try {
                    $payload = SigningKey::decode($cookie);
                } catch (JWTException $error) {
                    // Authorized remains false
                }

                $userExists = false;
                $userId = $payload['userId'] ?? '';
                if (!empty($userId)) {
                    /** @var DBUser $user */
                    $user = $authorization->skip(fn () => $dbForPlatform->getDocument('users', $userId));
                    if (!$user->isEmpty() && $user->getAttribute('status', false)) {
                        $userExists = true;
                    }
                }

                $jwtSessionId = $payload['sessionId'] ?? '';
                $sessionActive = !empty($jwtSessionId)
                    && $user->sessionActive($jwtSessionId, Config::getParam('console')['auths']['sessionsInvalidatedAt'] ?? null)
                    && $user->sessionFactorsMet($jwtSessionId);

                $hasProjectAccess = false;
                $project = $authorization->skip(fn () => $dbForPlatform->getDocument('projects', $projectId));
                if (!$project->isEmpty() && !$user->isEmpty()) {
                    // Same project-read check as HTTP admin mode and realtime: confirmed
                    // membership alone is not enough when the only role is another project.
                    $projectAuthorization = new Authorization();
                    foreach ($user->getRoles($projectAuthorization) as $role) {
                        $projectAuthorization->addRole($role);
                    }
                    $hasProjectAccess = $projectAuthorization->isValid(new Input(PermissionType::Read, $project->getPermissionsByType(PermissionType::Read)));
                }

                if ($userExists && $sessionActive && $hasProjectAccess) {
                    $authorized = true;
                }
            }

            if (!$authorized) {
                $response
                    ->addHeader('Cache-Control', 'no-store, no-cache, must-revalidate, max-age=0')
                    ->addHeader('Pragma', 'no-cache')
                    ->redirect($url . '/auth/preview?'
                        . \http_build_query([
                            'projectId' => $projectId,
                            'origin' => $protocol . '://' . $host,
                            'path' => $path
                        ]));
                return true;
            }
        }

        $body = $swooleRequest->getContent() ?: '';
        $method = $swooleRequest->server['request_method'];

        // getHeaders() follows PSR-7 and returns each header as a list of values;
        // collapse to single-line strings for the function/site header map below.
        // Session cookies may be scoped to a parent of the functions/sites domain; never forward them to user code.
        $strippedCookies = [COOKIE_NAME_PREVIEW];
        foreach (\array_keys($request->getCookieParams()) as $name) {
            if (\str_starts_with((string) $name, 'a_session_')) {
                $strippedCookies[] = $name;
            }
        }

        $requestHeaders = \array_map(
            static fn (array $values) => \implode(', ', $values),
            $request->getHeadersWithoutCookies($strippedCookies)
        );
        // Clients without cookie support send their session in this header instead.
        unset($requestHeaders['x-fallback-cookies']);

        if ($resource->isEmpty() || !$resource->getAttribute('enabled')) {
            if ($type === 'function') {
                throw new AppwriteException(AppwriteException::FUNCTION_NOT_FOUND, view: $errorView);
            } else {
                throw new AppwriteException(AppwriteException::SITE_NOT_FOUND, view: $errorView);
            }
        }

        if ($getIsResourceBlocked($project, $type === 'function' ? RESOURCE_TYPE_FUNCTIONS : RESOURCE_TYPE_SITES, $resource->getId())) {
            throw new AppwriteException(AppwriteException::GENERAL_RESOURCE_BLOCKED, view: $errorView);
        }

        $version = match ($type) {
            'function' => $resource->getAttribute('version', 'v2'),
            'site' => 'v5',
        };

        $runtimes = Config::getParam($version === 'v2' ? 'runtimes-v2' : 'runtimes', []);
        $spec = Config::getParam('specifications')[$resource->getAttribute('runtimeSpecification', APP_COMPUTE_SPECIFICATION_DEFAULT)];

        $runtime = match ($type) {
            'function' => $runtimes[$resource->getAttribute('runtime')] ?? null,
            'site' => $runtimes[$resource->getAttribute('buildRuntime')] ?? null,
        };

        // Static site enforced runtime
        if ($deployment->getAttribute('adapter', '') === 'static') {
            $runtime = $runtimes['static-1'] ?? null;
        }

        if (\is_null($runtime)) {
            throw new AppwriteException(AppwriteException::FUNCTION_RUNTIME_UNSUPPORTED, 'Runtime "' . $resource->getAttribute('runtime', '') . '" is not supported', view: $errorView);
        }

        $allowAnyStatus = !\is_null($apiKey) && $apiKey->isDeploymentStatusIgnored();
        if (!$allowAnyStatus && $deployment->getAttribute('status') !== 'ready') {
            $status = $deployment->getAttribute('status');
            $collection = $type === 'function' ? 'functions' : 'sites';
            $resourceUrl = "/projects/{$project->getId()}/{$collection}/{$resource->getId()}";
            // Function deployments are listed on the function page itself
            $deploymentsUrl = $type === 'function' ? $resourceUrl : "{$resourceUrl}/deployments";
            $deploymentUrl = "{$resourceUrl}/deployments/{$deployment->getId()}";

            switch ($status) {
                case 'failed':
                    $exception = new AppwriteException(AppwriteException::BUILD_FAILED, view: $errorView);
                    $exception->addCTA('View logs', $url . $deploymentUrl);
                    break;
                case 'canceled':
                    $exception = new AppwriteException(AppwriteException::BUILD_CANCELED, view: $errorView);
                    $exception->addCTA('View deployments', $url . $deploymentsUrl);
                    break;
                default:
                    $exception = new AppwriteException(AppwriteException::BUILD_NOT_READY, view: $errorView);
                    $exception->addCTA('Reload', '/');
                    $exception->addCTA('View logs', $url . $deploymentUrl);
                    break;
            }
            throw $exception;
        }

        if ($type === 'function') {
            $permissions = $resource->getAttribute('execute');
            if (!(\in_array('any', $permissions)) && !(\in_array('guests', $permissions))) {
                $exception = new AppwriteException(AppwriteException::FUNCTION_EXECUTE_PERMISSION_MISSING, view: $errorView);
                $exception->addCTA('View settings', $url . "/projects/{$project->getId()}/functions/{$resource->getId()}/settings");
                throw $exception;
            }
        }

        $executionId = Id::unique();

        $headers = Headers::stripReserved($requestHeaders);
        $headers['x-appwrite-execution-id'] = $executionId;
        $headers['x-appwrite-user-id'] = '';
        $headers['x-appwrite-country-code'] = '';
        $headers['x-appwrite-continent-code'] = '';
        $headers['x-appwrite-continent-eu'] = 'false';
        $ip = $request->getIP();
        $headers['x-appwrite-client-ip'] = $ip;

        $jwtExpiry = $resource->getAttribute('timeout', 900) + 60; // 1min extra to account for possible cold-starts
        $jwtObj = new JWT(SigningKey::current(), 'HS256', $jwtExpiry, 0);
        $jwtKey = $jwtObj->encode([
            Key::PURPOSE_CLAIM => Key::PURPOSE,
            'projectId' => $project->getId(),
            'projectSequence' => $project->getSequence(),
            'scopes' => Deployments::scopes($resource),
            ...Deployments::claims($resource),
        ]);
        $headers['x-appwrite-key'] = API_KEY_EPHEMERAL . '_' . $jwtKey;
        $headers['x-appwrite-trigger'] = 'http';
        $headers['x-appwrite-user-jwt'] = '';

        if (!empty($ip)) {
            $geoRecord = $geo->get($ip);
            if (!$geoRecord->isEmpty()) {
                $headers['x-appwrite-country-code'] = $geoRecord->getCountryCode();
                $headers['x-appwrite-continent-code'] = $geoRecord->getContinentCode();
                $headers['x-appwrite-continent-eu'] = $geoRecord->isEu() ? 'true' : 'false';
            }
        }

        $headersFiltered = [];
        foreach ($headers as $key => $value) {
            if (\in_array(\strtolower($key), FUNCTION_ALLOWLIST_HEADERS_REQUEST)) {
                $headersFiltered[] = ['name' => $key, 'value' => $value];
            }
        }

        $execution = new Document([
            '$id' => $executionId,
            '$permissions' => [],
            'resourceInternalId' => $resource->getSequence(),
            'resourceId' => $resource->getId(),
            'deploymentInternalId' => $deployment->getSequence(),
            'deploymentId' => $deployment->getId(),
            'responseStatusCode' => 0,
            'responseHeaders' => [],
            'requestPath' => $path,
            'requestMethod' => $method,
            'requestHeaders' => $headersFiltered,
            'errors' => '',
            'logs' => '',
            'duration' => 0.0,
        ]);

        if ($type === 'function') {
            $execution->setAttribute('resourceType', 'functions');
            $execution->setAttribute('trigger', 'http'); // http / schedule / event
            $execution->setAttribute('status', 'processing'); // waiting / processing / completed / failed

            $queueForEvents
                ->setParam('functionId', $resource->getId())
                ->setParam('executionId', $execution->getId())
                ->setContext('function', $resource);
        } elseif ($type === 'site') {
            $execution->setAttribute('resourceType', 'sites');

            $queueForEvents
                ->setParam('siteId', $resource->getId())
                ->setParam('executionId', $execution->getId())
                ->setContext('site', $resource);
        }

        $durationStart = \microtime(true);

        $vars = [];

        // V2 vars
        if ($version === 'v2') {
            $vars = \array_merge($vars, [
                'APPWRITE_FUNCTION_TRIGGER' => $headers['x-appwrite-trigger'],
                'APPWRITE_FUNCTION_DATA' => $body,
                'APPWRITE_FUNCTION_USER_ID' => $headers['x-appwrite-user-id'],
                'APPWRITE_FUNCTION_JWT' => $headers['x-appwrite-user-jwt']
            ]);
        }

        // Shared vars
        foreach ($resource->getAttribute('varsProject', []) as $var) {
            $vars[$var->getAttribute('key')] = $var->getAttribute('value', '');
        }

        // Function vars
        foreach ($resource->getAttribute('vars', []) as $var) {
            $vars[$var->getAttribute('key')] = $var->getAttribute('value', '');
        }

        $protocol = System::getEnv('_APP_OPTIONS_FORCE_HTTPS') == 'disabled' ? 'http' : 'https';
        $endpoint = "$protocol://{$platform['apiHostname']}/v1";

        // Appwrite vars
        if ($type === 'function') {
            $vars = \array_merge($vars, [
                'APPWRITE_FUNCTION_API_ENDPOINT' => $endpoint,
                'APPWRITE_FUNCTION_ID' => $resource->getId(),
                'APPWRITE_FUNCTION_NAME' => $resource->getAttribute('name'),
                'APPWRITE_FUNCTION_DEPLOYMENT' => $deployment->getId(),
                'APPWRITE_FUNCTION_PROJECT_ID' => $project->getId(),
                'APPWRITE_FUNCTION_RUNTIME_NAME' => $runtime['name'] ?? '',
                'APPWRITE_FUNCTION_RUNTIME_VERSION' => $runtime['version'] ?? '',
                'APPWRITE_FUNCTION_CPUS' => $spec['cpus'] ?? APP_COMPUTE_CPUS_DEFAULT,
                'APPWRITE_FUNCTION_MEMORY' => $spec['memory'] ?? APP_COMPUTE_MEMORY_DEFAULT,
            ]);
        } elseif ($type === 'site') {
            $vars = \array_merge($vars, [
                'APPWRITE_SITE_API_ENDPOINT' => $endpoint,
                'APPWRITE_SITE_ID' => $resource->getId(),
                'APPWRITE_SITE_NAME' => $resource->getAttribute('name'),
                'APPWRITE_SITE_DEPLOYMENT' => $deployment->getId(),
                'APPWRITE_SITE_PROJECT_ID' => $project->getId(),
                'APPWRITE_SITE_RUNTIME_NAME' => $runtime['name'] ?? '',
                'APPWRITE_SITE_RUNTIME_VERSION' => $runtime['version'] ?? '',
                'APPWRITE_SITE_CPUS' => $spec['cpus'] ?? APP_COMPUTE_CPUS_DEFAULT,
                'APPWRITE_SITE_MEMORY' => $spec['memory'] ?? APP_COMPUTE_MEMORY_DEFAULT,
            ]);
        }

        $vars = \array_merge($vars, [
            'APPWRITE_VERSION' => APP_VERSION_STABLE,
            'APPWRITE_REGION' => $project->getAttribute('region'),
            'APPWRITE_DEPLOYMENT_TYPE' => $deployment->getAttribute('type', ''),
            'APPWRITE_VCS_REPOSITORY_ID' => $deployment->getAttribute('providerRepositoryId', ''),
            'APPWRITE_VCS_REPOSITORY_NAME' => $deployment->getAttribute('providerRepositoryName', ''),
            'APPWRITE_VCS_REPOSITORY_OWNER' => $deployment->getAttribute('providerRepositoryOwner', ''),
            'APPWRITE_VCS_REPOSITORY_URL' => $deployment->getAttribute('providerRepositoryUrl', ''),
            'APPWRITE_VCS_REPOSITORY_BRANCH' => $deployment->getAttribute('providerBranch', ''),
            'APPWRITE_VCS_REPOSITORY_BRANCH_URL' => $deployment->getAttribute('providerBranchUrl', ''),
            'APPWRITE_VCS_COMMIT_HASH' => $deployment->getAttribute('providerCommitHash', ''),
            'APPWRITE_VCS_COMMIT_MESSAGE' => $deployment->getAttribute('providerCommitMessage', ''),
            'APPWRITE_VCS_COMMIT_URL' => $deployment->getAttribute('providerCommitUrl', ''),
            'APPWRITE_VCS_COMMIT_AUTHOR_NAME' => $deployment->getAttribute('providerCommitAuthor', ''),
            'APPWRITE_VCS_COMMIT_AUTHOR_URL' => $deployment->getAttribute('providerCommitAuthorUrl', ''),
            'APPWRITE_VCS_ROOT_DIRECTORY' => $deployment->getAttribute('providerRootDirectory', ''),
        ]);

        // SPA fallbackFile override
        if ($deployment->getAttribute('adapter', '') === 'static' && $deployment->getAttribute('fallbackFile', '') !== '') {
            $vars['OPEN_RUNTIMES_STATIC_FALLBACK'] = $deployment->getAttribute('fallbackFile', '');
        }

        /** Execute function */
        $executionResponse = [
            'headers' => [],
            'body' => '',
        ];
        $streamed = null;
        $streamParts = [];
        $streamBody = '';
        $canStreamResponse = !$isPreview
            && System::getEnv('_APP_COMPUTE_STREAMING', 'enabled') === 'enabled';

        $isHead = $request->getMethod() === Request::METHOD_HEAD;
        $onExecutionPart = !$canStreamResponse ? null : function (string $name, string $chunk, bool $isLast) use (&$streamed, &$streamParts, &$streamBody, $isHead, $response, $execution, $errorView, $type): void {
            if ($name !== 'body') {
                // Only the parts read below, and only while they still can be.
                if ($streamed === null) {
                    $streamParts[$name] = ($streamParts[$name] ?? '') . $chunk;
                }

                return;
            }

            if ($streamed === null) {
                $statusCode = \intval($streamParts['statusCode'] ?? 200);
                $headers = \json_decode($streamParts['headers'] ?? '', true);

                if (!\is_array($headers)) {
                    throw new AppwriteException(AppwriteException::GENERAL_SERVER_ERROR, 'Executor response headers could not be decoded', view: $errorView);
                }

                // A runtime may send header names in any casing.
                $headers = \array_change_key_case($headers);

                // A failed response may be replaced by a branded page, and a small sized one keeps its content-length; both need the whole body. Larger ones stream, except HEAD, which has no body.
                $declared = $headers['content-length'] ?? null;
                $declared = \is_array($declared) ? ($declared[0] ?? null) : $declared;
                $sized = \is_numeric($declared) && ((int) $declared <= MAX_OUTPUT_CHUNK_SIZE || $isHead);
                $streamed = $statusCode < 400 && !$sized;

                if ($streamed) {
                    $headers[$type === 'function' ? 'x-appwrite-execution-id' : 'x-appwrite-log-id'] = $execution->getId();

                    $contentType = 'text/plain';

                    foreach ($headers as $header => $values) {
                        $lowercased = \strtolower($header);

                        if ($lowercased === 'content-type') {
                            $contentType = \is_array($values) ? ($values[0] ?? $contentType) : $values;
                            continue;
                        }

                        // Framing describes the buffered response, not the chunked one.
                        if ($lowercased === 'transfer-encoding' || $lowercased === 'content-length') {
                            continue;
                        }

                        foreach ((array) $values as $value) {
                            $response->addHeader($header, $value);
                        }
                    }

                    $response
                        ->setContentType($contentType)
                        ->setStatusCode($statusCode);
                }
            }

            if (!$streamed) {
                // A HEAD response is sent without a body.
                if ($isHead) {
                    return;
                }
                // A runtime may send more than it declared.
                if (\strlen($streamBody) + \strlen($chunk) > MAX_OUTPUT_CHUNK_SIZE) {
                    throw new AppwriteException(AppwriteException::GENERAL_SERVER_ERROR, 'Execution response is too large to buffer.', view: $errorView);
                }
                $streamBody .= $chunk;

                return;
            }

            if (!$response->stream($chunk)) {
                throw new \RuntimeException('Failed to write response chunk.');
            }
        };

        try {
            $version = match ($type) {
                'function' => $resource->getAttribute('version', 'v2'),
                'site' => 'v5',
            };
            $entrypoint = match ($type) {
                'function' => $deployment->getAttribute('entrypoint', ''),
                'site' => '',
            };
            $source = $deployment->getAttribute('buildPath', '');

            $startCommand = Deployments::startCommand($deployment, Deployments::defaultStartCommand($resource, $deployment, $runtime));

            $runtimeEntrypoint = match ($version) {
                'v2' => '',
                default => "nohup helpers/start.sh \"$startCommand\"",
            };

            $entrypoint = match ($type) {
                'function' => $deployment->getAttribute('entrypoint', ''),
                'site' => '',
            };

            try {
                $executionResponse = $executor->createExecution(
                    projectId: $project->getId(),
                    deploymentId: $deployment->getId(),
                    body: \strlen($body) > 0 ? $body : null,
                    variables: $vars,
                    // The executor decrements this across cold-start + execution,
                    // so previews need the full 60s here too, not just on requestTimeout.
                    timeout: $isPreview ? 60 : $resource->getAttribute('timeout', 30),
                    image: $runtime['image'],
                    source: $source,
                    entrypoint: $entrypoint,
                    version: $version,
                    path: $path,
                    method: $method,
                    headers: $headers,
                    runtimeEntrypoint: $runtimeEntrypoint,
                    cpus: $spec['cpus'] ?? APP_COMPUTE_CPUS_DEFAULT,
                    memory: $spec['memory'] ?? APP_COMPUTE_MEMORY_DEFAULT,
                    logging: $resource->getAttribute('logging', true),
                    // Temporary mitigation for slow cold starts: 60s for all
                    // synchronous executions until cold starts are addressed.
                    requestTimeout: 60,
                    responseFormat: $canStreamResponse ? Executor::RESPONSE_FORMAT_STREAM : Executor::RESPONSE_FORMAT_ARRAY_HEADERS,
                    onPart: $onExecutionPart
                );
            } catch (ExecutorTimeout $th) {
                throw new AppwriteException(AppwriteException::FUNCTION_SYNCHRONOUS_TIMEOUT, previous: $th);
            }

            if ($streamed !== null) {
                $executionResponse['body'] = $streamBody;
            }

            // Ended only here, once the executor has confirmed the rest of the envelope arrived.
            if ($streamed === true) {
                $response->stream('', true);
            }

            $headerOverrides = [];

            // Branded 404 override
            $isResponseBranded = false;
            if ($executionResponse['statusCode'] === 404 && $deployment->getAttribute('adapter', '') === 'static') {
                $layout = new View(__DIR__ . '/../views/general/404.phtml');
                $executionResponse['body'] = $layout->render();
                $headerOverrides['content-length'] = \strlen($executionResponse['body']);
                $isResponseBranded = true;
            }

            // Branded banner for previews
            if (!$isResponseBranded) {
                if (\is_null($apiKey) || $apiKey->isBannerDisabled() === false) {
                    $transformation = new Transformation();
                    $transformation->addAdapter(new Preview());
                    $transformation->setInput($executionResponse['body']);

                    $simpleHeaders = [];
                    foreach ($executionResponse['headers'] as $key => $value) {
                        $simpleHeaders[$key] = \is_array($value) ? \implode(', ', $value) : $value;
                    }

                    $transformation->setTraits($simpleHeaders);
                    if ($isPreview && $transformation->transform()) {
                        $executionResponse['body'] = $transformation->getOutput();
                        $headerOverrides['content-length'] = \strlen($executionResponse['body']);
                    }
                }
            }

            // Branded error pages (when developer left body empty)
            if ($executionResponse['statusCode'] >= 400 && empty($executionResponse['body'])) {
                $layout = new View($errorView);
                $layout
                    ->setParam('title', $project->getAttribute('name') . ' - Error')
                    ->setParam('type', 'proxy_error_override')
                    ->setParam('code', $executionResponse['statusCode']);

                $executionResponse['body'] = $layout->render();

                $headerOverrides['content-length'] = \strlen($executionResponse['body']);
                $headerOverrides['content-type'] = 'text/html';
            }

            if ($deployment->getAttribute('resourceType') === 'functions') {
                $headerOverrides['x-appwrite-execution-id'] = $execution->getId();
            } elseif ($deployment->getAttribute('resourceType') === 'sites') {
                $headerOverrides['x-appwrite-log-id'] = $execution->getId();
            }

            // Headers that must have single values (RFC 7230)
            $singleValueHeaders = ['content-length', 'content-type'];

            foreach ($headerOverrides as $key => $value) {
                $keyLower = \strtolower($key);
                if (\in_array($keyLower, $singleValueHeaders)) {
                    // Single-value headers must replace, not append
                    $executionResponse['headers'][$key] = $value;
                } elseif (\array_key_exists($key, $executionResponse['headers'])) {
                    if (\is_array($executionResponse['headers'][$key])) {
                        $executionResponse['headers'][$key][] = $value;
                    } else {
                        $executionResponse['headers'][$key] = [$executionResponse['headers'][$key], $value];
                    }
                } else {
                    $executionResponse['headers'][$key] = $value;
                }
            }

            $headersFiltered = [];
            foreach ($executionResponse['headers'] as $key => $value) {
                if (\in_array(\strtolower($key), FUNCTION_ALLOWLIST_HEADERS_RESPONSE)) {
                    $headersFiltered[] = ['name' => $key, 'value' => \is_array($value) ? \implode(', ', $value) : $value];
                }
            }

            $logs = Logs::truncate('Logs', $executionResponse['logs'] ?? null, APP_FUNCTION_LOG_LENGTH_LIMIT);
            $errors = Logs::truncate('Errors', $executionResponse['errors'] ?? null, APP_FUNCTION_ERROR_LENGTH_LIMIT);

            /** Update execution status */
            $status = $executionResponse['statusCode'] >= 500 ? 'failed' : 'completed';
            $execution->setAttribute('status', $status);
            $execution->setAttribute('logs', $logs);
            $execution->setAttribute('errors', $errors);
            $execution->setAttribute('responseStatusCode', $executionResponse['statusCode']);
            $execution->setAttribute('responseHeaders', $headersFiltered);
            $execution->setAttribute('duration', \microtime(true) - $durationStart);
        } catch (\Throwable $th) {
            if ($streamed === true) {
                // Content is already on the wire; a truncated response must not read as a complete one.
                $response->abort();
            }

            $execution
                ->setAttribute('duration', \microtime(true) - $durationStart)
                ->setAttribute('responseStatusCode', 500)
                ->setAttribute('status', 'failed')
                ->setAttribute('errors', $th->getMessage() . "\nError Code: " . $th->getCode());

            Console::error($th->getMessage());

            if ($th instanceof AppwriteException) {
                throw $th;
            }
        } finally {
            $bus->dispatch(new ExecutionCompleted(
                execution: Logs::entry($execution),
                project: $project->getArrayCopy(),
                spec: $spec,
                resource: $resource->getArrayCopy(),
            ));
        }

        $execution->setAttribute('logs', '');
        $execution->setAttribute('errors', '');

        $headers = [];
        foreach (($executionResponse['headers'] ?? []) as $key => $value) {
            $headers[] = ['name' => $key, 'value' => \is_array($value) ? \implode(', ', $value) : $value];
        }

        $execution->setAttribute('responseBody', $executionResponse['body'] ?? '');
        $execution->setAttribute('responseHeaders', $headers);

        $body = $execution['responseBody'];

        if ($streamed !== true) {
            // Swoole frames the body it sends; a runtime's content-length may not match it. A HEAD response sends no body, so it keeps the declared one.
            $contentType = 'text/plain';
            foreach ($executionResponse['headers'] as $name => $values) {
                if (\strtolower($name) === 'content-type') {
                    $contentType = \is_array($values) ? $values[0] : $values;
                    continue;
                }

                if (\strtolower($name) === 'transfer-encoding' || (\strtolower($name) === 'content-length' && !$isHead)) {
                    continue;
                }

                if (\is_array($values)) {
                    foreach ($values as $value) {
                        $response->addHeader($name, $value);
                    }
                } else {
                    $response->addHeader($name, $values);
                }
            }

            $response
                ->setContentType($contentType)
                ->setStatusCode($execution['responseStatusCode'] ?? 200)
                ->send($body);
        }

        $bus->dispatch(new RequestCompleted(
            project: $project->getArrayCopy(),
            request: $request,
            response: $response,
            deployment: $deployment->getArrayCopy(),
        ));

        /* cleanup */
        if ($executionsRetentionCount > 0 && ENABLE_EXECUTIONS_LIMIT_ON_ROUTE) {
            $resourceType = $type === 'function'
                ? RESOURCE_TYPE_FUNCTIONS
                : RESOURCE_TYPE_SITES;

            $publisherForDeletes->enqueue(new DeleteMessage(
                project: $project,
                type: DELETE_TYPE_EXECUTIONS_LIMIT,
                resource: (string) $resource->getSequence(),
                resourceType: $resourceType,
            ));
        }

        return true;
    } elseif ($type === 'api') {
        return false;
    } elseif ($type === 'redirect') {
        $url = $rule->getAttribute('redirectUrl', '');
        $response->redirect($url, \intval($rule->getAttribute('redirectStatusCode', 301)));
        return true;
    } else {
        throw new AppwriteException(AppwriteException::GENERAL_SERVER_ERROR, 'Unknown resource type ' . $type, view: $errorView);
    }
}

Http::init()
    ->groups(['api'])
    ->inject('usage')
    ->inject('request')
    ->inject('geo')
    ->action(function (Context $usage, Request $request, Geo $geo) {
        $uri = $request->getURI();
        $parts = explode('/', trim($uri, '/'));
        $geoRecord = $geo->get($request->getIP());
        $country = $geoRecord->isEmpty() ? '' : strtolower($geoRecord->getCountryCode());

        $usage
            ->setPath($uri)
            ->setMethod($request->getMethod())
            ->setUserAgent($request->getUserAgent(''))
            ->setHostname($request->getOrigin('') ?: $request->getHostname())
            ->setCountry($country)
            ->setIp($request->getIP())
            ->setSdk(strtolower($request->getHeaderLine('x-sdk-name', '')))
            ->setSdkVersion($request->getHeaderLine('x-sdk-version', ''))
            ->setProtocol(strtolower($request->getProtocol()))
            ->setAccept($request->getHeaderLine('accept', ''))
            ->setAcceptLanguage($request->getHeaderLine('accept-language', ''))
            ->setQuery((string) $request->getServer('query_string', ''))
            ->setRegion(System::getEnv('_APP_REGION', 'default'))
            ->setService($parts[1] ?? $parts[0])
            ->setResourceType('')
            ->setResourceId('')
            ->setResourceInternalId('')
            ->setResourcePath('');
    });

Http::shutdown()
    ->groups(['api'])
    ->inject('usage')
    ->inject('response')
    ->inject('project')
    ->action(function (Context $usage, Response $response, Document $project) {
        $usage->setStatus($response->getStatusCode());
        if ($usage->getResourcePath() === '' && !$project->isEmpty()) {
            $usage->fillMissingResource('project', $project->getId(), (string) $project->getSequence());
        }
    });

Http::init()
    ->groups(['api'])
    ->inject('project')
    ->inject('mode')
    ->action(function (Document $project, string $mode) {
        if ($mode === APP_MODE_ADMIN && $project->getId() === 'console') {
            throw new AppwriteException(AppwriteException::GENERAL_BAD_REQUEST, 'Admin mode is not allowed for console project');
        }
    });

Http::init()
    ->groups(['database', 'functions', 'sites', 'messaging'])
    ->inject('project')
    ->inject('request')
    ->action(function (Document $project, Request $request) {
        if ($project->getId() === 'console') {
            $message = empty($request->getHeaderLine('x-appwrite-project')) ?
                'No Appwrite project was specified. Please specify your project ID when initializing your Appwrite SDK.' :
                'This endpoint is not available for the console project. The Appwrite Console is a reserved project ID and cannot be used with the Appwrite SDKs and APIs. Please check if your project ID is correct.';
            throw new AppwriteException(AppwriteException::GENERAL_ACCESS_FORBIDDEN, $message);
        }
    });

Http::init()
    ->groups(['api', 'web'])
    ->inject('utopia')
    ->inject('swooleRequest')
    ->inject('request')
    ->inject('response')
    ->inject('project')
    ->inject('dbForPlatform')
    ->inject('getProjectDB')
    ->inject('locale')
    ->inject('localeCodes')
    ->inject('geo')
    ->inject('queueForEvents')
    ->inject('bus')
    ->inject('executor')
    ->inject('platform')
    ->inject('getIsResourceBlocked')
    ->inject('previewHostname')
    ->inject('apiKey')
    ->inject('bearer')
    ->inject('cors')
    ->inject('authorization')
    ->inject('publisherForDeletes')
    ->inject('executionsRetentionCount')
    ->inject('lock')
    ->inject('params')
    ->action(function (Http $utopia, SwooleRequest $swooleRequest, Request $request, Response $response, Document $project, Database $dbForPlatform, callable $getProjectDB, Locale $locale, array $localeCodes, Geo $geo, Event $queueForEvents, Bus $bus, Executor $executor, array $platform, callable $getIsResourceBlocked, string $previewHostname, ?Key $apiKey, ?object $bearer, Cors $cors, Authorization $authorization, DeletePublisher $publisherForDeletes, int $executionsRetentionCount, Lock $lock, array $params) {
        /*
        * Appwrite Router
        */
        $hostname = $request->getHostname();
        $platformHostnames = $platform['hostnames'] ?? [];
        // Only run Router when external domain
        if (!\in_array($hostname, $platformHostnames) || !empty($previewHostname)) {
            if (router($utopia, $dbForPlatform, $getProjectDB, $swooleRequest, $request, $response, $queueForEvents, $bus, $executor, $geo, $getIsResourceBlocked, $platform, $previewHostname, $authorization, $apiKey, $publisherForDeletes, $executionsRetentionCount, $lock)) {
                $utopia->match($request)?->route->label('router', true);
            }
        }

        /*
        * Request format
        */
        $route = $utopia->match($request)?->route;
        $request->setRoute($route);

        if ($route === null) {
            $response->setStatusCode(404);
            $response->send('Not Found');
            return;
        }

        $requestFormat = $request->getHeaderLine('x-appwrite-response-format', System::getEnv('_APP_SYSTEM_RESPONSE_FORMAT', ''));
        if ($requestFormat) {
            if (version_compare($requestFormat, '1.4.0', '<')) {
                $request->addFilter(new RequestV16());
            }
            if (version_compare($requestFormat, '1.5.0', '<')) {
                $request->addFilter(new RequestV17());
            }
            if (version_compare($requestFormat, '1.6.0', '<')) {
                $request->addFilter(new RequestV18());
            }
            if (version_compare($requestFormat, '1.7.0', '<')) {
                $request->addFilter(new RequestV19());
            }
            if (version_compare($requestFormat, '1.8.0', '<')) {
                $request->addFilter(new RequestV20(fn (): Database => $getProjectDB($project), $params));
            }
            if (version_compare($requestFormat, '1.9.0', '<')) {
                $request->addFilter(new RequestV21());
            }
            if (version_compare($requestFormat, '1.9.1', '<')) {
                $request->addFilter(new RequestV22());
            }
            if (version_compare($requestFormat, '1.9.2', '<')) {
                $request->addFilter(new RequestV23());
            }
            if (version_compare($requestFormat, '1.9.3', '<')) {
                $request->addFilter(new RequestV24());
            }
            if (version_compare($requestFormat, '1.9.4', '<')) {
                $request->addFilter(new RequestV25());
            }
            if (version_compare($requestFormat, '1.9.5', '<')) {
                $request->addFilter(new RequestV26());
            }
            if (version_compare($requestFormat, '2.0.0', '<')) {
                $request->addFilter(new RequestV27());
            }
            if (version_compare($requestFormat, '2.8.0', '<')) {
                $request->addFilter(new RequestV28());
            }
            if (version_compare($requestFormat, '2.9.0', '<')) {
                $request->addFilter(new RequestV29());
            }
        }
        if (!$requestFormat || version_compare($requestFormat, '2.8.0', '>=')) {
            $request->addFilter(new RequestV28());
        }

        $localeParam = (string) $request->getParam('locale', $request->getHeaderLine('x-appwrite-locale', ''));
        if (\in_array($localeParam, $localeCodes)) {
            $locale->setDefault($localeParam);
        }

        $localHosts = ['localhost','localhost:'.$request->getPort()];

        $migrationHost = System::getEnv('_APP_MIGRATION_HOST');
        if (!empty($migrationHost)) {
            // Treat the migration host like localhost because internal migration and
            // CI traffic may use it before a public domain is configured.
            $localHosts[] = $migrationHost;
            $localHosts[] = $migrationHost.':'.$request->getPort();
        }

        $warnings = [];

        /*
         * Response format
         */
        $responseFormat = $request->getHeaderLine('x-appwrite-response-format', System::getEnv('_APP_SYSTEM_RESPONSE_FORMAT', ''));
        if ($responseFormat) {
            if (version_compare($responseFormat, '2.9.0', '<')) {
                $response->addFilter(new ResponseV31());
            }
            if (version_compare($responseFormat, '2.8.0', '<')) {
                $response->addFilter(new ResponseV30());
            }
            if (version_compare($responseFormat, '2.4.0', '<')) {
                $response->addFilter(new ResponseV29());
            }
            if (version_compare($responseFormat, '2.3.0', '<')) {
                $response->addFilter(new ResponseV28());
            }
            if (version_compare($responseFormat, '2.0.0', '<')) {
                $response->addFilter(new ResponseV27());
            }
            if (version_compare($responseFormat, '1.9.5', '<')) {
                $response->addFilter(new ResponseV26($request, $apiKey, $bearer));
            }
            if (version_compare($responseFormat, '1.9.4', '<')) {
                $response->addFilter(new ResponseV25());
            }
            if (version_compare($responseFormat, '1.9.3', '<')) {
                $response->addFilter(new ResponseV24());
            }
            if (version_compare($responseFormat, '1.9.2', '<')) {
                $response->addFilter(new ResponseV23());
            }
            if (version_compare($responseFormat, '1.9.1', '<')) {
                $response->addFilter(new ResponseV22());
            }
            if (version_compare($responseFormat, '1.9.0', '<')) {
                $response->addFilter(new ResponseV21());
            }
            if (version_compare($responseFormat, '1.8.0', '<')) {
                $response->addFilter(new ResponseV20());
            }
            if (version_compare($responseFormat, '1.7.0', '<')) {
                $response->addFilter(new ResponseV19());
            }
            if (version_compare($responseFormat, '1.6.0', '<')) {
                $response->addFilter(new ResponseV18());
            }
            if (version_compare($responseFormat, '1.5.0', '<')) {
                $response->addFilter(new ResponseV17());
            }
            if (version_compare($responseFormat, '1.4.0', '<')) {
                $response->addFilter(new ResponseV16());
            }
            if (version_compare($responseFormat, APP_VERSION_STABLE, '>')) {
                $warnings[] = "The current SDK is built for Appwrite " . $responseFormat . ". However, the current Appwrite server version is " . APP_VERSION_STABLE . ". Please downgrade your SDK to match the Appwrite version: https://appwrite.io/docs/sdks";
            }
        }

        // Add Appwrite warning headers
        if (!empty($warnings)) {
            $response->addHeader('X-Appwrite-Warning', implode(';', $warnings));
        }

        if (System::getEnv('_APP_OPTIONS_FORCE_HTTPS', 'disabled') === 'enabled') { // Force HTTPS
            if ($request->getProtocol() !== 'https' && !in_array(($swooleRequest->header['host'] ?? ''), $localHosts)) { // localhost allowed for proxy
                if ($request->getMethod() !== Request::METHOD_GET) {
                    throw new AppwriteException(AppwriteException::GENERAL_PROTOCOL_UNSUPPORTED, 'Method unsupported over HTTP. Please use HTTPS instead.');
                }

                $response->redirect('https://' . $request->getHostname() . $request->getURI());
                return;
            }
        }
    });

/**
 * Security headers
 *
 * @see https://www.owasp.org/index.php/List_of_useful_HTTP_headers
 */
Http::init()
    ->groups(['api', 'web', 'graphql'])
    ->inject('request')
    ->inject('response')
    ->inject('cors')
    ->inject('originValidator')
    ->inject('apiKey')
    ->action(function (Request $request, Response $response, Cors $cors, Validator $originValidator, ?Key $apiKey) {
        // CORS headers
        foreach ($cors->headers($request->getOrigin()) as $name => $value) {
            $response->addHeader($name, $value);
        }

        // Security headers
        $response
            ->addHeader('Server', 'Appwrite')
            ->addHeader('X-Content-Type-Options', 'nosniff');

        if ($request->getProtocol() === 'https') {
            $maxAge = 60 * 60 * 24 * 126; // 126 days
            $response->addHeader('Strict-Transport-Security', "max-age=$maxAge");
        }

        // Application level CSRF protection
        $origin = $request->getOrigin();
        $authenticatedByKey = $apiKey !== null
            && $apiKey->getRole() === DBUser::ROLE_KEYS
            && ! $apiKey->isExpired();
        if (empty($origin) || $authenticatedByKey) {
            return;
        }
        $route = $request->getRoute();
        if ($route?->getLabel('origin', false) === '*') {
            return;
        }
        if (!$originValidator->isValid($origin)) {
            throw new AppwriteException(AppwriteException::GENERAL_UNKNOWN_ORIGIN, $originValidator->getDescription());
        }
    });

/**
 * Automatic certificate generation
 */
Http::init()
   ->groups(['api', 'web'])
   ->inject('request')
   ->inject('console')
   ->inject('dbForPlatform')
   ->inject('publisherForCertificates')
   ->inject('platform')
    ->inject('authorization')
    ->inject('certifiedDomains')
    ->inject('bus')
   ->action(function (Request $request, Document $console, Database $dbForPlatform, Certificate $publisherForCertificates, array $platform, Authorization $authorization, Table $certifiedDomains, Bus $bus) {
       $hostname = $request->getHostname();
       $platformHostnames = $platform['hostnames'] ?? [];

       // 1. Cache hit
       if ($certifiedDomains->exists(md5($hostname))) {
           return;
       }

       // 2. Domain validation
       $domain = new Domain(!empty($hostname) ? $hostname : '');
       if (empty($domain->get()) || !$domain->isKnown() || $domain->isTest()) {
           $certifiedDomains->set(md5($domain->get()), ['value' => 0]);
           return;
       }

       if (str_starts_with($request->getURI(), '/.well-known/acme-challenge')) {
           return;
       }

       // 3. Check if domain is a main domain
       if (!in_array($domain->get(), $platformHostnames)) {
           return;
       }

       // 4. Check/create rule (requires DB access)
       $authorization->skip(function () use ($dbForPlatform, $domain, $console, $publisherForCertificates, $certifiedDomains, $bus) {
           try {
               // TODO: (@Meldiron) Remove after 1.7.x migration
               $isMd5 = System::getEnv('_APP_RULES_FORMAT') === 'md5';
               $document = $isMd5
                   ? $dbForPlatform->getDocument('rules', md5($domain->get()))
                   : $dbForPlatform->findOne('rules', [
                       Query::equal('domain', [$domain->get()]),
                   ]);

               if (!$document->isEmpty()) {
                   return;
               }

               // 5. Create new rule
               $owner = '';

               // Mark owner as Appwrite if its appwrite-owned domain
               $appwriteDomains = [];
               $appwriteDomainEnvs = [
                   System::getEnv('_APP_DOMAIN_FUNCTIONS_FALLBACK', ''),
                   System::getEnv('_APP_DOMAIN_FUNCTIONS', ''),
                   System::getEnv('_APP_DOMAIN_SITES', ''),
               ];
               foreach ($appwriteDomainEnvs as $appwriteDomainEnv) {
                   foreach (\explode(',', $appwriteDomainEnv) as $appwriteDomain) {
                       if (empty($appwriteDomain)) {
                           continue;
                       }
                       $appwriteDomains[] = $appwriteDomain;
                   }
               }

               foreach ($appwriteDomains as $appwriteDomain) {
                   if (\str_ends_with($domain->get(), $appwriteDomain)) {
                       $owner = 'Appwrite';
                       break;
                   }
               }

               $ruleId = $isMd5 ? md5($domain->get()) : Id::unique();
               $document = new Document([
                   '$id' => $ruleId,
                   'domain' => $domain->get(),
                   'type' => 'api',
                   'status' => 'verifying',
                   'projectId' => $console->getId(),
                   'projectInternalId' => $console->getSequence(),
                   'search' => implode(' ', [$ruleId, $domain->get()]),
                   'owner' => $owner,
                   'region' => $console->getAttribute('region')
               ]);

               $document = $dbForPlatform->createDocument('rules', $document);
               $bus->dispatch(new RuleCreated($document->getArrayCopy()));

               Console::info('Issuing a TLS certificate for the main domain (' . $domain->get() . ') in a few seconds...');
               $publisherForCertificates->enqueue(new \Appwrite\Event\Message\Certificate(
                   project: $console,
                   domain: $document,
                   skipRenewCheck: true,
               ));
           } catch (Duplicate $e) {
               Console::info('Certificate already exists');
           } finally {
               $certifiedDomains->set(md5($domain->get()), ['value' => 1]);
           }
       });
   });

Http::options()
    ->inject('utopia')
    ->inject('swooleRequest')
    ->inject('request')
    ->inject('response')
    ->inject('dbForPlatform')
    ->inject('getProjectDB')
    ->inject('queueForEvents')
    ->inject('bus')
    ->inject('executor')
    ->inject('geo')
    ->inject('getIsResourceBlocked')
    ->inject('platform')
    ->inject('previewHostname')
    ->inject('project')
    ->inject('apiKey')
    ->inject('cors')
    ->inject('authorization')
    ->inject('publisherForDeletes')
    ->inject('executionsRetentionCount')
    ->inject('lock')
    ->action(function (Http $utopia, SwooleRequest $swooleRequest, Request $request, Response $response, Database $dbForPlatform, callable $getProjectDB, Event $queueForEvents, Bus $bus, Executor $executor, Geo $geo, callable $getIsResourceBlocked, array $platform, string $previewHostname, Document $project, ?Key $apiKey, Cors $cors, Authorization $authorization, DeletePublisher $publisherForDeletes, int $executionsRetentionCount, Lock $lock) {
        /*
        * Appwrite Router
        */
        $platformHostnames = $platform['hostnames'] ?? [];
        // Only run Router when external domain
        if (!in_array($request->getHostname(), $platformHostnames) || !empty($previewHostname)) {
            if (router($utopia, $dbForPlatform, $getProjectDB, $swooleRequest, $request, $response, $queueForEvents, $bus, $executor, $geo, $getIsResourceBlocked, $platform, $previewHostname, $authorization, $apiKey, $publisherForDeletes, $executionsRetentionCount, $lock)) {
                $utopia->match($request)?->route->label('router', true);
            }
        }

        foreach ($cors->headers($request->getOrigin()) as $name => $value) {
            $response->addHeader($name, $value);
        }

        $response
            ->addHeader('Server', 'Appwrite')
            ->noContent();

        /** OPTIONS requests in utopia do not execute shutdown handlers, as a result we need to track the OPTIONS requests explicitly
         * @see https://github.com/utopia-php/http/blob/0.33.16/src/App.php#L825-L855
         */
        $bus->dispatch(new RequestCompleted(
            project: $project->getArrayCopy(),
            request: $request,
            response: $response,
        ));
    });

// Security counters for the requests answered without an error; CE's error hook counts the rest.
Http::shutdown()
    ->inject('route')
    ->inject('request')
    ->inject('response')
    ->inject('telemetry')
    ->action(function (?Route $route, Request $request, Response $response, Telemetry $telemetry) {
        (new SecurityMetrics($telemetry))->answered(
            $request->getMethod(),
            $route?->getPath(),
            $response->getStatusCode(),
            SecurityMetrics::authScheme(fn (string $header): bool => $request->getHeaderLine($header, '') !== ''),
            null,
        );
    });

Http::error()
    ->inject('error')
    ->inject('utopia')
    ->inject('request')
    ->inject('response')
    ->inject('project')
    ->inject('bus')
    ->inject('authorization')
    ->inject('localeCodes')
    ->inject('telemetry')
    ->action(function (Throwable $error, Http $utopia, Request $request, Response $response, Document $project, Bus $bus, Authorization $authorization, array $localeCodes, Telemetry $telemetry) {
        $version = System::getEnv('_APP_VERSION', 'UNKNOWN');
        $route = $utopia->match($request)?->route;
        $class = \get_class($error);
        $code = $error->getCode();
        $message = $error->getMessage();
        $file = $error->getFile();
        $line = $error->getLine();
        $trace = $error->getTrace();

        Span::current()?->setError($error);

        switch ($class) {
            case Utopia\Http\Exception::class:
                $error = new AppwriteException(AppwriteException::GENERAL_UNKNOWN, $message, $code, $error);
                switch ($code) {
                    case 400:
                        $error->setType(AppwriteException::GENERAL_ARGUMENT_INVALID);
                        break;
                    case 404:
                        $error->setType(AppwriteException::GENERAL_ROUTE_NOT_FOUND);
                        break;
                }
                break;
            case Utopia\Database\Exception\Authorization::class:
                $error = new AppwriteException(AppwriteException::USER_UNAUTHORIZED);
                break;
            case Utopia\Database\Exception\Timeout::class:
                $error = new AppwriteException(AppwriteException::DATABASE_TIMEOUT, previous: $error);
                break;
            case Utopia\Cache\Exception\Unavailable::class:
                $error = new AppwriteException(AppwriteException::GENERAL_CACHE_UNAVAILABLE, previous: $error);
                break;
            case Utopia\Database\Exception\Structure::class:
                $error = new AppwriteException(AppwriteException::GENERAL_ARGUMENT_INVALID, $message, previous: $error);
                break;
        }

        $code = $error->getCode();
        $message = $error->getMessage();

        if ($error instanceof AppwriteException) {
            $publish = $error->isPublishable();
        } else {
            $publish = $error->getCode() === 0 || $error->getCode() >= 500;
        }

        /**
         * If not a publishable error, track usage stats. Publishable errors are >= 500 or those explicitly marked as publish=true in errors.php
         */
        if (!$publish && $project->getId() !== 'console') {
            $errorUser = new DBUser();
            try {
                $resolvedUser = $utopia->context()->get('user');
                if ($resolvedUser instanceof DBUser) {
                    $errorUser = $resolvedUser;
                }
            } catch (\Throwable) {
                // User resource may not be available in error context
            }
            if (!$errorUser->isPrivileged($authorization->getRoles())) {
                $bus->dispatch(new RequestCompleted(
                    project: $project->getArrayCopy(),
                    request: $request,
                    response: $response,
                ));
            }
        }

        Span::add('http.hostname', $request->getHostname());
        $locale = (string) $request->getParam('locale', $request->getHeaderLine('x-appwrite-locale', ''));
        if (\in_array($locale, $localeCodes, true)) {
            Span::add('http.locale', $locale);
        }
        if (Span::current()?->get('project.id') === null) {
            Span::add('project.id', $project->getId());
        }

        try {
            /** @var Utopia\Database\Document $user */
            $user = $utopia->context()->get('user');
            Span::add('user.id', $user->isEmpty() ? 'guest-' . hash('sha256', $request->getIP()) : $user->getId());
        } catch (\Throwable) {
            // User resource may not be available in error context
        }

        try {
            $dsn = new DSN($project->getAttribute('database', 'console'));
        } catch (\InvalidArgumentException) {
            // TODO: Temporary until all projects are using shared tables
            $dsn = new DSN('mysql://' . $project->getAttribute('database', 'console'));
        }
        Span::add('database.host', $dsn->getHost());

        /** Wrap all exceptions inside Appwrite\Extend\Exception */
        if (!($error instanceof AppwriteException)) {
            $error = new AppwriteException(AppwriteException::GENERAL_UNKNOWN, $message, $code, $error);
        }

        switch ($code) { // Don't show 500 errors!
            case 400: // Error allowed publicly
            case 401: // Error allowed publicly
            case 402: // Error allowed publicly
            case 403: // Error allowed publicly
            case 404: // Error allowed publicly
            case 405: // Error allowed publicly
            case 408: // Error allowed publicly
            case 409: // Error allowed publicly
            case 410: // Error allowed publicly
            case 412: // Error allowed publicly
            case 416: // Error allowed publicly
            case 422: // Error allowed publicly
            case 424: // Error allowed publicly
            case 429: // Error allowed publicly
            case 451: // Error allowed publicly
            case 501: // Error allowed publicly
            case 503: // Error allowed publicly
                break;
            default:
                $code = 500; // All other errors get the generic 500 server error status code
                $message = 'Server Error';
        }

        //$_SERVER = []; // Reset before reporting to error log to avoid keys being compromised

        $type = $error->getType();

        (new SecurityMetrics($telemetry))->answered(
            $request->getMethod(),
            $route?->getPath(),
            $code,
            SecurityMetrics::authScheme(fn (string $header): bool => $request->getHeaderLine($header, '') !== ''),
            $type,
        );

        // The metrics above count every attempt, without identity. A failed sign-in, recovery or MFA attempt is also
        // audited here, capped per IP: shutdown hooks audit what succeeded and don't run for a request that threw.
        // Audits are not published on self-hosted: skip the limiter's round trip there.
        $failure = $route !== null ? Attempt::event($route, $code) : null;
        if ($failure !== null && System::getEnv('_APP_EDITION', 'self-hosted') !== 'self-hosted') {
            try {
                $context = $utopia->context();
                $admitted = $context->get('timelimit')(
                    Attempt::key($project, $request->getIP()),
                    Attempt::LIMIT + 1,
                    Attempt::WINDOW,
                    fn (TimeLimit $window): bool|string => Attempt::admit($window),
                );
                if ($admitted !== false) {
                    // The user behind the request (a session's, for MFA): it may be what failed to resolve.
                    try {
                        $failedUser = $context->get('user');
                        $mode = $context->get('mode');
                        $impersonator = $context->get('auditContext')->impersonatorUser;
                    } catch (Throwable) {
                        $failedUser = null;
                        $mode = null;
                        $impersonator = null;
                    }
                    $context->get('publisherForAudits')->enqueue($context->get('authAttempt')->failure(
                        event: $failure,
                        route: $route,
                        request: $request,
                        project: $project,
                        user: $failedUser instanceof Document ? $failedUser : new Document(),
                        impersonator: $impersonator ?? new Document(),
                        mode: \is_string($mode) ? $mode : APP_MODE_DEFAULT,
                        error: $type,
                        code: $code,
                        secret: System::getEnv('_APP_OPENSSL_KEY_V1', ''),
                        admitted: $admitted,
                    ));
                }
            } catch (Throwable $th) {
                // The response is already decided: auditing it must not change it. A limiter outage drops the audit.
                Console::warning('[Audit] Failed to audit a failed attempt: ' . $th->getMessage());
            }
        }

        $output = Http::isDevelopment() ? [
            'message' => $message,
            'code' => $code,
            'file' => $file,
            'line' => $line,
            'trace' => \json_encode($trace, JSON_UNESCAPED_UNICODE) === false ? [] : $trace, // check for failing encode
            'version' => APP_VERSION_STABLE,
            'type' => $type,
        ] : [
            'message' => $message,
            'code' => $code,
            'version' => APP_VERSION_STABLE,
            'type' => $type,
        ];

        // Add CORS headers to error responses so browsers can read the error.
        // Wrapped in try-catch: if the error itself is a DB failure, resolving
        // the cors resource (which depends on rule -> DB) would cascade.
        // Uses override:true to avoid duplicate headers if init() already set them.
        try {
            $cors = $utopia->context()->get('cors');
            foreach ($cors->headers($request->getOrigin()) as $name => $value) {
                $response
                    ->removeHeader($name)
                    ->addHeader($name, $value);
            }
        } catch (Throwable) {
            // Degrade gracefully - error response without CORS is no worse than before.
        }

        $response
            ->addHeader('Cache-Control', 'no-cache, no-store, must-revalidate')
            ->addHeader('Expires', '0')
            ->addHeader('Pragma', 'no-cache')
            ->setStatusCode($code);

        $template = $error->getView();

        // SDKs send `accept: text/html` to these routes too, so only non-SDK requests get the error page
        if ($template === null && $route && $request->getHeaderLine('x-sdk-name') === '') {
            $template = $route->getLabel('error', null);
        }

        // TODO: Ideally use group 'api' here, but all wildcard routes seem to have 'api' at the moment
        if (empty($route) || !\str_starts_with($route->getPath(), '/v1')) {
            $template = __DIR__ . '/../views/general/error.phtml';
        }

        if (!empty($template)) {
            $layout = new View($template);

            $layout
                ->setParam('title', $project->getAttribute('name') . ' - Error')
                ->setParam('development', Http::isDevelopment())
                ->setParam('projectName', $project->getAttribute('name'))
                ->setParam('projectURL', $project->getAttribute('url'))
                ->setParam('message', $output['message'])
                ->setParam('type', $output['type'])
                ->setParam('code', $output['code'])
                ->setParam('trace', $output['trace'] ?? [])
                ->setParam('exception', $error);

            $response->html($layout->render());
            return;
        }

        $response->dynamic(
            new Document($output),
            $utopia->isDevelopment() ? Response::MODEL_ERROR_DEV : Response::MODEL_ERROR
        );
    });

Http::get('/robots.txt')
    ->desc('Robots.txt File')
    ->label('scope', 'public')
    ->label('docs', false)
    ->inject('utopia')
    ->inject('swooleRequest')
    ->inject('request')
    ->inject('response')
    ->inject('dbForPlatform')
    ->inject('getProjectDB')
    ->inject('queueForEvents')
    ->inject('bus')
    ->inject('executor')
    ->inject('geo')
    ->inject('getIsResourceBlocked')
    ->inject('platform')
    ->inject('previewHostname')
    ->inject('apiKey')
    ->inject('authorization')
    ->inject('publisherForDeletes')
    ->inject('executionsRetentionCount')
    ->inject('lock')
    ->action(function (Http $utopia, SwooleRequest $swooleRequest, Request $request, Response $response, Database $dbForPlatform, callable $getProjectDB, Event $queueForEvents, Bus $bus, Executor $executor, Geo $geo, callable $getIsResourceBlocked, array $platform, string $previewHostname, ?Key $apiKey, Authorization $authorization, DeletePublisher $publisherForDeletes, int $executionsRetentionCount, Lock $lock) {
        $platformHostnames = $platform['hostnames'] ?? [];
        if (in_array($request->getHostname(), $platformHostnames) || !empty($previewHostname)) {
            $template = new View(__DIR__ . '/../views/general/robots.phtml');
            $response->text($template->render(false));
        } else {
            if (router($utopia, $dbForPlatform, $getProjectDB, $swooleRequest, $request, $response, $queueForEvents, $bus, $executor, $geo, $getIsResourceBlocked, $platform, $previewHostname, $authorization, $apiKey, $publisherForDeletes, $executionsRetentionCount, $lock)) {
                $utopia->match($request)?->route->label('router', true);
            } else {
                throw new AppwriteException(AppwriteException::GENERAL_ROUTE_NOT_FOUND);
            }
        }
    });

Http::get('/humans.txt')
    ->desc('Humans.txt File')
    ->label('scope', 'public')
    ->label('docs', false)
    ->inject('utopia')
    ->inject('swooleRequest')
    ->inject('request')
    ->inject('response')
    ->inject('dbForPlatform')
    ->inject('getProjectDB')
    ->inject('queueForEvents')
    ->inject('bus')
    ->inject('executor')
    ->inject('geo')
    ->inject('getIsResourceBlocked')
    ->inject('platform')
    ->inject('previewHostname')
    ->inject('apiKey')
    ->inject('authorization')
    ->inject('publisherForDeletes')
    ->inject('executionsRetentionCount')
    ->inject('lock')
    ->action(function (Http $utopia, SwooleRequest $swooleRequest, Request $request, Response $response, Database $dbForPlatform, callable $getProjectDB, Event $queueForEvents, Bus $bus, Executor $executor, Geo $geo, callable $getIsResourceBlocked, array $platform, string $previewHostname, ?Key $apiKey, Authorization $authorization, DeletePublisher $publisherForDeletes, int $executionsRetentionCount, Lock $lock) {
        $platformHostnames = $platform['hostnames'] ?? [];
        if (in_array($request->getHostname(), $platformHostnames) || !empty($previewHostname)) {
            $template = new View(__DIR__ . '/../views/general/humans.phtml');
            $response->text($template->render(false));
        } else {
            if (router($utopia, $dbForPlatform, $getProjectDB, $swooleRequest, $request, $response, $queueForEvents, $bus, $executor, $geo, $getIsResourceBlocked, $platform, $previewHostname, $authorization, $apiKey, $publisherForDeletes, $executionsRetentionCount, $lock)) {
                $utopia->match($request)?->route->label('router', true);
            } else {
                throw new AppwriteException(AppwriteException::GENERAL_ROUTE_NOT_FOUND);
            }
        }
    });

Http::get('/.well-known/acme-challenge/*')
    ->desc('SSL Verification')
    ->label('scope', 'public')
    ->label('docs', false)
    ->inject('request')
    ->inject('response')
    ->action(function (Request $request, Response $response) {
        $uriChunks = \explode('/', $request->getURI());
        $token = $uriChunks[\count($uriChunks) - 1];

        $validator = new Text(100, allowList: [
            ...Text::NUMBERS,
            ...Text::ALPHABET_LOWER,
            ...Text::ALPHABET_UPPER,
            '-',
            '_'
        ]);

        if (!$validator->isValid($token) || \count($uriChunks) !== 4) {
            throw new AppwriteException(AppwriteException::GENERAL_ARGUMENT_INVALID, 'Invalid challenge token.');
        }

        $base = \realpath(APP_STORAGE_CERTIFICATES);
        $absolute = \realpath($base . '/.well-known/acme-challenge/' . $token);

        if (!$base) {
            throw new AppwriteException(AppwriteException::GENERAL_SERVER_ERROR, 'Storage error');
        }

        if (!$absolute) {
            throw new AppwriteException(AppwriteException::GENERAL_ROUTE_NOT_FOUND, 'Unknown path');
        }

        if (\substr($absolute, 0, \strlen($base)) !== $base) {
            throw new AppwriteException(AppwriteException::GENERAL_UNAUTHORIZED_SCOPE, 'Invalid path');
        }

        if (!\file_exists($absolute)) {
            throw new AppwriteException(AppwriteException::GENERAL_ROUTE_NOT_FOUND, 'Unknown path');
        }

        $content = @\file_get_contents($absolute);

        if (!$content) {
            throw new AppwriteException(AppwriteException::GENERAL_SERVER_ERROR, 'Failed to get contents');
        }

        $response->text($content);
    });

include_once __DIR__ . '/shared/api.php';
include_once __DIR__ . '/shared/api/auth.php';

Http::get('/v1/ping')
    ->groups(['api', 'general'])
    ->desc('Test the connection between the Appwrite and the SDK.')
    ->label('scope', 'global')
    ->label('sdk', new Method(
        namespace: 'ping',
        group: null,
        name: 'get',
        description: <<<EOT
        Send a ping to project as part of onboarding.
        EOT,
        auth: [AuthType::ADMIN, AuthType::KEY, AuthType::JWT, AuthType::SESSION],
        responses: [
            new SDKResponse(
                code: Response::STATUS_CODE_OK,
                model: Response::MODEL_ANY,
            )
        ],
    ))
    ->inject('response')
    ->inject('project')
    ->inject('dbForPlatform')
    ->inject('queueForEvents')
    ->inject('authorization')
    ->action(function (Response $response, Document $project, Database $dbForPlatform, Event $queueForEvents, Authorization $authorization) {
        if ($project->isEmpty() || $project->getId() === 'console') {
            throw new AppwriteException(AppwriteException::PROJECT_NOT_FOUND);
        }

        $pingCount = $project->getAttribute('pingCount', 0) + 1;

        if ($pingCount === 1) {
            $project = $authorization->skip(fn () => $dbForPlatform->updateDocument('projects', $project->getId(), new Document([
                'pingCount' => $pingCount,
                'pingedAt' => DateTime::now(),
            ])));

            $queueForEvents
                ->setEvent('projects.[projectId].ping')
                ->setParam('projectId', $project->getId())
                ->setPayload($response->output($project, Response::MODEL_PROJECT));
        }

        $response->text('Pong!');
    });

// Preview authorization
Http::get('/_appwrite/authorize')
    ->inject('request')
    ->inject('response')
    ->inject('previewHostname')
    ->action(function (Request $request, Response $response, string $previewHostname) {

        $host = $request->getHostname();
        if (!empty($previewHostname)) {
            $host = $previewHostname;
        }

        $protocol = $request->getProtocol();

        $jwt = $request->getParam('jwt', '');
        $path = $request->getParam('path', '/');
        if ($path === '') {
            $path = '/';
        }

        // The path is appended to this host's origin, so it must stay a path:
        // root-relative, not scheme-relative, and single-line.
        if (
            !\is_string($path)
            || !\str_starts_with($path, '/')
            || \str_starts_with($path, '//')
            || \str_starts_with($path, '/\\')
            || \str_contains($path, "\r")
            || \str_contains($path, "\n")
        ) {
            throw new AppwriteException(AppwriteException::GENERAL_ARGUMENT_INVALID, 'Path must be relative to the site root');
        }

        $duration = 60 * 60 * 24; // 1 day in seconds
        $expire = DateTime::formatTz(DateTime::addSeconds(new \DateTime(), $duration));

        $response
            ->addCookie(COOKIE_NAME_PREVIEW, $jwt, (new \DateTime($expire))->getTimestamp(), '/', $host, ('https' === $protocol), true, null)
            ->addHeader('Cache-Control', 'no-store, no-cache, must-revalidate, max-age=0')
            ->addHeader('Pragma', 'no-cache')
            ->redirect($protocol . '://' . $host . $path);
    });

Http::wildcard()
    ->groups(['api'])
    ->label('scope', 'global')
    ->action(function () {
        throw new AppwriteException(AppwriteException::GENERAL_ROUTE_NOT_FOUND);
    });

foreach (Config::getParam('services', []) as $service) {
    if (!empty($service['controller'])) {
        include_once $service['controller'];
    }
}

// Check for any errors found while we were initialising the SDK Methods.
if (!empty(Method::getErrors())) {
    throw new \Exception('Errors found during SDK initialization:' . PHP_EOL . implode(PHP_EOL, Method::getErrors()));
}

// Modules

$platform = new Appwrite();
$platform->init(Service::TYPE_HTTP);
