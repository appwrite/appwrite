<?php

namespace Appwrite\Platform\Tasks;

use Appwrite\Auth\EncryptionKey;
use Appwrite\Auth\JobsSecret;
use Appwrite\Docker\Compose;
use Appwrite\Docker\Compose\Files;
use Appwrite\Docker\Compose\Generator;
use Appwrite\Docker\Env;
use Appwrite\Installer\Report;
use Appwrite\Installer\Scheme;
use Appwrite\Installer\Secret;
use Appwrite\Migration\Infrastructure\Migration as InfrastructureMigration;
use Appwrite\Platform\Installer\Runtime\State;
use Appwrite\Platform\Installer\Server as InstallerServer;
use Appwrite\Platform\Installer\Validator\AppDomain;
use Appwrite\Utopia\View;
use Swoole\Coroutine;
use Utopia\Analytics\Adapter\Appwrite as Analytics;
use Utopia\Auth\Proofs\Password;
use Utopia\Client\Adapter\Curl\Client as CurlAdapter;
use Utopia\Client\Client;
use Utopia\Config\Config;
use Utopia\Console\Command;
use Utopia\Console\Console;
use Utopia\Platform\Action;
use Utopia\Psr7\ContentType;
use Utopia\Psr7\Header;
use Utopia\Psr7\Method;
use Utopia\Psr7\Request\Factory as RequestFactory;
use Utopia\System\System;
use Utopia\Validator\Boolean;
use Utopia\Validator\Nullable;
use Utopia\Validator\Port;
use Utopia\Validator\Text;
use Utopia\Validator\WhiteList;

class Install extends Action
{
    private const int INSTALL_STEP_DELAY_SECONDS = 2;
    private const int WEB_SERVER_CHECK_ATTEMPTS = 10;
    private const int WEB_SERVER_CHECK_DELAY_SECONDS = 1;

    private const int HEALTH_CHECK_ATTEMPTS = 30;
    private const int HEALTH_CHECK_DELAY_SECONDS = 1;
    private const int DOCKER_COMPOSE_UP_TIMEOUT_SECONDS = 600;
    private const int PROC_CLOSE_TIMEOUT_SECONDS = 60;

    private const string PATTERN_ENV_VAR_NAME = '/^[A-Z0-9_]+$/';
    private const string PATTERN_DB_PASSWORD_VAR = '/^_APP_DB_.*_PASS$/';
    private const string USAGE_PASSWORD_VAR = '_APP_USAGE_PASS';
    // Their defaults are the shared passwords older installs were created with: kept for upgrades, replaced on a fresh install.
    private const array DATABASE_PASSWORD_VARS = ['_APP_DB_PASS', '_APP_DB_ROOT_PASS'];
    private const array USAGE_DSN_VARS = ['_APP_CONNECTIONS_DB_USAGE', '_APP_CONNECTIONS_DB_EXECUTIONS'];
    private const string PATTERN_SESSION_COOKIE = '/a_session_console=([^;]+)/';

    public const string CHANNEL_STABLE = 'stable';
    public const string CHANNEL_NIGHTLY = 'nightly';

    protected const string FORCE_HTTPS_DESCRIPTION = 'Force HTTPS (enabled|disabled). When enabled, Traefik redirects HTTP to HTTPS on the Appwrite domains. A fresh install defaults to enabled for a public hostname; an upgrade keeps the existing value, and adds the redirect only when HTTPS is turned on or passed as enabled';

    private const string APPWRITE_API_URL = 'http://appwrite';
    private const string DEFAULT_DOMAIN = 'localhost';
    private const string PROJECT = 'console';
    private const string INSTALLATIONS_URL = 'https://cloud.appwrite.io/v1/growth/installations';
    private const string ANALYTICS_PROJECT = 'self-hosted';
    private const string ANALYTICS_PROPERTY = 'installs';

    protected bool $isUpgrade = false;
    protected bool $migrate = false;
    protected string $hostPath = '';
    protected ?bool $isLocalInstall = null;
    protected ?array $installerConfig = null;
    protected string $path = '/usr/src/code/appwrite';
    protected string $topology = 'combined';
    protected string $channel = self::CHANNEL_STABLE;

    public static function getName(): string
    {
        return 'install';
    }

    public function __construct()
    {
        $this
            ->desc('Install Appwrite')
            ->param('http-port', '', new Port(), 'Server HTTP port, optionally bound to a host IP (127.0.0.1:80)', true)
            ->param('https-port', '', new Port(), 'Server HTTPS port, optionally bound to a host IP (127.0.0.1:443)', true)
            ->param('organization', 'appwrite', new Text(0), 'Docker Registry organization', true)
            ->param('image', 'appwrite', new Text(0), 'Main appwrite docker image', true)
            ->param('interactive', 'Y', new Text(1), 'Run an interactive session', true)
            ->param('no-start', false, new Boolean(true), 'Run an interactive session', true)
            ->param('database', 'postgresql', new WhiteList(['postgresql', 'mariadb', 'mongodb']), 'Database to use (postgresql|mariadb|mongodb)', true)
            ->param('topology', 'combined', new WhiteList(['combined', 'separate']), 'Worker and scheduler topology (combined|separate)', true)
            ->param('channel', self::CHANNEL_STABLE, new WhiteList([self::CHANNEL_STABLE, self::CHANNEL_NIGHTLY]), 'Release channel to track (stable|nightly). Nightly is unsupported and moves daily.', true)
            ->param('domain', '', new AppDomain(), 'Appwrite hostname, also used as the custom domain CNAME target', true)
            ->param('force-https', null, new Nullable(new WhiteList([Scheme::ENABLED, Scheme::DISABLED], true)), self::FORCE_HTTPS_DESCRIPTION, true)
            ->callback($this->action(...));
    }

