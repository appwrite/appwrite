<?php

namespace Appwrite\Docker\Compose;

use Exception;

class Generator
{
    private const array SELECTABLE_SERVICE_GROUPS = [
        'database' => [
            'default' => 'postgresql',
            'services' => [
                'postgresql',
                'mariadb',
                'mongodb',
            ],
        ],
    ];

    private const array SELECTABLE_VOLUME_GROUPS = [
        'database' => [
            'postgresql' => ['appwrite-postgresql'],
            'mariadb' => ['appwrite-mariadb'],
            'mongodb' => ['appwrite-mongodb', 'appwrite-mongodb-keyfile'],
        ],
    ];

    private const array TOPOLOGY_SERVICE_GROUPS = [
        'topology' => [
            'default' => 'combined',
            'modes' => [
                'combined' => [
                    'appwrite-worker',
                    'appwrite-task-scheduler',
                ],
                'separate' => [],
            ],
            'profile' => 'separate',
        ],
    ];

    /**
     * Services behind a profile that are kept, without the profile, only when their param is true.
     */
    private const array OPTIONAL_SERVICE_GROUPS = [
        'reviews' => ['appwrite-reviews'],
    ];

    private const string RUST_SERVICE = 'appwrite-rust';

    /**
     * The Rust modules Traefik sends the API's module prefixes to (`/v1/tablesdb` is Databases').
     */
    private const array RUST_MODULES = ['account', 'users', 'teams', 'databases', 'messaging', 'functions', 'sites'];

    /**
     * The Rust modules each database's E2E lane covers, where it is not every module. Rust
     * declines the others (`_APP_RUST_ROUTES_DISABLED`) and its fallback has PHP serve them.
     * Extend a list when its lane runs that module's suites.
     */
    private const array RUST_TESTED = [
        'mongodb' => ['users'],
    ];

    private const array LOCAL_VOLUME_PREPENDS = [
        'appwrite' => [
            'param' => 'hostPath',
            'volume' => '{hostPath}:/usr/src/code:rw',
        ],
    ];

    private const array HOST_PATH_REWRITABLE_BINDS = [
        './mongo-init.js:/mongo-init.js:ro',
        './mongo-entrypoint.sh:/mongo-entrypoint.sh:ro',
        './clickhouse-config.xml:/etc/clickhouse-server/config.d/appwrite.xml:ro',
        './clickhouse-init.sh:/docker-entrypoint-initdb.d/clickhouse-init.sh:ro',
    ];

    private const array PARAM_DEFAULTS = [
        'version' => 'latest',
        'database' => 'postgresql',
        'hostPath' => '',
        'topology' => 'combined',
        'reviews' => false,
    ];

    private const array DEPENDENCY_SELECTORS = [
        'database' => [
            'param' => 'database',
            'condition' => [
                'condition' => 'service_healthy',
            ],
            'placeholders' => [
                '${_APP_DB_HOST:-postgresql}',
            ],
        ],
    ];

    private const array YAML_DOCUMENT_MARKER_PATTERNS = [
        '/^---\R/',
        '/\R\\.\\.\\.\R?$/',
    ];

    /**
     * @var array<string, mixed>
     */
    private array $compose;

    /**
     * @var array<string, mixed>
     */
    private array $params = [];

    private array $selectableServices = [
        'postgresql',
        'mariadb',
        'mongodb',
    ];

    public function __construct(string $compose)
    {
        $parsed = \yaml_parse($compose);

        if (!\is_array($parsed)) {
            throw new Exception('Failed to parse Docker Compose file');
        }

        $this->compose = $parsed;
    }

    /**
     * @param array<string, mixed> $params
     */
    public function render(array $params): string
    {
        $compose = $this->compose;
        $this->params = $this->normalizeParams($params);
        $this->selectableServices = $this->getSelectableServices();

        $compose['services'] = $this->filterServices($compose['services'] ?? []);
        $compose['volumes'] = $this->filterVolumes($compose['volumes'] ?? []);

        foreach ($compose['services'] as $name => &$service) {
            if (!\is_array($service)) {
                continue;
            }

            $this->rewriteDependencies($service);
            $this->rewriteRelativeBindMounts($service);
            $this->rewriteLocalVolumes($name, $service);
        }
        unset($service);

        return $this->emit($compose);
    }

