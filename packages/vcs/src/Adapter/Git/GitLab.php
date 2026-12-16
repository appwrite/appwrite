<?php

namespace Utopia\VCS\Adapter\Git;

use Exception;
use Utopia\Cache\Cache;
use Utopia\Console\Command;
use Utopia\VCS\Adapter\Git;
use Utopia\VCS\Exception\RepositoryNotFound;

class GitLab extends Git
{
    public const CONTENTS_FILE = 'file';
    public const CONTENTS_DIRECTORY = 'dir';

    #[\Override]
    protected string $endpoint = 'http://gitlab:80/api/v4';
    protected string $gitlabUrl = 'http://gitlab:80';
    #[\Override]
    protected string $accessToken;

    /**
     * @var array<string, string>
     */
    #[\Override]
    protected $headers = ['content-type' => 'application/json'];

    public function __construct(protected Cache $cache)
    {
    }

    public function setEndpoint(string $endpoint): void
    {
        $this->gitlabUrl = rtrim($endpoint, '/');
        $this->endpoint = $this->gitlabUrl . '/api/v4';
    }

    public function getName(): string
    {
        return 'gitlab';
    }

    public function getEventHeaderName(): string
    {
        return 'x-gitlab-event';
    }

    public function getSignatureHeaderName(): string
    {
        return 'x-gitlab-token';
    }

    public function getSupportedWebhookScopes(): array
    {
        return [self::WEBHOOK_SCOPE_REPOSITORY];
    }

    public function getRepositoryUrl(string $owner, string $repositoryName): string
    {
        return "{$this->gitlabUrl}/{$owner}/{$repositoryName}";
    }

    public function getOrganizationUrl(string $owner): string
    {
        return "{$this->gitlabUrl}/{$owner}";
    }

    public function getBranchUrl(string $owner, string $repositoryName, string $branch): string
    {
        return $this->getRepositoryUrl($owner, $repositoryName) . "/-/tree/{$branch}";
    }

    public function getCommitUrl(string $owner, string $repositoryName, string $commitHash): string
    {
        return $this->getRepositoryUrl($owner, $repositoryName) . "/-/commit/{$commitHash}";
    }

    public function getFileUrl(string $owner, string $repositoryName, string $reference): string
    {
        return $this->getRepositoryUrl($owner, $repositoryName) . "/-/blob/{$reference}";
    }

    public function initializeVariables(string $installationId, string $privateKey, ?string $appId = null, ?string $accessToken = null, ?string $refreshToken = null): void
    {
        if (!\in_array($accessToken, [null, '', '0'], true)) {
            $this->accessToken = $accessToken;
            return;
        }
        throw new Exception('accessToken is required for this adapter.');
    }

    protected function generateAccessToken(string $privateKey, string $appId): void
    {
    }

    /**
     * Create a new group/organization
     * Returns "id:path" format so both numeric ID and path are available
     */
    public function createOrganization(string $orgName): string
    {
        $url = '/groups';

        $response = $this->call(self::METHOD_POST, $url, ['Authorization' => 'Bearer ' . $this->accessToken], [
            'name' => $orgName,
            'path' => $orgName,
            'visibility' => 'public',
        ]);

        $responseBody = $response['body'] ?? [];
        $responseHeaders = $response['headers'] ?? [];
        $statusCode = $responseHeaders['status-code'] ?? 0;
        if ($statusCode >= 400) {
            throw new Exception("Creating organization {$orgName} failed with status code {$statusCode}", $statusCode);
        }

        return ($responseBody['id'] ?? '') . ':' . ($responseBody['path'] ?? '');
    }

    /**
     * Extract owner path from "id:path" format
     */
    private function getOwnerPath(string $owner): string
    {
        if (str_contains($owner, ':')) {
            return substr($owner, strpos($owner, ':') + 1);
        }
        return $owner;
    }

    /**
     * Extract namespace ID from "id:path" format
     */
    private function getNamespaceId(string $owner): string
    {
        $pos = strpos($owner, ':');
        if ($pos !== false) {
            return substr($owner, 0, $pos);
        }
        return $owner;
    }

    public function createRepository(string $owner, string $repositoryName, bool $private): array
    {
        $namespaceId = (int) $this->getNamespaceId($owner);

        $url = '/projects';

        $response = $this->call(self::METHOD_POST, $url, ['Authorization' => 'Bearer ' . $this->accessToken], [
            'name' => $repositoryName,
            'path' => $repositoryName,
            'namespace_id' => $namespaceId,
            'visibility' => $private ? 'private' : 'public',
        ]);

        $body = $response['body'] ?? [];
        $responseHeaders = $response['headers'] ?? [];
        $statusCode = $responseHeaders['status-code'] ?? 0;
        if ($statusCode >= 400) {
            throw new Exception("Creating repository {$repositoryName} failed with status code {$statusCode}", $statusCode);
        }
        $result = \is_array($body) ? $body : [];
        $result['pushed_at'] = $result['last_activity_at'] ?? '';
        return $result;
    }

    public function deleteRepository(string $owner, string $repositoryName): bool
    {
        $ownerPath = $this->getOwnerPath($owner);
        $projectPath = urlencode("{$ownerPath}/{$repositoryName}");
        $url = "/projects/{$projectPath}";

        $response = $this->call(self::METHOD_DELETE, $url, ['Authorization' => 'Bearer ' . $this->accessToken]);

        $responseHeaders = $response['headers'] ?? [];
        $responseHeadersStatusCode = $responseHeaders['status-code'] ?? 0;
        if ($responseHeadersStatusCode >= 400) {
            throw new Exception("Deleting repository {$repositoryName} failed with status code {$responseHeadersStatusCode}", $responseHeadersStatusCode);
        }

        return true;
    }

    public function getRepository(string $owner, string $repositoryName): array
    {
        $ownerPath = $this->getOwnerPath($owner);
        $projectPath = urlencode("{$ownerPath}/{$repositoryName}");
        $url = "/projects/{$projectPath}";

        $response = $this->call(self::METHOD_GET, $url, ['Authorization' => 'Bearer ' . $this->accessToken]);

        $responseHeaders = $response['headers'] ?? [];
        $responseHeadersStatusCode = $responseHeaders['status-code'] ?? 0;
        if ($responseHeadersStatusCode >= 400) {
            throw new RepositoryNotFound('Repository not found');
        }

        $result = $response['body'] ?? [];
        if (\is_array($result)) {
            $result['pushed_at'] = $result['last_activity_at'] ?? '';
        }
        return \is_array($result) ? $result : [];
    }