    public function action(
        string $httpPort,
        string $httpsPort,
        string $organization,
        string $image,
        string $interactive,
        bool $noStart,
        string $database,
        string $topology,
        string $channel = self::CHANNEL_STABLE,
        string $domain = '',
        ?string $forceHttps = null
    ): void {
        $forceHttps = $this->requestedHttps($forceHttps);
        $this->channel = $channel;
        $isUpgrade = $this->isUpgrade;
        $defaultHttpPort = '80';
        $defaultHttpsPort = '443';
        $config = Config::getParam('variables');

        /** @var array<string, array<string, string>> $vars array where key is variable name and value is variable */
        $vars = [];

        foreach ($config as $category) {
            foreach ($category['variables'] ?? [] as $var) {
                $vars[$var['name']] = $var;
            }
        }

        Console::success('Starting Appwrite installation...');

        $isLocalInstall = $this->isLocalInstall();
        $this->applyLocalPaths($isLocalInstall, true);

        // Create directory with write permissions
        if (!\file_exists(\dirname($this->path))) {
            if (!@\mkdir(\dirname($this->path), 0755, true)) {
                Console::error('Can\'t create directory ' . \dirname($this->path));
                Console::exit(1);
            }
        }

        // Check for existing installation
        $data = $this->readExistingCompose();
        $envFileExists = file_exists($this->path . '/' . $this->getEnvFileName());
        $existingInstallation = $data !== '' || $envFileExists;

        $existingDatabase = null;

        if ($existingInstallation) {
            $time = \time();
            $composeFileName = $this->getComposeFileName();
            Console::info('Compose file found, creating backup: ' . $composeFileName . '.' . $time . '.backup');
            file_put_contents($this->path . '/' . $composeFileName . '.' . $time . '.backup', $data);
            $compose = new Compose($data);
            if (!$this->hasExplicitTopologyParam()) {
                $detected = $this->detectTopologyFromCompose($compose);
                if ($detected !== null) {
                    $topology = $detected;
                }
            }
            $appwrite = $compose->getService('appwrite');
            $oldVersion = $appwrite->getImageVersion();
            try {
                $ports = $compose->getService('traefik')->getPorts();
            } catch (\Throwable $th) {
                $ports = [];
                Console::warning('Traefik not found. Falling back to default ports.');
            }

            $envData = @file_get_contents($this->path . '/' . $this->getEnvFileName());
            $vars = $this->existingVariables($vars, $oldVersion ? $data : '', $oldVersion && $envData !== false ? $envData : '');

            if ($oldVersion) {
                if ($envData !== false) {
                    if (!$isLocalInstall) {
                        Console::info('Env file found, creating backup: .env.' . $time . '.backup');
                        file_put_contents($this->path . '/.env.' . $time . '.backup', $envData);
                    }
                    $env = new Env($envData);

                    // The compose file publishes ${_APP_HTTP_PORT} and ${_APP_HTTPS_PORT}, so .env holds the ports in use.
                    $defaultHttpPort = ($env->list()['_APP_HTTP_PORT'] ?? '') ?: $defaultHttpPort;
                    $defaultHttpsPort = ($env->list()['_APP_HTTPS_PORT'] ?? '') ?: $defaultHttpsPort;
                }

                // A literal port in the compose file is what is published, even if .env says otherwise.
                foreach ($ports as $published => $target) {
                    $published = (string) $published;
                    if (\str_starts_with($published, '$')) {
                        continue;
                    }

                    if ($target === '80') {
                        $defaultHttpPort = $published;
                    }

                    if ($target === '443') {
                        $defaultHttpsPort = $published;
                    }
                }
            }

            // Detect database type from existing installation.
            // 1.9.0+ installs have _APP_DB_ADAPTER; pre-1.9.0 installs
            // can be detected by the DB service name or _APP_DB_HOST.
            foreach ($compose->getServices() as $service) {
                $svcEnv = $service->getEnvironment()->list();
                if (isset($svcEnv['_APP_DB_ADAPTER'])) {
                    $existingDatabase = $svcEnv['_APP_DB_ADAPTER'];
                    break;
                }
            }
            if ($existingDatabase === null) {
                $envFilePath = $this->path . '/' . $this->getEnvFileName();
                $rawEnv = @file_get_contents($envFilePath);
                if ($rawEnv !== false) {
                    $existingDatabase = (new Env($rawEnv))->list()['_APP_DB_ADAPTER'] ?? null;
                }
            }
            if ($existingDatabase === null) {
                $existingDatabase = $this->detectDatabaseFromCompose($compose);
            }
            if ($existingDatabase !== null) {
                if ($existingDatabase !== $database) {
                    $database = $existingDatabase;
                    Console::info("Detected existing database: {$database}");
                }
                $vars['_APP_DB_ADAPTER']['default'] = $database;
            }
        }

        $installerConfig = $this->readInstallerConfig();
        $enabledDatabases = $installerConfig['enabledDatabases'] ?? ['postgresql', 'mariadb', 'mongodb'];
        $isExistingDatabase = $isUpgrade && $existingDatabase !== null && $database === $existingDatabase;
        if (!in_array($database, $enabledDatabases, true) && !$isExistingDatabase) {
            Console::error("Database '{$database}' is not available. Available options: " . implode(', ', $enabledDatabases));
            Console::exit(1);
        }

        $this->setTopology($topology);

        // If interactive and web mode enabled, start web server
        // Skip the web installer when explicit CLI params are provided
        if ($interactive === 'Y' && Console::isInteractive() && !$this->hasExplicitCliParams()) {
            Console::success('Starting web installer...');
            Console::info('Press Ctrl+C to cancel installation');

            $detectedDb = ($existingInstallation && isset($existingDatabase)) ? $existingDatabase : null;
            $this->startWebServer($defaultHttpPort, $defaultHttpsPort, $organization, $image, $noStart, $vars, $isUpgrade || $existingInstallation, $detectedDb);
            return;
        }

        // Fall back to CLI mode
        $source = ($interactive === 'Y' && Console::isInteractive()) ? Report::SOURCE_CLI : Report::SOURCE_CLI_HEADLESS;
        if (empty($httpPort)) {
            $httpPort = Console::confirm('Choose your server HTTP port: (default: ' . $defaultHttpPort . ')');
            $httpPort = ($httpPort) ?: $defaultHttpPort;
        }

        if (empty($httpsPort)) {
            $httpsPort = Console::confirm('Choose your server HTTPS port: (default: ' . $defaultHttpsPort . ')');
            $httpsPort = ($httpsPort) ?: $defaultHttpsPort;
        }

        $portValidator = new Port();
        foreach (['HTTP' => $httpPort, 'HTTPS' => $httpsPort] as $label => $port) {
            if (!$portValidator->isValid($port)) {
                Console::error("Invalid {$label} port '{$port}'. " . $portValidator->getDescription() . '.');
                Console::exit(1);
            }
        }

        $userInput = [];
        if ($domain !== '') {
            $userInput['_APP_DOMAIN'] = $domain;
            $userInput['_APP_DOMAIN_TARGET'] = $domain;
        }

        if ($forceHttps !== null) {
            $userInput[Scheme::VARIABLE] = $forceHttps;
        }

        foreach ($vars as $var) {
            if (isset($userInput[$var['name']])) {
                continue;
            }

            if (!$var['required'] || !Console::isInteractive() || $interactive !== 'Y') {
                continue;
            }

            if ($var['name'] === '_APP_DB_ADAPTER' && $data !== '') {
                $userInput[$var['name']] = $database;
                continue;
            }

            $value = Console::confirm($var['question'] . ' (default: \'' . $var['default'] . '\')');

            if (!empty($value)) {
                $userInput[$var['name']] = $value;
            }

            if ($var['filter'] === 'domainTarget' && !empty($value) && $value !== 'localhost') {
                Console::warning("\nIf you haven't already done so, set the following record for {$value} on your DNS provider:\n");
                $mask = "%-15.15s %-10.10s %-30.30s\n";
                printf($mask, "Type", "Name", "Value");
                printf($mask, "A or AAAA", "@", "<YOUR PUBLIC IP>");
                Console::warning("\nUse 'AAAA' if you're using an IPv6 address and 'A' if you're using an IPv4 address.\n");
            }
        }
        $userInput['_APP_DB_ADAPTER'] = $userInput['_APP_DB_ADAPTER'] ?? $database;
        $database = $userInput['_APP_DB_ADAPTER'];

        $conflict = $this->findDatabaseVolumeConflict($database);
        if ($conflict !== null) {
            Console::error($conflict);
            Console::exit(1);
        }

        $shouldGenerateSecrets = !$existingInstallation && !$isUpgrade;
        $input = $this->prepareEnvironmentVariables($userInput, $vars, $shouldGenerateSecrets);
        $this->performInstallation($httpPort, $httpsPort, $organization, $image, $input, $noStart, null, null, $isUpgrade, migrate: $this->migrate, source: $source, httpsExplicit: $forceHttps !== null);
    }


    protected function startWebServer(string $defaultHttpPort, string $defaultHttpsPort, string $organization, string $image, bool $noStart, array $vars, bool $isUpgrade = false, ?string $lockedDatabase = null): void
    {
        $port = InstallerServer::INSTALLER_WEB_PORT;

        @unlink(InstallerServer::INSTALLER_COMPLETE_FILE);

        $state = new State();
        $state->clearStaleLock();

        $installerConfig = $this->readInstallerConfig();
        $enabledDatabases = $installerConfig['enabledDatabases'] ?? ['postgresql', 'mariadb', 'mongodb'];
        if ($isUpgrade && $lockedDatabase !== null && !in_array($lockedDatabase, $enabledDatabases, true)) {
            $enabledDatabases[] = $lockedDatabase;
        }

        $config = [
            'defaultHttpPort' => $defaultHttpPort,
            'defaultHttpsPort' => $defaultHttpsPort,
            'organization' => $organization,
            'image' => $image,
            'noStart' => $noStart,
            'vars' => $vars,
            'isUpgrade' => $isUpgrade,
            'lockedDatabase' => $lockedDatabase,
            'topology' => $this->topology,
            'enabledDatabases' => $enabledDatabases,
            'isLocal' => $this->isLocalInstall(),
            'hostPath' => $this->hostPath ?: null,
        ];

        // Restarting the installer rewrites this config, which would drop the version an
        // interrupted upgrade started from -- the one record left once the compose file and
        // .env read as the version being installed.
        if (isset($installerConfig['upgradeFrom'])) {
            $config['upgradeFrom'] = $installerConfig['upgradeFrom'];
        }

        $this->setInstallerConfig($config);

        // Start Swoole-based installer server in background. The script sends its
        // output to a log file, so the shell exits at once instead of waiting on a
        // pipe the server holds open, and prints its PID. The variable name, the
        // log path and the command reach it as positional parameters, never in
        // its text, and the secret arrives on stdin so no process list shows it.
        $secret = Secret::generate()->value;
        $logFile = \sys_get_temp_dir() . '/appwrite-installer-server.log';
        $server = (new Command('sh'))
            ->flag('-c')
            ->argument('IFS= read -r secret; export "$1=$secret"; log=$2; shift 2; "$@" > "$log" 2>&1 & echo $!')
            ->argument('sh')
            ->argument(Secret::ENVIRONMENT)
            ->argument($logFile)
            ->argument('php')
            ->argument(dirname(__DIR__) . '/Installer/Server.php');
        $stdout = '';
        $stderr = '';
        Console::execute($server, $secret . "\n", $stdout, $stderr);
        $pid = (int) \trim($stdout);

        \register_shutdown_function(function () use ($pid) {
            if ($pid > 0 && \function_exists('posix_kill')) {
                @\posix_kill($pid, SIGTERM);
            }
        });
        Console::info('Installer secret: ' . $secret);
        Console::info('Open your browser at: http://localhost:' . $port . '/?secret=' . $secret);

        \sleep(1);

        if (!$this->waitForWebServer($port)) {
            $log = @\file_get_contents($logFile);
            if ($log !== false && $log !== '') {
                Console::error('Installer server log:');
                Console::error($log);
            }
            Console::warning('Web installer did not respond in time. Please refresh the browser.');
            return;
        }

        if ($this->isInstallationComplete($port)) {
            Console::success('Installation completed.');
        }
    }

