<?php

namespace Appwrite\Deployment;

use Ahc\Jwt\JWT;
use Appwrite\Auth\Key;
use Appwrite\Auth\SigningKey;
use Appwrite\Event\Message\Build as BuildMessage;
use Appwrite\Event\Publisher\Build as BuildPublisher;
use Appwrite\Extend\Exception;
use Appwrite\Functions\RuntimeStages;
use Appwrite\Platform\Modules\Compute\Validator\VariableKey;
use Appwrite\Vcs\Validator\Directory;
use Executor\Executor;
use OpenRuntimes\Orchestrator\Enum\ArchiveCompression;
use OpenRuntimes\Orchestrator\Enum\CallbackEvent;
use OpenRuntimes\Orchestrator\Enum\ReadFormat;
use OpenRuntimes\Orchestrator\Exception\ApiException;
use OpenRuntimes\Orchestrator\Jobs;
use OpenRuntimes\Orchestrator\Model\Artifact\ArchiveArtifact;
use OpenRuntimes\Orchestrator\Model\Artifact\CloneArtifact;
use OpenRuntimes\Orchestrator\Model\Artifact\DownloadArtifact;
use OpenRuntimes\Orchestrator\Model\Artifact\ReadArtifact;
use OpenRuntimes\Orchestrator\Model\Artifact\StatArtifact;
use OpenRuntimes\Orchestrator\Model\Artifact\UnarchiveArtifact;
use OpenRuntimes\Orchestrator\Model\Artifact\UploadArtifact;
use OpenRuntimes\Orchestrator\Model\Callback;
use OpenRuntimes\Orchestrator\Model\Volume;
use Psr\Http\Message\StreamInterface;
use Utopia\Config\Config;
use Utopia\Console\Command;
use Utopia\Console\Console;
use Utopia\Database\Database;
use Utopia\Database\DateTime;
use Utopia\Database\Document;
use Utopia\Database\Permission;
use Utopia\Database\Query;
use Utopia\Database\Role;
use Utopia\DSN\DSN;
use Utopia\Psr7\Stream;
use Utopia\Storage\Device;
use Utopia\Storage\Device\Local;
use Utopia\Storage\DeviceType;
use Utopia\System\System;
use Utopia\VCS\Adapter\Git;

/**
 * Owns a deployment's lifecycle: upload bookkeeping, creating it and
 * dispatching the build as an open-runtimes jobs-service job, and canceling one
 * in flight.
 *
 * Source crosses the boundary via the artifacts system (presigned GET download
 * + unarchive, run by the sidecar) — a GET has no request-body cap, so large
 * sources are fine. The build output and package-manager cache go wherever
 * the builds device is (see storage()). On the local device only this
 * deployment's directory and this project's cache directory on the builds
 * volume are attached to the build worker at their Appwrite paths, so build.sh
 * writes its artifact + the cache squashfs straight onto the volume Appwrite
 * already reads, and cannot list or write another deployment's tree. On a remote device (S3 and friends) no volume spans
 * Appwrite and the build workers, so the sidecar moves them over s3://
 * upload/download artifacts instead. The orchestrator supports the generic
 * _APP_STORAGE_S3_* configuration; legacy provider-specific variables and
 * _APP_CONNECTIONS_STORAGE are retained by Appwrite only for backward
 * compatibility. Either way the multi-hundred-MB output stays off the
 * (capped) HTTP upload path and out of the Appwrite process.
 * Deployments that need yet another strategy override storage() — everything
 * else about the payload stays the same.
 *
 * Covers function and site deployments whose source is a tarball: manual
 * upload, duplicate/rebuild, VCS commits, and templates (public GitHub tarball
 * resolved from a git reference). Site builds also emit a JSON build manifest,
 * read back post-job as an artifact callback for adapter detection.
 */