    /**
     * @return array<string, string>
     */
    #[\Override]
    public function getRepositoryPresignedUrlHeaders(): array
    {
        return ['Authorization' => 'Bearer ' . $this->accessToken];
    }

    /**
     * Get a URL to download the repository archive.
     *
     * GitLab only signs archive URLs when backed by object storage, so this is
     * the plain archive endpoint; the access token travels in the headers from
     * getRepositoryPresignedUrlHeaders(), never in the URL.
     *
     * @param  string  $owner Owner name of the repository
     * @param  string  $repositoryName Name of the repository
     * @param  string  $ref Branch, tag or commit to download (defaults to the default branch)
     * @param  string  $format Archive format: 'tarball' or 'zipball'
     * @return string Archive download URL
     */
    public function getRepositoryPresignedUrl(string $owner, string $repositoryName, string $ref = '', string $format = 'tarball'): string
    {
        $extension = match ($format) {
            'tarball' => 'tar.gz',
            'zipball' => 'zip',
            default => throw new Exception("Invalid archive format: {$format}. Use 'tarball' or 'zipball'."),
        };

        $ownerPath = $this->getOwnerPath($owner);
        $projectPath = urlencode("{$ownerPath}/{$repositoryName}");

        $url = "{$this->endpoint}/projects/{$projectPath}/repository/archive.{$extension}";
        if ($ref !== '' && $ref !== '0') {
            $url .= '?sha=' . urlencode($ref);
        }

        return $url;
    }

    public function hasAccessToAllRepositories(): bool
    {
        return true;
    }

    public function getInstallationRepository(string $repositoryName): array
    {
        throw new Exception('getInstallationRepository is not applicable for this adapter');
    }

    /**
     * List namespaces the current user can browse: their personal namespace
     * plus every group they belong to. GitLab's own /namespaces endpoint
     * already combines both with correct pagination, so this is a thin
     * passthrough rather than a hand-rolled merge of /user + /groups.
     *
     * @return array{items: array<array{id: string, name: string, path: string, kind: string, avatarUrl: string}>, total: int}
     */
    public function listNamespaces(int $page, int $per_page, string $search = ''): array
    {
        $url = "/namespaces?page={$page}&per_page={$per_page}";
        if ($search !== '' && $search !== '0') {
            $url .= '&search=' . urlencode($search);
        }

        $response = $this->call(self::METHOD_GET, $url, ['Authorization' => 'Bearer ' . $this->accessToken]);
        $responseHeaders = $response['headers'] ?? [];
        $statusCode = $responseHeaders['status-code'] ?? 0;
        if ($statusCode >= 400) {
            throw new Exception("Failed to list namespaces: HTTP {$statusCode}", $statusCode);
        }

        $items = $response['body'] ?? [];
        $items = \is_array($items) ? $items : [];

        $namespaces = array_map(fn (array $namespace): array => [
            'id' => (string) ($namespace['id'] ?? ''),
            'name' => $namespace['name'] ?? ($namespace['path'] ?? ''),
            'path' => $namespace['full_path'] ?? ($namespace['path'] ?? ''),
            'kind' => $namespace['kind'] ?? 'group',
            'avatarUrl' => $namespace['avatar_url'] ?? '',
        ], $items);

        return [
            'items' => $namespaces,
            'total' => (int) ($responseHeaders['x-total'] ?? \count($namespaces)),
        ];
    }

    public function searchRepositories(string $owner, int $page, int $per_page, string $search = ''): array
    {
        $ownerPath = $this->getOwnerPath($owner);

        // Try group first, fall back to user namespace
        $url = "/groups/{$ownerPath}/projects?page={$page}&per_page={$per_page}";
        if ($search !== '' && $search !== '0') {
            $url .= '&search=' . urlencode($search);
        }

        $response = $this->call(self::METHOD_GET, $url, ['Authorization' => 'Bearer ' . $this->accessToken]);
        $responseHeaders = $response['headers'] ?? [];
        $statusCode = $responseHeaders['status-code'] ?? 0;

        // No group by that name -- fall back to /projects?membership=true
        // (GitLab has no endpoint listing a personal namespace's private
        // projects directly) and filter to the requested owner below.
        $filterByNamespace = false;
        if ($statusCode === 404) {
            $filterByNamespace = true;
            $url = "/projects?membership=true&page={$page}&per_page={$per_page}";
            if ($search !== '' && $search !== '0') {
                $url .= '&search=' . urlencode($search);
            }
            $response = $this->call(self::METHOD_GET, $url, ['Authorization' => 'Bearer ' . $this->accessToken]);
            $responseHeaders = $response['headers'] ?? [];
            $statusCode = $responseHeaders['status-code'] ?? 0;
        }

        if ($statusCode >= 400) {
            return ['items' => [], 'total' => 0];
        }

        $responseBody = $response['body'] ?? [];
        if (!\is_array($responseBody)) {
            return ['items' => [], 'total' => 0];
        }

        $repositories = [];
        foreach ($responseBody as $repo) {
            if ($filterByNamespace && ($repo['namespace']['path'] ?? '') !== $ownerPath) {
                continue;
            }

            $repositories[] = [
                'id' => $repo['id'] ?? 0,
                'name' => $repo['name'] ?? '',
                'description' => $repo['description'] ?? '',
                'private' => ($repo['visibility'] ?? '') === 'private',
                'pushed_at' => $repo['last_activity_at'] ?? '',
            ];
        }

        // Total comes from the X-Total header, except when filtering
        // client-side, where the header covers every namespace, not just this owner.
        $total = $filterByNamespace
            ? \count($repositories)
            : (int) ($responseHeaders['x-total'] ?? \count($repositories));

        return [
            'items' => $repositories,
            'total' => $total,
        ];
    }

    public function getRepositoryName(string $repositoryId): string
    {
        $url = "/projects/{$repositoryId}";

        $response = $this->call(self::METHOD_GET, $url, ['Authorization' => 'Bearer ' . $this->accessToken]);

        $responseHeaders = $response['headers'] ?? [];
        $responseHeadersStatusCode = $responseHeaders['status-code'] ?? 0;
        if ($responseHeadersStatusCode >= 400) {
            throw new Exception("Repository {$repositoryId} not found");
        }

        $responseBody = $response['body'] ?? [];
        return $responseBody['path'] ?? '';
    }

