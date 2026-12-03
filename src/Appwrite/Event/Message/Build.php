<?php

namespace Appwrite\Event\Message;

use Appwrite\Deployment\Deployments;
use Utopia\Config\Config;
use Utopia\Database\Document;
use Utopia\Database\PermissionType;

final class Build extends Base
{
    public function __construct(
        public readonly Document $project,
        public readonly Document $resource,
        public readonly Document $deployment,
        public readonly string $type,
        public readonly ?Document $template = null,
        public readonly array $platform = [],
        public readonly ?int $timeout = null,
        public readonly ?Document $installation = null,
        public readonly string $previewDomain = '',
    ) {
    }

    #[\Override]
    public function toArray(): array
    {
        $platform = !empty($this->platform) ? $this->platform : Config::getParam('platform', []);

        $project = ProjectContext::fromDocument($this->project)->toArray();
        $name = (string) $this->project->getAttribute('name', '');
        if ($name !== '') {
            $project['name'] = $name;
        }
        $parentId = (string) $this->project->getAttribute('parentId', '');
        if ($parentId !== '') {
            $project['parentId'] = $parentId;
        }
        $environmentId = (string) $this->project->getAttribute('environmentId', '');
        if ($environmentId !== '') {
            $project['environmentId'] = $environmentId;
        }
        $readPermissions = $this->project->getPermissionsByType(PermissionType::Read);
        if ($readPermissions !== []) {
            $project['readPermissions'] = $readPermissions;
        }

        // Keep encrypted environment variables off the queue broker; the worker
        // queries dbForProject.variables directly right before job submission.
        $resource = $this->resource->getArrayCopy();
        unset($resource['vars'], $resource['varsProject']);

        // Never serialize OAuth personalAccessToken / personalRefreshToken onto
        // the queue broker; App-auth providers (GitHub, Origin, Entire) need
        // only these non-secret metadata fields.
        $installation = null;
        if ($this->installation !== null && !$this->installation->isEmpty()) {
            $installation = [
                '$id' => $this->installation->getId(),
                'provider' => (string) $this->installation->getAttribute('provider', ''),
                'providerInstallationId' => (string) $this->installation->getAttribute('providerInstallationId', ''),
                'personal' => (bool) $this->installation->getAttribute('personal', false),
            ];
        }

        // Resolve runtime image, specification, framework-wrapped build command,
        // and granted scopes at enqueue time so the Rust worker never drifts
        // from appwrite/runtimes or app/config/{frameworks,specifications}.php.
        $collection = $this->resource->getCollection();
        $isSite = $collection === 'sites';
        $version = $isSite ? 'v5' : (string) $this->resource->getAttribute('version', 'v2');
        $runtimeKey = (string) $this->resource->getAttribute($isSite ? 'buildRuntime' : 'runtime', '');
        $runtimeConfig = Config::getParam($version === 'v2' ? 'runtimes-v2' : 'runtimes', [])[$runtimeKey] ?? null;
        $runtime = is_array($runtimeConfig) ? [
            'image' => (string) ($runtimeConfig['image'] ?? ''),
            'name' => (string) ($runtimeConfig['name'] ?? ''),
            'version' => (string) ($runtimeConfig['version'] ?? ''),
        ] : null;

        $specKey = (string) $this->resource->getAttribute('buildSpecification', defined('APP_COMPUTE_SPECIFICATION_DEFAULT') ? APP_COMPUTE_SPECIFICATION_DEFAULT : 's-0.5vcpu-512mb');
        $specConfig = Config::getParam('specifications', [])[$specKey] ?? null;
        $spec = is_array($specConfig) ? [
            'cpus' => (float) ($specConfig['cpus'] ?? 1.0),
            'memory' => (int) ($specConfig['memory'] ?? 512),
        ] : null;

        return [
            'project' => $project,
            'resource' => $resource,
            'deployment' => $this->deployment->getArrayCopy(),
            'type' => $this->type,
            'template' => $this->template?->getArrayCopy(),
            'platform' => $platform,
            'timeout' => $this->timeout,
            'installation' => $installation,
            'previewDomain' => $this->previewDomain,
            'runtime' => $runtime,
            'spec' => $spec,
            'buildCommand' => Deployments::command($this->resource, $this->deployment),
            'scopes' => Deployments::scopes($this->resource),
        ];
    }

    #[\Override]
    public static function fromArray(array $data): static
    {
        return new self(
            project: new Document($data['project'] ?? []),
            resource: new Document($data['resource'] ?? []),
            deployment: new Document($data['deployment'] ?? []),
            type: $data['type'] ?? '',
            template: !empty($data['template']) ? new Document($data['template']) : null,
            platform: $data['platform'] ?? [],
            timeout: isset($data['timeout']) ? (int) $data['timeout'] : null,
            installation: !empty($data['installation']) ? new Document($data['installation']) : null,
            previewDomain: (string) ($data['previewDomain'] ?? ''),
        );
    }
}