    public function prepareEnvironmentVariables(array $userInput, array $vars, bool $shouldGenerateSecrets = true): array
    {
        $input = [];
        $defaults = [];
        $password = new Password();

        // Start with all defaults
        foreach ($vars as $var) {
            $filter = $var['filter'] ?? null;
            $default = $var['default'] ?? null;
            $hasDefault = $default !== null && $default !== '';
            $defaults[$var['name']] = $default;

            if ($filter === 'password') {
                $replaceDefault = $shouldGenerateSecrets && \in_array($var['name'], self::DATABASE_PASSWORD_VARS, true);
                if ($hasDefault && !$replaceDefault) {
                    $input[$var['name']] = $default;
                } elseif ($shouldGenerateSecrets) {
                    /*;#+@:/?& broke DSNs locally */
                    $input[$var['name']] = $this->generatePasswordValue($var['name'], $password);
                } else {
                    $input[$var['name']] = '';
                }
            } else {
                $input[$var['name']] = $default;
            }
        }

        // Override with user inputs
        foreach ($userInput as $key => $value) {
            if ($value !== null && $value !== '') {
                $input[$key] = $value;
            }
        }

        if ($shouldGenerateSecrets && ($userInput[Scheme::VARIABLE] ?? '') === '') {
            $input[Scheme::VARIABLE] = Scheme::value(Scheme::defaultFor((string) ($input['_APP_DOMAIN'] ?? '')));
        }

        foreach ($vars as $var) {
            if (($var['filter'] ?? null) !== 'token') {
                continue;
            }
            $name = $var['name'];
            $value = $input[$name] ?? '';
            $value = is_string($value) ? $value : '';
            // Upgrades generate a missing signing key too: tokens signed before it keep verifying with the encryption key
            $input[$name] = match ($name) {
                '_APP_JOBS_SECRET' => JobsSecret::resolve($value),
                '_APP_SIGNING_KEY_V1' => EncryptionKey::resolve($value, generate: true),
                default => EncryptionKey::resolve($value, $shouldGenerateSecrets),
            };
        }

        // The bundled ClickHouse DSNs carry its password, so a fresh install writes the generated or chosen one into them.
        $usagePassword = (string) ($input[self::USAGE_PASSWORD_VAR] ?? '');
        if ($shouldGenerateSecrets && $usagePassword !== '') {
            foreach (self::USAGE_DSN_VARS as $name) {
                $dsn = (string) ($input[$name] ?? '');
                if ($dsn === '' || $dsn === ($defaults[$name] ?? null)) {
                    $input[$name] = 'http://appwrite:' . \rawurlencode($usagePassword) . '@clickhouse:8123/appwrite';
                }
            }
        }

        // Multiline values (e.g. GitHub App PEM private keys) are allowed; env.phtml
        // encodes them as escaped single-line double-quoted assignments.

        // Point at the bundled database container, unless the host is an external database kept from the existing .env
        $database = $input['_APP_DB_ADAPTER'] ?? 'postgresql';
        $host = (string) ($input['_APP_DB_HOST'] ?? '');
        if ($host !== '' && !\in_array($host, ['mongodb', 'mariadb', 'postgresql'], true)) {
            return $input;
        }

        if ($database === 'mongodb') {
            $input['_APP_DB_HOST'] = 'mongodb';
            $input['_APP_DB_PORT'] = 27017;
        } elseif ($database === 'mariadb') {
            $input['_APP_DB_HOST'] = 'mariadb';
            $input['_APP_DB_PORT'] = 3306;
        } elseif ($database === 'postgresql') {
            $input['_APP_DB_HOST'] = 'postgresql';
            $input['_APP_DB_PORT'] = 5432;
        }

        return $input;
    }

    /**
     * Explains why the install cannot go ahead when the chosen database's volume exists but
     * the .env holding its passwords does not: the database only accepts the passwords it
     * was created with, which nothing else records. Null when there is no such conflict.
     */
    public function findDatabaseVolumeConflict(string $database): ?string
    {
        // The local installer shares the development stack's Compose project and volumes.
        if ($this->isLocalInstall() || file_exists($this->path . '/' . $this->getEnvFileName())) {
            return null;
        }

        // Compose prefixes volumes with the project, named after the install directory unless COMPOSE_PROJECT_NAME is set.
        $project = System::getEnv('COMPOSE_PROJECT_NAME', '') ?: \basename($this->path);
        $volume = $project . '_appwrite-' . $database;
        $stdout = '';
        $stderr = '';
        $inspect = (new Command('docker'))
            ->argument('volume')
            ->argument('inspect')
            ->argument($volume);

        if (Console::execute($inspect, '', $stdout, $stderr) !== 0) {
            return null;
        }

        $compose = $this->getComposeFileName();
        $env = $this->getEnvFileName();

        return 'Found the database volume "' . $volume . '" from an earlier install, but not the ' . $env . ' that holds its passwords.'
            . ' Its database only accepts the passwords it was created with.'
            . ' Restore the earlier ' . $compose . ' and ' . $env . ' to keep that data, or remove the volume with "docker volume rm ' . $volume . '" to start fresh.';
    }

    private function updateProgress(?callable $progress, string $step, string $status, array $messages = [], array $details = [], ?string $messageOverride = null): void
    {
        if (!$progress) {
            return;
        }

        if ($messageOverride !== null) {
            $message = $messageOverride;
        } else {
            $key = $status === InstallerServer::STATUS_COMPLETED ? 'done' : 'start';
            $message = $messages[$step][$key] ?? null;
            if ($message === null) {
                return;
            }
        }

        try {
            $progress($step, $status, $message, $details);
        } catch (\Throwable $e) {
        }
        if ($status === InstallerServer::STATUS_IN_PROGRESS) {
            sleep(self::INSTALL_STEP_DELAY_SECONDS);
        }
    }

    private function setInstallerConfig(array $config): void
    {
        $json = json_encode($config, JSON_UNESCAPED_SLASHES);
        if (!is_string($json)) {
            return;
        }

        $this->installerConfig = $config;
        putenv('APPWRITE_INSTALLER_CONFIG=' . $json);
        $path = InstallerServer::INSTALLER_CONFIG_FILE;
        if (@file_put_contents($path, $json) === false) {
            return;
        }
        @chmod($path, 0600);
    }