    public function getRepositoryTree(string $owner, string $repositoryName, string $branch, bool $recursive = false): array
    {
        $ownerPath = $this->getOwnerPath($owner);
        $projectPath = urlencode("{$ownerPath}/{$repositoryName}");
        $url = "/projects/{$projectPath}/repository/tree?ref=" . urlencode($branch);

        if ($recursive) {
            $page = 1;
            $allItems = [];
            do {
                $pagedUrl = $url . "&recursive=true&per_page=100&page={$page}";
                $response = $this->call(self::METHOD_GET, $pagedUrl, ['Authorization' => 'Bearer ' . $this->accessToken]);
                $responseHeaders = $response['headers'] ?? [];
                $responseHeadersStatusCode = $responseHeaders['status-code'] ?? 0;
                if ($responseHeadersStatusCode >= 400) {
                    return [];
                }
                $responseBody = $response['body'] ?? [];
                if (!\is_array($responseBody) || $responseBody === []) {
                    break;
                }
                $allItems = array_merge($allItems, $responseBody);
                $page++;
            } while (\count($responseBody) === 100);
            return array_column($allItems, 'path');
        }

        $response = $this->call(self::METHOD_GET, $url, ['Authorization' => 'Bearer ' . $this->accessToken]);

        $responseHeaders = $response['headers'] ?? [];
        $responseHeadersStatusCode = $responseHeaders['status-code'] ?? 0;
        if ($responseHeadersStatusCode >= 400) {
            return [];
        }

        $responseBody = $response['body'] ?? [];
        if (!\is_array($responseBody)) {
            return [];
        }

        return array_column($responseBody, 'path');
    }

    public function getRepositoryContent(string $owner, string $repositoryName, string $path, string $ref = ''): array
    {
        $ownerPath = $this->getOwnerPath($owner);
        $projectPath = urlencode("{$ownerPath}/{$repositoryName}");
        $encodedPath = urlencode($this->normalizeRepositoryPath($path));
        $url = "/projects/{$projectPath}/repository/files/{$encodedPath}?ref=" . urlencode($ref === '' || $ref === '0' ? 'HEAD' : $ref);

        $response = $this->call(self::METHOD_GET, $url, ['Authorization' => 'Bearer ' . $this->accessToken]);

        $responseHeaders = $response['headers'] ?? [];
        $responseHeadersStatusCode = $responseHeaders['status-code'] ?? 0;
        if ($responseHeadersStatusCode !== 200) {
            throw new \Utopia\VCS\Exception\FileNotFound();
        }

        $responseBody = $response['body'] ?? [];

        $content = '';
        if (($responseBody['encoding'] ?? '') === 'base64') {
            $rawContent = $responseBody['content'] ?? '';
            $content = base64_decode((string) $rawContent, true);
            if ($content === false) {
                throw new \Utopia\VCS\Exception\FileNotFound();
            }
        } else {
            throw new \Utopia\VCS\Exception\FileNotFound();
        }

        return [
            'sha' => $responseBody['blob_id'] ?? '',
            'size' => $responseBody['size'] ?? 0,
            'content' => $content,
        ];
    }

    public function listRepositoryContents(string $owner, string $repositoryName, string $path = '', string $ref = ''): array
    {
        $path = $this->normalizeRepositoryPath($path);

        $ownerPath = $this->getOwnerPath($owner);
        $projectPath = urlencode("{$ownerPath}/{$repositoryName}");
        $url = "/projects/{$projectPath}/repository/tree" . ($ref === '' || $ref === '0' ? '' : '?ref=' . urlencode($ref));

        if ($path !== '') {
            $url .= ($ref === '' || $ref === '0' ? '?' : '&') . 'path=' . urlencode($path);
        }

        $response = $this->call(self::METHOD_GET, $url, ['Authorization' => 'Bearer ' . $this->accessToken]);

        $responseHeaders = $response['headers'] ?? [];
        $responseHeadersStatusCode = $responseHeaders['status-code'] ?? 0;
        if ($responseHeadersStatusCode >= 400) {
            return [];
        }

        $responseBody = $response['body'] ?? [];
        if (!\is_array($responseBody)) {
            return [];
        }

        $contents = [];
        foreach ($responseBody as $item) {
            $type = ($item['type'] ?? '') === 'blob' ? self::CONTENTS_FILE : self::CONTENTS_DIRECTORY;
            $contents[] = [
                'name' => $item['name'] ?? '',
                'size' => 0,
                'type' => $type,
            ];
        }

        return $contents;
    }

    public function listRepositoryLanguages(string $owner, string $repositoryName): array
    {
        $ownerPath = $this->getOwnerPath($owner);
        $projectPath = urlencode("{$ownerPath}/{$repositoryName}");
        $url = "/projects/{$projectPath}/languages";

        $response = $this->call(self::METHOD_GET, $url, ['Authorization' => 'Bearer ' . $this->accessToken]);

        $responseHeaders = $response['headers'] ?? [];
        $responseHeadersStatusCode = $responseHeaders['status-code'] ?? 0;
        if ($responseHeadersStatusCode >= 400) {
            return [];
        }

        $responseBody = $response['body'] ?? [];
        if (!\is_array($responseBody)) {
            return [];
        }

        return array_keys($responseBody);
    }

    public function createFile(string $owner, string $repositoryName, string $filepath, string $content, string $message = 'Add file', string $branch = ''): array
    {
        $ownerPath = $this->getOwnerPath($owner);
        $projectPath = urlencode("{$ownerPath}/{$repositoryName}");
        $encodedFilepath = urlencode($filepath);
        $url = "/projects/{$projectPath}/repository/files/{$encodedFilepath}";

        $payload = [
            'branch' => $branch === '' || $branch === '0' ? 'main' : $branch,
            'content' => base64_encode($content),
            'encoding' => 'base64',
            'commit_message' => $message,
            'author_name' => 'utopia',
            'author_email' => 'utopia@example.com',
        ];

        $response = $this->call(self::METHOD_POST, $url, ['Authorization' => 'Bearer ' . $this->accessToken], $payload);

        $responseHeaders = $response['headers'] ?? [];
        $responseHeadersStatusCode = $responseHeaders['status-code'] ?? 0;
        if ($responseHeadersStatusCode >= 400) {
            throw new Exception("Failed to create file {$filepath}: HTTP {$responseHeadersStatusCode}", $responseHeadersStatusCode);
        }

        return $response['body'] ?? [];
    }

