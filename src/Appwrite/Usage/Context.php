<?php

namespace Appwrite\Usage;

use Utopia\Database\Document;

class Context
{
    private const int QUERY_NAMES_MAX = 20;
    private const int QUERY_NAME_MAX_BYTES = 64;

    protected array $metrics = [];
    protected array $reduce = [];
    protected string $path = '';
    protected string $method = '';
    protected int $status = 0;
    protected string $service = '';
    protected string $resourceType = '';
    protected string $resourceId = '';
    protected string $resourceInternalId = '';
    protected string $resourcePath = '';
    protected string $teamId = '';
    protected string $teamInternalId = '';
    protected string $country = '';
    protected string $region = '';
    protected string $hostname = '';
    protected string $userAgent = '';
    protected string $ip = '';
    protected string $sdk = '';
    protected string $sdkVersion = '';
    protected string $protocol = '';
    protected string $accept = '';
    protected string $acceptLanguage = '';
    protected string $queryKeys = '';

    public function setPath(string $path): static
    {
        $this->path = $path;
        return $this;
    }

    public function setMethod(string $method): static
    {
        $this->method = $method;
        return $this;
    }

    public function setStatus(int $status): static
    {
        $this->status = $status;
        return $this;
    }

    public function setService(string $service): static
    {
        $this->service = $service;
        return $this;
    }

    public function getService(): string
    {
        return $this->service;
    }

    public function setResource(string $resource): static
    {
        return $this->setResourceType($resource);
    }

    public function setResourceType(string $resourceType): static
    {
        $this->resourceType = $resourceType;
        return $this;
    }

    public function setResourceId(string $resourceId): static
    {
        $this->resourceId = $resourceId;
        return $this;
    }

    public function getResourceId(): string
    {
        return $this->resourceId;
    }

    public function setResourceInternalId(string $resourceInternalId): static
    {
        $this->resourceInternalId = $resourceInternalId;
        return $this;
    }

    public function setResourcePath(string $path): static
    {
        $this->resourcePath = $path;
        return $this;
    }

    public function getResourcePath(): string
    {
        return $this->resourcePath;
    }

    public function setTeamId(string $teamId): static
    {
        $this->teamId = $teamId;
        return $this;
    }

    public function setTeamInternalId(string $teamInternalId): static
    {
        $this->teamInternalId = $teamInternalId;
        return $this;
    }

    /**
     * Canonical form of the `country` column. ClickHouse compares strings
     * case-sensitively, so readers must fold filter values the same way this
     * folds them on the way in or an uppercase filter matches nothing.
     */
    public static function normalizeCountry(string $country): string
    {
        return strtolower($country);
    }

    public function setCountry(string $country): static
    {
        $this->country = self::normalizeCountry($country);
        return $this;
    }

    public function getCountry(): string
    {
        return $this->country;
    }

    public function setRegion(string $region): static
    {
        $this->region = $region;
        return $this;
    }

    public function setHostname(string $origin): static
    {
        if ($origin === '') {
            $this->hostname = '';
            return $this;
        }

        $host = $origin;
        if (str_contains($host, '://')) {
            $parsed = parse_url($host);
            $host = is_array($parsed) && isset($parsed['host']) ? $parsed['host'] : '';
        } else {
            $host = explode('/', $host, 2)[0];
            $host = explode('?', $host, 2)[0];
        }

        if (str_contains($host, ':')) {
            $host = explode(':', $host, 2)[0];
        }

        $this->hostname = strtolower($host);
        return $this;
    }

    public function getHostname(): string
    {
        return $this->hostname;
    }

    public function setUserAgent(string $userAgent): static
    {
        $this->userAgent = $userAgent;
        return $this;
    }

    public function getUserAgent(): string
    {
        return $this->userAgent;
    }

    public function setIp(string $ip): static
    {
        $this->ip = $ip;
        return $this;
    }

    public function getIp(): string
    {
        return $this->ip;
    }

    public function setSdk(string $sdk): static
    {
        $this->sdk = $sdk;
        return $this;
    }

    public function getSdk(): string
    {
        return $this->sdk;
    }

    public function setSdkVersion(string $sdkVersion): static
    {
        $this->sdkVersion = $sdkVersion;
        return $this;
    }

    public function getSdkVersion(): string
    {
        return $this->sdkVersion;
    }

    public function setProtocol(string $protocol): static
    {
        $this->protocol = $protocol;
        return $this;
    }

    public function setAccept(string $accept): static
    {
        $this->accept = $accept;
        return $this;
    }

    public function setAcceptLanguage(string $acceptLanguage): static
    {
        $this->acceptLanguage = $acceptLanguage;
        return $this;
    }

    /**
     * Comma-joined query parameter names (values are intentionally excluded).
     */
    public function setQueryKeys(string $queryKeys): static
    {
        $this->queryKeys = $queryKeys;
        return $this;
    }