    public function performInstallation(
        string $httpPort,
        string $httpsPort,
        string $organization,
        string $image,
        array $input,
        bool $noStart,
        ?callable $progress = null,
        ?string $resumeFromStep = null,
        bool $isUpgrade = false,
        array $account = [],
        ?callable $onComplete = null,
        bool $migrate = false,
        string $source = Report::SOURCE_CLI,
        bool $httpsExplicit = false,
    ): void {
        $isLocalInstall = $this->isLocalInstall();
        $this->applyLocalPaths($isLocalInstall, false);

        $isCLI = php_sapi_name() === 'cli';
        $useExistingConfig = $this->reusesExistingConfig($isUpgrade);

        if ($useExistingConfig) {
            $input[Scheme::VARIABLE] = $this->reusedHttps((string) ($input[Scheme::VARIABLE] ?? ''), $httpsExplicit);
        }

        $httpsWarning = $this->nonstandardHttpsWarning((string) ($input[Scheme::VARIABLE] ?? ''));
        if ($httpsWarning !== null && $source !== Report::SOURCE_WEB) {
            Console::warning($httpsWarning);
        }

        if ($isLocalInstall) {
            $image = 'appwrite';
            $organization = 'appwrite';
        }

        $templateForEnv = new View($this->buildFromProjectPath('/app/views/install/env.phtml'));
        $composePath = $this->buildFromProjectPath('/docker-compose.yml');
        $composeYaml = \file_get_contents($composePath);
        if ($composeYaml === false) {
            throw new \RuntimeException('Failed to read docker-compose.yml from ' . $composePath);
        }
        $composeGenerator = new Generator($composeYaml);

        $database = $input['_APP_DB_ADAPTER'] ?? 'postgresql';

        $stableVersion = \defined('APP_VERSION_STABLE') ? APP_VERSION_STABLE : 'latest';
        $version = \getenv('_APP_VERSION') ?: $stableVersion;

        // A nightly image reports the tag it was pulled under -- 2.0-nightly.<date> --
        // which names a channel rather than a release, and so cannot be carried forward:
        // there is no X.Y to re-derive a nightly tag from, and writing it back would keep
        // an install asking for the stable channel on nightly. The release the image was
        // built from is compiled in, and both channels take their tag from it.
        if ($this->isNightlyTag($version)) {
            $version = $stableVersion;
        }

        // The nightly channel tracks the minor line rather than one release, so the
        // tag has to stay rolling -- pinning X.Y.Z would freeze the install on a
        // single build. See the Releases section of AGENTS.md.
        if ($this->channel === self::CHANNEL_NIGHTLY) {
            $version = $this->nightlyTag($version);
        }

        if ($isLocalInstall) {
            $version = 'local';
        }

        // Read before the compose file and .env are rewritten below, which would replace
        // the version being upgraded from with the one being upgraded to. The compose file
        // is authoritative -- it is what the running containers were started from -- and
        // .env covers installations whose compose file is missing or unreadable.
        $installedVersion = '';
        if ($isUpgrade) {
            $existingCompose = $this->readExistingCompose();

            if ($existingCompose !== '') {
                try {
                    $tag = (new Compose($existingCompose))->getService('appwrite')->getImageVersion();

                    // Compose files before 2.0 interpolate the tag, so the service reads
                    // back "${_APP_IMAGE:-appwrite/appwrite}:${_APP_VERSION:-latest}" and
                    // the part after the first colon is an expression, not a version.
                    // Anything that does not start with a digit is left to .env below,
                    // which holds the value that expression resolves to.
                    if (\preg_match('/^\d/', $tag) === 1) {
                        $installedVersion = $tag;
                    }
                } catch (\Throwable) {
                    // No appwrite service to read a tag from; .env below covers it.
                }
            }

            if ($installedVersion === '') {
                $existingEnv = @\file_get_contents($this->path . '/' . $this->getEnvFileName());
                $installedVersion = $existingEnv === false
                    ? ''
                    : (string) ((new Env($existingEnv))->list()['_APP_VERSION'] ?? '');
            }

            // An attempt that was interrupted after rewriting those files leaves both
            // reading as the version being installed, which would look like an upgrade with
            // nothing to cross. Remember the version first, so a resumed attempt still knows
            // where it started; the infrastructure changes below forget it once applied.
            $installerConfig = $this->readInstallerConfig();

            if ($installedVersion === '' || $installedVersion === $version) {
                $installedVersion = (string) ($installerConfig['upgradeFrom'] ?? '');
            } elseif (($installerConfig['upgradeFrom'] ?? null) !== $installedVersion) {
                $this->setInstallerConfig(\array_merge($installerConfig, ['upgradeFrom' => $installedVersion]));
            }
        }

        if (!$isLocalInstall && $this->hostPath === '') {
            $this->hostPath = $this->detectInstallerHostPath($this->path) ?? '';
        }

        $enabledRuntimes = \array_unique(\array_filter(\array_map(
            'trim',
            \explode(',', ($input['_APP_FUNCTIONS_RUNTIMES'] ?? '') . ',' . ($input['_APP_SITES_RUNTIMES'] ?? ''))
        )));
        $runtimes = Config::getParam('runtimes', []);
        $runtimeImages = [];
        foreach ($enabledRuntimes as $runtime) {
            $imageName = $runtimes[$runtime]['image'] ?? '';
            if ($imageName !== '') {
                $runtimeImages[] = $imageName;
            }
        }
        $executorImages = \implode(',', \array_unique($runtimeImages));

        $input['_APP_HTTP_PORT'] = $httpPort;
        $input['_APP_HTTPS_PORT'] = $httpsPort;
        $input['_APP_IMAGE'] = "{$organization}/{$image}";
        $input['_APP_VERSION'] = $version;
        $input['_APP_EXECUTOR_IMAGES'] = $executorImages;

        $composeContent = $composeGenerator->render([
            'version' => $version,
            'database' => $database,
            'hostPath' => $this->hostPath,
            'topology' => $this->topology,
            // Reviews are optional: the review service is added only once its secret is set.
            'reviews' => ($input['_APP_REVIEWS_SECRET'] ?? '') !== '',
            ...$this->httpsParameters($input, $httpsPort, $httpsExplicit),
        ]);

        $templateForEnv->setParam('vars', $input);

        $steps = [
            InstallerServer::STEP_DOCKER_COMPOSE,
            InstallerServer::STEP_ENV_VARS,
            InstallerServer::STEP_DOCKER_CONTAINERS,
            InstallerServer::STEP_ACCOUNT_SETUP,
            InstallerServer::STEP_MIGRATION,
        ];

        $startIndex = 0;
        $resumeFromStep = match ($resumeFromStep) {
            InstallerServer::STEP_CONFIG_FILES => InstallerServer::STEP_DOCKER_COMPOSE,
            default => $resumeFromStep,
        };
        if ($resumeFromStep !== null) {
            $resumeIndex = array_search($resumeFromStep, $steps, true);
            if ($resumeIndex !== false) {
                $startIndex = $resumeIndex;
            }
        }

        $currentStep = null;

        $messages = $this->buildStepMessages($isUpgrade);

        try {
            if ($startIndex <= 1) {
                $this->updateProgress($progress, InstallerServer::STEP_CONFIG_FILES, InstallerServer::STATUS_IN_PROGRESS, $messages);
            }

            if ($startIndex <= 0) {
                $currentStep = InstallerServer::STEP_DOCKER_COMPOSE;
                $this->updateProgress($progress, InstallerServer::STEP_DOCKER_COMPOSE, InstallerServer::STATUS_IN_PROGRESS, $messages);

                if (!$useExistingConfig) {
                    $this->writeComposeFile($composeContent);
                }

                $this->updateProgress($progress, InstallerServer::STEP_DOCKER_COMPOSE, InstallerServer::STATUS_COMPLETED, $messages);
            }

            if ($startIndex <= 1) {
                $currentStep = InstallerServer::STEP_ENV_VARS;
                $this->updateProgress($progress, InstallerServer::STEP_ENV_VARS, InstallerServer::STATUS_IN_PROGRESS, $messages);

                if (!$useExistingConfig) {
                    $this->writeEnvFile($templateForEnv);
                }

                $this->updateProgress($progress, InstallerServer::STEP_ENV_VARS, InstallerServer::STATUS_COMPLETED, $messages);
                $this->updateProgress($progress, InstallerServer::STEP_CONFIG_FILES, InstallerServer::STATUS_COMPLETED, $messages);
            }

            if (!$useExistingConfig && $startIndex <= 1) {
                $this->copyConfigFiles(match ($database) {
                    'mongodb' => ['clickhouse-config.xml', 'clickhouse-init.sh', 'mongo-entrypoint.sh', 'mongo-init.js'],
                    default => ['clickhouse-config.xml', 'clickhouse-init.sh'],
                });
            }

            // Changes to what the containers run on, rather than to what is inside the
            // database. The new compose file and .env are written by now, and a volume or a
            // mount can only be moved while nothing is attached to it -- so this has to
            // happen before anything starts, including a start the operator does by hand
            // after --no-start. Not bounded by the step being resumed from: a version is
            // only still here because the changes for it have not all landed yet, whichever
            // step the attempt that left it got to.
            if ($isUpgrade && $installedVersion !== '') {
                $applied = true;

                foreach (InfrastructureMigration::between($installedVersion, $version) as $migration) {
                    Console::info('Applying infrastructure changes from ' . $migration->getName() . '...');

                    try {
                        $applied = $migration->setContext($input, $this->path)->execute() && $applied;
                    } catch (\Throwable $error) {
                        // The containers still start: what could not be changed is reported
                        // rather than taking the upgrade down with it.
                        $applied = false;
                        Console::warning('Infrastructure changes from ' . $migration->getName() . ' failed: ' . $error->getMessage());
                    }
                }

                // Forgotten only once everything landed, so anything that failed is tried
                // again next time; from here a later upgrade reads its starting version off
                // the compose file rather than replaying this one.
                if ($applied) {
                    $installerConfig = $this->readInstallerConfig();
                    unset($installerConfig['upgradeFrom']);
                    $this->setInstallerConfig($installerConfig);
                }
            }

            if (!$noStart) {
                $shouldStartContainers = $startIndex <= 2;
                if ($shouldStartContainers) {
                    $currentStep = InstallerServer::STEP_DOCKER_CONTAINERS;
                    $this->updateProgress($progress, InstallerServer::STEP_DOCKER_CONTAINERS, InstallerServer::STATUS_IN_PROGRESS, $messages);

                    $this->runDockerCompose($input, $isLocalInstall, $useExistingConfig, $isCLI, $progress, $isUpgrade);

                    if (!$isUpgrade) {
                        $this->updateProgress($progress, InstallerServer::STEP_DOCKER_CONTAINERS, InstallerServer::STATUS_COMPLETED, $messages);
                        $this->updateProgress($progress, InstallerServer::STEP_ACCOUNT_SETUP, InstallerServer::STATUS_IN_PROGRESS, messageOverride: 'Creating Appwrite account...');
                    }
                }

                if (!$isLocalInstall && (file_exists('/.dockerenv') || file_exists('/run/.containerenv'))) {
                    $this->connectInstallerToAppwriteNetwork();
                }

                $domain = $this->domain($input);
                $headers = $this->apiHeaders($input);

                $healthStep = $isUpgrade ? InstallerServer::STEP_DOCKER_CONTAINERS : InstallerServer::STEP_ACCOUNT_SETUP;
                if ($isUpgrade && $startIndex >= 4) {
                    $healthStep = InstallerServer::STEP_MIGRATION;
                }
                if (!$isUpgrade) {
                    $currentStep = InstallerServer::STEP_ACCOUNT_SETUP;
                }
                $apiUrl = $this->waitForApiReady($headers, $httpPort, $isLocalInstall, $progress, $healthStep);

                if ($isUpgrade && $shouldStartContainers) {
                    $this->updateProgress($progress, InstallerServer::STEP_DOCKER_CONTAINERS, InstallerServer::STATUS_COMPLETED, $messages);
                }

                if (!$isUpgrade && $startIndex <= 3) {
                    $this->createInitialAdminAccount($account, $progress, $apiUrl, $headers, $domain);
                }

                if ($isUpgrade && $migrate) {
                    // Allow the containers-completed SSE event to flush
                    // before blocking on migration exec
                    usleep(200_000);
                    $currentStep = InstallerServer::STEP_MIGRATION;
                    $this->runDatabaseMigration($progress, $isLocalInstall);
                } elseif ($isUpgrade) {
                    $this->updateProgress($progress, InstallerServer::STEP_MIGRATION, InstallerServer::STATUS_COMPLETED, messageOverride: 'Migration skipped');
                }

                // Signal completion before tracking so the SSE stream
                // finishes and the frontend can redirect immediately.
                if ($onComplete) {
                    try {
                        $onComplete();
                    } catch (\Throwable) {
                    }
                }

                if ($isCLI) {
                    Console::success('Appwrite installed successfully');
                }
            } else {
                if ($isCLI) {
                    Console::success('Installation files created. Run "docker compose up -d" to start Appwrite');
                }
            }

            $report = $this->report($input, $isUpgrade, $version, $account, $source, !$noStart);

            // Run tracking in a coroutine when inside a Swoole
            // request so it doesn't block the worker.
            if (Coroutine::getCid() !== -1) {
                go(fn () => $this->track($report));
            } else {
                $this->track($report);
            }
        } catch (\Throwable $e) {
            if ($currentStep) {
                $details = [];
                $previous = $e->getPrevious();
                if ($previous instanceof \Throwable && $previous->getMessage() !== '') {
                    $details['output'] = $previous->getMessage();
                }
                $this->updateProgress($progress, $currentStep, InstallerServer::STATUS_ERROR, $messages, $details, $e->getMessage());
            }
            throw $e;
        }
    }