    public function createBranch(string $owner, string $repositoryName, string $newBranchName, string $oldBranchName): array
    {
        $ownerPath = $this->getOwnerPath($owner);
        $projectPath = urlencode("{$ownerPath}/{$repositoryName}");
        $url = "/projects/{$projectPath}/repository/branches";

        $response = $this->call(self::METHOD_POST, $url, ['Authorization' => 'Bearer ' . $this->accessToken], [
            'branch' => $newBranchName,
            'ref' => $oldBranchName,
        ]);

        $responseHeaders = $response['headers'] ?? [];
        $responseHeadersStatusCode = $responseHeaders['status-code'] ?? 0;
        if ($responseHeadersStatusCode >= 400) {
            throw new Exception("Failed to create branch {$newBranchName}: HTTP {$responseHeadersStatusCode}", $responseHeadersStatusCode);
        }

        return $response['body'] ?? [];
    }

    public function createPullRequest(string $owner, string $repositoryName, string $title, string $head, string $base, string $body = ''): array
    {
        $ownerPath = $this->getOwnerPath($owner);
        $projectPath = urlencode("{$ownerPath}/{$repositoryName}");
        $url = "/projects/{$projectPath}/merge_requests";

        $payload = [
            'title'         => $title,
            'source_branch' => $head,
            'target_branch' => $base,
            'description'   => $body,
        ];

        $response = $this->call(self::METHOD_POST, $url, ['Authorization' => 'Bearer ' . $this->accessToken], $payload);

        $responseHeaders = $response['headers'] ?? [];
        $statusCode = $responseHeaders['status-code'] ?? 0;
        if ($statusCode >= 400) {
            throw new Exception("Failed to create merge request: HTTP {$statusCode}", $statusCode);
        }

        return $response['body'] ?? [];
    }

    public function createWebhook(string $owner, string $repositoryName, string $url, string $secret, array $events = ['push', 'pull_request', 'comment']): int
    {
        $ownerPath = $this->getOwnerPath($owner);
        $projectPath = urlencode("{$ownerPath}/{$repositoryName}");
        $apiUrl = "/projects/{$projectPath}/hooks";

        $payload = [
            'url' => $url,
            'token' => $secret,
            'enable_ssl_verification' => false,
            'push_events' => \in_array('push', $events),
            'merge_requests_events' => \in_array('pull_request', $events),
            'note_events' => \in_array('comment', $events),
        ];

        $response = $this->call(self::METHOD_POST, $apiUrl, ['Authorization' => 'Bearer ' . $this->accessToken], $payload);

        $responseHeaders = $response['headers'] ?? [];
        $responseHeadersStatusCode = $responseHeaders['status-code'] ?? 0;
        if ($responseHeadersStatusCode >= 400) {
            $body = $response['body'] ?? [];
            throw new Exception("Failed to create webhook: HTTP {$responseHeadersStatusCode} - " . json_encode($body), $responseHeadersStatusCode);
        }

        $responseBody = $response['body'] ?? [];
        return $responseBody['id'] ?? 0;
    }

    public function createComment(string $owner, string $repositoryName, int $pullRequestNumber, string $comment): string
    {
        $ownerPath = $this->getOwnerPath($owner);
        $projectPath = urlencode("{$ownerPath}/{$repositoryName}");
        $url = "/projects/{$projectPath}/merge_requests/{$pullRequestNumber}/notes";

        $response = $this->call(self::METHOD_POST, $url, ['Authorization' => 'Bearer ' . $this->accessToken], ['body' => $comment]);

        $responseHeaders = $response['headers'] ?? [];
        $statusCode = $responseHeaders['status-code'] ?? 0;
        if ($statusCode >= 400) {
            throw new Exception("Failed to create comment: HTTP {$statusCode}", $statusCode);
        }

        $responseBody = $response['body'] ?? [];
        if (!\array_key_exists('id', $responseBody)) {
            throw new Exception('Comment creation response is missing comment ID.');
        }

        return $pullRequestNumber . ':' . ($responseBody['id'] ?? '');
    }

    public function getComment(string $owner, string $repositoryName, string $commentId): string
    {
        $ownerPath = $this->getOwnerPath($owner);
        $projectPath = urlencode("{$ownerPath}/{$repositoryName}");

        $parts = explode(':', $commentId, 2);
        if (\count($parts) !== 2) {
            return '';
        }

        [$mrIid, $noteId] = $parts;
        $url = "/projects/{$projectPath}/merge_requests/{$mrIid}/notes/{$noteId}";
        $response = $this->call(self::METHOD_GET, $url, ['Authorization' => 'Bearer ' . $this->accessToken]);

        return $response['body']['body'] ?? '';
    }

    public function updateComment(string $owner, string $repositoryName, string $commentId, string $comment): string
    {
        $ownerPath = $this->getOwnerPath($owner);
        $projectPath = urlencode("{$ownerPath}/{$repositoryName}");

        $parts = explode(':', $commentId, 2);
        if (\count($parts) !== 2) {
            throw new Exception("Invalid comment ID format: {$commentId}");
        }

        [$mrIid, $noteId] = $parts;
        $url = "/projects/{$projectPath}/merge_requests/{$mrIid}/notes/{$noteId}";
        $response = $this->call(self::METHOD_PUT, $url, ['Authorization' => 'Bearer ' . $this->accessToken], ['body' => $comment]);

        $responseHeaders = $response['headers'] ?? [];
        if (($responseHeaders['status-code'] ?? 0) !== 200) {
            throw new Exception('Failed to update comment: HTTP ' . ($responseHeaders['status-code'] ?? 0), $responseHeaders['status-code'] ?? 0);
        }

        return $commentId;
    }

    public function getUser(string $username): array
    {
        $url = '/users?username=' . rawurlencode($username);

        $response = $this->call(self::METHOD_GET, $url, ['Authorization' => 'Bearer ' . $this->accessToken]);

        $responseHeaders = $response['headers'] ?? [];
        $statusCode = $responseHeaders['status-code'] ?? 0;
        if ($statusCode >= 400) {
            throw new Exception("Failed to get user: HTTP {$statusCode}", $statusCode);
        }

        $body = $response['body'] ?? [];

        // GitLab returns an array of users — return first match
        if (empty($body[0])) {
            throw new Exception("User not found: {$username}");
        }

        return $body[0];
    }

