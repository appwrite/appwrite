<?php

namespace Appwrite\Platform\Installer\Http\Installer;

use Appwrite\Auth\EncryptionKey;
use Appwrite\Auth\Validator\Password;
use Appwrite\Installer\Report;
use Appwrite\Installer\Scheme;
use Appwrite\Platform\Installer\Runtime\Config;
use Appwrite\Platform\Installer\Runtime\State;
use Appwrite\Platform\Installer\Server;
use Appwrite\Platform\Installer\Validator\AppDomain;
use Appwrite\Platform\Installer\Validator\ServicePassword;
use Swoole\Http\Response as SwooleResponse;
use Utopia\Emails\Validator\Email;
use Utopia\Http\Adapter\Swoole\Request;
use Utopia\Http\Adapter\Swoole\Response;
use Utopia\Platform\Action;
use Utopia\Validator\Boolean;
use Utopia\Validator\Nullable;
use Utopia\Validator\Port;
use Utopia\Validator\Text;
use Utopia\Validator\WhiteList;

class Install extends Action
{
    private const int SSE_KEEPALIVE_DELAY_MICROSECONDS = 500000;

    public static function getName(): string
    {
        return 'installerInstall';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_POST)
            ->setHttpPath('/install')
            ->desc('Run installation')
            ->param('appDomain', '', new AppDomain(), 'Application domain (hostname, IP, or bracket IPv6 with optional port)')
            ->param('httpPort', '80', new Port(), 'HTTP port, optionally bound to a host IP (127.0.0.1:80)')
            ->param('httpsPort', '443', new Port(), 'HTTPS port, optionally bound to a host IP (127.0.0.1:443)')
            ->param('forceHttps', null, new Nullable(new Boolean(true)), 'Generate HTTPS API URLs and enforce HTTPS; null follows the hostname default', true)
            ->param('emailCertificates', '', new Email(allowEmpty: true), 'Email for SSL certificates', true)
            ->param('opensslKey', '', new Text(64, 0), 'Secret API key', true)
            ->param('databasePassword', '', new ServicePassword(), 'Password of the bundled database user; empty generates one', true)
            ->param('clickhousePassword', '', new ServicePassword(), 'Password of the bundled ClickHouse user; empty generates one', true)
            ->param('accountName', '', new Text(128, 0), 'Account name', true)
            ->param('accountEmail', '', new Email(allowEmpty: true), 'Account email address', true)
            ->param('accountPassword', '', new Password(allowEmpty: true), 'Account password', true)
            ->param('database', '', new WhiteList(['postgresql', 'mariadb', 'mongodb']), 'Database adapter', true)
            ->param('topology', 'combined', new WhiteList(['combined', 'separate']), 'Worker and scheduler topology', true)
            ->param('installId', '', new Text(64, 0), 'Installation ID', true)
            ->param('retryStep', null, new Nullable(new WhiteList([
                Server::STEP_CONFIG_FILES,
                Server::STEP_DOCKER_COMPOSE,
                Server::STEP_ENV_VARS,
                Server::STEP_DOCKER_CONTAINERS,
                Server::STEP_ACCOUNT_SETUP,
                Server::STEP_MIGRATION,
            ], true)), 'Retry from step', true)
            ->param('migrate', false, new Boolean(true), 'Run database migration after upgrade', true)
            ->inject('request')
            ->inject('response')
            ->inject('swooleResponse')
            ->inject('installerState')
            ->inject('installerConfig')
            ->inject('installerPaths')
            ->callback($this->action(...));
    }

    public function action(
        string $appDomain,
        string $httpPort,
        string $httpsPort,
        ?bool $forceHttps,
        string $emailCertificates,
        string $opensslKey,
        string $databasePassword,
        string $clickhousePassword,
        string $accountName,
        string $accountEmail,
        string $accountPassword,
        string $database,
        string $topology,
        string $installId,
        ?string $retryStep,
        bool $migrate,
        Request $request,
        Response $response,
        SwooleResponse $swooleResponse,
        State $state,
        Config $config,
        array $paths
    ): void {
        $acceptHeader = $request->getHeaderLine('accept');
        $wantsStream = stripos($acceptHeader, 'text/event-stream') !== false;

        if ($wantsStream) {
            $swooleResponse->header('Content-Type', 'text/event-stream');
            $swooleResponse->header('Cache-Control', 'no-cache');
            $swooleResponse->header('Connection', 'keep-alive');
            $swooleResponse->header('X-Accel-Buffering', 'no');

            $swooleResponse->write("event: ping\ndata: {\"time\":" . time() . "}\n\n");
        }

        if (!Validate::validateSecret($request)) {
            $this->sendUnauthorized($response, $swooleResponse, $wantsStream, 'Invalid installer secret');
            return;
        }

        if (!Validate::validateCsrf($request)) {
            $this->sendBadRequest($response, $swooleResponse, $wantsStream, 'Invalid CSRF token');
            return;
        }

        $appDomain = trim($appDomain);
        $emailCertificates = trim($emailCertificates);
        if ($emailCertificates === '') {
            $emailCertificates = trim($accountEmail);
        }
        $opensslKey = trim($opensslKey);

        // Empty never overrides the installed key; prepareEnvironmentVariables generates one only on a fresh install.
        if (EncryptionKey::isInsecure($opensslKey)) {
            $opensslKey = '';
        }

        // Upgrades keep the installed passwords: the databases apply them only when their volumes are created, and the DSNs carry ClickHouse's.
        if ($config->isUpgrade()) {
            $databasePassword = '';
            $clickhousePassword = '';
        }

        $account = [];
        if (!$config->isUpgrade()) {
            $accountEmail = trim($accountEmail);
            $accountName = trim($accountName);

            // Both blank means no account is wanted: the installer skips creating one and
            // it can be made from the console afterwards. Either one filled is an attempt
            // to create one, so the pair still has to be valid.
            if ($accountEmail !== '' || $accountPassword !== '') {
                if ($accountEmail === '' || !$state->isValidEmailAddress($accountEmail)) {
                    $this->sendBadRequest($response, $swooleResponse, $wantsStream, 'Please enter a valid email address', Server::STEP_ACCOUNT_SETUP);
                    return;
                }

                if (!$state->isValidPassword($accountPassword)) {
                    $this->sendBadRequest($response, $swooleResponse, $wantsStream, 'Password must be at least 8 characters', Server::STEP_ACCOUNT_SETUP);
                    return;
                }

                $account = [
                    'name' => $accountName !== '' ? $accountName : $this->deriveNameFromEmail($accountEmail),
                    'email' => $accountEmail,
                    'password' => $accountPassword,
                ];
            }
        }

        $lockedDatabase = $config->getLockedDatabase();
        if (!$lockedDatabase) {
            $database = strtolower(trim($database));
            if (!$state->isValidDatabaseAdapter($database)) {
                $this->sendBadRequest($response, $swooleResponse, $wantsStream, 'Please select a supported database');
                return;
            }
            if (!$config->isDatabaseEnabled($database)) {
                $this->sendBadRequest($response, $swooleResponse, $wantsStream, 'The selected database is not available');
                return;
            }
        }

        $installId = $state->sanitizeInstallId($installId);
        if ($installId === '') {
            $installId = bin2hex(random_bytes(8));
        }

        @unlink(Server::INSTALLER_COMPLETE_FILE);

        $state->clearStaleLockIfNeeded();

        try {
            $lockResult = $state->reserveGlobalLock($installId);
        } catch (\Throwable $e) {
            if ($wantsStream) {
                $this->writeSseEvent($swooleResponse, Server::STATUS_ERROR, ['message' => 'Lock failed: ' . $e->getMessage()]);
                $swooleResponse->end();
            } else {
                $response->setStatusCode(Response::STATUS_CODE_INTERNAL_SERVER_ERROR);
                $response->json(['success' => false, 'message' => 'Lock failed: ' . $e->getMessage()]);
            }
            return;
        }

        if ($lockResult !== 'ok') {
            $lockMessage = $lockResult === 'locked'
                ? 'Installation already in progress'
                : 'Installer lock unavailable';
            if ($wantsStream) {
                $this->writeSseEvent($swooleResponse, Server::STATUS_ERROR, ['message' => $lockMessage]);
                $swooleResponse->end();
            } else {
                $statusCode = $lockResult === 'locked'
                    ? Response::STATUS_CODE_CONFLICT
                    : Response::STATUS_CODE_SERVICE_UNAVAILABLE;
                $response->setStatusCode($statusCode);
                $response->json(['success' => false, 'message' => $lockMessage]);
            }
            return;
        }

        $existingPath = $state->progressFilePath($installId);
        $existing = null;
        if (file_exists($existingPath)) {
            $existing = $state->readProgressFile($installId);
            if (!empty($existing['steps']) && $retryStep === null) {
                $previousHadError = isset($existing['error']);
                $allCompleted = !$previousHadError && $this->allStepsCompleted($existing['steps']);

                if ($previousHadError || $allCompleted) {
                    @unlink($existingPath);
                    $existing = null;
                } else {
                    $state->updateGlobalLock($installId, Server::STATUS_ERROR);
                    if ($wantsStream) {
                        $this->writeSseEvent($swooleResponse, Server::STATUS_ERROR, ['message' => 'Installation already started']);
                        $swooleResponse->end();
                    } else {
                        $response->setStatusCode(Response::STATUS_CODE_CONFLICT);
                        $response->json(['success' => false, 'message' => 'Installation already started']);
                    }
                    return;
                }
            }
        }

        try {
            $state->ensureBootstrapped();
            $installer = new \Appwrite\Platform\Tasks\Install();
            $installer->setTopology($topology);

            if ($wantsStream) {
                $this->writeSseEvent($swooleResponse, 'install-id', ['installId' => $installId]);
            }

            $state->updateGlobalLock($installId, Server::STATUS_IN_PROGRESS);

            $payloadInput = [
                '_APP_ENV' => 'production',
                '_APP_OPENSSL_KEY_V1' => $opensslKey,
                '_APP_DB_PASS' => $databasePassword,
                '_APP_USAGE_PASS' => $clickhousePassword,
                '_APP_DOMAIN' => $appDomain ?: 'localhost',
                '_APP_DOMAIN_TARGET' => $appDomain ?: 'localhost',
                '_APP_EMAIL_CERTIFICATES' => $emailCertificates,
                '_APP_DB_ADAPTER' => $lockedDatabase ?? ($database ?: 'postgresql'),
            ];
            if ($forceHttps !== null) {
                $payloadInput[Scheme::VARIABLE] = Scheme::value($forceHttps);
            }

            $previousHadError = is_array($existing) && isset($existing['error']);
            if ($this->hasPayload($existing) && !$previousHadError) {
                $stored = $existing['payload'];
                $inputValues = [
                    'httpPort' => $httpPort,
                    'httpsPort' => $httpsPort,
                    'database' => $database,
                    'appDomain' => $appDomain,
                    'emailCertificates' => $emailCertificates,
                    'forceHttps' => $forceHttps,
                ];
                foreach ($inputValues as $field => $inputValue) {
                    if (!isset($stored[$field])) {
                        continue;
                    }
                    if ($field === 'forceHttps') {
                        if ($inputValue !== null && (bool) $stored[$field] !== $inputValue) {
                            $state->updateGlobalLock($installId, Server::STATUS_ERROR);
                            $this->sendBadRequest($response, $swooleResponse, $wantsStream, 'Installation payload mismatch');
                            return;
                        }
                        continue;
                    }
                    if ($inputValue === '') {
                        continue;
                    }
                    $inputValue = (string) $inputValue;
                    $storedValue = (string) $stored[$field];
                    if (in_array($field, ['httpPort', 'httpsPort'], true)) {
                        $storedValue = trim($storedValue);
                        $inputValue = trim($inputValue);
                    }
                    if ($storedValue !== $inputValue) {
                        $state->updateGlobalLock($installId, Server::STATUS_ERROR);
                        $this->sendBadRequest($response, $swooleResponse, $wantsStream, 'Installation payload mismatch');
                        return;
                    }
                }

                $sensitiveFields = [
                    'opensslKey' => ['hash' => 'opensslKeyHash', 'value' => $opensslKey],
                    'databasePassword' => ['hash' => 'databasePasswordHash', 'value' => $databasePassword],
                    'clickhousePassword' => ['hash' => 'clickhousePasswordHash', 'value' => $clickhousePassword],
                ];
                foreach ($sensitiveFields as $field => $info) {
                    $hashField = $info['hash'];
                    $incomingValue = $info['value'];
                    if (!isset($stored[$hashField]) && !isset($stored[$field])) {
                        continue;
                    }
                    $incomingHash = $state->hashSensitiveValue($incomingValue);
                    if (isset($stored[$hashField])) {
                        if (!hash_equals((string) $stored[$hashField], $incomingHash)) {
                            $state->updateGlobalLock($installId, Server::STATUS_ERROR);
                            $this->sendBadRequest($response, $swooleResponse, $wantsStream, 'Installation payload mismatch');
                            return;
                        }
                    } elseif (isset($stored[$field]) && $incomingValue !== '' && (string) $stored[$field] !== $incomingValue) {
                        $state->updateGlobalLock($installId, Server::STATUS_ERROR);
                        $this->sendBadRequest($response, $swooleResponse, $wantsStream, 'Installation payload mismatch');
                        return;
                    }
                }

                $payloadInput['_APP_DOMAIN'] = $stored['appDomain'] ?? $payloadInput['_APP_DOMAIN'];
                $payloadInput['_APP_DOMAIN_TARGET'] = $stored['appDomain'] ?? $payloadInput['_APP_DOMAIN_TARGET'];
                $payloadInput['_APP_EMAIL_CERTIFICATES'] = $stored['emailCertificates'] ?? $payloadInput['_APP_EMAIL_CERTIFICATES'];
                $payloadInput['_APP_DB_ADAPTER'] = $lockedDatabase ?? ($stored['database'] ?? $payloadInput['_APP_DB_ADAPTER']);
                if (isset($stored['forceHttps'])) {
                    $payloadInput[Scheme::VARIABLE] = Scheme::value((bool) $stored['forceHttps']);
                }
                $httpPort = (string) ($stored['httpPort'] ?? $httpPort ?: $config->getDefaultHttpPort());
                $httpsPort = (string) ($stored['httpsPort'] ?? $httpsPort ?: $config->getDefaultHttpsPort());
            }

            $vars = $config->getVars();
            $conflict = $installer->findDatabaseVolumeConflict($payloadInput['_APP_DB_ADAPTER']);
            if ($conflict !== null) {
                $state->updateGlobalLock($installId, Server::STATUS_ERROR);
                $this->sendBadRequest($response, $swooleResponse, $wantsStream, $conflict);
                return;
            }

            // The config is read when the installer starts, so files found now were written by an earlier attempt of this install.
            $shouldGenerateSecrets = !$config->isUpgrade();
            $envVars = $installer->prepareEnvironmentVariables($payloadInput, $vars, $shouldGenerateSecrets);

            $state->writeProgressFile($installId, [
                'payload' => [
                    'httpPort' => $httpPort ?: $config->getDefaultHttpPort(),
                    'httpsPort' => $httpsPort ?: $config->getDefaultHttpsPort(),
                    'database' => $lockedDatabase ?? ($database ?: 'postgresql'),
                    'appDomain' => $appDomain ?: 'localhost',
                    'emailCertificates' => $emailCertificates,
                    'forceHttps' => isset($payloadInput[Scheme::VARIABLE]) ? $payloadInput[Scheme::VARIABLE] === Scheme::ENABLED : null,
                    'opensslKeyHash' => $state->hashSensitiveValue($opensslKey),
                    'databasePasswordHash' => $state->hashSensitiveValue($databasePassword),
                    'clickhousePasswordHash' => $state->hashSensitiveValue($clickhousePassword),
                ],
                'step' => 'start',
                'status' => Server::STATUS_IN_PROGRESS,
                'message' => 'Installation started',
                'updatedAt' => time(),
            ]);

            $progress = function (string $step, string $status, string $message, array $details = []) use ($installId, $wantsStream, $swooleResponse, $state) {
                $payload = [
                    'installId' => $installId,
                    'step' => $step,
                    'status' => $status,
                    'message' => $message,
                    'updatedAt' => time(),
                ];
                if (!empty($details)) {
                    $payload['details'] = $details;
                }
                $state->writeProgressFile($installId, $payload);
                $state->updateGlobalLock($installId, Server::STATUS_IN_PROGRESS);
                if ($wantsStream) {
                    $this->writeSseEvent($swooleResponse, 'progress', $payload);
                }
            };

            $responseSent = false;
            $onComplete = function () use ($wantsStream, $swooleResponse, $response, $installId, $state, &$responseSent) {
                if ($responseSent) {
                    return;
                }
                $responseSent = true;
                $state->updateGlobalLock($installId, Server::STATUS_COMPLETED);
                if ($wantsStream) {
                    $this->writeSseEvent($swooleResponse, 'done', ['installId' => $installId, 'success' => true]);
                    usleep(self::SSE_KEEPALIVE_DELAY_MICROSECONDS);
                    $swooleResponse->write(": keepalive\n\n");
                    usleep(self::SSE_KEEPALIVE_DELAY_MICROSECONDS);
                    $swooleResponse->end();
                } else {
                    $response->json([
                        'success' => true,
                        'installId' => $installId,
                        'message' => 'Installation completed successfully',
                    ]);
                }
            };

            $installer->performInstallation(
                $httpPort ?: $config->getDefaultHttpPort(),
                $httpsPort ?: $config->getDefaultHttpsPort(),
                $config->getOrganization(),
                $config->getImage(),
                $envVars,
                $config->getNoStart(),
                $progress,
                $retryStep,
                $config->isUpgrade(),
                $account,
                $onComplete,
                $migrate,
                Report::SOURCE_WEB,
            );

            $onComplete();
        } catch (\Throwable $e) {
            $this->handleInstallationError($e, $installId, $wantsStream, $response, $swooleResponse, $state);
        }
    }

    private function writeSseEvent(SwooleResponse $swooleResponse, string $event, array $payload): void
    {
        $swooleResponse->write("event: $event\ndata: " . json_encode($payload) . "\n\n");
    }

    private function sendBadRequest(Response $response, SwooleResponse $swooleResponse, bool $wantsStream, string $message, string $step = Server::STEP_CONFIG_FILES): void
    {
        $this->sendError($response, $swooleResponse, $wantsStream, Response::STATUS_CODE_BAD_REQUEST, $message, $step);
    }

    private function sendUnauthorized(Response $response, SwooleResponse $swooleResponse, bool $wantsStream, string $message): void
    {
        $this->sendError($response, $swooleResponse, $wantsStream, Response::STATUS_CODE_UNAUTHORIZED, $message);
    }

    private function sendError(Response $response, SwooleResponse $swooleResponse, bool $wantsStream, int $status, string $message, string $step = Server::STEP_CONFIG_FILES): void
    {
        if ($wantsStream) {
            $this->writeSseEvent($swooleResponse, Server::STATUS_ERROR, ['message' => $message, 'step' => $step]);
            $swooleResponse->end();
        } else {
            $response->setStatusCode($status);
            $response->json(['success' => false, 'message' => $message]);
        }
    }

    private function handleInstallationError(\Throwable $e, string $installId, bool $wantsStream, Response $response, SwooleResponse $swooleResponse, State $state): void
    {
        if ($installId !== '') {
            $state->writeProgressFile($installId, [
                'step' => Server::STATUS_ERROR,
                'status' => Server::STATUS_ERROR,
                'message' => $e->getMessage(),
                'details' => $this->buildErrorDetails($e),
                'updatedAt' => time(),
            ]);
            $state->updateGlobalLock($installId, Server::STATUS_ERROR);
        }

        if ($wantsStream) {
            $this->writeSseEvent($swooleResponse, Server::STATUS_ERROR, [
                'message' => $e->getMessage(),
                'details' => $this->buildErrorDetails($e)
            ]);
            $swooleResponse->end();
        } else {
            $response->setStatusCode(Response::STATUS_CODE_INTERNAL_SERVER_ERROR);
            $response->json(['success' => false, 'message' => $e->getMessage()]);
        }
    }

    private function buildErrorDetails(\Throwable $e): array
    {
        return [];
    }

    private function hasPayload(mixed $data): bool
    {
        return is_array($data) && isset($data['payload']) && is_array($data['payload']);
    }

    private function allStepsCompleted(array $steps): bool
    {
        foreach ($steps as $step) {
            if (($step['status'] ?? '') !== Server::STATUS_COMPLETED) {
                return false;
            }
        }
        return true;
    }

    private function deriveNameFromEmail(string $email): string
    {
        $parts = explode('@', $email);
        $username = $parts[0];
        $cleaned = preg_replace('/[^a-zA-Z0-9]/', '', $username);
        return ucfirst($cleaned);
    }
}