    /**
     * The tags nightly.yml publishes: `nightly`, `X.Y-nightly` and
     * `X.Y-nightly.<date>`. A self-hoster's own tag that happens to mention the
     * word is theirs, not this channel's, and is carried forward untouched.
     */
    private function isNightlyTag(string $version): bool
    {
        return $version === 'nightly'
            || \str_ends_with($version, '-nightly')
            || \str_contains($version, '-nightly.');
    }

    /**
     * The rolling nightly tag for the minor line a stable version belongs to,
     * e.g. 2.0.1 -> 2.0-nightly.
     */
    private function nightlyTag(string $version): string
    {
        [$major, $minor] = \array_pad(\explode('.', $version), 2, '');

        if (!\ctype_digit($major) || !\ctype_digit($minor)) {
            Console::warning("Cannot derive a nightly tag from '{$version}'; using the bare nightly tag.");

            return 'nightly';
        }

        return "{$major}.{$minor}-nightly";
    }

    /**
     * @param array<string, mixed> $input
     */
    private function domain(array $input): string
    {
        return (string) ($input['_APP_DOMAIN'] ?? self::DEFAULT_DOMAIN);
    }

    /**
     * @param array<string, mixed> $input
     * @return array<string, string>
     */
    private function apiHeaders(array $input): array
    {
        return [Header::HOST => $this->domain($input)]
            + Scheme::headers(Scheme::fromExisting($input[Scheme::VARIABLE] ?? null));
    }

    /**
     * @param array<string, string> $headers
     */
    private function createInitialAdminAccount(array $account, ?callable $progress, string $apiUrl, array $headers, string $domain): void
    {
        $name = $account['name'] ?? 'Admin';
        $email = $account['email'] ?? null;
        $password = $account['password'] ?? null;

        if (!$email || !$password) {
            return;
        }

        try {
            $this->updateProgress(
                $progress,
                InstallerServer::STEP_ACCOUNT_SETUP,
                InstallerServer::STATUS_IN_PROGRESS,
                messageOverride: 'Creating Appwrite account'
            );

            // Create the account, tolerating "already exists" and "console
            // is restricted" errors so we can still create a session
            // (common when re-running the installer or upgrading).
            $userId = null;
            try {
                $userId = $this->makeApiCall('/v1/account', [
                    'userId' => 'unique()',
                    'email' => $email,
                    'password' => $password,
                    'name' => $name
                ], false, $apiUrl, $headers);
            } catch (\Throwable $e) {
                $message = $e->getMessage();
                $accountExists = \stripos($message, 'already exists') !== false
                    || \stripos($message, 'console is restricted') !== false;
                if (!$accountExists) {
                    throw $e;
                }
            }

            $session = $this->makeApiCall('/v1/account/sessions/email', [
                'email' => $email,
                'password' => $password
            ], true, $apiUrl, $headers);

            $this->updateProgress(
                $progress,
                InstallerServer::STEP_ACCOUNT_SETUP,
                InstallerServer::STATUS_COMPLETED,
                details: [
                    'userId' => $userId ?? $session['id'],
                    'sessionId' => $session['id'],
                    'sessionSecret' => $session['secret'],
                    'sessionExpire' => $session['expire'] ?? null
                ],
                messageOverride: 'Account created successfully'
            );
        } catch (\Throwable $e) {
            $this->updateProgress(
                $progress,
                InstallerServer::STEP_ACCOUNT_SETUP,
                InstallerServer::STATUS_ERROR,
                details: [
                    'output' => "apiUrl={$apiUrl}, domain={$domain}",
                    'trace' => $e->getTraceAsString(),
                ],
                messageOverride: 'Account creation failed: ' . $e->getMessage()
            );
        }
    }

    private function runDatabaseMigration(?callable $progress, bool $isLocalInstall): void
    {
        $this->updateProgress(
            $progress,
            InstallerServer::STEP_MIGRATION,
            InstallerServer::STATUS_IN_PROGRESS,
            messageOverride: 'Running database migration...'
        );

        // Allow the SSE chunk to flush before the blocking exec
        usleep(100_000);

        if ($isLocalInstall) {
            $composePath = $this->hostPath !== '' ? $this->hostPath : $this->path;
            $command = (new Command('docker'))
                ->argument('compose')
                ->option('--env-file', $composePath . '/' . $this->getEnvFileName())
                ->option('-f', $composePath . '/' . $this->getComposeFileName())
                ->option('--project-name', 'appwrite')
                ->option('--project-directory', $composePath)
                ->argument('exec')
                // migrate needs no terminal, and older Compose v2 refuses one it cannot allocate
                ->flag('-T')
                ->argument('appwrite')
                ->argument('migrate');
        } else {
            $command = (new Command('docker'))->argument('exec')->argument('appwrite')->argument('migrate');
        }

        $stdout = '';
        $stderr = '';
        $exit = Console::execute($command, '', $stdout, $stderr);

        if ($exit !== 0) {
            $message = trim($stdout . "\n" . $stderr);
            $this->updateProgress(
                $progress,
                InstallerServer::STEP_MIGRATION,
                InstallerServer::STATUS_ERROR,
                details: ['output' => $message],
                messageOverride: 'Migration failed: ' . ($message ?: 'exit code ' . $exit)
            );
            throw new \RuntimeException('Database migration failed', 0, $message !== '' ? new \RuntimeException($message) : null);
        }

        $this->updateProgress(
            $progress,
            InstallerServer::STEP_MIGRATION,
            InstallerServer::STATUS_COMPLETED,
            messageOverride: 'Database migration completed'
        );
    }

    private function report(array $input, bool $isUpgrade, string $version, array $account, string $source, bool $started): ?Report
    {
        $environment = $input['_APP_ENV'] ?? 'development';
        if (Report::optedOut((string) System::getEnv('DO_NOT_TRACK', ''), $environment, $this->isLocalInstall())) {
            return null;
        }

        $domain = $input['_APP_DOMAIN'] ?? 'localhost';
        $loopback = Report::isLoopback($domain);
        $hostIp = $loopback ? $domain : @gethostbyname($domain);

        // A loopback host is a local or test instance; count it, but without the account.
        if ($loopback) {
            $account = [];
        }

        // nproc counts the processing units this process may use, which a container can
        // limit. The report is best effort: a host without nproc reports no count.
        $stdout = '';
        $stderr = '';
        $cpus = @Console::execute(new Command('nproc'), '', $stdout, $stderr) === 0 ? ((int) \trim($stdout) ?: null) : null;
        try {
            $ram = System::getMemoryTotal() ?: null;
        } catch (\Throwable) {
            $ram = null;
        }

        return new Report(
            action: $isUpgrade ? Report::ACTION_UPGRADE : Report::ACTION_INSTALL,
            source: $source,
            version: $version,
            channel: $this->channel,
            topology: $this->topology,
            domain: $domain,
            database: $input['_APP_DB_ADAPTER'] ?? 'postgresql',
            started: $started,
            name: $account['name'] ?? null,
            email: $account['email'] ?? null,
            ip: ($hostIp !== $domain) ? $hostIp : null,
            os: php_uname('s') . ' ' . php_uname('r'),
            arch: php_uname('m'),
            cpus: $cpus,
            ram: $ram,
        );
    }

    private function track(?Report $report): void
    {
        if ($report === null || !$report->sendable()) {
            return;
        }

        // https://donottrack.sh
        if (!\in_array(System::getEnv('DO_NOT_TRACK', ''), ['', '0', 'false'], true)) {
            return;
        }

        try {
            (new Client(new CurlAdapter()))
                ->withConnectTimeout(5)
                ->withTimeout(5)
                ->withFollowRedirects(maxHops: 5)
                ->sendRequest((new RequestFactory())->body(
                    Method::POST,
                    self::INSTALLATIONS_URL,
                    \json_encode($report->payload(), JSON_THROW_ON_ERROR),
                    ContentType::JSON,
                    [
                        Header::USER_AGENT => $report->userAgent(),
                        'X-Appwrite-Project' => self::PROJECT,
                    ],
                ));
        } catch (\Throwable) {
            // tracking shouldn't block installation
        }

        try {
            (new Analytics(self::ANALYTICS_PROJECT, self::ANALYTICS_PROPERTY))
                ->setUserAgent($report->userAgent())
                ->createEvent($report->event());
        } catch (\Throwable) {
            // tracking shouldn't block installation
        }
    }

