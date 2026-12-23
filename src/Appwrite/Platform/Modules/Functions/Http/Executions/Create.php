<?php

namespace Appwrite\Platform\Modules\Functions\Http\Executions;

use Ahc\Jwt\JWT;
use Appwrite\Auth\Key;
use Appwrite\Auth\SigningKey;
use Appwrite\Bus\Events\ExecutionCompleted;
use Appwrite\Bus\Events\ExecutionScheduled;
use Appwrite\Deployment\Deployments;
use Appwrite\Event\Event;
use Appwrite\Event\Message\Delete as DeleteMessage;
use Appwrite\Event\Message\Func as FunctionMessage;
use Appwrite\Event\Publisher\Delete as DeletePublisher;
use Appwrite\Event\Publisher\Func as FunctionPublisher;
use Appwrite\Extend\Exception;
use Appwrite\Extend\Exception as AppwriteException;
use Appwrite\Functions\Validator\Headers;
use Appwrite\Geo\Geo;
use Appwrite\Platform\Modules\Compute\Base;
use Appwrite\SDK\AuthType;
use Appwrite\SDK\Method;
use Appwrite\SDK\Response as SDKResponse;
use Appwrite\Utopia\Database\Documents\User;
use Appwrite\Utopia\Response;
use Executor\Exception\Timeout as ExecutorTimeout;
use Executor\Executor;
use Utopia\Auth\Proofs\Token;
use Utopia\Auth\Store;
use Utopia\Bus\Bus;
use Utopia\Config\Config;
use Utopia\Console\Console;
use Utopia\Database\Database;
use Utopia\Database\DateTime;
use Utopia\Database\Document;
use Utopia\Database\Id;
use Utopia\Database\Permission;
use Utopia\Database\Role;
use Utopia\Database\Validator\Authorization;
use Utopia\Database\Validator\Authorization\Input;
use Utopia\Database\Validator\Datetime as DatetimeValidator;
use Utopia\Database\Validator\UID;
use Utopia\Http\Adapter\Swoole\Request;
use Utopia\Platform\Action;
use Utopia\Platform\Enum;
use Utopia\Platform\Scope\HTTP;
use Utopia\Span\Span;
use Utopia\System\System;
use Utopia\Validator\Boolean;
use Utopia\Validator\JSON\ObjectValidator as JSONObject;
use Utopia\Validator\Nullable;
use Utopia\Validator\Text;
use Utopia\Validator\WhiteList;

class Create extends Base
{
    use HTTP;