    /**
     * Records the parameter names of a raw query string, never their values: in the order they were
     * sent, without repeats, numbered brackets written as empty ones (`queries[0]` as `queries[]`).
     *
     * The list is bounded. A name that is too long, is not valid UTF-8 or contains the separator is
     * left out rather than cut, so no name is recorded that nobody sent.
     */
    public function setQuery(string $query): static
    {
        $names = [];
        foreach (\explode('&', $query) as $pair) {
            $name = $this->mergeNumberedBrackets(\strtolower(\urldecode(\explode('=', $pair, 2)[0])));
            if (
                $name === ''
                || \strlen($name) > self::QUERY_NAME_MAX_BYTES
                || \str_contains($name, ',')
                || !\mb_check_encoding($name, 'UTF-8')
                || \in_array($name, $names, true)
            ) {
                continue;
            }
            $names[] = $name;
            if (\count($names) === self::QUERY_NAMES_MAX) {
                break;
            }
        }

        return $this->setQueryKeys(\implode(',', $names));
    }

    /**
     * Writes each `[<digits>]` as `[]`, so `queries[0]` and `queries[1]` are one name.
     */
    private function mergeNumberedBrackets(string $name): string
    {
        $parts = \explode('[', $name);
        foreach ($parts as $index => $part) {
            $end = \strpos($part, ']');
            if ($index > 0 && $end !== false && \ctype_digit(\substr($part, 0, $end))) {
                $parts[$index] = \substr($part, $end);
            }
        }

        return \implode('[', $parts);
    }

    /**
     * Add a metric with the metadata active at the time it was emitted.
     */
    public function addMetric(string $key, int $value): static
    {
        $this->metrics[] = $this->metric($key, $value);

        return $this;
    }

    public function addResourceMetric(string $key, int $value, string $resourceType, string $resourceInternalId): static
    {
        $this->metrics[] = [
            ...$this->metric($key, $value),
            'resourceType' => $resourceType,
            'resourceInternalId' => $resourceInternalId,
        ];

        return $this;
    }

    /**
     * @return array<string, mixed>
     */
    private function metric(string $key, int $value): array
    {
        return [
            'key' => $key,
            'value' => $value,
            'path' => $this->path,
            'method' => $this->method,
            'status' => $this->status,
            'service' => $this->service,
            'resourceType' => $this->resourceType,
            'resourceId' => $this->resourceId,
            'resourceInternalId' => $this->resourceInternalId,
            'resourcePath' => $this->resourcePath,
            'teamId' => $this->teamId,
            'teamInternalId' => $this->teamInternalId,
            'country' => $this->country,
            'region' => $this->region,
            'hostname' => $this->hostname,
            'userAgent' => $this->userAgent,
            'ip' => $this->ip,
            'sdk' => $this->sdk,
            'sdkVersion' => $this->sdkVersion,
            'protocol' => $this->protocol,
            'accept' => $this->accept,
            'acceptLanguage' => $this->acceptLanguage,
            'queryKeys' => $this->queryKeys,
        ];
    }

    /**
     * @return array<int, array<string, mixed>>
     */
    public function getMetrics(): array
    {
        return array_map(function (array $metric): array {
            if ((int) ($metric['status'] ?? 0) === 0) {
                $metric['status'] = $this->status;
            }
            if (($metric['resourcePath'] ?? '') === '') {
                $metric['resourcePath'] = $this->resourcePath;
            }
            return $metric;
        }, $this->metrics);
    }

    /** @return array<Document> */
    public function getReduce(): array
    {
        return $this->reduce;
    }

    public function isEmpty(): bool
    {
        return empty($this->metrics) && empty($this->reduce);
    }

    public function fillMissingResource(string $resourceType, string $resourceId, string $resourceInternalId): static
    {
        $this->setResourceType($resourceType);
        $this->setResourceId($resourceId);
        $this->setResourceInternalId($resourceInternalId);

        foreach ($this->metrics as $index => $metric) {
            if (($metric['resourceType'] ?? '') === '') {
                $this->metrics[$index]['resourceType'] = $resourceType;
            }
            if (($metric['resourceId'] ?? '') === '') {
                $this->metrics[$index]['resourceId'] = $resourceId;
            }
            if (($metric['resourceInternalId'] ?? '') === '') {
                $this->metrics[$index]['resourceInternalId'] = $resourceInternalId;
            }
        }

        return $this;
    }

    public function reset(): static
    {
        $this->metrics = [];
        $this->reduce = [];
        $this->path = '';
        $this->method = '';
        $this->status = 0;
        $this->service = '';
        $this->resourceType = '';
        $this->resourceId = '';
        $this->resourceInternalId = '';
        $this->resourcePath = '';
        $this->teamId = '';
        $this->teamInternalId = '';
        $this->country = '';
        $this->region = '';
        $this->hostname = '';
        $this->userAgent = '';
        $this->ip = '';
        $this->sdk = '';
        $this->sdkVersion = '';
        $this->protocol = '';
        $this->accept = '';
        $this->acceptLanguage = '';
        $this->queryKeys = '';

        return $this;
    }
}