    /**
     * Wait for the Appwrite API to respond. Builds candidate URLs based on
     * the runtime context and returns whichever responds first.
     *
     * Candidates (in order of preference):
     *  - Docker internal DNS (http://appwrite): preferred when on the appwrite network
     *  - localhost:{port}: works when running directly on the host (local dev)
     *  - host.docker.internal:{port}: non-local fallback for host-published ports
     *
     * @param array<string, string> $headers
     */
    private function waitForApiReady(array $headers, string $httpPort, bool $isLocalInstall, ?callable $progress, string $step = InstallerServer::STEP_ACCOUNT_SETUP): string
    {
        $client = (new Client(new CurlAdapter()))
            ->withTimeout(2)
            ->withConnectTimeout(2)
            ->withFollowRedirects(maxHops: 5);
        $requestFactory = new RequestFactory();

        $healthPath = '/v1/health/version';

        // A port bound to one host interface (127.0.0.1:80) is still reached on its port.
        $separator = \strrpos($httpPort, ':');
        if ($separator !== false) {
            $httpPort = \substr($httpPort, $separator + 1);
        }

        if ($isLocalInstall) {
            $candidates = (file_exists('/.dockerenv') || file_exists('/run/.containerenv'))
                ? ['http://host.docker.internal:' . $httpPort . $healthPath]
                : ['http://localhost:' . $httpPort . $healthPath];
        } else {
            $candidates = [
                self::APPWRITE_API_URL . $healthPath,
                'http://host.docker.internal:' . $httpPort . $healthPath,
            ];
        }

        $lastErrors = [];

        for ($i = 0; $i < self::HEALTH_CHECK_ATTEMPTS; $i++) {
            foreach ($candidates as $url) {
                try {
                    $request = $requestFactory->createRequest(Method::GET, $url);
                    foreach ($headers as $name => $value) {
                        $request = $request->withHeader($name, $value);
                    }
                    $response = $client->sendRequest($request);
                    if ($response->getStatusCode() === 200) {
                        return \rtrim(\substr($url, 0, -\strlen($healthPath)), '/');
                    }
                    $lastErrors[$url] = "HTTP {$response->getStatusCode()}";
                } catch (\Throwable $e) {
                    $lastErrors[$url] = $e->getMessage();
                }
            }

            if ($progress) {
                try {
                    $progress(
                        $step,
                        InstallerServer::STATUS_IN_PROGRESS,
                        'Waiting for Appwrite to be ready...',
                        []
                    );
                } catch (\Throwable) {
                }
            }

            if ($i < self::HEALTH_CHECK_ATTEMPTS - 1) {
                sleep(self::HEALTH_CHECK_DELAY_SECONDS);
            }
        }

        $errorDetail = implode('; ', array_map(
            fn ($url, $err) => "{$url} => {$err}",
            array_keys($lastErrors),
            array_values($lastErrors)
        ));

        throw new \Exception("Failed to connect with Appwrite in time. Tried: {$errorDetail}");
    }

    /**
     * Connect the installer container to the appwrite network, retrying
     * until it succeeds or we run out of attempts.
     */
    private function connectInstallerToAppwriteNetwork(): void
    {
        // Resolve our own container ID, which works regardless of how the
        // container was started (--name, random name, etc.).
        $containerId = trim((string) @file_get_contents('/etc/hostname'));
        if ($containerId === '') {
            $containerId = InstallerServer::DEFAULT_CONTAINER;
        }
        $connect = (new Command('docker'))->argument('network')->argument('connect')->argument('appwrite')->argument($containerId);

        $outputStr = '';
        for ($i = 0; $i < 10; $i++) {
            $stdout = '';
            $stderr = '';
            if (Console::execute($connect, '', $stdout, $stderr) === 0) {
                return;
            }

            $outputStr = trim($stdout . ' ' . $stderr);
            if (str_contains($outputStr, 'already exists')) {
                return;
            }

            sleep(1);
        }

        throw new \Exception('Failed to connect installer to appwrite network: ' . $outputStr);
    }

    /**
     * @param array<string, mixed> $body
     * @param array<string, string> $headers
     */
    private function makeApiCall(string $endpoint, array $body, bool $extractSession, string $apiUrl, array $headers): string|array
    {
        $response = (new Client(new CurlAdapter()))
            ->withTimeout(30)
            ->withConnectTimeout(10)
            ->withFollowRedirects(maxHops: 5)
            ->sendRequest((new RequestFactory())->body(
                Method::POST,
                $apiUrl . $endpoint,
                \json_encode($body, JSON_THROW_ON_ERROR),
                ContentType::JSON,
                ['X-Appwrite-Project' => self::PROJECT] + $headers,
            ));

        $body = (string) $response->getBody();

        if ($response->getStatusCode() !== 201) {
            $error = \json_decode($body, true, flags: JSON_THROW_ON_ERROR);
            $message = $error['message'] ?? ('HTTP ' . $response->getStatusCode() . ': ' . $body);
            throw new \Exception("API call failed ({$endpoint}): {$message}");
        }

        $data = \json_decode($body, true, flags: JSON_THROW_ON_ERROR);
        if (!isset($data['$id'])) {
            throw new \Exception('API response missing ID field');
        }

        if ($extractSession) {
            // The last Set-Cookie carrying the session wins, as it would in a browser
            $secret = null;
            foreach ($response->getHeader(Header::SET_COOKIE) as $setCookie) {
                if (preg_match(self::PATTERN_SESSION_COOKIE, $setCookie, $matches)) {
                    $secret = $matches[1];
                }
            }

            if ($secret === null) {
                throw new \Exception('Session created but no cookie found');
            }

            return [
                'id' => $data['$id'],
                'secret' => urldecode($secret),
                'expire' => $data['expire'] ?? null
            ];
        }

        return $data['$id'];
    }

    private function buildStepMessages(bool $isUpgrade): array
    {
        $isUpgradeLabel = $isUpgrade ? 'updated' : 'created';
        $verbs = [
            InstallerServer::STEP_CONFIG_FILES => $isUpgrade ? 'Updating' : 'Creating',
            InstallerServer::STEP_DOCKER_COMPOSE => $isUpgrade ? 'Updating' : 'Generating',
            InstallerServer::STEP_ENV_VARS => $isUpgrade ? 'Updating' : 'Configuring',
            InstallerServer::STEP_DOCKER_CONTAINERS => $isUpgrade ? 'Restarting' : 'Starting',
        ];

        return [
            InstallerServer::STEP_CONFIG_FILES => [
                'start' => $verbs[InstallerServer::STEP_CONFIG_FILES] . ' configuration files...',
                'done' => 'Configuration files ' . $isUpgradeLabel,
            ],
            InstallerServer::STEP_DOCKER_COMPOSE => [
                'start' => $verbs[InstallerServer::STEP_DOCKER_COMPOSE] . ' Docker Compose file...',
                'done' => 'Docker Compose file ' . $isUpgradeLabel,
            ],
            InstallerServer::STEP_ENV_VARS => [
                'start' => $verbs[InstallerServer::STEP_ENV_VARS] . ' environment variables...',
                'done' => 'Environment variables ' . $isUpgradeLabel,
            ],
            InstallerServer::STEP_DOCKER_CONTAINERS => [
                'start' => $verbs[InstallerServer::STEP_DOCKER_CONTAINERS] . ' Docker containers...',
                'done' => $isUpgrade ? 'Docker containers restarted' : 'Docker containers started',
            ],
        ];
    }

    private function writeComposeFile(string $renderedContent): void
    {
        $composeFileName = $this->getComposeFileName();
        $targetPath = $this->path . '/' . $composeFileName;

        $result = @file_put_contents($targetPath, $renderedContent);
        if ($result === false) {
            $lastError = error_get_last();
            $errorMsg = $lastError ? $lastError['message'] : 'Unknown error';
            throw new \Exception('Failed to save Docker Compose file: ' . $errorMsg . ' (path: ' . $targetPath . ')');
        }
    }

    private function writeEnvFile(View $template): void
    {
        $envFileName = $this->getEnvFileName();
        if (!\file_put_contents($this->path . '/' . $envFileName, $template->render(false))) {
            throw new \Exception('Failed to save environment variables file');
        }
    }

    /**
     * Copy the files the compose file bind-mounts next to itself.
     *
     * @param array<string> $files
     */
    private function copyConfigFiles(array $files): void
    {
        foreach ($files as $file) {
            $source = $this->buildFromProjectPath('/' . $file);
            if (file_exists($source)) {
                $target = $this->path . '/' . $file;
                // A local install writes into the project root itself, and copy() fails onto the same file
                if (\realpath($source) === \realpath($target)) {
                    continue;
                }
                if (@copy($source, $target) === false) {
                    $lastError = error_get_last();
                    $errorMsg = $lastError ? $lastError['message'] : 'Unknown error';
                    throw new \RuntimeException('Failed to copy ' . $file . ' to ' . $target . ': ' . $errorMsg);
                }
                // copy() drops the executable bit, which decides how the ClickHouse entrypoint runs its init script.
                @chmod($target, fileperms($source) & 0777);
            }
        }
    }