    public function getOwnerName(string $installationId, ?int $repositoryId = null): string
    {
        // A missing or non-positive id means "no repository", same as on Gitea
        if ($repositoryId !== null && $repositoryId > 0) {
            $url = "/projects/{$repositoryId}";
            $response = $this->call(self::METHOD_GET, $url, ['Authorization' => 'Bearer ' . $this->accessToken]);
            $responseHeaders = $response['headers'] ?? [];
            $statusCode = $responseHeaders['status-code'] ?? 0;
            if ($statusCode >= 400) {
                throw new Exception("Failed to get owner name for repository {$repositoryId}: HTTP {$statusCode}", $statusCode);
            }
            $responseBody = $response['body'] ?? [];
            $namespace = $responseBody['namespace'] ?? [];
            // A subgroup's path is only its last segment; the API needs the full path
            $path = \is_array($namespace) ? ($namespace['full_path'] ?? $namespace['path'] ?? '') : '';

            return \is_string($path) ? $path : '';
        }

        $url = '/user';
        $response = $this->call(self::METHOD_GET, $url, ['Authorization' => 'Bearer ' . $this->accessToken]);
        $responseHeaders = $response['headers'] ?? [];
        $statusCode = $responseHeaders['status-code'] ?? 0;
        if ($statusCode >= 400) {
            throw new Exception("Failed to get current user: HTTP {$statusCode}", $statusCode);
        }
        $responseBody = $response['body'] ?? [];
        return $responseBody['username'] ?? '';
    }

    public function getPullRequest(string $owner, string $repositoryName, int $pullRequestNumber): array
    {
        $ownerPath = $this->getOwnerPath($owner);
        $projectPath = urlencode("{$ownerPath}/{$repositoryName}");
        $url = "/projects/{$projectPath}/merge_requests/{$pullRequestNumber}";

        $response = $this->call(self::METHOD_GET, $url, ['Authorization' => 'Bearer ' . $this->accessToken]);

        $responseHeaders = $response['headers'] ?? [];
        $statusCode = $responseHeaders['status-code'] ?? 0;
        if ($statusCode >= 400) {
            throw new Exception("Failed to get merge request: HTTP {$statusCode}", $statusCode);
        }

        $mr = $response['body'] ?? [];

        $sourceProjectId = \is_array($mr) ? ($mr['source_project_id'] ?? null) : null;
        $targetProjectId = \is_array($mr) ? ($mr['target_project_id'] ?? null) : null;

        // Normalize to match expected shape (consistent with Gitea/GitHub)
        return [
            'number'  => $mr['iid'] ?? 0,
            'title'   => $mr['title'] ?? '',
            'state'   => $mr['state'] ?? '',
            'head'    => [
                'ref' => $mr['source_branch'] ?? '',
                'sha' => $mr['sha'] ?? '',
            ],
            'base'    => [
                'ref' => $mr['target_branch'] ?? '',
            ],
            // A merge request from another project is a fork; unknown without both IDs
            'external' => $sourceProjectId !== null && $targetProjectId !== null
                ? $sourceProjectId !== $targetProjectId
                : null,
        ];
    }

    public function getPullRequestFiles(string $owner, string $repositoryName, int $pullRequestNumber): array
    {
        $ownerPath = $this->getOwnerPath($owner);
        $projectPath = urlencode("{$ownerPath}/{$repositoryName}");

        // Poll until diff is ready (patch_id_sha not null)
        $maxAttempts = 10;
        for ($attempt = 0; $attempt < $maxAttempts; $attempt++) {
            $mrResponse = $this->call(
                self::METHOD_GET,
                "/projects/{$projectPath}/merge_requests/{$pullRequestNumber}",
                ['Authorization' => 'Bearer ' . $this->accessToken],
            );
            $mrBody = $mrResponse['body'] ?? [];
            if (($mrBody['patch_id_sha'] ?? null) !== null) {
                break;
            }
            usleep(1000000); // 1 second
        }

        // Fetch diffs with pagination
        $allFiles = [];
        $page = 1;
        $perPage = 100;

        while (true) {
            $url = "/projects/{$projectPath}/merge_requests/{$pullRequestNumber}/diffs?page={$page}&per_page={$perPage}";
            $response = $this->call(self::METHOD_GET, $url, ['Authorization' => 'Bearer ' . $this->accessToken]);

            $responseHeaders = $response['headers'] ?? [];
            $statusCode = $responseHeaders['status-code'] ?? 0;
            if ($statusCode >= 400) {
                throw new Exception("Failed to get merge request files: HTTP {$statusCode}", $statusCode);
            }

            $files = $response['body'] ?? [];
            if (!\is_array($files) || $files === []) {
                break;
            }

            foreach ($files as $diff) {
                $allFiles[] = [
                    'filename' => $diff['new_path'] ?? $diff['old_path'] ?? '',
                ];
            }

            if (\count($files) < $perPage) {
                break;
            }
            $page++;
        }

        return $allFiles;
    }

    public function getPullRequestFromBranch(string $owner, string $repositoryName, string $branch): array
    {
        $ownerPath = $this->getOwnerPath($owner);
        $projectPath = urlencode("{$ownerPath}/{$repositoryName}");
        $url = "/projects/{$projectPath}/merge_requests?state=opened&source_branch=" . urlencode($branch);

        $response = $this->call(self::METHOD_GET, $url, ['Authorization' => 'Bearer ' . $this->accessToken]);

        $responseHeaders = $response['headers'] ?? [];
        $statusCode = $responseHeaders['status-code'] ?? 0;
        if ($statusCode >= 400) {
            throw new Exception("Failed to list merge requests: HTTP {$statusCode}", $statusCode);
        }

        $body = $response['body'] ?? [];
        if (empty($body[0])) {
            return [];
        }

        $mr = $body[0];

        return [
            'number' => $mr['iid'] ?? 0,
            'title'  => $mr['title'] ?? '',
            'state'  => $mr['state'] ?? '',
            'head'   => [
                'ref' => $mr['source_branch'] ?? '',
                'sha' => $mr['sha'] ?? '',
            ],
            'base'   => [
                'ref' => $mr['target_branch'] ?? '',
            ],
        ];
    }

    public function listBranches(string $owner, string $repositoryName): array
    {
        $ownerPath = $this->getOwnerPath($owner);
        $projectPath = urlencode("{$ownerPath}/{$repositoryName}");

        $branches = [];
        $page = 1;
        do {
            $pagedUrl = "/projects/{$projectPath}/repository/branches?per_page=100&page={$page}";
            $response = $this->call(self::METHOD_GET, $pagedUrl, ['Authorization' => 'Bearer ' . $this->accessToken]);
            $responseHeaders = $response['headers'] ?? [];
            $responseHeadersStatusCode = $responseHeaders['status-code'] ?? 0;
            if ($responseHeadersStatusCode >= 400) {
                return [];
            }
            $responseBody = $response['body'] ?? [];
            if (!\is_array($responseBody) || $responseBody === []) {
                break;
            }
            foreach ($responseBody as $branch) {
                $branches[] = $branch['name'] ?? '';
            }
            $page++;
        } while (\count($responseBody) === 100);

        return $branches;
    }