    /**
     * @param array<string, mixed> $params
     * @return array<string, mixed>
     */
    private function normalizeParams(array $params): array
    {
        $params = \array_merge(self::PARAM_DEFAULTS, $params);

        foreach (self::SELECTABLE_SERVICE_GROUPS as $param => $config) {
            if (!\in_array($params[$param], $config['services'], true)) {
                $params[$param] = $config['default'];
            }
        }

        foreach (self::TOPOLOGY_SERVICE_GROUPS as $param => $config) {
            if (!\array_key_exists($params[$param], $config['modes'])) {
                $params[$param] = $config['default'];
            }
        }

        foreach (\array_keys(self::OPTIONAL_SERVICE_GROUPS) as $param) {
            $params[$param] = $params[$param] === true;
        }

        $params['hostPath'] = \rtrim((string)$params['hostPath'], '/');

        return $params;
    }

    /**
     * @return string[]
     */
    private function getSelectableServices(): array
    {
        $services = [];

        foreach (self::SELECTABLE_SERVICE_GROUPS as $config) {
            $services = \array_merge($services, $config['services']);
        }

        return \array_values(\array_unique($services));
    }

    /**
     * @param array<string, mixed> $services
     * @return array<string, mixed>
     */
    private function filterServices(array $services): array
    {
        foreach (self::OPTIONAL_SERVICE_GROUPS as $param => $names) {
            foreach ($names as $name) {
                if (!isset($services[$name]) || !\is_array($services[$name])) {
                    continue;
                }

                if ($this->params[$param]) {
                    unset($services[$name]['profiles']);
                } else {
                    unset($services[$name]);
                }
            }
        }

        foreach (self::SELECTABLE_SERVICE_GROUPS as $param => $config) {
            foreach ($config['services'] as $service) {
                if ($service !== $this->params[$param]) {
                    unset($services[$service]);
                }
            }
        }

        $tested = self::RUST_TESTED[$this->params['database']] ?? null;
        if ($tested !== null && isset($services[self::RUST_SERVICE]['environment'])) {
            $disabled = \implode(',', \array_values(\array_diff(self::RUST_MODULES, $tested)));
            foreach ($services[self::RUST_SERVICE]['environment'] as &$variable) {
                if ($variable === '_APP_RUST_ROUTES_DISABLED') {
                    $variable = '_APP_RUST_ROUTES_DISABLED=${_APP_RUST_ROUTES_DISABLED:-' . $disabled . '}';
                }
            }
            unset($variable);
        }

        foreach (self::TOPOLOGY_SERVICE_GROUPS as $param => $config) {
            $selected = $this->params[$param];
            $profile = $config['profile'];
            $combined = $config['modes']['combined'];

            if ($selected === 'separate') {
                foreach ($services as &$service) {
                    if (!\is_array($service)) {
                        continue;
                    }

                    $base = $service['extends']['service'] ?? null;
                    if (!\is_string($base) || !\in_array($base, $combined, true) || !isset($services[$base])) {
                        continue;
                    }

                    $environment = $this->mergeEnvironment($services[$base]['environment'] ?? [], $service['environment'] ?? []);
                    $service = \array_replace_recursive($services[$base], $service);
                    if ($environment !== []) {
                        $service['environment'] = $environment;
                    }
                    unset($service['extends'], $service['profiles']);
                }
                unset($service);
            }

            foreach ($services as $name => &$service) {
                if (!\is_array($service)) {
                    continue;
                }

                $profiles = $service['profiles'] ?? [];
                if ($selected === 'combined' && \in_array($profile, $profiles, true)) {
                    unset($services[$name]);
                    continue;
                }

                if ($selected === 'separate') {
                    if (\in_array($name, $combined, true)) {
                        $service['profiles'] = ['combined'];
                    } elseif (\in_array($profile, $profiles, true)) {
                        unset($service['profiles']);
                    }
                }
            }
            unset($service);
        }

        return $services;
    }