    protected function runDockerCompose(array $input, bool $isLocalInstall, bool $useExistingConfig, bool $isCLI, ?callable $progress = null, bool $isUpgrade = false): void
    {
        $env = [];
        if (!$useExistingConfig) {
            foreach ($input as $key => $value) {
                if ($value === null || $value === '') {
                    continue;
                }
                if (!preg_match(self::PATTERN_ENV_VAR_NAME, $key)) {
                    throw new \Exception("Invalid environment variable name: $key");
                }
                $env[] = $key . '=' . $value;
            }
        }

        if ($isCLI) {
            Console::log("Running \"docker compose up -d --remove-orphans --renew-anon-volumes\"");
        }

        $composePath = $this->path;
        if ($isLocalInstall && $this->hostPath !== '') {
            $composePath = $this->hostPath;
        }
        $envFile = $composePath . '/' . $this->getEnvFileName();

        $command = [
            'docker',
            'compose',
            '--env-file',
            $envFile,
        ];
        foreach ((new Files($this->path, $this->getComposeFileName()))->names() as $name) {
            $command[] = '-f';
            $command[] = $composePath . '/' . $name;
        }

        if ($isLocalInstall) {
            $command[] = '--project-name';
            $command[] = 'appwrite';
        }

        $command[] = '--project-directory';
        $command[] = $composePath;

        $stdout = '';
        $stderr = '';
        if (Console::execute($this->compose($env, [...$command, 'config', '--quiet']), '', $stdout, $stderr) !== 0) {
            $message = trim($stdout . "\n" . $stderr);
            throw new \RuntimeException('Invalid Docker Compose file', 0, $message !== '' ? new \RuntimeException($message) : null);
        }

        $up = $this->compose($env, [...$command, 'up', '-d', '--remove-orphans', '--renew-anon-volumes']);

        if ($progress) {
            $totalServices = $this->countComposeServices($this->compose($env, [...$command, 'config', '--services']));
            if ($totalServices > 0) {
                $verb = $isUpgrade ? 'Restarting' : 'Starting';
                try {
                    $progress(
                        InstallerServer::STEP_DOCKER_CONTAINERS,
                        InstallerServer::STATUS_IN_PROGRESS,
                        "$verb Docker containers...",
                        ['containerStarted' => 0, 'containerTotal' => $totalServices]
                    );
                } catch (\Throwable) {
                }
            }
            $result = $this->execWithContainerProgress($up, $totalServices, $progress, $isUpgrade);
            $message = trim(implode("\n", $result['output']));
            $exit = $result['exit'];
        } else {
            $exit = Console::execute($up, '', $stdout, $stderr);
            $message = trim($stdout . "\n" . $stderr);
        }

        if ($exit !== 0) {
            $previous = $message !== '' ? new \RuntimeException($message) : null;
            throw new \RuntimeException('Failed to start containers', 0, $previous);
        }
        if ($isLocalInstall && $isCLI && $message !== '') {
            Console::log($message);
        }
    }

    /**
     * docker compose run through env, so its variables reach it as arguments
     * rather than as a shell assignment in front of it.
     *
     * @param list<string> $env KEY=value pairs
     * @param list<string> $argv
     */
    private function compose(array $env, array $argv): Command
    {
        $command = new Command('env');
        foreach ([...$env, ...$argv] as $argument) {
            $command->argument($argument);
        }

        return $command;
    }

    /**
     * Services in the merged compose configuration, overrides included.
     */
    private function countComposeServices(Command $command): int
    {
        $stdout = '';
        $stderr = '';
        if (Console::execute($command, '', $stdout, $stderr) !== 0) {
            return 0;
        }

        return count(array_filter(explode("\n", $stdout), fn (string $service): bool => trim($service) !== ''));
    }

    private function execWithContainerProgress(Command $command, int $totalServices, callable $progress, bool $isUpgrade): array
    {
        $verb = $isUpgrade ? 'Restarting' : 'Starting';
        $message = "$verb Docker containers...";
        $started = 0;
        $output = [];

        // argv, with stderr joining stdout: the progress lines arrive on either
        $process = proc_open(
            $command->toArray(),
            [1 => ['pipe', 'w'], 2 => ['redirect', 1]],
            $pipes
        );

        if (!is_resource($process)) {
            return ['output' => [], 'exit' => 1];
        }

        stream_set_blocking($pipes[1], false);
        $deadline = time() + self::DOCKER_COMPOSE_UP_TIMEOUT_SECONDS;
        $buffer = '';
        $timedOut = false;

        while (true) {
            $status = proc_get_status($process);
            if (time() >= $deadline && $status['running']) {
                $timedOut = true;
                $output[] = 'Docker Compose did not finish starting containers within ' . self::DOCKER_COMPOSE_UP_TIMEOUT_SECONDS . ' seconds.';
                break;
            }

            $read = [$pipes[1]];
            $write = null;
            $except = null;
            $changed = @stream_select($read, $write, $except, 1);

            if ($changed > 0) {
                $chunk = fread($pipes[1], 8192);
                if ($chunk === false || $chunk === '') {
                    if (!$status['running']) {
                        break;
                    }
                    continue;
                }
                $buffer .= $chunk;
                while (($pos = strpos($buffer, "\n")) !== false) {
                    $trimmed = rtrim(substr($buffer, 0, $pos), "\r");
                    $buffer = substr($buffer, $pos + 1);
                    $output[] = $trimmed;

                    if (str_contains($trimmed, 'Container') && (str_contains($trimmed, 'Started') || str_contains($trimmed, 'Running'))) {
                        $started = min($started + 1, $totalServices);
                        if ($totalServices > 0) {
                            try {
                                $progress(
                                    InstallerServer::STEP_DOCKER_CONTAINERS,
                                    InstallerServer::STATUS_IN_PROGRESS,
                                    $message,
                                    ['containerStarted' => $started, 'containerTotal' => $totalServices]
                                );
                            } catch (\Throwable) {
                            }
                        }
                    }
                }
            }

            if (!$status['running'] && ($changed === 0 || feof($pipes[1]))) {
                break;
            }
        }

        if ($buffer !== '') {
            $output[] = rtrim($buffer, "\r\n");
        }

        fclose($pipes[1]);

        if ($timedOut) {
            proc_terminate($process, SIGTERM);
            usleep(500_000);

            if (proc_get_status($process)['running']) {
                proc_terminate($process, SIGKILL);
            }
        }

        $closeExit = $this->procCloseWithTimeout($process, self::PROC_CLOSE_TIMEOUT_SECONDS);
        $exit = $timedOut ? 124 : $closeExit;

        return ['output' => $output, 'exit' => $exit];
    }

    /**
     * Wait up to $timeoutSeconds for a process to exit, then kill it.
     *
     * proc_close() blocks indefinitely which can hang the installer if
     * docker compose refuses to exit after all containers are running.
     *
     * @param resource $process A process resource from proc_open()
     */
    private function procCloseWithTimeout($process, int $timeoutSeconds): int
    {
        $deadline = time() + $timeoutSeconds;

        while (time() < $deadline) {
            $status = proc_get_status($process);
            if (!$status['running']) {
                $exitCode = $status['exitcode'];
                $closeCode = proc_close($process);
                return $exitCode !== -1 ? $exitCode : $closeCode;
            }
            usleep(250_000);
        }

        proc_terminate($process, SIGTERM);
        usleep(500_000);

        if (proc_get_status($process)['running']) {
            proc_terminate($process, SIGKILL);
        }

        proc_close($process);

        return 124;
    }

    protected function isLocalInstall(): bool
    {
        if ($this->isLocalInstall === null) {
            $config = $this->readInstallerConfig();
            $this->isLocalInstall = !empty($config['isLocal']);
        }

        return $this->isLocalInstall;
    }

    protected function readInstallerConfig(): array
    {
        if ($this->installerConfig !== null) {
            return $this->installerConfig;
        }

        $this->installerConfig = [];
        $decodeConfig = static function (string $json): ?array {
            $decoded = json_decode($json, true);
            return is_array($decoded) ? $decoded : null;
        };

        $json = getenv('APPWRITE_INSTALLER_CONFIG');
        $path = InstallerServer::INSTALLER_CONFIG_FILE;
        $fileJson = file_exists($path) ? file_get_contents($path) : null;

        foreach ([$json, $fileJson] as $candidate) {
            if (!is_string($candidate) || $candidate === '') {
                continue;
            }

            $decoded = $decodeConfig($candidate);
            if ($decoded !== null) {
                $this->installerConfig = $decoded;
                return $this->installerConfig;
            }
        }

        return $this->installerConfig;
    }

    protected function getInstallerHostPath(): string
    {
        $config = $this->readInstallerConfig();
        if (!empty($config['hostPath'])) {
            return (string) $config['hostPath'];
        }

        $cwd = getcwd();
        return $cwd !== false ? $cwd : '.';
    }

    protected function detectInstallerHostPath(string $containerPath): ?string
    {
        if (!file_exists('/.dockerenv') && !file_exists('/run/.containerenv')) {
            return null;
        }

        $containerId = trim((string) @file_get_contents('/etc/hostname'));
        if ($containerId === '') {
            return null;
        }

        $inspect = (new Command('docker'))
            ->argument('inspect')
            ->option('--format', '{{ json .Mounts }}')
            ->argument($containerId);
        $stdout = '';
        $stderr = '';
        if (Console::execute($inspect, '', $stdout, $stderr) !== 0 || \trim($stdout) === '') {
            return null;
        }

        $mounts = \json_decode($stdout, true);
        if (!\is_array($mounts)) {
            return null;
        }

        $containerPath = \rtrim($containerPath, '/');
        foreach ($mounts as $mount) {
            if (!\is_array($mount)) {
                continue;
            }
            $source = $mount['Source'] ?? null;
            $destination = $mount['Destination'] ?? null;
            if (!\is_string($source) || !\is_string($destination) || $source === '' || $destination === '') {
                continue;
            }

            $destination = \rtrim($destination, '/');
            $hostPath = match (true) {
                $destination === $containerPath => \rtrim($source, '/'),
                \str_starts_with($containerPath . '/', $destination . '/') => \rtrim($source, '/') . \substr($containerPath, \strlen($destination)),
                default => null,
            };

            if ($hostPath !== null) {
                return $hostPath;
            }
        }

        return null;
    }