    public function listTags(string $owner, string $repositoryName, string $search = ''): array
    {
        $ownerPath = $this->getOwnerPath($owner);
        $projectPath = urlencode("{$ownerPath}/{$repositoryName}");

        $tags = [];
        $page = 1;
        do {
            $pagedUrl = "/projects/{$projectPath}/repository/tags?per_page=100&page={$page}";
            $response = $this->call(self::METHOD_GET, $pagedUrl, ['Authorization' => 'Bearer ' . $this->accessToken]);
            $responseHeaders = $response['headers'] ?? [];
            $responseHeadersStatusCode = $responseHeaders['status-code'] ?? 0;
            if ($responseHeadersStatusCode >= 400) {
                return [];
            }
            $responseBody = $response['body'] ?? [];
            if (!\is_array($responseBody) || $responseBody === []) {
                break;
            }
            foreach ($responseBody as $tag) {
                $tags[] = $tag['name'] ?? '';
            }
            $page++;
        } while (\count($responseBody) === 100);

        return $this->matchGlob($tags, $search);
    }

    public function getCommit(string $owner, string $repositoryName, string $commitHash): array
    {
        $ownerPath = $this->getOwnerPath($owner);
        $projectPath = urlencode("{$ownerPath}/{$repositoryName}");
        $url = "/projects/{$projectPath}/repository/commits/" . urlencode($commitHash);

        $response = $this->call(self::METHOD_GET, $url, ['Authorization' => 'Bearer ' . $this->accessToken]);

        $responseHeaders = $response['headers'] ?? [];
        $responseHeadersStatusCode = $responseHeaders['status-code'] ?? 0;
        if ($responseHeadersStatusCode === 404) {
            throw new RepositoryNotFound('Commit not found.');
        }
        if ($responseHeadersStatusCode >= 400) {
            throw new Exception('Commit not found or inaccessible.', \is_int($responseHeadersStatusCode) ? $responseHeadersStatusCode : 0);
        }

        $commit = $response['body'] ?? [];

        return [
            'commitAuthor' => $commit['author_name'] ?? 'Unknown',
            'commitMessage' => $commit['message'] ?? 'No message',
            'commitHash' => $commit['id'] ?? '',
            'commitUrl' => $commit['web_url'] ?? '',
            'commitAuthorAvatar' => '',
            'commitAuthorUrl' => '',
        ];
    }

    public function getLatestCommit(string $owner, string $repositoryName, string $branch): array
    {
        $ownerPath = $this->getOwnerPath($owner);
        $projectPath = urlencode("{$ownerPath}/{$repositoryName}");
        $url = "/projects/{$projectPath}/repository/commits?ref_name=" . urlencode($branch) . '&per_page=1';

        $response = $this->call(self::METHOD_GET, $url, ['Authorization' => 'Bearer ' . $this->accessToken]);

        $responseHeaders = $response['headers'] ?? [];
        $responseHeadersStatusCode = $responseHeaders['status-code'] ?? 0;
        if ($responseHeadersStatusCode === 404) {
            throw new RepositoryNotFound("Branch not found: {$branch}");
        }
        if ($responseHeadersStatusCode >= 400) {
            throw new Exception("Failed to get latest commit: HTTP {$responseHeadersStatusCode}", $responseHeadersStatusCode);
        }

        $responseBody = $response['body'] ?? [];
        if (empty($responseBody[0])) {
            throw new Exception('Latest commit response is missing required information.');
        }

        $commit = $responseBody[0];

        return [
            'commitAuthor' => $commit['author_name'] ?? 'Unknown',
            'commitMessage' => $commit['message'] ?? 'No message',
            'commitHash' => $commit['id'] ?? '',
            'commitUrl' => $commit['web_url'] ?? '',
            'commitAuthorAvatar' => '',
            'commitAuthorUrl' => '',
        ];
    }

    public function updateCommitStatus(string $repositoryName, string $commitHash, string $owner, string $state, string $description = '', string $target_url = '', string $context = ''): void
    {
        $ownerPath = $this->getOwnerPath($owner);
        $projectPath = urlencode("{$ownerPath}/{$repositoryName}");
        $url = "/projects/{$projectPath}/statuses/" . urlencode($commitHash);

        // GitLab states: pending, running, success, failed, canceled
        $stateMap = [
            'pending' => 'pending',
            'success' => 'success',
            'failure' => 'failed',
            'error' => 'failed',
            'cancelled' => 'canceled',
        ];

        $gitlabState = $stateMap[$state] ?? $state;

        $payload = [
            'state' => $gitlabState,
        ];

        if ($description !== '' && $description !== '0') {
            $payload['description'] = $description;
        }

        if ($target_url !== '' && $target_url !== '0') {
            $payload['target_url'] = $target_url;
        }

        if ($context !== '' && $context !== '0') {
            $payload['name'] = $context;
        }

        $response = $this->call(self::METHOD_POST, $url, ['Authorization' => 'Bearer ' . $this->accessToken], $payload);

        $responseHeaders = $response['headers'] ?? [];
        $responseHeadersStatusCode = $responseHeaders['status-code'] ?? 0;
        if ($responseHeadersStatusCode >= 400) {
            throw new Exception("Failed to update commit status: HTTP {$responseHeadersStatusCode}", $responseHeadersStatusCode);
        }
    }

    public function generateCloneCommand(string $owner, string $repositoryName, string $version, string $versionType, string $directory, string $rootDirectory): Command
    {
        $ownerPath = $this->getOwnerPath($owner);

        // GitLab clone URL format: http://oauth2:{token}@host/owner/repo.git
        $baseUrl = $this->gitlabUrl;
        if (isset($this->accessToken) && ($this->accessToken !== '' && $this->accessToken !== '0')) {
            $baseUrl = str_replace('://', '://oauth2:' . urlencode($this->accessToken) . '@', $this->gitlabUrl);
        }

        $cloneUrl = "{$baseUrl}/{$ownerPath}/{$repositoryName}.git";

        return $this->cloneCommand($cloneUrl, $version, $versionType, $directory, $rootDirectory);
    }

    // Maps GitLab's native action to the GitHub/Gitea verbs consumers key off of; 'merge' counts as 'closed' too.
    private const array MERGE_REQUEST_ACTION_MAP = [
        'open' => 'opened',
        'reopen' => 'reopened',
        'update' => 'synchronize',
        'close' => 'closed',
        'merge' => 'closed',
    ];