    /**
     * Merges an extending service's environment over its base the way Compose does: by variable name,
     * keeping the base order and appending new names. List entries are `NAME` or `NAME=value`.
     *
     * @param array<int|string, mixed> $base
     * @param array<int|string, mixed> $overrides
     * @return array<int|string, mixed>
     */
    private function mergeEnvironment(array $base, array $overrides): array
    {
        if (!\array_is_list($base) || !\array_is_list($overrides)) {
            return \array_replace($base, $overrides);
        }

        $merged = [];
        foreach ([...$base, ...$overrides] as $entry) {
            $merged[\explode('=', (string) $entry, 2)[0]] = $entry;
        }

        return \array_values($merged);
    }

    /**
     * @param array<string, mixed> $volumes
     * @return array<string, mixed>
     */
    private function filterVolumes(array $volumes): array
    {
        foreach (self::SELECTABLE_VOLUME_GROUPS as $param => $groups) {
            foreach ($groups as $service => $names) {
                if ($service === $this->params[$param]) {
                    continue;
                }

                foreach ($names as $name) {
                    unset($volumes[$name]);
                }
            }
        }

        return $volumes;
    }

    /**
     * @param array<string, mixed> $service
     */
    private function rewriteDependencies(array &$service): void
    {
        if (!isset($service['depends_on'])) {
            return;
        }

        foreach (self::DEPENDENCY_SELECTORS as $selector) {
            $selected = $this->params[$selector['param']];
            $removable = [
                ...$this->selectableServices,
                ...$selector['placeholders'],
            ];

            if (\array_is_list($service['depends_on'])) {
                $hasSelectedDependency = false;
                $dependsOn = \array_values(\array_filter(
                    $service['depends_on'],
                    function (mixed $dependency) use ($removable, &$hasSelectedDependency): bool {
                        if (!\in_array($dependency, $removable, true)) {
                            return true;
                        }

                        $hasSelectedDependency = true;

                        return false;
                    }
                ));

                if ($hasSelectedDependency) {
                    $dependsOn = \array_fill_keys($dependsOn, ['condition' => 'service_started']);
                    $dependsOn[$selected] = $selector['condition'];
                }

                $service['depends_on'] = $dependsOn;
                continue;
            }

            $hasSelectedDependency = false;
            foreach ($removable as $dependency) {
                if (\array_key_exists($dependency, $service['depends_on'])) {
                    $hasSelectedDependency = true;
                }

                unset($service['depends_on'][$dependency]);
            }

            if ($hasSelectedDependency) {
                $service['depends_on'][$selected] = $selector['condition'];
            }
        }
    }

    /**
     * @param array<string, mixed> $service
     */
    private function rewriteRelativeBindMounts(array &$service): void
    {
        if (empty($this->params['hostPath']) || empty($service['volumes'])) {
            return;
        }

        foreach ($service['volumes'] as &$volume) {
            if (!\is_string($volume) || !\str_starts_with($volume, './')) {
                continue;
            }

            if ($this->params['version'] !== 'local' && !\in_array($volume, self::HOST_PATH_REWRITABLE_BINDS, true)) {
                continue;
            }

            $volume = $this->params['hostPath'] . '/' . \substr($volume, 2);
        }
        unset($volume);
    }

    /**
     * @param array<string, mixed> $service
     */
    private function rewriteLocalVolumes(string $name, array &$service): void
    {
        if ($this->params['version'] !== 'local' || !isset(self::LOCAL_VOLUME_PREPENDS[$name])) {
            return;
        }

        $config = self::LOCAL_VOLUME_PREPENDS[$name];
        if (empty($this->params[$config['param']])) {
            return;
        }

        $service['volumes'] ??= [];
        \array_unshift($service['volumes'], $this->replacePlaceholders($config['volume']));
    }

    /**
     * @param array<string, mixed> $compose
     */
    private function emit(array $compose): string
    {
        $yaml = \yaml_emit($compose, YAML_UTF8_ENCODING, YAML_LN_BREAK);

        foreach (self::YAML_DOCUMENT_MARKER_PATTERNS as $pattern) {
            $yaml = \preg_replace($pattern, '', $yaml) ?? $yaml;
        }

        return $yaml;
    }

    private function replacePlaceholders(string $value): string
    {
        foreach ($this->params as $param => $replacement) {
            if (\is_scalar($replacement)) {
                $value = \str_replace('{' . $param . '}', (string)$replacement, $value);
            }
        }

        return $value;
    }

}