readonly class Deployments
{
    public function __construct(
        private Jobs $jobs,
        protected Database $dbForProject,
        protected Document $project,
        private array $platform,
        private BuildPublisher $publisherForBuilds,
        private bool $worker = false,
    ) {
    }

    /** The worker records failure, duration and usage together. */
    public function forWorker(): static
    {
        return clone($this, ['worker' => true]);
    }

    /** Check the worker's snapshot and advance the same row under its write lock. */
    public static function transitionBuild(Database $database, Document $attempt, Document $changes): ?Document
    {
        return $database->withTransaction(static function () use ($database, $attempt, $changes): ?Document {
            $current = $database->getDocument('deployments', $attempt->getId(), forUpdate: true);
            if ($current->isEmpty()
                || $current->getSequence() !== $attempt->getSequence()
                || $current->getAttribute('status') !== $attempt->getAttribute('status')
                || $current->getAttribute('buildStartedAt') !== $attempt->getAttribute('buildStartedAt')
                || $current->getAttribute('buildPath') !== $attempt->getAttribute('buildPath')
                || $current->getAttribute('buildEndedAt') !== $attempt->getAttribute('buildEndedAt')
                || $current->getAttribute('buildDuration') !== $attempt->getAttribute('buildDuration')) {
                return null;
            }

            return $database->updateDocument('deployments', $current->getId(), $changes);
        });
    }

    /** The same service bound to another project. */
    public function for(Database $dbForProject, Document $project): static
    {
        return clone($this, ['dbForProject' => $dbForProject, 'project' => $project]);
    }

    /**
     * Saves chunked-upload progress onto the deployment — source path/size,
     * chunk counters, metadata. Never triggers a build; call createFromUpload()
     * once the upload is complete. Pass a single `Document` carrying every field
     * the deployment should end up with: either a fresh, not-yet-persisted
     * one (a plain `new Document([...])`), or the existing one fetched from
     * the database with more attributes set via `setAttributes()`. A new
     * document (one with no $sequence, i.e. not yet persisted — a document
     * only gets one from the database, never from `setAttributes()`) gets
     * the standard $permissions and resourceId/resourceInternalId/
     * resourceType merged in automatically.
     */
    public function upload(Document $resource, Document $deployment): Document
    {
        if ($deployment->getSequence() === null) {
            return $this->dbForProject->createDocument('deployments', new Document([
                '$permissions' => self::permissions(),
                ...self::resourceFields($resource),
                ...$deployment->getArrayCopy(),
            ]));
        }

        return $this->dbForProject->updateDocument('deployments', $deployment->getId(), $deployment);
    }

    /**
     * Finalizes the deployment document (see upload() for what `$deployment`
     * should carry) and dispatches it for building from its own uploaded
     * source. Marks it queued, writes its buildPath and deactivates any other
     * active deployment for $resource. A deployment canceled before it is
     * queued is left canceled and never dispatched. Returns the persisted,
     * updated deployment.
     */
    public function createFromUpload(Document $resource, Document $deployment, int $timeout): Document
    {
        return $this->submit($resource, $deployment, $timeout, null);
    }

    /**
     * Same as createFromUpload(), but builds from a public git reference
     * (a template's repository) instead of the deployment's own uploaded
     * source. $reference is already resolved to a concrete commit/branch/tag
     * — resolving a version range (e.g. "0.3.*") is the caller's job, since
     * only it holds the GitHub client that can do so.
     */
    public function createFromRef(
        Document $resource,
        Document $deployment,
        int $timeout,
        string $owner,
        string $repository,
        string $type,
        string $reference,
        string $rootDirectory = '',
    ): Document {
        // The jobs-service has no GitHub client of its own — it only fetches
        // tarballs — so $reference must already be a concrete commit/branch/
        // tag; codeload only understands one ref per tarball, not a range.
        $url = "https://codeload.github.com/{$owner}/{$repository}/tar.gz/{$reference}";

        return $this->submit($resource, $deployment, $timeout, ['url' => $url, 'subdir' => $rootDirectory]);
    }

    /**
     * Same as createFromUpload(), but builds from a remote tarball at $url
     * (a VCS presigned URL) instead of the deployment's own uploaded source.
     */
    /**
     * @param array<string, string> $headers Sent with the source fetch, for a
     *                                       url whose provider authenticates by header
     */
    public function createFromUrl(
        Document $resource,
        Document $deployment,
        int $timeout,
        string $url,
        string $rootDirectory = '',
        array $headers = [],
    ): Document {
        return $this->submit($resource, $deployment, $timeout, ['url' => $url, 'subdir' => $rootDirectory, 'headers' => $headers]);
    }

    /**
     * Same as createFromUpload(), but builds from a tree on this host that a
     * worker checked out itself: packs it flat, like a manual upload's
     * tarball, into the deployment's own source and builds from there.
     */
    public function createFromDirectory(Document $resource, Document $deployment, int $timeout, string $directory): Document
    {
        $projectId = $this->project->getId();
        $deploymentId = $deployment->getId();
        $resourceType = $resource->getCollection();

        $archive = \rtrim(\sys_get_temp_dir(), '/') . "/source-{$deploymentId}.tar.gz";
        $sourcePath = static::sourcePath($projectId, $resourceType, $deploymentId);
        $device = getDevice(($resourceType === 'sites' ? APP_STORAGE_SITES : APP_STORAGE_FUNCTIONS) . "/app-{$projectId}");

        // The archive holds the customer's source on a shared host, so it is
        // removed however packing or storing it ends
        try {
            $stdout = '';
            $stderr = '';
            $exit = Console::execute(
                (new Command('tar'))->flag('-czf')->argument($archive)->option('-C', $directory)->argument('--exclude=.git')->argument('.'),
                '',
                $stdout,
                $stderr,
            );
            if ($exit !== 0) {
                throw new Exception(Exception::GENERAL_SERVER_ERROR, 'Failed to pack the source: ' . $stderr);
            }

            $file = \fopen($archive, 'rb');
            if ($file === false) {
                throw new Exception(Exception::GENERAL_SERVER_ERROR, 'Failed to read the packed source.');
            }

            try {
                if (!$device->write($sourcePath, Stream::fromResource($file), 'application/gzip')) {
                    throw new Exception(Exception::GENERAL_SERVER_ERROR, 'Failed to store the packed source.');
                }
            } finally {
                \fclose($file);
            }
        } finally {
            if (\is_file($archive)) {
                \unlink($archive);
            }
        }

        $size = $device->getFileSize($sourcePath);
        $deployment->setAttributes([
            'sourcePath' => $sourcePath,
            'sourceSize' => $size,
            'totalSize' => $size,
            'sourceChunksTotal' => 1,
            'sourceChunksUploaded' => 1,
        ]);

        return $this->createFromUpload($resource, $deployment, $timeout);
    }

    /**
     * Same as createFromUpload(), but builds from a repository on a VCS
     * provider: a presigned archive URL when the provider hands those out, a
     * git clone through the jobs-service's clone artifact when the provider
     * serves content over the git protocol only (Origin), or a clone by the
     * Builds worker when only the provider's own tooling can fetch it
     * (Entire), which then builds the tree it checked out.
     *
     * @param string $ref Branch, tag, or commit the deployment builds from
     */
    public function createFromVcs(
        Document $resource,
        Document $deployment,
        int $timeout,
        Git $vcs,
        string $owner,
        string $repository,
        string $ref,
        string $rootDirectory = '',
    ): Document {
        // Values stored before root directories were validated may still leave the repository
        if (!(new Directory(\PHP_INT_MAX))->isValid($rootDirectory)) {
            $message = 'Root directory must stay inside the repository.';
            if ($this->worker) {
                throw new Exception(Exception::GENERAL_ARGUMENT_INVALID, $message);
            }
            $this->dbForProject->updateDocuments('deployments', new Document([
                'status' => 'failed',
                'buildLogs' => "\n{$message}\n",
                'buildEndedAt' => DateTime::now(),
            ]), [
                Query::equal('$id', [$deployment->getId()]),
                Query::notEqual('status', 'canceled'),
            ]);

            throw new Exception(Exception::GENERAL_ARGUMENT_INVALID, $message);
        }

        $deployment->setAttribute('providerRootDirectory', $rootDirectory);

        if ($vcs->supportsRepositoryArchives()) {
            return $this->createFromUrl(
                $resource,
                $deployment,
                $timeout,
                $vcs->getRepositoryPresignedUrl($owner, $repository, $ref),
                $rootDirectory,
                $vcs->getRepositoryPresignedUrlHeaders(),
            );
        }

        if (!$vcs->supportsRepositoryCloneUrl()) {
            // The worker reads the ref off the deployment, the way the
            // template push does
            $deployment = $this->upload($resource, $deployment->setAttribute('status', 'waiting'));

            try {
                $queued = $this->publisherForBuilds->enqueue(new BuildMessage(
                    project: $this->project,
                    resource: $resource,
                    deployment: $deployment,
                    type: BUILD_TYPE_DEPLOYMENT,
                    template: new Document(),
                    platform: $this->platform,
                    timeout: $timeout,
                ));
                if ($queued === false) {
                    throw new Exception(Exception::GENERAL_SERVER_ERROR, 'Failed to queue the build.');
                }
            } catch (\Throwable $error) {
                // Failed like a job submit() cannot hand over, rather than left
                // waiting on a build that never starts
                $this->dbForProject->updateDocuments('deployments', new Document([
                    'status' => 'failed',
                    'buildLogs' => "\nAn internal error occurred while building. Please try again, and contact support if the problem persists.\n",
                    'buildEndedAt' => DateTime::now(),
                ]), [
                    Query::equal('$id', [$deployment->getId()]),
                    Query::notEqual('status', 'canceled'),
                ]);

                throw $error;
            }

            return $deployment;
        }

        return $this->submit($resource, $deployment, $timeout, [
            'clone' => $vcs->getRepositoryCloneUrl($owner, $repository),
            'ref' => $ref,
            'subdir' => $rootDirectory,
            'headers' => $vcs->getRepositoryCloneHeaders(),
        ]);
    }

    private function submit(Document $resource, Document $deployment, int $timeout, ?array $source): Document
    {
        $attempt = $deployment;
        if ($this->worker) {
            if ($attempt->getAttribute('status') !== 'processing') {
                throw new \RuntimeException('Deployment claim changed.');
            }
            // Only persist the source fields. A stale copy must not overwrite
            // the status or the start time of another attempt.
            $sourceFields = ['providerRootDirectory', 'sourcePath', 'sourceSize', 'totalSize', 'sourceChunksTotal', 'sourceChunksUploaded'];
            $fields = \array_intersect_key($deployment->getArrayCopy(), \array_flip($sourceFields));
            if (self::transitionBuild($this->dbForProject, $attempt, new Document($fields)) === null) {
                throw new \RuntimeException('Deployment claim changed.');
            }
        } else {
            // The caller's copy may predate a cancellation.
            $deployment->removeAttribute('status');
            $deployment = $this->upload($resource, $deployment);
        }

        // Refused before it is queued: the deployment is left failed with the
        // reason, the active deployment stays live and no job is submitted.
        try {
            static::assertBuildable($resource);
            $this->admit($resource, $deployment);
        } catch (\Throwable $error) {
            if ($this->worker) {
                throw $error;
            }

            $buildLogs = $error instanceof Exception && $error->getCode() < 500
                ? "\n" . $error->getMessage() . "\n"
                : "\nAn internal error occurred while building. Please try again, and contact support if the problem persists.\n";

            $this->dbForProject->updateDocuments('deployments', new Document([
                'status' => 'failed',
                'buildLogs' => $buildLogs,
                'buildEndedAt' => DateTime::now(),
            ]), [
                Query::equal('$id', [$deployment->getId()]),
                Query::notEqual('status', 'canceled'),
            ]);

            throw $error;
        }

        $changes = new Document([
            'status' => 'waiting',
            'buildPath' => static::buildPath($this->project->getId(), $deployment->getId()),
            // Build time is billed from here, so setup and source download count.
            'buildStartedAt' => DateTime::now(),
            // These results belong to this build, including when duplicating a deployment.
            'buildDuration' => null,
            'buildEndedAt' => null,
            'adapter' => '',
        ]);
        if ($this->worker) {
            $deployment = self::transitionBuild($this->dbForProject, $attempt, $changes);
            if ($deployment === null) {
                throw new \RuntimeException('Deployment claim changed.');
            }
            // Keep the failure guard tied to the phase this worker won.
            $attempt->setAttributes($deployment->getArrayCopy());
        } else {
            $queued = $this->dbForProject->updateDocuments('deployments', $changes, [
                Query::equal('$id', [$deployment->getId()]),
                Query::notEqual('status', 'canceled'),
            ]);
            $deployment = $this->dbForProject->getDocument('deployments', $deployment->getId());
            if ($queued === 0) {
                return $deployment;
            }
        }

        // Claiming activation takes it away from the other pending deployments,
        // so a cancel landing while we do it would leave nothing able to go
        // live. Hand the claim back to exactly the deployments it was taken
        // from, and stop before submitting a job for a canceled deployment.
        $deactivated = $this->deactivateOthers($resource, $deployment);
        if (($this->worker || $deactivated !== []) && $this->status($deployment->getId()) === 'canceled') {
            foreach ($deactivated as $other) {
                $this->dbForProject->updateDocument('deployments', $other, new Document([
                    'activate' => true,
                ]));
            }

            if ($this->worker) {
                throw new \RuntimeException('Deployment canceled.');
            }
            return $this->dbForProject->getDocument('deployments', $deployment->getId());
        }

        try {
            $payload = static::payload($this->project, $resource, $deployment, $this->platform, $timeout, $source);
            try {
                $this->jobs->create(...$payload);
            } catch (ApiException $error) {
                if (!$this->worker || $error->statusCode !== 409) {
                    throw $error;
                }

                // Jobs returns the original job ID, including its case.
                $id = static::id($this->project->getId(), $deployment->getId());
                if ($payload['id'] !== $id || $this->jobs->get($id)->id !== $id) {
                    throw $error;
                }
            }
        } catch (\Throwable $error) {
            if ($this->worker) {
                throw $error;
            }

            // A refused variable key is the owner's to fix, so the build log
            // carries the actual reason; anything else stays a generic
            // internal error.
            $buildLogs = $error instanceof Exception && $error->getType() === Exception::VARIABLE_INVALID_KEY
                ? "\n" . $error->getMessage() . "\n"
                : "\nAn internal error occurred while building. Please try again, and contact support if the problem persists.\n";

            // Guarded like the transition above: a cancel that landed while the
            // job was being submitted must not be reported as a failure.
            $this->dbForProject->updateDocuments('deployments', new Document([
                'status' => 'failed',
                'buildLogs' => $buildLogs,
                'buildEndedAt' => DateTime::now(),
            ]), [
                Query::equal('$id', [$deployment->getId()]),
                Query::notEqual('status', 'canceled'),
            ]);

            throw $error;
        }

        return $deployment;
    }

    /**
     * Refuses a build on a frozen runtime version. Every build passes here
     * before admit(), which an edition may override without calling the parent.
     * It reads the runtime from the resource it is given, so a migration can
     * build a frozen resource on its new runtime before saving the switch.
     *
     * @throws Exception
     */
    final protected static function assertBuildable(Document $resource): void
    {
        $sites = $resource->getCollection() === 'sites';

        RuntimeStages::current()->assertBuildable(
            $resource->getAttribute($sites ? 'buildRuntime' : 'runtime', ''),
            new \DateTimeImmutable(),
            $sites ? 'sites' : 'functions',
        );
    }

    /**
     * Decides whether a deployment may be built, called once it is persisted
     * and before it is queued. Throw to refuse it: a refusal with a code under
     * 500 is shown to the owner in the build logs. Every deployment passes
     * here, from the API, VCS webhooks and the builds worker alike.
     */
    protected function admit(Document $resource, Document $deployment): void
    {
    }

    /**
     * Best-effort cancel of an in-flight build. The deployment is already
     * marked canceled by the caller; this only needs to stop the backend from
     * still writing to it.
     */
    public function cancel(string $deploymentId): void
    {
        $this->jobs->delete(static::id($this->project->getId(), $deploymentId));

        // A canceled build never completes, so the Jobs worker never moves or
        // clears its staged source (see payload()). Unlinking follows symlinked
        // parent directories the build could plant, so clean up only inside
        // the builds tree.
        $device = static::device($this->project->getId());
        $staged = static::stagedSourcePath($device, $deploymentId);
        if ($device->getType() === DeviceType::Local && \realpath(\dirname($staged)) === \dirname($staged)) {
            $device->delete($staged);
        }
    }

    /**
     * Deactivates any other active deployment for $resource before this one
     * goes live, called once the deployment is queued for building.
     *
     * @return array<string> The ids it deactivated, so the caller can hand the
     *                       claim back if this deployment never gets to build.
     */
    protected function deactivateOthers(Document $resource, Document $deployment): array
    {
        if (!$deployment->getAttribute('activate', false)) {
            return [];
        }

        $others = $this->dbForProject->find('deployments', [
            Query::equal('activate', [true]),
            Query::equal('resourceId', [$resource->getId()]),
            Query::equal('resourceType', [$resource->getCollection()]),
            Query::notEqual('$id', $deployment->getId()),
        ]);

        $deactivated = [];
        foreach ($others as $other) {
            $this->dbForProject->updateDocument('deployments', $other->getId(), new Document([
                'activate' => false,
            ]));
            $deactivated[] = $other->getId();
        }

        return $deactivated;
    }

    private function status(string $deploymentId): string
    {
        return $this->dbForProject->getDocument('deployments', $deploymentId)->getAttribute('status', '');
    }

    /**
     * The build command for a deployment: its buildCommands, wrapped for
     * sites with the framework's env and bundle commands.
     */
    public static function command(Document $resource, Document $deployment): string
    {
        $command = $deployment->getAttribute('buildCommands', '');
        if ($resource->getCollection() !== 'sites') {
            return $command;
        }

        $framework = Config::getParam('frameworks', [])[$resource->getAttribute('framework', '')] ?? [];

        return \implode(' && ', \array_filter([
            $framework['envCommand'] ?? '',
            $command,
            $framework['bundleCommand'] ?? '',
        ], fn ($command) => !empty($command)));
    }

    /**
     * The start command a deployment of $resource runs by default: its site
     * framework adapter's, its function framework's, or else the runtime's.
     * Deployments::startCommand() then lets a custom deployment command replace it.
     *
     * @param array<string, mixed> $runtime
     */
    public static function defaultStartCommand(Document $resource, Document $deployment, array $runtime): string
    {
        $default = $runtime['startCommand'] ?? '';

        if ($resource->getCollection() === 'sites') {
            $framework = Config::getParam('frameworks', [])[$resource->getAttribute('framework', '')] ?? [];
            $adapter = ($framework['adapters'] ?? [])[$deployment->getAttribute('adapter', '')] ?? [];

            return $adapter['startCommand'] ?? $default;
        }

        $framework = Config::getParam('functionFrameworks', [])[$resource->getAttribute('framework', '')] ?? [];

        return $framework['startCommand'] ?? $default;
    }

    /**
     * Resolve the command passed to helpers/start.sh.
     *
     * Framework and runtime defaults use relative paths such as
     * `bash helpers/server.sh`, which must be resolved from `/usr/local/server`.
     * Console creation flows persist that same default onto the deployment. Always
     * wrapping a non-empty deployment startCommand with `cd .../src/function`
     * breaks those relative helper paths and causes the runtime to crash-loop
     * until the request times out (HTTP 408).
     *
     * Only truly custom deployment start commands are prefixed with a cd into
     * the function source directory.
     */
    public static function startCommand(Document $deployment, string $default): string
    {
        $command = $deployment->getAttribute('startCommand', '');

        if ($command === '' || $command === $default) {
            return $default;
        }

        $escaped = \str_replace(['"', '`', '$'], ['\\"', '\\`', '\\$'], $command);

        return 'cd /usr/local/server/src/function/ && ' . $escaped;
    }

    /**
     * @return array<string, mixed> Named arguments for OpenRuntimes\Orchestrator\Jobs::create().
     */
    protected static function payload(
        Document $project,
        Document $resource,
        Document $deployment,
        array $platform,
        int $timeout,
        ?array $source = null,
    ): array {
        $projectId = $project->getId();
        $deploymentId = $deployment->getId();
        $isSite = $resource->getCollection() === 'sites';

        $runtime = self::runtime($resource, self::version($resource));
        $spec = Config::getParam('specifications')[$resource->getAttribute('buildSpecification', APP_COMPUTE_SPECIFICATION_DEFAULT)];
        $cpus = (float) ($spec['cpus'] ?? APP_COMPUTE_CPUS_DEFAULT);

        // Some runtimes/frameworks can't compile with less memory than this.
        $minMemory = $isSite ? 2048 : 1024;
        if (\in_array($resource->getAttribute('framework', ''), ['analog', 'tanstack-start'], true)) {
            $minMemory = 4096;
        }
        $memory = \max((int) ($spec['memory'] ?? APP_COMPUTE_MEMORY_DEFAULT), $minMemory);

        // The jobs-service (and the containers it spawns) reach Appwrite over
        // the internal Docker network, so the presigned + callback URLs use an
        // internal endpoint, falling back to the platform hostname. That traffic
        // stays on plain HTTP regardless of _APP_OPTIONS_FORCE_HTTPS — TLS
        // terminates at the public proxy, not on the internal network — so the
        // fallback scheme is always http. Deriving it from FORCE_HTTPS produced
        // an https:// URL the sidecar could not reach (port 80 only), leaving the
        // deployment stuck in waiting.
        $endpoint = System::getEnv('_APP_JOBS_ENDPOINT', "http://{$platform['apiHostname']}");

        // Source artifacts, all ending in /mnt/code/source:
        //  - remote tarball ($source with url): templates (public codeload URL)
        //    and VCS (a short-lived presigned URL). Git-forge archives wrap the
        //    tree in a "{repo}-{ref}/" root the caller can't predict, so strip
        //    drops it and subdir then extracts just the rootDirectory from the
        //    unwrapped tree. Uploaded tarballs (the else branch) are flat — no
        //    strip.
        //  - git clone ($source with clone): a provider without archive
        //    downloads; the sidecar clones over Git HTTPS and checks the tree
        //    out directly, so there is no archive to unarchive.
        //  - otherwise: the deployment's uploaded tarball, fetched from Appwrite
        //    over a presigned GET (manual upload / duplicate).
        if (isset($source['clone'])) {
            $subdir = \trim($source['subdir'] ?? '', '/');
            $sourceArtifacts = [
                new CloneArtifact(id: 'source', in: $source['clone'], out: 'source', ref: $source['ref'] ?? '', subdir: $subdir, headers: $source['headers'] ?? []),
            ];
        } elseif ($source !== null) {
            $subdir = \trim($source['subdir'] ?? '', '/');
            $sourceArtifacts = [
                new DownloadArtifact(id: 'source', in: $source['url'], out: 'source.tar.gz', headers: $source['headers'] ?? []),
                new UnarchiveArtifact(id: 'extract', in: 'source.tar.gz', out: 'source', subdir: $subdir !== '' ? $subdir : null, strip: true, depends: 'source'),
            ];
        } else {
            // Presigned source-download URL (GET, no request-body cap), fetched by
            // the sidecar. Bound to this deployment + direction; valid for the whole
            // build window plus transfer slack.
            $ttl = $timeout + 300;
            $base = "{$endpoint}/v1/{$resource->getCollection()}/{$resource->getId()}/deployments/{$deploymentId}";
            $sourceUrl = "{$base}/download?" . \http_build_query([
                'type' => Token::TYPE_SOURCE,
                ...static::query($project),
                'token' => Token::sign($deploymentId, Token::TYPE_SOURCE, $ttl),
            ]);
            $sourceArtifacts = [
                new DownloadArtifact(id: 'source', in: $sourceUrl, out: 'source.tar.gz'),
                new UnarchiveArtifact(id: 'extract', in: 'source.tar.gz', out: 'source', depends: 'source'),
            ];
        }

        // Only the sidecar ever sees a remote source, so pack the root
        // directory it builds, flat like an uploaded tarball, and keep it where
        // manual uploads keep theirs. On S3 the sidecar uploads it before
        // build.sh starts; locally the worker can only stage it on the builds
        // volume, which the build can write too (see the Jobs worker).
        $stage = null;
        if ($source !== null) {
            $sourceArtifacts[] = new ArchiveArtifact(id: 'sourceArchive', in: 'source', out: 'source-root.tar.gz', compression: ArchiveCompression::Gzip, depends: isset($source['clone']) ? 'source' : 'extract');
            $sourceArtifacts[] = new StatArtifact(id: 'sourceSize', in: 'source-root.tar.gz', depends: 'sourceArchive');

            $sourceDevice = getDevice(($isSite ? APP_STORAGE_SITES : APP_STORAGE_FUNCTIONS) . "/app-{$projectId}");
            if ($sourceDevice->getType() === DeviceType::Local) {
                $staged = static::stagedSourcePath(static::device($projectId), $deploymentId);
                // Staging is best effort: the build runs even when it fails
                $stage = Command::group(Command::or(
                    Command::group(Command::and(
                        (new Command('mkdir'))->flag('-p')->argument(\dirname($staged)),
                        (new Command('cp'))->argument('/mnt/code/source-root.tar.gz')->argument($staged),
                    )),
                    new Command('true'),
                ));
            } else {
                $sourceArtifacts[] = new UploadArtifact(id: 'sourceUpload', in: 'source-root.tar.gz', out: static::objectUrl($sourceDevice, static::sourcePath($projectId, $resource->getCollection(), $deploymentId)), depends: 'sourceArchive');
            }
        }

        // Where output + cache land is a swappable strategy (see storage()) —
        // the default mounts this project's directory on the builds volume;
        // nothing else here cares which strategy is active.
        $output = static::storage($project, $resource, $deployment);

        // Site builds write a JSON build manifest into the workspace, read
        // back post-job so the Jobs worker can run adapter detection.
        $manifestArtifacts = $isSite ? [new ReadArtifact(id: 'manifest', in: 'manifest.json', format: ReadFormat::Json, depends: 'job')] : [];

        // build.sh runs its first argument as the build command; an empty one is left out
        $build = new Command('/usr/local/server/helpers/build.sh');
        $command = self::command($resource, $deployment);
        if ($command !== '') {
            $build->argument($command);
        }
        // A deprecated runtime still builds, and its build log says from when it won't.
        $notice = RuntimeStages::current()->buildNotice(
            $resource->getAttribute($isSite ? 'buildRuntime' : 'runtime', ''),
            new \DateTimeImmutable(),
            $isSite ? 'sites' : 'functions',
        );
        $steps = \array_values(\array_filter([
            $stage,
            $notice === null ? null : (new Command('echo'))->argument($notice),
            $build,
        ]));

        $env = self::variables($project, $resource, $deployment, $runtime, $cpus, $memory, $endpoint, $timeout) + [
            'OPEN_RUNTIMES_BUILD_INPUT_DIR' => '/mnt/code/source',
            'OPEN_RUNTIMES_BUILD_COMPRESSION' => static::compression(),
        ] + ($isSite ? ['OPEN_RUNTIMES_BUILD_MANIFEST' => '/mnt/code/manifest.json'] : []) + $output['environment'];

        // Two terminal callbacks: exit carries the code (fires before
        // post-job artifacts), complete confirms artifact delivery — the
        // worker joins them, so readiness holds on any storage strategy.
        // Manual uploads need artifact callbacks too: extraction can fail
        // before the worker starts and produces any build output.
        $events = [CallbackEvent::Log, CallbackEvent::Exit, CallbackEvent::Complete, CallbackEvent::Artifact];

        return [
            'id' => static::id($projectId, $deploymentId),
            'image' => $runtime['image'],
            'command' => (\count($steps) === 1 ? $steps[0] : Command::and(...$steps))->toString(),
            'cpu' => $cpus,
            'memory' => $memory,
            'timeoutSeconds' => $timeout,
            'workspace' => '/mnt/code',
            'meta' => [
                'projectId' => $projectId,
                'deploymentId' => $deploymentId,
                'resourceId' => $resource->getId(),
                'resourceType' => $resource->getCollection(),
                // Lets the log worker notice a secret that changed before it read them
                'secrets' => Redaction::fingerprint($resource),
            ],
            // The orchestrator expects environment as a string->string map.
            'environment' => \array_map('strval', $env),
            'artifacts' => [...$sourceArtifacts, ...$manifestArtifacts, ...$output['artifacts']],
            'volumes' => $output['volumes'],
            'callback' => new Callback(
                // No project in the URL: the route acts on the project named in the signed
                // job meta. A query parameter would name the project the request acts in,
                // and a platform whose projects are not all reached by their own ID refuses
                // some of them.
                url: "{$endpoint}/v1/jobs/event",
                events: $events,
                key: System::getEnv('_APP_JOBS_SECRET', ''),
            ),
        ];
    }

    /**
     * The query parameters that name the project in a link the build requests, such as the
     * one it downloads its uploaded source from. A platform whose projects are not all
     * reached by their own ID overrides this: storage paths and job ids keep the project's
     * own ID, but a link has to name the project the way a request reaches it.
     *
     * @return array<string, string>
     */
    protected static function query(Document $project): array
    {
        return ['project' => $project->getId()];
    }

    /**
     * The jobs-service job id for a deployment build (used to submit and cancel).
     *
     * The Kubernetes backend names the Job "job-<id>", and Kubernetes copies
     * that name into a pod label capped at 63 bytes, so an id over 59 chars
     * is refused and the build never starts. A project id of 33-36 chars (or
     * 30+ when hyphenated, which adds a length suffix) gets there, so those
     * ids are replaced by a hash. It has one hyphen, where a hyphen-free pair
     * has two and a hyphenated one at least four, so it never equals an id
     * that fits. Ids that fit are unchanged, so running builds stay cancellable.
     */
    public static function id(string $projectId, string $deploymentId): string
    {
        $id = Executor::runtimeId($projectId, $deploymentId) . '-build';

        if (\strlen($id) > 59) {
            $id = \substr(\hash('sha256', $id), 0, 32) . '-build';
        }

        return $id;
    }

    /**
     * The lock serializing a deployment's build callbacks and its cancellation.
     */
    public static function lock(string $projectInternalId, string $deploymentId): string
    {
        return "jobs-deployment:{$projectInternalId}:{$deploymentId}";
    }

    /**
     * The build output directory on the builds volume, where build.sh writes
     * under the volume strategy (see storage()).
     */
    public static function outputDirectory(string $projectId, string $deploymentId): string
    {
        return APP_STORAGE_BUILDS . "/app-{$projectId}/{$deploymentId}";
    }

    /**
     * The build artifact's path on the builds device, declared at submission
     * and read back through deviceForBuilds by the jobs worker, executions,
     * downloads and deletes. On the local device it is outputDirectory() +
     * the artifact, i.e. where build.sh writes; a path-style S3 device keys
     * it under its bucket.
     */
    public static function buildPath(string $projectId, string $deploymentId): string
    {
        return static::device($projectId)->getPath("{$deploymentId}/" . static::artifact());
    }

    /**
     * Whether $path holds a deployment file that is safe to read: on the local
     * device a regular file inside the device root, reached without symbolic
     * links, since builds can write the builds volume.
     *
     * @phpstan-impure
     */
    public static function isArtifact(Device $device, string $path): bool
    {
        if ($path === '') {
            return false;
        }

        if ($device->getType() !== DeviceType::Local) {
            return $device->exists($path);
        }

        return \str_starts_with($path, \rtrim($device->getRoot(), '/') . '/')
            && !\is_link($path)
            && \is_file($path)
            && \realpath($path) === $path;
    }

    /**
     * Opens a local deployment file that isArtifact() accepts, or null. The handle is kept only when it is still
     * the file at $path, so a build swapping in a link after the check cannot redirect reads made through it.
     */
    public static function openArtifact(Device $device, string $path): ?StreamInterface
    {
        if ($device->getType() !== DeviceType::Local || !static::isArtifact($device, $path)) {
            return null;
        }

        $handle = \fopen($path, 'rb');
        if ($handle === false) {
            return null;
        }

        $opened = \fstat($handle);
        $current = \lstat($path);

        if (
            $opened === false
            || $current === false
            || $opened['ino'] !== $current['ino']
            || $opened['dev'] !== $current['dev']
            || !static::isArtifact($device, $path)
        ) {
            \fclose($handle);

            return null;
        }

        return Stream::fromResource($handle);
    }

    /**
     * Where a remote-source deployment keeps the source it was built from: on
     * the resource's own device, like a manual upload's tarball. The Jobs
     * worker sets it as sourcePath once the file is there.
     */
    public static function sourcePath(string $projectId, string $resourceType, string $deploymentId): string
    {
        return getDevice(($resourceType === 'sites' ? APP_STORAGE_SITES : APP_STORAGE_FUNCTIONS) . "/app-{$projectId}")->getPath("{$deploymentId}.gz");
    }

    /**
     * Where the build worker leaves that source on the local device: this
     * project's directory on the builds volume, the only path it mounts.
     */
    public static function stagedSourcePath(Device $deviceForBuilds, string $deploymentId): string
    {
        return $deviceForBuilds->getPath("{$deploymentId}/source.tar.gz");
    }

    /**
     * Removes the deployment's directory on the builds device: the artifact,
     * the staged source and anything else the build left there. On the local
     * device the build can write the directory, so it is removed only when it
     * is not reached through a symbolic link. True once nothing is left there.
     */
    public static function deleteBuildDirectory(Device $deviceForBuilds, string $deploymentId): bool
    {
        $directory = $deviceForBuilds->getPath($deploymentId);
        if ($deviceForBuilds->getType() === DeviceType::Local) {
            if (!\file_exists($directory) && !\is_link($directory)) {
                return true;
            }

            if (\realpath($directory) !== $directory) {
                return false;
            }
        }

        return $deviceForBuilds->deletePath($deploymentId);
    }

    /**
     * The artifact filename build.sh produces for the configured compression.
     */
    public static function artifact(): string
    {
        return match (static::compression()) {
            'none' => 'code.tar',
            'squashfs' => 'code.sqfs',
            default => 'code.tar.gz',
        };
    }

    protected static function compression(): string
    {
        return System::getEnv('_APP_COMPUTE_BUILD_COMPRESSION', 'gzip');
    }

    /**
     * Deterministic build-cache key, shared across a resource's deployments so
     * package-manager caches (npm/yarn/pnpm) survive between builds.
     */
    public static function cacheKey(string $projectId, string $resourceId, string $image): string
    {
        return \substr(\hash('sha256', "{$projectId}:{$resourceId}:{$image}"), 0, 48);
    }

    /**
     * The package-manager cache's path on the builds device (see buildPath()).
     */
    public static function cachePath(string $projectId, string $cacheKey): string
    {
        return static::device($projectId)->getPath("cache/{$cacheKey}.sqfs");
    }

    /**
     * The build cache of the image a resource builds with now. The key hashes
     * the image, so a runtime change leaves the previous cache at another key
     * and deleting the resource has to remove this one.
     *
     * @throws Exception when the resource's runtime is not supported
     */
    public static function resourceCachePath(string $projectId, Document $resource): string
    {
        $runtime = self::runtime($resource, self::version($resource));

        return static::cachePath($projectId, static::cacheKey($projectId, $resource->getId(), $runtime['image'] ?? ''));
    }

    /**
     * The builds device for a project, as everything else reads it
     * (deviceForBuilds).
     */
    protected static function device(string $projectId): Device
    {
        return getDevice(APP_STORAGE_BUILDS . "/app-{$projectId}");
    }

    /**
     * Where build.sh's output artifact and package-manager cache land, and
     * what the job needs to get them there. On the local device only this
     * deployment's output directory and this project's cache directory of the
     * builds volume are mounted (Volume.subPath) and build.sh writes straight
     * to buildPath()/cachePath() — sibling deployments and app-{projectId}
     * trees stay off the worker. Both directories are created first because
     * Docker's named-volume Subpath must exist before the container starts. On a remote device (S3 and friends) build.sh
     * writes into the job workspace and the sidecar moves output and cache
     * over s3:// artifacts, keyed as buildPath()/cachePath(), so everything
     * reading through deviceForBuilds works unchanged. Open Runtimes Orchestrator
     * accepts the generic _APP_STORAGE_S3_* configuration, not deprecated
     * provider-specific variables or _APP_CONNECTIONS_STORAGE. 'job' in
     * `depends` is the orchestrator's sentinel for "after the build command
     * finishes".
     *
     * @return array{volumes: array<Volume>, artifacts: array<mixed>, environment: array<string, string>}
     */
    protected static function storage(Document $project, Document $resource, Document $deployment): array
    {
        $projectId = $project->getId();
        $deploymentId = $deployment->getId();
        $runtime = self::runtime($resource, self::version($resource));
        $cacheKey = static::cacheKey($projectId, $resource->getId(), $runtime['image'] ?? '');
        $cachePath = static::cachePath($projectId, $cacheKey);
        $device = static::device($projectId);

        $volume = System::getEnv('_APP_BUILDS_VOLUME', 'appwrite-builds');
        $outputDirectory = static::outputDirectory($projectId, $deploymentId);
        $cacheDirectory = \dirname($cachePath);

        if ($device instanceof Local) {
            $device->createDirectory($outputDirectory);
            $device->createDirectory($cacheDirectory);
        }

        return match ($device->getType()) {
            DeviceType::Local => [
                'volumes' => [
                    new Volume(
                        source: $volume,
                        path: $outputDirectory,
                        subPath: "app-{$projectId}/{$deploymentId}",
                    ),
                    new Volume(
                        source: $volume,
                        path: $cacheDirectory,
                        subPath: "app-{$projectId}/cache",
                    ),
                ],
                'artifacts' => [],
                'environment' => [
                    'OPEN_RUNTIMES_BUILD_OUTPUT_DIR' => $outputDirectory,
                    'OPEN_RUNTIMES_BUILD_CACHE_ARTIFACT' => $cachePath,
                ],
            ],
            default => [
                'volumes' => [],
                'artifacts' => [
                    ...($device->exists($cachePath) ? [new DownloadArtifact(id: 'cachePull', in: static::objectUrl($device, $cachePath), out: "cache/{$cacheKey}.sqfs")] : []),
                    new UploadArtifact(id: 'output', in: 'output/' . static::artifact(), out: static::objectUrl($device, static::buildPath($projectId, $deploymentId)), depends: 'job'),
                    new UploadArtifact(id: 'cache', in: "cache/{$cacheKey}.sqfs", out: static::objectUrl($device, $cachePath), depends: 'job'),
                ],
                'environment' => [
                    'OPEN_RUNTIMES_BUILD_OUTPUT_DIR' => '/mnt/code/output',
                    'OPEN_RUNTIMES_BUILD_CACHE_ARTIFACT' => "/mnt/code/cache/{$cacheKey}.sqfs",
                ],
            ],
        };
    }

    /**
     * Map a code device path (a build, its cache or a source) to the
     * s3://bucket/key artifact URL the sidecar uploads to, resolving the
     * bucket from the same configuration getDevice() reads so artifact
     * writes and device reads land on the same object. An
     * S3 device with an explicit endpoint (S3-compatible stores such as MinIO)
     * is path-style and already keys objects under its bucket, so the path is
     * the URL as is; a virtual-host device passes paths verbatim, so the
     * bucket is prepended.
     */
    protected static function objectUrl(Device $device, string $path): string
    {
        $type = $device->getType();
        $configuredDevice = DeviceType::tryFrom(\strtolower(System::getEnv('_APP_STORAGE_DEVICE', DeviceType::Local->value))) ?? DeviceType::Local;
        $s3AccessKey = System::getEnv('_APP_STORAGE_S3_ACCESS_KEY', '');
        $s3AccessSecret = System::getEnv('_APP_STORAGE_S3_SECRET', '');
        $s3Bucket = System::getEnv('_APP_STORAGE_S3_BUCKET', '');
        $hasS3Configuration = $s3AccessKey !== '' && $s3AccessSecret !== '' && $s3Bucket !== '';
        $codeConnection = System::getEnv('_APP_CONNECTIONS_STORAGE_CODE', '');
        $connection = $codeConnection !== '' ? $codeConnection : System::getEnv('_APP_CONNECTIONS_STORAGE', '');
        $usesS3Configuration = $codeConnection === '' && $hasS3Configuration && ($connection === '' || \in_array($configuredDevice, [DeviceType::S3, DeviceType::AwsS3], true));

        if (\in_array($type, [DeviceType::S3, DeviceType::AwsS3], true) && System::getEnv('_APP_STORAGE_S3_ENDPOINT', '') !== '') {
            $bucket = '';
        } elseif (! $usesS3Configuration && $connection !== '') {
            $bucket = \trim((new DSN($connection))->getPath() ?? '', '/');
        } elseif ($usesS3Configuration) {
            $bucket = $s3Bucket;
        } else {
            $prefix = match ($type) {
                DeviceType::DoSpaces => 'DO_SPACES',
                DeviceType::Backblaze => 'BACKBLAZE',
                DeviceType::Linode => 'LINODE',
                DeviceType::Wasabi => 'WASABI',
                DeviceType::S3, DeviceType::AwsS3, DeviceType::Local => null,
            };
            $bucket = $prefix === null ? '' : System::getEnv("_APP_STORAGE_{$prefix}_BUCKET", '');
        }

        return 's3://' . \ltrim(($bucket !== '' ? "/{$bucket}" : '') . $path, '/');
    }

    protected static function version(Document $resource): string
    {
        return $resource->getCollection() === 'sites' ? 'v5' : $resource->getAttribute('version', 'v2');
    }

    /**
     * Scopes encoded into the resource's auto-generated ephemeral API keys
     *
     * @return array<string>
     */
    public static function scopes(Document $resource): array
    {
        $granted = Config::getParam('computeScopes', [])[$resource->getCollection()] ?? [];

        return \array_values(\array_unique(\array_merge($resource->getAttribute('scopes', []), $granted)));
    }

    /**
     * The claim that names the function or site an ephemeral key is minted for.
     *
     * @return array<string, string>
     */
    public static function claims(Document $resource): array
    {
        return [$resource->getCollection() === 'sites' ? 'siteId' : 'functionId' => $resource->getId()];
    }

    protected static function runtime(Document $resource, string $version): array
    {
        $key = $resource->getAttribute($resource->getCollection() === 'sites' ? 'buildRuntime' : 'runtime');
        $runtime = Config::getParam($version === 'v2' ? 'runtimes-v2' : 'runtimes', [])[$key] ?? null;
        if ($runtime === null) {
            throw new Exception(Exception::FUNCTION_RUNTIME_UNSUPPORTED, 'Runtime "' . $key . '" is not supported');
        }

        return $runtime;
    }

    private static function variables(
        Document $project,
        Document $resource,
        Document $deployment,
        array $runtime,
        float $cpus,
        int $memory,
        string $endpoint,
        int $timeout,
    ): array {
        $vars = [];

        foreach ($resource->getAttribute('varsProject', []) as $var) {
            $vars[$var->getAttribute('key')] = $var->getAttribute('value', '');
        }
        foreach ($resource->getAttribute('vars', []) as $var) {
            $vars[$var->getAttribute('key')] = $var->getAttribute('value', '');
        }

        // Keys that predate the VariableKey endpoint guard can hold bytes the
        // orchestrator refuses in an env var name (a stray tab, UTF-16 text),
        // which would reject the whole build job after submission. Refuse only
        // what the cluster would refuse, before the job leaves this process.
        foreach (\array_keys($vars) as $key) {
            if (!VariableKey::isEnvVarName((string) $key)) {
                throw new Exception(
                    Exception::VARIABLE_INVALID_KEY,
                    'Variable key ' . \json_encode((string) $key) . ' is not a valid environment variable name. Update or delete this variable, then retry the deployment.'
                );
            }
        }

        $apiKey = (new JWT(SigningKey::current(), 'HS256', $timeout, 0))->encode([
            Key::PURPOSE_CLAIM => Key::PURPOSE,
            'projectId' => $project->getId(),
            'projectSequence' => $project->getSequence(),
            'scopes' => static::scopes($resource),
            ...static::claims($resource),
        ]);

        $prefix = $resource->getCollection() === 'sites' ? 'SITE' : 'FUNCTION';

        return \array_merge($vars, [
            // Consumed by the open-runtimes build helper (build.sh).
            'OPEN_RUNTIMES_ENTRYPOINT' => $deployment->getAttribute('entrypoint', ''),
            'OPEN_RUNTIMES_OUTPUT_DIRECTORY' => $deployment->getAttribute('buildOutput', '') ?: $resource->getAttribute('outputDirectory', ''),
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
            "APPWRITE_{$prefix}_API_ENDPOINT" => "{$endpoint}/v1",
            "APPWRITE_{$prefix}_API_KEY" => API_KEY_EPHEMERAL . '_' . $apiKey,
            "APPWRITE_{$prefix}_ID" => $resource->getId(),
            "APPWRITE_{$prefix}_NAME" => $resource->getAttribute('name'),
            "APPWRITE_{$prefix}_DEPLOYMENT" => $deployment->getId(),
            "APPWRITE_{$prefix}_PROJECT_ID" => $project->getId(),
            "APPWRITE_{$prefix}_RUNTIME_NAME" => $runtime['name'] ?? '',
            "APPWRITE_{$prefix}_RUNTIME_VERSION" => $runtime['version'] ?? '',
            "APPWRITE_{$prefix}_CPUS" => $cpus,
            "APPWRITE_{$prefix}_MEMORY" => $memory,
            'OPEN_RUNTIMES_NFT' => System::getEnv('_APP_OPEN_RUNTIMES_NFT', 'enabled'),
        ]);
    }

    /**
     * Deployments are written only by the console, project keys and workers, which all run with authorization
     * disabled, so no role is granted write access.
     *
     * @return array<string>
     */
    public static function permissions(): array
    {
        return [
            Permission::read(Role::any()),
        ];
    }

    /**
     * @return array<string, mixed>
     */
    private static function resourceFields(Document $resource): array
    {
        return [
            'resourceInternalId' => $resource->getSequence(),
            'resourceId' => $resource->getId(),
            'resourceType' => $resource->getCollection(),
        ];
    }
}