    public function getEvents(string $event, string $payload): array
    {
        $payloadArray = json_decode($payload, true);
        if ($payloadArray === null || !\is_array($payloadArray)) {
            throw new Exception('Invalid payload.');
        }

        switch ($event) {
            case 'Push Hook':
                $project = $payloadArray['project'] ?? [];
                $commits = $payloadArray['commits'] ?? [];
                $checkoutSha = $payloadArray['checkout_sha'] ?? '';
                $latestCommit = [];
                foreach ($commits as $c) {
                    if (($c['id'] ?? '') === $checkoutSha) {
                        $latestCommit = $c;
                        break;
                    }
                }
                if (empty($latestCommit) && !empty($commits)) {
                    $latestCommit = array_last($commits);
                }

                $repositoryId = \strval($project['id'] ?? '');
                [$owner, $repositoryName] = $this->getProjectPath($project);
                $repositoryUrl = $project['web_url'] ?? '';
                $ref = \is_string($payloadArray['ref'] ?? null) ? $payloadArray['ref'] : '';
                $branch = str_starts_with($ref, 'refs/heads/') ? substr($ref, \strlen('refs/heads/')) : $ref;
                $branchUrl = !empty($repositoryUrl) && !empty($branch) ? $repositoryUrl . '/-/tree/' . $branch : '';

                $affectedFiles = [];
                foreach ($commits as $commit) {
                    $changedFiles = array_merge($commit['added'] ?? [], $commit['modified'] ?? [], $commit['removed'] ?? []);
                    foreach ($changedFiles as $file) {
                        $affectedFiles[$file] = true;
                    }
                }

                $allZeroSha = str_repeat('0', 40);

                return [[
                    'branchCreated' => ($payloadArray['before'] ?? '') === $allZeroSha,
                    'branchDeleted' => ($payloadArray['after'] ?? '') === $allZeroSha,
                    'branch' => $branch,
                    'branchUrl' => $branchUrl,
                    'repositoryId' => $repositoryId,
                    'repositoryName' => $repositoryName,
                    'repositoryUrl' => $repositoryUrl,
                    'installationId' => '', // GitLab personal installs have none
                    'commitHash' => $checkoutSha,
                    'owner' => $owner,
                    'authorUrl' => '',
                    'authorAvatarUrl' => $payloadArray['user_avatar'] ?? '',
                    'headCommitAuthorName' => $latestCommit['author']['name'] ?? '',
                    'headCommitAuthorEmail' => $latestCommit['author']['email'] ?? '',
                    'headCommitMessage' => $latestCommit['message'] ?? '',
                    'headCommitUrl' => $latestCommit['url'] ?? '',
                    'external' => false,
                    'pullRequestNumber' => '',
                    'action' => '',
                    'affectedFiles' => array_keys($affectedFiles),
                ]];

            case 'Merge Request Hook':
                $project = $payloadArray['project'] ?? [];
                $mr = $payloadArray['object_attributes'] ?? [];

                $repositoryId = \strval($project['id'] ?? '');
                [$owner, $repositoryName] = $this->getProjectPath($project);
                $repositoryUrl = $project['web_url'] ?? '';
                $branch = $mr['source_branch'] ?? '';
                $branchUrl = !empty($repositoryUrl) && !empty($branch) ? $repositoryUrl . '/-/tree/' . $branch : '';
                $action = self::MERGE_REQUEST_ACTION_MAP[$mr['action'] ?? ''] ?? '';

                // Cross-project MR = fork-based external contribution; defaults to false (intentional) if IDs are missing.
                $external = isset($mr['source_project_id'], $mr['target_project_id'])
                    && $mr['source_project_id'] !== $mr['target_project_id'];

                return [[
                    'branch' => $branch,
                    'branchUrl' => $branchUrl,
                    'repositoryId' => $repositoryId,
                    'repositoryName' => $repositoryName,
                    'repositoryUrl' => $repositoryUrl,
                    'installationId' => '',
                    'commitHash' => $mr['last_commit']['id'] ?? '',
                    'owner' => $owner,
                    'authorUrl' => '',
                    'authorAvatarUrl' => $payloadArray['user']['avatar_url'] ?? '',
                    'headCommitUrl' => $mr['last_commit']['url'] ?? '',
                    'external' => $external,
                    'pullRequestNumber' => $mr['iid'] ?? '',
                    'pullRequestAuthor' => $this->pullRequestAuthorOf($payloadArray, \is_array($mr) ? ($mr['author_id'] ?? null) : null),
                    'action' => $action,
                ]];

            case 'Note Hook':
                return $this->commentEvents($payloadArray);

            default:
                return [];
        }
    }

    /**
     * A comment created on a merge request, in the shape GitHub's comment
     * events are reported in. A note on a diff opens or continues a
     * discussion on a line, a 'review' comment whose thread is that
     * discussion; GitLab does not say which note opened it, so every diff
     * note names the discussion as the one it replies to. Any other note is
     * an 'issue' comment on the conversation. Comments on commits, issues and
     * snippets, system notes and edits are left out.
     *
     * @param array<mixed> $payload
     * @return array<array<mixed>>
     */
    private function commentEvents(array $payload): array
    {
        $note = \is_array($payload['object_attributes'] ?? null) ? $payload['object_attributes'] : [];
        $mergeRequest = \is_array($payload['merge_request'] ?? null) ? $payload['merge_request'] : [];
        $project = \is_array($payload['project'] ?? null) ? $payload['project'] : [];
        $user = \is_array($payload['user'] ?? null) ? $payload['user'] : [];

        if (($note['noteable_type'] ?? '') !== 'MergeRequest' || ($note['system'] ?? false) === true) {
            return [];
        }

        // Older GitLab releases send no action; a note they report is a new one.
        $action = $note['action'] ?? 'create';
        if ($action !== 'create') {
            return [];
        }

        $isReview = ($note['type'] ?? null) === 'DiffNote';
        $discussionId = \is_scalar($note['discussion_id'] ?? null) ? (string) $note['discussion_id'] : '';
        [$owner, $repositoryName] = $this->getProjectPath($project);

        return [[
            'repositoryId' => $this->stringOf($project['id'] ?? null),
            'repositoryName' => $repositoryName,
            'repositoryUrl' => $project['web_url'] ?? '',
            'owner' => $owner,
            'installationId' => '',
            'pullRequestNumber' => \is_numeric($mergeRequest['iid'] ?? null) ? (int) $mergeRequest['iid'] : 0,
            'pullRequestAuthor' => $this->pullRequestAuthorOf($payload, $mergeRequest['author_id'] ?? null),
            'action' => 'created',
            'commentId' => $this->stringOf($note['id'] ?? null),
            'commentKind' => $isReview ? 'review' : 'issue',
            'commentThreadId' => $isReview ? $discussionId : '',
            'commentReplyToId' => $isReview ? $discussionId : '',
            'commentBody' => \is_string($note['note'] ?? null) ? $note['note'] : '',
            'commentUrl' => \is_string($note['url'] ?? null) ? $note['url'] : '',
            'commentAuthor' => $user['username'] ?? '',
            'commentAuthorId' => $this->stringOf($user['id'] ?? null),
            // GitLab's bot users (project and group access tokens) are members like anyone else.
            'commentAuthorType' => 'User',
        ]];
    }