    public static function getName()
    {
        return 'createExecution';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_POST)
            ->setHttpPath('/v1/functions/:functionId/executions')
            ->desc('Create execution')
            ->groups(['api', 'functions'])
            ->label('scope', ['executions.write', 'execution.write'])
            ->label('resourceType', RESOURCE_TYPE_FUNCTIONS)
            ->label('event', 'functions.[functionId].executions.[executionId].create')
            ->label('usage.resource', 'function/{request.functionId}')
            ->label('sdk', new Method(
                namespace: 'functions',
                group: 'executions',
                name: 'createExecution',
                description: <<<EOT
                Trigger a function execution. The returned object will return you the current execution status. You can ping the `Get Execution` endpoint to get updates on the current execution status. Once this endpoint is called, your function execution process will start asynchronously.
                EOT,
                auth: [AuthType::ADMIN, AuthType::SESSION, AuthType::KEY, AuthType::JWT],
                responses: [
                    new SDKResponse(
                        code: Response::STATUS_CODE_CREATED,
                        model: Response::MODEL_EXECUTION,
                    )
                ],
            ))
            ->param('functionId', '', fn (Database $dbForProject) => new UID($dbForProject->getMaxUidLength()), 'Function ID.', false, ['dbForProject'])
            ->param('body', '', new Text(10485760, 0), 'HTTP body of execution. Default value is empty string.', true)
            ->param('async', false, new Boolean(true), 'Execute code in the background. Default value is false.', true)
            ->param('path', '/', new Text(2048), 'HTTP path of execution. Path can include query params. Default value is /', true)
            ->param('method', 'POST', new Whitelist(['GET', 'POST', 'PUT', 'PATCH', 'DELETE', 'OPTIONS', 'HEAD'], true), 'HTTP method of execution. Default value is POST.', true, enum: new Enum(name: 'ExecutionMethod'))
            // JSONObject accepts empty JSON `{}` (stdClass from utopia-http) and `[]`;
            // Assoc + Text AnyOf rejected empty objects after http started preserving them.
            ->param('headers', [], new JSONObject(65535), 'HTTP headers of execution. Defaults to empty.', true)
            ->param('scheduledAt', null, new Nullable(new Text(100)), 'Scheduled execution time in [ISO 8601](https://www.iso.org/iso-8601-date-and-time-format.html) format. DateTime value must be in future with precision in minutes.', true)
            ->inject('response')
            ->inject('request')
            ->inject('project')
            ->inject('dbForProject')
            ->inject('dbForPlatform')
            ->inject('user')
            ->inject('queueForEvents')
            ->inject('publisherForFunctions')
            ->inject('geo')
            ->inject('store')
            ->inject('proofForToken')
            ->inject('executor')
            ->inject('platform')
            ->inject('authorization')
            ->inject('publisherForDeletes')
            ->inject('executionsRetentionCount')
            ->inject('bus')
            ->callback($this->action(...));
    }

    public function action(
        string $functionId,
        string $body,
        mixed $async,
        ?string $path,
        string $method,
        mixed $headers,
        ?string $scheduledAt,
        Response $response,
        Request $request,
        Document $project,
        Database $dbForProject,
        Database $dbForPlatform,
        User $user,
        Event $queueForEvents,
        FunctionPublisher $publisherForFunctions,
        Geo $geo,
        Store $store,
        Token $proofForToken,
        Executor $executor,
        array $platform,
        Authorization $authorization,
        DeletePublisher $publisherForDeletes,
        int $executionsRetentionCount,
        Bus $bus,
    ) {
        $path ??= '/';
        $async = \strval($async) === 'true' || \strval($async) === '1';

        if (!$async && !is_null($scheduledAt)) {
            throw new Exception(Exception::GENERAL_BAD_REQUEST, 'Scheduled executions must run asynchronously. Set scheduledAt to a future date, or set async to true.');
        }

        if (!is_null($scheduledAt)) {
            $validator = new DatetimeValidator(requireDateInFuture: true, precision: DateTimeValidator::PRECISION_MINUTES, offset: 60);
            if (!$validator->isValid($scheduledAt)) {
                throw new Exception(Exception::GENERAL_BAD_REQUEST, 'Execution schedule must be a valid date, and at least 1 minute from now');
            }
        }

        if ($headers instanceof \stdClass) {
            $headers = (array) $headers;
        } elseif (\is_string($headers)) {
            $headers = \json_decode($headers, true);
        }

        if (!\is_array($headers)) {
            $headers = [];
        }

        // 'headers' validator
        $validator = new Headers();
        if (!$validator->isValid($headers)) {
            throw new Exception(Exception::GENERAL_ARGUMENT_INVALID, $validator->getDescription());
        }

        $headers = Headers::stripReserved($headers);

        // These wait in the queue or in a schedule, which hold only valid UTF-8. A synchronous one takes any bytes.
        if ($async) {
            foreach (['path' => $path, 'headers' => $headers, 'body' => $body] as $param => $value) {
                if (!\mb_check_encoding($value, 'UTF-8')) {
                    throw new Exception(Exception::GENERAL_ARGUMENT_INVALID, "Invalid `{$param}` param: Value must be valid UTF-8 when the execution is asynchronous.");
                }
            }
        }

        /* @var Document $function */
        $function = $authorization->skip(fn () => $dbForProject->getDocument('functions', $functionId));

        $isAPIKey = $user->isKey($authorization->getRoles());
        $isPrivilegedUser = $user->isPrivileged($authorization->getRoles());

        if ($function->isEmpty() || (!$function->getAttribute('enabled') && !$isAPIKey && !$isPrivilegedUser)) {
            throw new Exception(Exception::FUNCTION_NOT_FOUND);
        }

        $version = $function->getAttribute('version', 'v2');
        $runtimes = Config::getParam($version === 'v2' ? 'runtimes-v2' : 'runtimes', []);

        $spec = Config::getParam('specifications')[$function->getAttribute('runtimeSpecification', APP_COMPUTE_SPECIFICATION_DEFAULT)];

        $runtime = (isset($runtimes[$function->getAttribute('runtime', '')])) ? $runtimes[$function->getAttribute('runtime', '')] : null;

        if (\is_null($runtime)) {
            throw new Exception(Exception::FUNCTION_RUNTIME_UNSUPPORTED, 'Runtime "' . $function->getAttribute('runtime', '') . '" is not supported');
        }

        $deployment = $authorization->skip(fn () => $dbForProject->getDocument('deployments', $function->getAttribute('deploymentId', '')));

        if ($deployment->getAttribute('resourceId') !== $function->getId()) {
            throw new Exception(Exception::DEPLOYMENT_NOT_FOUND, 'Deployment not found. Create a deployment before trying to execute a function');
        }

        if ($deployment->isEmpty()) {
            throw new Exception(Exception::DEPLOYMENT_NOT_FOUND, 'Deployment not found. Create a deployment before trying to execute a function');
        }

        if ($deployment->getAttribute('status') !== 'ready') {
            throw new Exception(Exception::BUILD_NOT_READY);
        }

        if (!$authorization->isValid(new Input('execute', $function->getAttribute('execute')))) { // Check if user has write access to execute function
            throw new Exception(Exception::USER_UNAUTHORIZED, $authorization->getDescription());
        }

        $jwt = ''; // initialize
        if (!$user->isEmpty()) { // If userId exists, generate a JWT for function
            $sessions = $user->getAttribute('sessions', []);
            $current = new Document();

            foreach ($sessions as $session) {
                if (!$session instanceof Document) {
                    continue;
                }

                if ($proofForToken->verify($store->getProperty('secret', ''), $session->getAttribute('secret'))) { // Find most recent active session for user ID and JWT headers
                    $current = $session;
                }
            }

            if (!$current->isEmpty()) {
                $jwtExpiry = $function->getAttribute('timeout', 900) + 60; // 1min extra to account for possible cold-starts
                $jwtObj = new JWT(SigningKey::current(), 'HS256', $jwtExpiry, 0);
                $jwt = $jwtObj->encode([
                    'projectId' => $project->getId(),
                    'userId' => $user->getId(),
                    'sessionId' => $current->getId(),
                ]);
            } else {
                // A JWT cannot be used to create another JWT, so forward the caller's token as-is
                $jwt = $request->getHeaderLine('x-appwrite-jwt');
            }
        }

        $jwtExpiry = $function->getAttribute('timeout', 900) + 60; // 1min extra to account for possible cold-starts
        $jwtObj = new JWT(SigningKey::current(), 'HS256', $jwtExpiry, 0);
        $apiKey = $jwtObj->encode([
            Key::PURPOSE_CLAIM => Key::PURPOSE,
            'projectId' => $project->getId(),
            'projectSequence' => $project->getSequence(),
            'scopes' => Deployments::scopes($function),
            ...Deployments::claims($function),
        ]);

        $executionId = Id::unique();
        $headers['x-appwrite-execution-id'] = $executionId;
        $headers['x-appwrite-key'] = API_KEY_EPHEMERAL . '_' . $apiKey;
        $headers['x-appwrite-trigger'] = 'http';
        $headers['x-appwrite-user-id'] = $user->getId();
        $headers['x-appwrite-user-jwt'] = $jwt;
        $headers['x-appwrite-country-code'] = '';
        $headers['x-appwrite-continent-code'] = '';
        $headers['x-appwrite-continent-eu'] = 'false';
        $ip = $request->getIP();
        $headers['x-appwrite-client-ip'] = $ip;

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

        $status = $async ? 'waiting' : 'processing';

        if (!is_null($scheduledAt)) {
            $status = 'scheduled';
        }

        $execution = new Document([
            '$id' => $executionId,
            '$permissions' => !$user->isEmpty() ? [Permission::read(Role::user($user->getId()))] : [],
            '$createdAt' => DateTime::now(),
            '$updatedAt' => DateTime::now(),
            'resourceInternalId' => $function->getSequence(),
            'resourceId' => $function->getId(),
            'resourceType' => 'functions',
            'deploymentInternalId' => $deployment->getSequence(),
            'deploymentId' => $deployment->getId(),
            'trigger' => (!is_null($scheduledAt)) ? 'schedule' : 'http',
            'status' => $status, // waiting / processing / completed / failed / scheduled
            'responseStatusCode' => 0,
            'responseHeaders' => [],
            'requestPath' => $path,
            'requestMethod' => $method,
            'requestHeaders' => $headersFiltered,
            'errors' => '',
            'logs' => '',
            'duration' => 0.0,
        ]);

        $queueForEvents
            ->setParam('functionId', $function->getId())
            ->setParam('executionId', $execution->getId())
            ->setContext('function', $function);

        if ($async) {
            if (is_null($scheduledAt)) {
                $published = $publisherForFunctions->enqueue(new FunctionMessage(
                    project: $project,
                    user: $user,
                    function: $function,
                    functionId: $function->getId(),
                    deployment: $deployment,
                    execution: $execution,
                    type: 'http',
                    jwt: $jwt,
                    body: $body,
                    path: $path,
                    headers: $headers,
                    method: $method,
                ));
                // A missing acknowledgement can still mean the job reached the broker.
                // Never retry it here or publish a waiting snapshot on refusal.
                if ($published === false) {
                    throw new Exception(Exception::GENERAL_SERVER_ERROR, 'Could not enqueue function execution');
                }
            } else {
                // The worker re-mints every reserved header when the schedule fires, so the ephemeral API key and
                // user JWT must not sit in the client-readable schedule. Keep the client IP, the one it reads back.
                $storedHeaders = \array_filter(
                    $headers,
                    fn (string $name): bool => \strtolower($name) === 'x-appwrite-client-ip'
                        || !\str_starts_with(\strtolower($name), 'x-appwrite-'),
                    ARRAY_FILTER_USE_KEY
                );

                $data = [
                    'headers' => $storedHeaders,
                    'path' => $path,
                    'method' => $method,
                    'body' => $body,
                    'userId' => $user->getId(),
                    'functionId' => $function->getId(),
                ];

                $schedule = $dbForPlatform->createDocument('schedules', new Document([
                    'region' => $project->getAttribute('region'),
                    'resourceType' => SCHEDULE_RESOURCE_TYPE_EXECUTION,
                    'resourceId' => $execution->getId(),
                    'resourceInternalId' => $execution->getSequence(),
                    'resourceUpdatedAt' => DateTime::now(),
                    'projectId' => $project->getId(),
                    'projectInternalId' => $project->getSequence(),
                    'schedule' => $scheduledAt,
                    'data' => $data,
                    'active' => true,
                ]));

                $execution = $execution
                    ->setAttribute('scheduleId', $schedule->getId())
                    ->setAttribute('scheduleInternalId', $schedule->getSequence())
                    ->setAttribute('scheduledAt', $scheduledAt);
            }

            $bus->dispatch(new ExecutionScheduled(
                execution: $execution->getArrayCopy(),
                project: $project->getArrayCopy(),
            ));

            if ($executionsRetentionCount > 0 && ENABLE_EXECUTIONS_LIMIT_ON_ROUTE) {
                $cleanup = new DeleteMessage(
                    project: $project,
                    type: DELETE_TYPE_EXECUTIONS_LIMIT,
                    resource: (string) $function->getSequence(),
                    resourceType: RESOURCE_TYPE_FUNCTIONS,
                );
                if ($scheduledAt !== null) {
                    $publisherForDeletes->enqueue($cleanup);
                } else {
                    $this->publishRetention($publisherForDeletes, $cleanup);
                }
            }

            $response->setStatusCode(Response::STATUS_CODE_ACCEPTED);
            $response->dynamic($execution, Response::MODEL_EXECUTION);
            return;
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
        foreach ($function->getAttribute('varsProject', []) as $var) {
            $vars[$var->getAttribute('key')] = $var->getAttribute('value', '');
        }

        // Function vars
        foreach ($function->getAttribute('vars', []) as $var) {
            $vars[$var->getAttribute('key')] = $var->getAttribute('value', '');
        }

        $protocol = System::getEnv('_APP_OPTIONS_FORCE_HTTPS') == 'disabled' ? 'http' : 'https';
        $endpoint = "$protocol://{$platform['apiHostname']}/v1";

        // Appwrite vars
        $vars = \array_merge($vars, [
            'APPWRITE_FUNCTION_API_ENDPOINT' => $endpoint,
            'APPWRITE_FUNCTION_ID' => $functionId,
            'APPWRITE_FUNCTION_NAME' => $function->getAttribute('name'),
            'APPWRITE_FUNCTION_DEPLOYMENT' => $deployment->getId(),
            'APPWRITE_FUNCTION_PROJECT_ID' => $project->getId(),
            'APPWRITE_FUNCTION_RUNTIME_NAME' => $runtime['name'] ?? '',
            'APPWRITE_FUNCTION_RUNTIME_VERSION' => $runtime['version'] ?? '',
            'APPWRITE_FUNCTION_CPUS' => $spec['cpus'] ?? APP_COMPUTE_CPUS_DEFAULT,
            'APPWRITE_FUNCTION_MEMORY' => $spec['memory'] ?? APP_COMPUTE_MEMORY_DEFAULT,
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

        /** Execute function */
        $executionResponse = [
            'headers' => [],
            'body' => '',
        ];

        try {
            $version = $function->getAttribute('version', 'v2');
            $command = Deployments::startCommand($deployment, Deployments::defaultStartCommand($function, $deployment, $runtime));

            $source = $deployment->getAttribute('buildPath', '');
            $command = $version === 'v2' ? '' : "nohup helpers/start.sh \"$command\"";
            try {
                $executionResponse = $executor->createExecution(
                    projectId: $project->getId(),
                    deploymentId: $deployment->getId(),
                    body: \strlen($body) > 0 ? $body : null,
                    variables: $vars,
                    timeout: $function->getAttribute('timeout', 0),
                    image: $runtime['image'],
                    source: $source,
                    entrypoint: $deployment->getAttribute('entrypoint', ''),
                    version: $version,
                    path: $path,
                    method: $method,
                    headers: $headers,
                    runtimeEntrypoint: $command,
                    cpus: $spec['cpus'] ?? APP_COMPUTE_CPUS_DEFAULT,
                    memory: $spec['memory'] ?? APP_COMPUTE_MEMORY_DEFAULT,
                    logging: $function->getAttribute('logging', true),
                    requestTimeout: 30
                );
            } catch (ExecutorTimeout $th) {
                throw new AppwriteException(AppwriteException::FUNCTION_SYNCHRONOUS_TIMEOUT, previous: $th);
            }

            $headersFiltered = [];
            foreach ($executionResponse['headers'] as $key => $value) {
                if (\in_array(\strtolower($key), FUNCTION_ALLOWLIST_HEADERS_RESPONSE)) {
                    $headersFiltered[] = ['name' => $key, 'value' => $value];
                }
            }

            $logs = $this->truncate('Logs', $executionResponse['logs'] ?? null, APP_FUNCTION_LOG_LENGTH_LIMIT);
            $errors = $this->truncate('Errors', $executionResponse['errors'] ?? null, APP_FUNCTION_ERROR_LENGTH_LIMIT);

            /** Update execution status */
            $status = $executionResponse['statusCode'] >= 500 ? 'failed' : 'completed';
            $execution->setAttribute('status', $status);
            $execution->setAttribute('responseStatusCode', $executionResponse['statusCode']);
            $execution->setAttribute('responseHeaders', $headersFiltered);
            $execution->setAttribute('logs', $logs);
            $execution->setAttribute('errors', $errors);
            $execution->setAttribute('duration', \microtime(true) - $durationStart);
        } catch (\Throwable $th) {
            $execution
                ->setAttribute('duration', \microtime(true) - $durationStart)
                ->setAttribute('status', 'failed')
                ->setAttribute('responseStatusCode', 500)
                ->setAttribute('errors', $th->getMessage() . "\nError Code: " . $th->getCode());
            Console::error($th->getMessage());

            if ($th instanceof AppwriteException) {
                throw $th;
            }
        } finally {
            $bus->dispatch(new ExecutionCompleted(
                execution: $execution->getArrayCopy(),
                project: $project->getArrayCopy(),
                spec: $spec,
                resource: $function->getArrayCopy(),
            ));
        }

        $executionResponse['headers']['x-appwrite-execution-id'] = $execution->getId();

        $headers = [];
        foreach (($executionResponse['headers'] ?? []) as $key => $value) {
            $headers[] = ['name' => $key, 'value' => $value];
        }

        $execution->setAttribute('responseBody', $executionResponse['body'] ?? '');
        $execution->setAttribute('responseHeaders', $headers);

        // GraphQL collects the answer itself, so nothing may be sent here. For the others it is JSON unless
        // multipart is asked for, so output it cannot carry is refused the same way for every client.
        if ($response->getContentType() !== Response::CONTENT_TYPE_NULL) {
            $response->setContentType(Response::CONTENT_TYPE_JSON);
            $acceptTypes = \explode(', ', $request->getHeaderLine('accept'));
            foreach ($acceptTypes as $acceptType) {
                if (\str_starts_with($acceptType, 'application/json') || \str_starts_with($acceptType, 'application/*')) {
                    break;
                } elseif (\str_starts_with($acceptType, 'multipart/form-data') || \str_starts_with($acceptType, 'multipart/*')) {
                    $response->setContentType(Response::CONTENT_TYPE_MULTIPART);
                    break;
                }
            }
        }

        if ($executionsRetentionCount > 0 && ENABLE_EXECUTIONS_LIMIT_ON_ROUTE) {
            $this->publishRetention($publisherForDeletes, new DeleteMessage(
                project: $project,
                type: DELETE_TYPE_EXECUTIONS_LIMIT,
                resource: (string) $function->getSequence(),
                resourceType: RESOURCE_TYPE_FUNCTIONS,
            ));
        }

        $response
            ->setStatusCode(Response::STATUS_CODE_CREATED)
            ->dynamic($execution, Response::MODEL_EXECUTION);
    }

    /**
     * Logs are text, but a function can write any bytes. Invalid ones are replaced, then the
     * last characters within the limit are kept behind a warning. Anything but text is left out.
     */
    private function truncate(string $kind, mixed $text, int $limit): string
    {
        if (!\is_string($text)) {
            return '';
        }

        $substitute = \mb_substitute_character();
        \mb_substitute_character(0xFFFD);
        $text = \mb_scrub($text, 'UTF-8');
        \mb_substitute_character($substitute);

        if (\strlen($text) <= $limit) {
            return $text;
        }

        $warning = "[WARNING] {$kind} truncated. The output exceeded {$limit} characters.\n";
        $length = \strlen($text);
        $start = $length - ($limit - \strlen($warning));
        while ($start < $length && (\ord($text[$start]) & 0xC0) === 0x80) {
            $start++;
        }

        return $warning . \substr($text, $start);
    }

    // After acceptance or execution, a cleanup failure must not encourage
    // the caller to submit the same invocation again.
    private function publishRetention(DeletePublisher $publisher, DeleteMessage $cleanup): void
    {
        try {
            $queued = $publisher->enqueue($cleanup);
        } catch (\Throwable) {
            $queued = false;
        }
        if ($queued === false) {
            Span::add('execution.retention.publish_failed', true);
        }
    }
}