    protected function buildFromProjectPath(string $suffix): string
    {
        if ($suffix !== '' && $suffix[0] !== '/') {
            $suffix = '/' . $suffix;
        }

        $roots = [
            dirname(__DIR__, 4),
            '/usr/local/share/appwrite',
        ];

        foreach ($roots as $root) {
            $path = $root . $suffix;
            if (file_exists($path)) {
                return $path;
            }
        }

        return $roots[0] . $suffix;
    }

    protected function applyLocalPaths(bool $isLocalInstall, bool $force = false): void
    {
        if (!$isLocalInstall) {
            return;
        }
        if (!$force && $this->hostPath !== '') {
            return;
        }
        $this->path = '/usr/src/code';
        $this->hostPath = $this->getInstallerHostPath();
    }

    /**
     * Check if any installer-specific CLI params were explicitly passed.
     * When params like --database or --http-port are provided, the user
     * intends to run in CLI mode rather than launching the web installer.
     */
    private function hasExplicitCliParams(): bool
    {
        $argv = $_SERVER['argv'] ?? [];
        foreach ($argv as $arg) {
            if (\str_starts_with($arg, '--')) {
                return true;
            }
        }
        return false;
    }

    /**
     * Detect the database adapter from a pre-1.9.0 compose file by
     * checking which DB service exists or reading _APP_DB_HOST.
     */
    private function detectDatabaseFromCompose(Compose $compose): ?string
    {
        $serviceNames = array_keys($compose->getServices());
        $dbServices = ['mariadb', 'mongodb', 'postgresql'];
        foreach ($dbServices as $db) {
            if (in_array($db, $serviceNames, true)) {
                return $db;
            }
        }

        foreach ($compose->getServices() as $service) {
            $env = $service->getEnvironment()->list();
            $host = $env['_APP_DB_HOST'] ?? null;
            if ($host !== null && in_array($host, $dbServices, true)) {
                return $host;
            }
        }

        return null;
    }

    public function setTopology(string $topology): void
    {
        $this->topology = \in_array($topology, ['combined', 'separate'], true)
            ? $topology
            : 'combined';
    }

    private function hasExplicitTopologyParam(): bool
    {
        foreach ($_SERVER['argv'] ?? [] as $arg) {
            if (\str_starts_with((string) $arg, '--topology')) {
                return true;
            }
        }

        return false;
    }

    private function detectTopologyFromCompose(Compose $compose): ?string
    {
        $names = array_keys($compose->getServices());
        if (\in_array('appwrite-worker', $names, true)) {
            return 'combined';
        }
        if (\in_array('appwrite-worker-functions', $names, true)) {
            return 'separate';
        }

        return null;
    }

    protected function readExistingCompose(): string
    {
        $composeFile = $this->path . '/' . $this->getComposeFileName();
        $data = @file_get_contents($composeFile);
        return !empty($data) ? $data : '';
    }

    /**
     * @param array<string, array<string, mixed>> $vars
     * @return array<string, array<string, mixed>>
     */
    private function existingVariables(array $vars, string $compose, string $env): array
    {
        $vars[Scheme::VARIABLE]['default'] = null;

        $sources = [];

        if ($compose !== '') {
            foreach ((new Compose($compose))->getServices() as $service) {
                $sources[] = $service->getEnvironment()->list();
            }
        }

        if ($env !== '') {
            $sources[] = (new Env($env))->list();
        }

        foreach ($sources as $source) {
            foreach ($source as $key => $value) {
                if ($value === null) {
                    continue;
                }

                $configVar = $vars[$key] ?? [];
                if (!empty($configVar) && !($configVar['overwrite'] ?? false)) {
                    $vars[$key]['default'] = $value;
                }
            }
        }

        $vars[Scheme::VARIABLE]['default'] = Scheme::carried($vars[Scheme::VARIABLE]['default']);

        return $vars;
    }

    /**
     * @param array<string, mixed> $input
     * @return array{httpsRedirect: bool, httpsPort: string}
     */
    private function httpsParameters(array $input, string $httpsPort, bool $explicit): array
    {
        return [
            'httpsRedirect' => $this->httpsRedirect($input, $explicit),
            'httpsPort' => Scheme::port($httpsPort),
        ];
    }

    /**
     * @param array<string, mixed> $input
     */
    private function httpsRedirect(array $input, bool $explicit): bool
    {
        $compose = $this->readExistingCompose();
        $existing = $this->existingHttps($compose);

        return Scheme::redirects(
            enabled: Scheme::fromExisting($input[Scheme::VARIABLE] ?? null),
            previous: $existing === null ? null : Scheme::fromExisting($existing),
            previouslyRedirected: $this->hasHttpsRedirect($compose),
            explicit: $explicit,
        );
    }

    private function hasHttpsRedirect(string $compose): bool
    {
        if ($compose === '') {
            return false;
        }

        try {
            $labels = (new Compose($compose))->getService(Generator::HTTPS_REDIRECT_SERVICE)->getLabels();
        } catch (\Throwable) {
            return false;
        }

        foreach (\array_keys($labels) as $label) {
            if (\str_starts_with($label, Generator::HTTPS_REDIRECT_ROUTER . '.')) {
                return true;
            }
        }

        return false;
    }

    private function requestedHttps(?string $value): ?string
    {
        return $value === '' ? null : $value;
    }

    private function reusesExistingConfig(bool $isUpgrade): bool
    {
        if ($this->isLocalInstall() || $isUpgrade) {
            return false;
        }

        return \file_exists($this->path . '/' . $this->getComposeFileName())
            && \file_exists($this->path . '/' . $this->getEnvFileName());
    }

    private function reusedHttps(string $requested, bool $explicit): string
    {
        $existing = Scheme::carried($this->existingHttps($this->readExistingCompose()));

        if (!$explicit) {
            return $existing;
        }

        $compose = $this->getComposeFileName();
        $env = $this->getEnvFileName();
        $variable = Scheme::VARIABLE;

        Console::warning(
            "Ignoring --force-https={$requested}: this installation reuses its existing {$compose} and {$env}, which keep {$variable}={$existing}."
            . " To change it, run the upgrade command with --force-https={$requested}, which also updates the HTTP to HTTPS redirect,"
            . " or set {$variable}={$requested} in {$env} and run docker compose up -d."
        );

        return $existing;
    }

    private function nonstandardHttpsWarning(string $value): ?string
    {
        if (!Scheme::nonstandard($value)) {
            return null;
        }

        $variable = Scheme::VARIABLE;
        $enabled = Scheme::ENABLED;
        $disabled = Scheme::DISABLED;

        return "Keeping {$variable}={$value}: only '{$enabled}' turns HTTPS on, so this installation serves plain HTTP links."
            . " To switch HTTPS on, run the upgrade command with --force-https={$enabled}."
            . " To keep HTTP and stop this warning, run it with --force-https={$disabled}.";
    }

    private function existingHttps(string $compose): ?string
    {
        $env = @\file_get_contents($this->path . '/' . $this->getEnvFileName());

        if ($compose === '' && $env === false) {
            return null;
        }

        $existing = $this->existingVariables([Scheme::VARIABLE => ['name' => Scheme::VARIABLE, 'default' => null]], $compose, $env === false ? '' : $env);

        return $existing[Scheme::VARIABLE]['default'];
    }

    protected function generatePasswordValue(string $varName, Password $password): string
    {
        $value = $password->generate();
        $urlSafe = \in_array($varName, [self::USAGE_PASSWORD_VAR, ...self::DATABASE_PASSWORD_VARS], true);
        if (!$urlSafe && !\preg_match(self::PATTERN_DB_PASSWORD_VAR, $varName)) {
            return $value;
        }

        // A leading "-" reads as a flag where a healthcheck passes the password as its own argument.
        do {
            $encoded = rtrim(strtr(base64_encode(hash('sha256', $value, true)), '+/', '-_'), '=');
            $value = $password->generate();
        } while (\str_starts_with($encoded, '-'));

        return $encoded;
    }

    protected function getComposeFileName(): string
    {
        return $this->isLocalInstall() ? 'docker-compose.web-installer.yml' : 'docker-compose.yml';
    }

    protected function getEnvFileName(): string
    {
        return $this->isLocalInstall() ? '.env.web-installer' : '.env';
    }

    private function isInstallationComplete(int $port): bool
    {
        $maxAttempts = 7200; // 2 hours maximum
        $attempt = 0;
        while ($attempt < $maxAttempts) {
            if (file_exists(InstallerServer::INSTALLER_COMPLETE_FILE)) {
                return true;
            }
            $handle = @fsockopen('localhost', $port, $errno, $errstr, 1);
            if ($handle === false) {
                return false;
            }
            \fclose($handle);
            \sleep(1);
            $attempt++;
        }
        return false;
    }

    private function waitForWebServer(int $port): bool
    {
        for ($attempt = 0; $attempt < self::WEB_SERVER_CHECK_ATTEMPTS; $attempt++) {
            $handle = @fsockopen('localhost', $port, $errno, $errstr, 1);
            if ($handle !== false) {
                \fclose($handle);
                return true;
            }
            \sleep(self::WEB_SERVER_CHECK_DELAY_SECONDS);
        }
        return false;
    }
}