    /**
     * A response's HTTP status code.
     *
     * @param array<mixed> $response
     */
    private function statusCodeOf(array $response): int
    {
        $headers = \is_array($response['headers'] ?? null) ? $response['headers'] : [];

        return \is_int($headers['status-code'] ?? null) ? $headers['status-code'] : 0;
    }

    /**
     * A response's decoded JSON body, or an empty array when it has none.
     *
     * @param array<mixed> $response
     * @return array<mixed>
     */
    private function bodyOf(array $response): array
    {
        return \is_array($response['body'] ?? null) ? $response['body'] : [];
    }

    /**
     * A scalar payload value as a string, and empty for anything else.
     */
    private function stringOf(mixed $value): string
    {
        return \is_scalar($value) ? (string) $value : '';
    }

    /**
     * A merge request's author, which a hook names by id only: known when the
     * user who triggered the hook is the author, empty otherwise.
     *
     * @param array<mixed> $payload
     */
    private function pullRequestAuthorOf(array $payload, mixed $authorId): string
    {
        $user = \is_array($payload['user'] ?? null) ? $payload['user'] : [];
        $userId = $this->stringOf($user['id'] ?? null);
        if ($userId === '' || $userId !== $this->stringOf($authorId)) {
            return '';
        }

        return \is_string($user['username'] ?? null) ? $user['username'] : '';
    }

    /**
     * A user's permission on a repository, from their access level including
     * the one inherited from its groups: 'admin' for maintainers and owners,
     * 'write' for developers, 'read' below that, and empty when they are no
     * member. The repository is named by its project id, as hooks name its
     * namespace by display name rather than by path.
     *
     * @throws Exception
     */
    public function getCollaboratorPermission(string $repositoryId, string $userId): string
    {
        $response = $this->call(self::METHOD_GET, '/projects/' . rawurlencode($repositoryId) . '/members/all/' . rawurlencode($userId), ['Authorization' => 'Bearer ' . $this->accessToken]);

        $statusCode = $this->statusCodeOf($response);
        if ($statusCode === 404) {
            return '';
        }
        if ($statusCode >= 400) {
            throw new Exception("Failed to get member: HTTP {$statusCode}", $statusCode);
        }

        $accessLevel = $this->bodyOf($response)['access_level'] ?? 0;
        $accessLevel = \is_int($accessLevel) ? $accessLevel : 0;

        return match (true) {
            $accessLevel >= 40 => 'admin',
            $accessLevel >= 30 => 'write',
            $accessLevel > 0 => 'read',
            default => '',
        };
    }

    /**
     * A webhook's project carries display names in 'namespace' and 'name' ("Jane Doe",
     * "My App"), which the API cannot address. Its 'path_with_namespace' holds the
     * paths the API takes, with the full group path for projects in subgroups.
     *
     * @return array{string, string} The owner path and the repository path
     */
    private function getProjectPath(mixed $project): array
    {
        if (!\is_array($project)) {
            return ['', ''];
        }

        $path = $project['path_with_namespace'] ?? null;
        if (\is_string($path)) {
            $separator = \strrpos($path, '/');
            if ($separator !== false) {
                return [\substr($path, 0, $separator), \substr($path, $separator + 1)];
            }
        }

        $owner = $project['namespace'] ?? '';
        $name = $project['name'] ?? '';

        return [\is_string($owner) ? $owner : '', \is_string($name) ? $name : ''];
    }

    /**
     * GitLab doesn't sign the payload -- it just echoes back the configured
     * secret token verbatim, so there's no HMAC to compute here.
     */
    #[\Override]
    public function validateWebhookEvent(string $payload, string $signature, string $signatureKey): bool
    {
        return hash_equals($signatureKey, $signature);
    }

    public function createTag(string $owner, string $repositoryName, string $tagName, string $target, string $message = ''): array
    {
        $ownerPath = $this->getOwnerPath($owner);
        $projectPath = urlencode("{$ownerPath}/{$repositoryName}");
        $url = "/projects/{$projectPath}/repository/tags";

        $payload = [
            'tag_name' => $tagName,
            'ref' => $target,
        ];

        if ($message !== '' && $message !== '0') {
            $payload['message'] = $message;
        }

        $response = $this->call(self::METHOD_POST, $url, ['Authorization' => 'Bearer ' . $this->accessToken], $payload);

        $responseHeaders = $response['headers'] ?? [];
        $responseHeadersStatusCode = $responseHeaders['status-code'] ?? 0;
        if ($responseHeadersStatusCode >= 400) {
            throw new Exception("Failed to create tag {$tagName}: HTTP {$responseHeadersStatusCode}", $responseHeadersStatusCode);
        }

        return $response['body'] ?? [];
    }

    public function getCommitStatuses(string $owner, string $repositoryName, string $commitHash): array
    {
        $ownerPath = $this->getOwnerPath($owner);
        $projectPath = urlencode("{$ownerPath}/{$repositoryName}");
        $url = "/projects/{$projectPath}/repository/commits/" . urlencode($commitHash) . '/statuses';

        $response = $this->call(self::METHOD_GET, $url, ['Authorization' => 'Bearer ' . $this->accessToken]);

        $responseHeaders = $response['headers'] ?? [];
        $responseHeadersStatusCode = $responseHeaders['status-code'] ?? 0;
        if ($responseHeadersStatusCode >= 400) {
            return [];
        }

        $responseBody = $response['body'] ?? [];
        if (!\is_array($responseBody)) {
            return [];
        }

        $statuses = [];
        foreach ($responseBody as $status) {
            $statuses[] = [
                'state' => $status['status'] ?? '',
                'description' => $status['description'] ?? '',
                'target_url' => $status['target_url'] ?? '',
                'context' => $status['name'] ?? '',
            ];
        }

        return $statuses;
    }
}
