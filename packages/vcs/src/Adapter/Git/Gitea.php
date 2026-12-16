<?php

namespace Utopia\VCS\Adapter\Git;

use Exception;
use Utopia\Cache\Cache;
use Utopia\Console\Command;
use Utopia\VCS\Adapter\Git;
use Utopia\VCS\Exception\FileNotFound;
use Utopia\VCS\Exception\RepositoryNotFound;

class Gitea extends Git
{
    public const CONTENTS_FILE = 'file';

    public const CONTENTS_DIRECTORY = 'dir';

    #[\Override]
    protected string $endpoint = 'http://gitea:3000/api/v1';

    #[\Override]
    protected string $accessToken;

    protected ?string $refreshToken = null;

    protected string $giteaUrl = 'http://gitea:3000';

    /**
     * Global Headers
     *
     * @var array<string, string>
     */
    #[\Override]
    protected $headers = ['content-type' => 'application/json'];

    public function __construct(protected Cache $cache)
    {
    }

    public function setEndpoint(string $endpoint): void
    {
        $this->giteaUrl = rtrim($endpoint, '/');
        $this->endpoint = $this->giteaUrl . '/api/v1';
    }

    /**
     * Get Adapter Name
     */
    public function getName(): string
    {
        return 'gitea';
    }

    /**
     * Gitea Initialisation with access token from OAuth2 flow.
     *
     * Note: Gitea uses OAuth2 instead of GitHub's App Installation flow.
     * The parameters are adapted to maintain interface compatibility:
     * - $installationId is used to pass the access token
     * - $privateKey is used to pass the refresh token
     * - $appId is used to pass the Gitea instance URL
     * - $accessToken is used to pass the access token
     * - $refreshToken is used to pass the refresh token
     */
    public function initializeVariables(string $installationId, string $privateKey, ?string $appId = null, ?string $accessToken = null, ?string $refreshToken = null): void
    {
        if (!\in_array($accessToken, [null, '', '0'], true)) {
            $this->accessToken = $accessToken;
            $this->refreshToken = $refreshToken;
            return;
        }

        throw new Exception('accessToken is required for this adapter.');
    }

    /**
     * Generate Access Token
     *
     * Note: This method is required by the Adapter interface but is not used for this adapter.
     * Gitea uses OAuth2 tokens that are provided directly via initializeVariables().
     */
    protected function generateAccessToken(string $privateKey, string $appId): void
    {
        // Not applicable for this adapter - OAuth2 tokens are passed directly

    }

    /**
     * Create new repository
     *
     * @return array<mixed> Details of new repository
     */
    public function createRepository(string $owner, string $repositoryName, bool $private): array
    {
        $url = "/orgs/{$owner}/repos";

        $response = $this->call(self::METHOD_POST, $url, ['Authorization' => "token $this->accessToken"], [
            'name' => $repositoryName,
            'private' => $private,
        ]);

        $responseHeaders = $response['headers'] ?? [];
        $statusCode = $responseHeaders['status-code'] ?? 0;
        if ($statusCode >= 400) {
            throw new Exception("Creating repository {$repositoryName} failed with status code {$statusCode}", $statusCode);
        }

        $result = $response['body'] ?? [];
        if (\is_array($result)) {
            // Gitea's API does not expose `pushed_at`; surface `updated_at` under that key
            // for parity with the other VCS adapters (GitHub, GitLab).
            $result['pushed_at'] ??= $result['updated_at'] ?? '';
        }
        return \is_array($result) ? $result : [];
    }

    public function createOrganization(string $orgName): string
    {
        $url = '/orgs';

        $response = $this->call(self::METHOD_POST, $url, ['Authorization' => "token $this->accessToken"], [
            'username' => $orgName,
            'visibility' => 'public',
        ]);

        $responseBody = $response['body'] ?? [];

        return $responseBody['name'] ?? '';
    }

    /**
     * Determines whether the installation has access to all repositories or specific repositories
     *
     * @return bool True if installation has access to all repositories, false if it has access to specific repositories
     *
     * @throws Exception
     */
    public function hasAccessToAllRepositories(): bool
    {
        return true;
    }

    /**
     * Search repositories in organization
     *
     * @param string $owner Organization or user name
     * @param int $page Page number for pagination
     * @param int $per_page Number of results per page
     * @param string $search Search query to filter repository names
     * @return array<mixed> Array with 'items' (repositories) and 'total' count
     */
    public function searchRepositories(string $owner, int $page, int $per_page, string $search = ''): array
    {
        $filteredRepos = [];
        $currentPage = 1;
        $maxPages = 50;

        $neededForPage = $page * $per_page;
        $maxToCollect = $neededForPage + $per_page;

        while ($currentPage <= $maxPages) {
            $queryParams = [
                'page' => $currentPage,
                'limit' => 100,
            ];

            if ($search !== '' && $search !== '0') {
                $queryParams['q'] = $search;
            }

            $query = http_build_query($queryParams);
            $url = "/repos/search?{$query}";

            $response = $this->call(self::METHOD_GET, $url, ['Authorization' => "token $this->accessToken"]);

            $responseHeaders = $response['headers'] ?? [];
            $responseHeadersStatusCode = $responseHeaders['status-code'] ?? 0;
            if ($responseHeadersStatusCode >= 400) {
                throw new Exception("Repository search failed with status code {$responseHeadersStatusCode}", $responseHeadersStatusCode);
            }

            $responseBody = $response['body'] ?? [];

            if (!\is_array($responseBody)) {
                throw new Exception('Unexpected response body: ' . json_encode($responseBody));
            }

            if (!\array_key_exists('data', $responseBody)) {
                throw new Exception('Repositories list missing in response: ' . json_encode($responseBody));
            }

            $repos = $responseBody['data'];

            if (empty($repos)) {
                break;
            }

            foreach ($repos as $repo) {
                $repoOwner = $repo['owner']['login'] ?? '';
                if ($repoOwner === $owner) {
                    $filteredRepos[] = $repo;

                    if (\count($filteredRepos) >= $maxToCollect) {
                        break 2;
                    }
                }
            }

            if (\count($repos) < 100) {
                break;
            }

            $currentPage++;
        }

        $total = \count($filteredRepos);
        $offset = ($page - 1) * $per_page;
        $pagedRepos = \array_slice($filteredRepos, $offset, $per_page);

        foreach ($pagedRepos as &$repo) {
            if (\is_array($repo)) {
                $repo['pushed_at'] ??= $repo['updated_at'] ?? '';
            }
        }
        unset($repo);

        return [
            'items' => $pagedRepos,
            'total' => $total,
        ];
    }

    /**
     * Get installation repository
     *
     * Note: Gitea doesn't have GitHub App installations.
     * This method is not applicable and throws an exception.
     *
     * @param string $repositoryName Name of the repository
     * @return array<mixed>
     * @throws Exception Always throws as installations don't exist in Gitea
     */
    public function getInstallationRepository(string $repositoryName): array
    {
        throw new Exception('getInstallationRepository is not applicable for this adapter - use getRepository() with owner and repo name instead');
    }

    public function getRepository(string $owner, string $repositoryName): array
    {
        $url = "/repos/{$owner}/{$repositoryName}";

        $response = $this->call(self::METHOD_GET, $url, ['Authorization' => "token $this->accessToken"]);


        $responseHeaders = $response['headers'] ?? [];
        $responseHeadersStatusCode = $responseHeaders['status-code'] ?? 0;
        if ($responseHeadersStatusCode >= 400) {
            throw new RepositoryNotFound('Repository not found');
        }

        $result = $response['body'] ?? [];
        if (\is_array($result)) {
            $result['pushed_at'] ??= $result['updated_at'] ?? '';
        }
        return \is_array($result) ? $result : [];
    }

    /**
     * @return array<string, string>
     */
    #[\Override]
    public function getRepositoryPresignedUrlHeaders(): array
    {
        return ['Authorization' => "token $this->accessToken"];
    }

    /**
     * Get a URL to download the repository archive.
     *
     * Gitea has no signing service for local storage, so this is the plain
     * archive endpoint; the access token travels in the headers from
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

        if ($ref === '' || $ref === '0') {
            $ref = $this->getRepository($owner, $repositoryName)['default_branch'] ?? '';
            if (empty($ref)) {
                throw new Exception('Unable to resolve default branch for archive download.');
            }
        }

        // Encode the ref but keep slashes so nested branch names (e.g. feature/foo) still resolve
        $encodedRef = str_replace('%2F', '/', rawurlencode((string) $ref));

        return "{$this->endpoint}/repos/{$owner}/{$repositoryName}/archive/{$encodedRef}.{$extension}";
    }

    public function getRepositoryName(string $repositoryId): string
    {
        $url = "/repositories/{$repositoryId}";

        $response = $this->call(self::METHOD_GET, $url, ['Authorization' => "token $this->accessToken"]);

        $responseBody = $response['body'] ?? [];

        if (!\array_key_exists('name', $responseBody)) {
            throw new RepositoryNotFound('Repository not found');
        }

        return $responseBody['name'] ?? '';
    }

    public function getRepositoryTree(string $owner, string $repositoryName, string $branch, bool $recursive = false): array
    {
        $url = "/repos/{$owner}/{$repositoryName}/git/trees/" . urlencode($branch) . ($recursive ? '?recursive=1' : '');

        $response = $this->call(self::METHOD_GET, $url, ['Authorization' => "token $this->accessToken"]);

        $responseHeaders = $response['headers'] ?? [];
        $responseHeadersStatusCode = $responseHeaders['status-code'] ?? 0;
        if ($responseHeadersStatusCode === 404) {
            return [];
        }

        $responseBody = $response['body'] ?? [];

        return array_column($responseBody['tree'] ?? [], 'path');
    }

    /**
     * Create a file in a repository
     *
     * @param string $owner Owner of the repository
     * @param string $repositoryName Name of the repository
     * @param string $filepath Path where file should be created
     * @param string $content Content of the file
     * @param string $message Commit message
     * @return array<mixed> Response from API
     */
    public function createFile(string $owner, string $repositoryName, string $filepath, string $content, string $message = 'Add file', string $branch = ''): array
    {
        $url = "/repos/{$owner}/{$repositoryName}/contents/{$filepath}";

        $payload = [
            'content' => base64_encode($content),
            'message' => $message,
        ];

        // Add branch if specified
        if ($branch !== '' && $branch !== '0') {
            $payload['branch'] = $branch;
        }

        $response = $this->call(
            self::METHOD_POST,
            $url,
            ['Authorization' => "token $this->accessToken"],
            $payload,
        );

        $responseHeaders = $response['headers'] ?? [];
        $responseHeadersStatusCode = $responseHeaders['status-code'] ?? 0;
        if ($responseHeadersStatusCode >= 400) {
            throw new Exception("Failed to create file {$filepath}: HTTP {$responseHeadersStatusCode}", $responseHeadersStatusCode);
        }

        return $response['body'] ?? [];
    }

    /**
     * Create a branch in a repository
     *
     * @param string $owner Owner of the repository
     * @param string $repositoryName Name of the repository
     * @param string $newBranchName Name of the new branch
     * @param string $oldBranchName Name of the branch to branch from
     * @return array<mixed> Response from API
     */
    public function createBranch(string $owner, string $repositoryName, string $newBranchName, string $oldBranchName): array
    {
        $url = "/repos/{$owner}/{$repositoryName}/branches";

        $response = $this->call(
            self::METHOD_POST,
            $url,
            ['Authorization' => "token $this->accessToken"],
            [
                'new_branch_name' => $newBranchName,
                'old_branch_name' => $oldBranchName,
            ],
        );

        $responseHeaders = $response['headers'] ?? [];
        $responseHeadersStatusCode = $responseHeaders['status-code'] ?? 0;
        if ($responseHeadersStatusCode >= 400) {
            throw new Exception("Failed to create branch {$newBranchName}: HTTP {$responseHeadersStatusCode}", $responseHeadersStatusCode);
        }

        return $response['body'] ?? [];
    }

    public function listRepositoryLanguages(string $owner, string $repositoryName): array
    {
        $url = "/repos/{$owner}/{$repositoryName}/languages";

        $response = $this->call(self::METHOD_GET, $url, ['Authorization' => "token $this->accessToken"]);

        $responseBody = $response['body'] ?? [];

        if (!empty($responseBody)) {
            return array_keys($responseBody);
        }

        return [];
    }

    public function getRepositoryContent(string $owner, string $repositoryName, string $path, string $ref = ''): array
    {
        $path = $this->normalizeRepositoryPath($path);
        $url = "/repos/{$owner}/{$repositoryName}/contents/{$path}";
        if ($ref !== '' && $ref !== '0') {
            $url .= '?ref=' . urlencode($ref);
        }

        $response = $this->call(self::METHOD_GET, $url, ['Authorization' => "token $this->accessToken"]);

        $responseHeaders = $response['headers'] ?? [];
        $responseHeadersStatusCode = $responseHeaders['status-code'] ?? 0;
        if ($responseHeadersStatusCode !== 200) {
            throw new FileNotFound();
        }

        $responseBody = $response['body'] ?? [];

        $encoding = $responseBody['encoding'] ?? '';
        $content = '';

        if ($encoding === 'base64') {
            $content = base64_decode($responseBody['content'] ?? '');
        } else {
            throw new FileNotFound();
        }

        return [
            'sha' => $responseBody['sha'] ?? '',
            'size' => $responseBody['size'] ?? 0,
            'content' => $content,
        ];
    }

    public function listRepositoryContents(string $owner, string $repositoryName, string $path = '', string $ref = ''): array
    {
        $path = $this->normalizeRepositoryPath($path);
        $url = "/repos/{$owner}/{$repositoryName}/contents";
        if ($path !== '' && $path !== '0') {
            $url .= "/{$path}";
        }
        if ($ref !== '' && $ref !== '0') {
            $url .= '?ref=' . urlencode($ref);
        }

        $response = $this->call(self::METHOD_GET, $url, ['Authorization' => "token $this->accessToken"]);

        $responseHeaders = $response['headers'] ?? [];
        $responseHeadersStatusCode = $responseHeaders['status-code'] ?? 0;
        if ($responseHeadersStatusCode === 404) {
            return [];
        }

        $responseBody = $response['body'] ?? [];

        $items = [];
        if (!empty($responseBody[0] ?? [])) {
            $items = $responseBody;
        } elseif (!empty($responseBody)) {
            $items = [$responseBody];
        }

        $contents = [];
        foreach ($items as $item) {
            $type = $item['type'] ?? 'file';
            $contents[] = [
                'name' => $item['name'] ?? '',
                'size' => $item['size'] ?? 0,
                'type' => $type === 'file' ? self::CONTENTS_FILE : self::CONTENTS_DIRECTORY,
            ];
        }

        return $contents;
    }

    public function deleteRepository(string $owner, string $repositoryName): bool
    {
        $url = "/repos/{$owner}/{$repositoryName}";

        $response = $this->call(self::METHOD_DELETE, $url, ['Authorization' => "token $this->accessToken"]);


        $responseHeaders = $response['headers'] ?? [];
        $responseHeadersStatusCode = $responseHeaders['status-code'] ?? 0;
        if ($responseHeadersStatusCode >= 400) {
            throw new Exception("Deleting repository {$repositoryName} failed with status code {$responseHeadersStatusCode}", $responseHeadersStatusCode);
        }

        return true;
    }

    /**
     * Create a pull request
     *
     * @param string $owner Owner of the repository
     * @param string $repositoryName Name of the repository
     * @param string $title PR title
     * @param string $head Source branch
     * @param string $base Target branch
     * @param string $body PR description (optional)
     * @return array<mixed> Created PR details
     */
    public function createPullRequest(string $owner, string $repositoryName, string $title, string $head, string $base, string $body = ''): array
    {
        $url = "/repos/{$owner}/{$repositoryName}/pulls";

        $payload = [
            'title' => $title,
            'head' => $head,
            'base' => $base,
        ];

        if ($body !== '' && $body !== '0') {
            $payload['body'] = $body;
        }

        $response = $this->call(
            self::METHOD_POST,
            $url,
            ['Authorization' => "token $this->accessToken"],
            $payload,
        );

        $responseHeaders = $response['headers'] ?? [];
        $responseHeadersStatusCode = $responseHeaders['status-code'] ?? 0;
        if ($responseHeadersStatusCode >= 400) {
            throw new Exception("Failed to create pull request: HTTP {$responseHeadersStatusCode}", $responseHeadersStatusCode);
        }

        return $response['body'] ?? [];
    }

    protected function getHookType(): string
    {
        return 'gitea';
    }

    /**
     * Create a webhook on a repository
     *
     * @param string $owner Owner of the repository
     * @param string $repositoryName Name of the repository
     * @param string $url Webhook URL to send events to
     * @param string $secret Webhook secret for signature validation
     * @param array<string> $events Events to trigger the webhook
     * @return int Webhook ID
     */
    public function createWebhook(string $owner, string $repositoryName, string $url, string $secret, array $events = ['push', 'pull_request', 'pull_request_comment']): int
    {
        $response = $this->call(
            self::METHOD_POST,
            "/repos/{$owner}/{$repositoryName}/hooks",
            ['Authorization' => "token $this->accessToken"],
            [
                'type' => $this->getHookType(),
                'active' => true,
                'events' => $events,
                'config' => [
                    'url' => $url,
                    'content_type' => 'json',
                    'secret' => $secret,
                ],
            ],
        );

        $responseHeaders = $response['headers'] ?? [];
        $responseHeadersStatusCode = $responseHeaders['status-code'] ?? 0;
        if ($responseHeadersStatusCode >= 400) {
            throw new Exception("Failed to create webhook: HTTP {$responseHeadersStatusCode}", $responseHeadersStatusCode);
        }

        return (int) ($response['body']['id'] ?? 0);
    }

    public function createComment(string $owner, string $repositoryName, int $pullRequestNumber, string $comment): string
    {
        $url = "/repos/{$owner}/{$repositoryName}/issues/{$pullRequestNumber}/comments";

        $response = $this->call(self::METHOD_POST, $url, ['Authorization' => "token $this->accessToken"], ['body' => $comment]);

        $responseHeaders = $response['headers'] ?? [];
        $responseHeadersStatusCode = $responseHeaders['status-code'] ?? 0;
        if ($responseHeadersStatusCode >= 400) {
            throw new Exception("Failed to create comment: HTTP {$responseHeadersStatusCode}", $responseHeadersStatusCode);
        }

        $responseBody = $response['body'] ?? [];

        if (!\array_key_exists('id', $responseBody)) {
            throw new Exception('Comment creation response is missing comment ID.');
        }

        return (string) ($responseBody['id'] ?? '');
    }

    public function getComment(string $owner, string $repositoryName, string $commentId): string
    {
        $url = "/repos/{$owner}/{$repositoryName}/issues/comments/{$commentId}";

        $response = $this->call(self::METHOD_GET, $url, ['Authorization' => "token $this->accessToken"]);

        $responseBody = $response['body'] ?? [];

        return $responseBody['body'] ?? '';
    }

    public function updateComment(string $owner, string $repositoryName, string $commentId, string $comment): string
    {
        $url = "/repos/{$owner}/{$repositoryName}/issues/comments/{$commentId}";

        $response = $this->call(self::METHOD_PATCH, $url, ['Authorization' => "token $this->accessToken"], ['body' => $comment]);

        $responseHeaders = $response['headers'] ?? [];
        $responseHeadersStatusCode = $responseHeaders['status-code'] ?? 0;
        if ($responseHeadersStatusCode >= 400) {
            throw new Exception("Failed to update comment: HTTP {$responseHeadersStatusCode}", $responseHeadersStatusCode);
        }

        $responseBody = $response['body'] ?? [];

        if (!\array_key_exists('id', $responseBody)) {
            throw new Exception('Comment update response is missing comment ID.');
        }

        return (string) ($responseBody['id'] ?? '');
    }

    /**
     * Get user information
     *
     * @param string $username Username to look up
     * @return array<mixed> User information
     */
    public function getUser(string $username): array
    {
        $url = '/users/' . rawurlencode($username);

        $response = $this->call(self::METHOD_GET, $url, ['Authorization' => "token $this->accessToken"]);

        $responseHeaders = $response['headers'] ?? [];
        $responseHeadersStatusCode = $responseHeaders['status-code'] ?? 0;
        if ($responseHeadersStatusCode >= 400) {
            throw new Exception("Failed to get user: HTTP {$responseHeadersStatusCode}", $responseHeadersStatusCode);
        }

        return $response['body'] ?? [];
    }

    protected function getAuthenticatedUserLogin(): string
    {
        $response = $this->call(self::METHOD_GET, '/user', ['Authorization' => "token $this->accessToken"]);

        $responseHeaders = $response['headers'] ?? [];
        $responseHeadersStatusCode = $responseHeaders['status-code'] ?? 0;
        if ($responseHeadersStatusCode >= 400) {
            throw new Exception("Failed to get authenticated user: HTTP {$responseHeadersStatusCode}", $responseHeadersStatusCode);
        }

        $login = $response['body']['login'] ?? '';
        if (empty($login)) {
            throw new Exception('Authenticated user login missing or empty in response');
        }

        return $login;
    }

    public function getEventHeaderName(): string
    {
        return 'x-gitea-event';
    }

    public function getSignatureHeaderName(): string
    {
        return 'x-gitea-signature';
    }

    public function getSupportedWebhookScopes(): array
    {
        return [self::WEBHOOK_SCOPE_REPOSITORY];
    }

    public function getRepositoryUrl(string $owner, string $repositoryName): string
    {
        return "{$this->giteaUrl}/{$owner}/{$repositoryName}";
    }

    public function getOrganizationUrl(string $owner): string
    {
        return "{$this->giteaUrl}/{$owner}";
    }

    public function getBranchUrl(string $owner, string $repositoryName, string $branch): string
    {
        return $this->getRepositoryUrl($owner, $repositoryName) . "/src/branch/{$branch}";
    }

    public function getCommitUrl(string $owner, string $repositoryName, string $commitHash): string
    {
        return $this->getRepositoryUrl($owner, $repositoryName) . "/commit/{$commitHash}";
    }

    public function getFileUrl(string $owner, string $repositoryName, string $reference): string
    {
        // Gitea requires a ref-type qualifier (branch/commit/tag) for a canonical
        // path, which this method's signature doesn't carry; the untyped /src/{ref}
        // form redirects to the correct canonical URL for whichever type it resolves to.
        return $this->getRepositoryUrl($owner, $repositoryName) . "/src/{$reference}";
    }

    public function getOwnerName(string $installationId, ?int $repositoryId = null): string
    {
        if ($repositoryId === null || $repositoryId <= 0) {
            return $this->getAuthenticatedUserLogin();
        }

        $url = "/repositories/{$repositoryId}";

        $response = $this->call(self::METHOD_GET, $url, ['Authorization' => "token $this->accessToken"]);

        $responseHeaders = $response['headers'] ?? [];
        $responseHeadersStatusCode = $responseHeaders['status-code'] ?? 0;

        if ($responseHeadersStatusCode === 404) {
            throw new RepositoryNotFound('Repository not found');
        }

        if ($responseHeadersStatusCode >= 400) {
            throw new Exception("Failed to get repository: HTTP {$responseHeadersStatusCode}", $responseHeadersStatusCode);
        }

        $responseBody = $response['body'] ?? [];
        $owner = $responseBody['owner'] ?? [];

        if (empty($owner['login'])) {
            throw new Exception('Owner login missing or empty in response');
        }

        return $owner['login'];
    }

    public function getPullRequest(string $owner, string $repositoryName, int $pullRequestNumber): array
    {
        $url = "/repos/{$owner}/{$repositoryName}/pulls/{$pullRequestNumber}";

        $response = $this->call(self::METHOD_GET, $url, ['Authorization' => "token $this->accessToken"]);

        $responseHeaders = $response['headers'] ?? [];
        $responseHeadersStatusCode = $responseHeaders['status-code'] ?? 0;
        if ($responseHeadersStatusCode >= 400) {
            throw new Exception("Failed to get pull request: HTTP {$responseHeadersStatusCode}", $responseHeadersStatusCode);
        }

        return $response['body'] ?? [];
    }

    /**
     * Get files changed in a pull request
     *
     * @return array<mixed> List of files changed in the pull request
     */
    public function getPullRequestFiles(string $owner, string $repositoryName, int $pullRequestNumber): array
    {
        $allFiles = [];
        $limit = 30;

        foreach (\range(1, 100) as $currentPage) {
            $url = "/repos/{$owner}/{$repositoryName}/pulls/{$pullRequestNumber}/files?page={$currentPage}&limit={$limit}";

            $response = $this->call(self::METHOD_GET, $url, ['Authorization' => "token $this->accessToken"]);

            $responseHeaders = $response['headers'] ?? [];
            $responseHeadersStatusCode = $responseHeaders['status-code'] ?? 0;
            if ($responseHeadersStatusCode >= 400) {
                throw new Exception("Failed to get pull request files: HTTP {$responseHeadersStatusCode}", $responseHeadersStatusCode);
            }

            $files = $response['body'] ?? [];
            if (!\is_array($files)) {
                throw new Exception("Failed to get pull request files: HTTP {$responseHeadersStatusCode} returned a non-JSON body");
            }

            $allFiles = array_merge($allFiles, $files);

            if (\count($files) < $limit) {
                break;
            }
        }

        return $allFiles;
    }

    public function getPullRequestFromBranch(string $owner, string $repositoryName, string $branch): array
    {

        $url = "/repos/{$owner}/{$repositoryName}/pulls?state=open&head=" . urlencode($branch);

        $response = $this->call(self::METHOD_GET, $url, ['Authorization' => "token $this->accessToken"]);

        $responseHeaders = $response['headers'] ?? [];
        $responseHeadersStatusCode = $responseHeaders['status-code'] ?? 0;
        if ($responseHeadersStatusCode >= 400) {
            throw new Exception("Failed to list pull requests: HTTP {$responseHeadersStatusCode}", $responseHeadersStatusCode);
        }

        $responseBody = $response['body'] ?? [];

        return $responseBody[0] ?? [];
    }

    /**
     * List all branches in a repository
     *
     * @param string $owner Owner of the repository
     * @param string $repositoryName Name of the repository
     * @return array<string> Array of branch names
     */
    public function listBranches(string $owner, string $repositoryName): array
    {
        $allBranches = [];
        $perPage = 50;

        foreach (\range(1, 100) as $currentPage) {
            $url = "/repos/{$owner}/{$repositoryName}/branches?page={$currentPage}&limit={$perPage}";

            $response = $this->call(self::METHOD_GET, $url, ['Authorization' => "token $this->accessToken"], decode: false);

            $responseHeaders = $response['headers'] ?? [];
            $responseHeadersStatusCode = $responseHeaders['status-code'] ?? 0;

            if ($responseHeadersStatusCode === 404) {
                return [];
            }

            if ($responseHeadersStatusCode >= 400) {
                if ($currentPage === 1) {
                    throw new Exception("Failed to list branches: HTTP {$responseHeadersStatusCode}", $responseHeadersStatusCode);
                }
                break;
            }

            $responseBody = json_decode($response['body'] ?? '', true);

            if (!\is_array($responseBody)) {
                break;
            }

            $pageCount = 0;
            foreach ($responseBody as $branch) {
                if (\is_array($branch) && \array_key_exists('name', $branch)) {
                    $allBranches[] = $branch['name'] ?? '';
                    $pageCount++;
                }
            }

            if ($pageCount < $perPage) {
                break;
            }
        }

        return $allBranches;
    }

    /**
     * Lists tags for a given repository, optionally filtered by a glob pattern.
     *
     * @param string $owner Owner of the repository
     * @param string $repositoryName Name of the repository
     * @param string $search Glob pattern (e.g. 'v1.*'); empty returns all tags
     * @return array<string> Array of tag names
     */
    public function listTags(string $owner, string $repositoryName, string $search = ''): array
    {
        $allTags = [];
        $perPage = 50;

        foreach (\range(1, 100) as $currentPage) {
            $url = "/repos/{$owner}/{$repositoryName}/tags?page={$currentPage}&limit={$perPage}";

            $response = $this->call(self::METHOD_GET, $url, ['Authorization' => "token $this->accessToken"], decode: false);

            $responseHeaders = $response['headers'] ?? [];
            $responseHeadersStatusCode = $responseHeaders['status-code'] ?? 0;

            if ($responseHeadersStatusCode === 404) {
                return [];
            }

            if ($responseHeadersStatusCode >= 400) {
                if ($currentPage === 1) {
                    throw new Exception("Failed to list tags: HTTP {$responseHeadersStatusCode}", $responseHeadersStatusCode);
                }
                break;
            }

            $responseBody = json_decode($response['body'] ?? '', true);

            if (!\is_array($responseBody)) {
                break;
            }

            $pageCount = 0;
            foreach ($responseBody as $tag) {
                if (\is_array($tag) && \array_key_exists('name', $tag)) {
                    $allTags[] = $tag['name'] ?? '';
                    $pageCount++;
                }
            }

            if ($pageCount < $perPage) {
                break;
            }
        }

        return $this->matchGlob($allTags, $search);
    }

    /**
     * Get details of a commit using commit hash
     *
     * @param string $owner Owner name of the repository
     * @param string $repositoryName Name of the repository
     * @param string $commitHash SHA of the commit
     * @return array<mixed> Details of the commit
     */
    public function getCommit(string $owner, string $repositoryName, string $commitHash): array
    {
        $url = "/repos/{$owner}/{$repositoryName}/git/commits/{$commitHash}";

        $response = $this->call(self::METHOD_GET, $url, ['Authorization' => "token $this->accessToken"]);

        $responseHeaders = $response['headers'] ?? [];
        $responseHeadersStatusCode = $responseHeaders['status-code'] ?? 0;
        if ($responseHeadersStatusCode === 404) {
            throw new RepositoryNotFound('Commit not found.');
        }
        if ($responseHeadersStatusCode >= 400) {
            throw new Exception('Commit not found or inaccessible.', \is_int($responseHeadersStatusCode) ? $responseHeadersStatusCode : 0);
        }

        $responseBody = $response['body'] ?? [];
        $responseBodyCommit = $responseBody['commit'] ?? [];
        $responseBodyCommitAuthor = $responseBodyCommit['author'] ?? [];
        $responseBodyAuthor = $responseBody['author'] ?? [];

        return [
            'commitAuthor' => $responseBodyCommitAuthor['name'] ?? 'Unknown',
            'commitMessage' => $responseBodyCommit['message'] ?? 'No message',
            'commitAuthorAvatar' => $responseBodyAuthor['avatar_url'] ?? '',
            'commitAuthorUrl' => $responseBodyAuthor['html_url'] ?? '',
            'commitHash' => $responseBody['sha'] ?? '',
            'commitUrl' => $responseBody['html_url'] ?? '',
        ];
    }

    /**
     * Get latest commit of a branch
     *
     * @param string $owner Owner name of the repository
     * @param string $repositoryName Name of the repository
     * @param string $branch Name of the branch
     * @return array<mixed> Details of the commit
     */
    public function getLatestCommit(string $owner, string $repositoryName, string $branch): array
    {
        $query = http_build_query([
            'sha' => $branch,
            'limit' => 1,
        ]);
        $url = "/repos/{$owner}/{$repositoryName}/commits?{$query}";

        $response = $this->call(self::METHOD_GET, $url, ['Authorization' => "token $this->accessToken"]);

        $responseHeaders = $response['headers'] ?? [];
        $responseHeadersStatusCode = $responseHeaders['status-code'] ?? 0;
        if ($responseHeadersStatusCode === 404) {
            throw new RepositoryNotFound("Branch not found: {$branch}");
        }
        if ($responseHeadersStatusCode >= 500) {
            // Some versions answer a missing branch with a server error, so the branch itself is checked.
            $path = \implode('/', \array_map(\rawurlencode(...), \explode('/', $branch)));
            $lookup = $this->call(self::METHOD_GET, "/repos/{$owner}/{$repositoryName}/branches/{$path}", ['Authorization' => "token $this->accessToken"]);
            $lookupHeaders = $lookup['headers'] ?? [];
            if (\is_array($lookupHeaders) && ($lookupHeaders['status-code'] ?? 0) === 404) {
                throw new RepositoryNotFound("Branch not found: {$branch}");
            }
        }
        if ($responseHeadersStatusCode >= 400) {
            throw new Exception("Latest commit response failed with status code {$responseHeadersStatusCode}", $responseHeadersStatusCode);
        }

        $responseBody = $response['body'] ?? [];

        if (empty($responseBody[0] ?? [])) {
            throw new Exception('Latest commit response is missing required information.');
        }

        $responseBodyFirst = $responseBody[0];
        $responseBodyFirstCommit = $responseBodyFirst['commit'] ?? [];
        $responseBodyFirstCommitAuthor = $responseBodyFirstCommit['author'] ?? [];
        $responseBodyFirstAuthor = $responseBodyFirst['author'] ?? [];

        return [
            'commitAuthor' => $responseBodyFirstCommitAuthor['name'] ?? 'Unknown',
            'commitMessage' => $responseBodyFirstCommit['message'] ?? 'No message',
            'commitHash' => $responseBodyFirst['sha'] ?? '',
            'commitUrl' => $responseBodyFirst['html_url'] ?? '',
            'commitAuthorAvatar' => $responseBodyFirstAuthor['avatar_url'] ?? '',
            'commitAuthorUrl' => $responseBodyFirstAuthor['html_url'] ?? '',
        ];
    }

    /**
     * Update commit status
     *
     * @param string $repositoryName Name of the repository
     * @param string $commitHash SHA of the commit
     * @param string $owner Owner of the repository
     * @param string $state Status: success, error, failure, pending, warning
     * @param string $description Status description
     * @param string $target_url Target URL for status
     * @param string $context Status context/identifier
     */
    public function updateCommitStatus(string $repositoryName, string $commitHash, string $owner, string $state, string $description = '', string $target_url = '', string $context = ''): void
    {
        $url = "/repos/{$owner}/{$repositoryName}/statuses/{$commitHash}";

        $body = [
            // A commit status knows no queue or cancellation
            'state' => match ($state) {
                'queued', 'in_progress' => 'pending',
                'cancelled' => 'error',
                default => $state,
            },
        ];

        if ($description !== '' && $description !== '0') {
            $body['description'] = $description;
        }

        if ($target_url !== '' && $target_url !== '0') {
            $body['target_url'] = $target_url;
        }

        if ($context !== '' && $context !== '0') {
            $body['context'] = $context;
        }

        $response = $this->call(self::METHOD_POST, $url, ['Authorization' => "token $this->accessToken"], $body);

        $responseHeaders = $response['headers'] ?? [];
        $responseHeadersStatusCode = $responseHeaders['status-code'] ?? 0;
        if ($responseHeadersStatusCode >= 400) {
            throw new Exception("Failed to update commit status: HTTP {$responseHeadersStatusCode}", $responseHeadersStatusCode);
        }
    }

    /**
         * Generate git clone command
         *
         * @param string $owner Owner of the repository
         * @param string $repositoryName Name of the repository
         * @param string $version Branch name, commit hash, or tag
         * @param string $versionType Type: branch, commit, or tag
         * @param string $directory Directory to clone into
         * @param string $rootDirectory Root directory for sparse checkout
         * @return Command Shell command to execute
         */
    public function generateCloneCommand(string $owner, string $repositoryName, string $version, string $versionType, string $directory, string $rootDirectory): Command
    {
        $cloneUrl = "{$this->giteaUrl}/{$owner}/{$repositoryName}";
        if (isset($this->accessToken) && ($this->accessToken !== '' && $this->accessToken !== '0')) {
            $cloneUrl = str_replace('://', "://{$owner}:{$this->accessToken}@", $this->giteaUrl) . "/{$owner}/{$repositoryName}";
        }

        return $this->cloneCommand($cloneUrl, $version, $versionType, $directory, $rootDirectory);
    }

    /**
     * Parses webhook event payload
     *
     * @param string $event Type of event: push, pull_request, etc
     * @param string $payload The webhook payload received from Gitea
     * @return array<mixed> Parsed payload as an array
     */
    public function getEvents(string $event, string $payload): array
    {
        $payload = json_decode($payload, true);

        if ($payload === null || !\is_array($payload)) {
            throw new Exception('Invalid payload.');
        }

        switch ($event) {
            case 'push':
                $payloadRepository = $payload['repository'] ?? [];
                $payloadRepositoryOwner = $payloadRepository['owner'] ?? [];
                $payloadSender = $payload['sender'] ?? [];
                $payloadHeadCommit = $payload['head_commit'] ?? [];
                $payloadHeadCommitAuthor = $payloadHeadCommit['author'] ?? [];

                $branchCreated = $payload['created'] ?? false;
                $branchDeleted = $payload['deleted'] ?? false;
                $repositoryId = \strval($payloadRepository['id'] ?? '');
                $repositoryName = $payloadRepository['name'] ?? '';
                $ref = \is_string($payload['ref'] ?? null) ? $payload['ref'] : '';
                $branch = str_starts_with($ref, 'refs/heads/') ? substr($ref, \strlen('refs/heads/')) : $ref;
                $repositoryUrl = $payloadRepository['html_url'] ?? '';
                $branchUrl = !empty($repositoryUrl) && !empty($branch) ? $repositoryUrl . '/src/branch/' . $branch : '';
                $commitHash = $payload['after'] ?? '';
                $owner = $payloadRepositoryOwner['login'] ?? '';
                $authorUrl = $payloadSender['html_url'] ?? '';
                $authorAvatarUrl = $payloadSender['avatar_url'] ?? '';
                $headCommitAuthorName = $payloadHeadCommitAuthor['name'] ?? '';
                $headCommitAuthorEmail = $payloadHeadCommitAuthor['email'] ?? '';
                $headCommitMessage = $payloadHeadCommit['message'] ?? '';
                $headCommitUrl = $payloadHeadCommit['url'] ?? '';

                $affectedFiles = [];
                foreach (($payload['commits'] ?? []) as $commit) {
                    foreach (($commit['added'] ?? []) as $added) {
                        $affectedFiles[$added] = true;
                    }

                    foreach (($commit['removed'] ?? []) as $removed) {
                        $affectedFiles[$removed] = true;
                    }

                    foreach (($commit['modified'] ?? []) as $modified) {
                        $affectedFiles[$modified] = true;
                    }
                }

                return [[
                    'branchCreated' => $branchCreated,
                    'branchDeleted' => $branchDeleted,
                    'branch' => $branch,
                    'branchUrl' => $branchUrl,
                    'repositoryId' => $repositoryId,
                    'repositoryName' => $repositoryName,
                    'repositoryUrl' => $repositoryUrl,
                    'installationId' => '',  // Gitea doesn't have installations
                    'commitHash' => $commitHash,
                    'owner' => $owner,
                    'authorUrl' => $authorUrl,
                    'authorAvatarUrl' => $authorAvatarUrl,
                    'headCommitAuthorName' => $headCommitAuthorName,
                    'headCommitAuthorEmail' => $headCommitAuthorEmail,
                    'headCommitMessage' => $headCommitMessage,
                    'headCommitUrl' => $headCommitUrl,
                    'external' => false,
                    'pullRequestNumber' => '',
                    'action' => '',
                    'affectedFiles' => array_keys($affectedFiles),
                ]];

            case 'pull_request':
                $payloadRepository = $payload['repository'] ?? [];
                $payloadRepositoryOwner = $payloadRepository['owner'] ?? [];
                $payloadSender = $payload['sender'] ?? [];
                $payloadPullRequest = $payload['pull_request'] ?? [];
                $payloadPullRequestHead = $payloadPullRequest['head'] ?? [];
                $payloadPullRequestHeadRepo = $payloadPullRequestHead['repo'] ?? [];
                $payloadPullRequestUser = $payloadPullRequest['user'] ?? [];
                $payloadPullRequestBase = $payloadPullRequest['base'] ?? [];

                $repositoryId = \strval($payloadRepository['id'] ?? '');
                $branch = $payloadPullRequestHead['ref'] ?? '';
                $repositoryName = $payloadRepository['name'] ?? '';
                $repositoryUrl = $payloadRepository['html_url'] ?? '';
                $branchUrl = !empty($repositoryUrl) && !empty($branch) ? $repositoryUrl . '/src/branch/' . $branch : '';
                $pullRequestNumber = $payload['number'] ?? '';
                $action = $payload['action'] ?? '';
                $owner = $payloadRepositoryOwner['login'] ?? '';
                $authorUrl = $payloadSender['html_url'] ?? '';
                $authorAvatarUrl = $payloadPullRequestUser['avatar_url'] ?? '';
                $commitHash = $payloadPullRequestHead['sha'] ?? '';
                $headCommitUrl = $repositoryUrl ? $repositoryUrl . '/commit/' . $commitHash : '';

                // Check if PR is from a fork (external)
                $headRepoFullName = $payloadPullRequestHeadRepo['full_name'] ?? '';
                $baseRepoFullName = $payloadRepository['full_name'] ?? '';
                $external = !empty($headRepoFullName) && !empty($baseRepoFullName) && $headRepoFullName !== $baseRepoFullName;

                return [[
                    'branch' => $branch,
                    'branchUrl' => $branchUrl,
                    'repositoryId' => $repositoryId,
                    'repositoryName' => $repositoryName,
                    'repositoryUrl' => $repositoryUrl,
                    'installationId' => '',  // Gitea doesn't have installations
                    'commitHash' => $commitHash,
                    'owner' => $owner,
                    'authorUrl' => $authorUrl,
                    'authorAvatarUrl' => $authorAvatarUrl,
                    'headCommitUrl' => $headCommitUrl,
                    'external' => $external,
                    'pullRequestNumber' => $pullRequestNumber,
                    'pullRequestAuthor' => \is_array($payloadPullRequestUser) ? ($payloadPullRequestUser['login'] ?? '') : '',
                    'action' => $action,
                ]];

            case 'issue_comment':
                return $this->commentEvents($payload);
        }

        return [];
    }

    /**
     * A comment created on a pull request, in the shape GitHub's comment
     * events are reported in. Gitea sends conversation comments and replies
     * in review threads alike, with nothing to tell them apart, so every one
     * is an 'issue' comment here; getReviewCommentThread() finds the thread
     * of one that is a review comment. Comments on issues and edits are left
     * out.
     *
     * @param array<mixed> $payload
     * @return array<array<mixed>>
     */
    private function commentEvents(array $payload): array
    {
        $issue = \is_array($payload['issue'] ?? null) ? $payload['issue'] : [];
        $pullRequest = \is_array($payload['pull_request'] ?? null) ? $payload['pull_request'] : [];
        $comment = \is_array($payload['comment'] ?? null) ? $payload['comment'] : [];
        $repository = \is_array($payload['repository'] ?? null) ? $payload['repository'] : [];
        $user = \is_array($comment['user'] ?? null) ? $comment['user'] : [];

        if (($payload['is_pull'] ?? false) !== true || ($payload['action'] ?? '') !== 'created') {
            return [];
        }

        $pullRequestUser = \is_array($pullRequest['user'] ?? null) ? $pullRequest['user'] : (\is_array($issue['user'] ?? null) ? $issue['user'] : []);
        $owner = \is_array($repository['owner'] ?? null) ? $repository['owner'] : [];
        $number = $issue['number'] ?? ($pullRequest['number'] ?? 0);

        return [[
            'repositoryId' => $this->stringOf($repository['id'] ?? null),
            'repositoryName' => $repository['name'] ?? '',
            'repositoryUrl' => $repository['html_url'] ?? '',
            'owner' => $owner['login'] ?? '',
            'installationId' => '',  // Gitea doesn't have installations
            'pullRequestNumber' => \is_numeric($number) ? (int) $number : 0,
            'pullRequestAuthor' => $pullRequestUser['login'] ?? '',
            'action' => 'created',
            'commentId' => $this->stringOf($comment['id'] ?? null),
            'commentKind' => 'issue',
            'commentThreadId' => '',
            'commentReplyToId' => '',
            'commentBody' => \is_string($comment['body'] ?? null) ? $comment['body'] : '',
            'commentUrl' => \is_string($comment['html_url'] ?? null) ? $comment['html_url'] : '',
            'commentAuthor' => $user['login'] ?? '',
            'commentAuthorId' => $this->stringOf($user['id'] ?? null),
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
     * The thread a review comment belongs to, named by its first comment:
     * Gitea lists a review's comments but not a thread's, so a thread is the
     * comments of submitted reviews on one line of one file, oldest first.
     * Empty when the comment is no review comment, as a conversation
     * comment is not.
     *
     * @throws Exception
     */
    public function getReviewCommentThread(string $owner, string $repositoryName, int $pullRequestNumber, string $commentId): string
    {
        $reviews = [];
        foreach (\range(1, 20) as $page) {
            $response = $this->call(self::METHOD_GET, "/repos/{$owner}/{$repositoryName}/pulls/{$pullRequestNumber}/reviews?limit=50&page={$page}", ['Authorization' => "token $this->accessToken"]);
            $statusCode = $this->statusCodeOf($response);
            if ($statusCode >= 400) {
                throw new Exception("Failed to list reviews: HTTP {$statusCode}", $statusCode);
            }

            $body = $this->bodyOf($response);
            \array_push($reviews, ...$body);
            if (\count($body) < 50) {
                break;
            }
        }

        $threads = [];
        $found = null;
        foreach ($reviews as $review) {
            if (!\is_array($review) || ($review['state'] ?? '') === 'PENDING' || ($review['comments_count'] ?? 1) === 0) {
                continue;
            }

            $response = $this->call(self::METHOD_GET, "/repos/{$owner}/{$repositoryName}/pulls/{$pullRequestNumber}/reviews/" . rawurlencode($this->stringOf($review['id'] ?? null)) . '/comments', ['Authorization' => "token $this->accessToken"]);
            $statusCode = $this->statusCodeOf($response);
            if ($statusCode >= 400) {
                throw new Exception("Failed to list review comments: HTTP {$statusCode}", $statusCode);
            }

            foreach ($this->bodyOf($response) as $comment) {
                if (!\is_array($comment)) {
                    continue;
                }

                $key = $this->stringOf($comment['path'] ?? null) . "\0" . $this->stringOf($comment['position'] ?? null) . "\0" . $this->stringOf($comment['original_position'] ?? null);
                $id = \is_int($comment['id'] ?? null) ? $comment['id'] : 0;
                $threads[$key] = isset($threads[$key]) ? \min($threads[$key], $id) : $id;
                if (\strval($id) === $commentId) {
                    $found = $key;
                }
            }
        }

        return $found === null ? '' : \strval($threads[$found]);
    }

    /**
     * A user's permission on a repository: 'admin' for its owner and admins,
     * 'write', 'read', or empty when they are no collaborator.
     *
     * @throws Exception
     */
    public function getCollaboratorPermission(string $owner, string $repositoryName, string $username): string
    {
        $response = $this->call(self::METHOD_GET, "/repos/{$owner}/{$repositoryName}/collaborators/" . rawurlencode($username) . '/permission', ['Authorization' => "token $this->accessToken"]);

        $statusCode = $this->statusCodeOf($response);
        if ($statusCode === 404 || $statusCode === 403) {
            return '';
        }
        if ($statusCode >= 400) {
            throw new Exception("Failed to get collaborator permission: HTTP {$statusCode}", $statusCode);
        }

        return match ($this->bodyOf($response)['permission'] ?? '') {
            'owner', 'admin' => 'admin',
            'write' => 'write',
            'read' => 'read',
            default => '',
        };
    }

    /**
     * Create a tag in a repository
     *
     * @param string $owner Owner of the repository
     * @param string $repositoryName Name of the repository
     * @param string $tagName Name of the tag (e.g., 'v1.0.0')
     * @param string $target Target commit SHA or branch name
     * @param string $message Tag message (optional)
     * @return array<mixed> Response from API
     */
    public function createTag(string $owner, string $repositoryName, string $tagName, string $target, string $message = ''): array
    {
        $url = "/repos/{$owner}/{$repositoryName}/tags";

        $payload = [
            'tag_name' => $tagName,
            'target' => $target,
        ];

        if ($message !== '' && $message !== '0') {
            $payload['message'] = $message;
        }

        $response = $this->call(
            self::METHOD_POST,
            $url,
            ['Authorization' => "token $this->accessToken"],
            $payload,
        );

        $responseHeaders = $response['headers'] ?? [];
        $responseHeadersStatusCode = $responseHeaders['status-code'] ?? 0;
        if ($responseHeadersStatusCode >= 400) {
            throw new Exception("Failed to create tag {$tagName}: HTTP {$responseHeadersStatusCode}", $responseHeadersStatusCode);
        }

        return $response['body'] ?? [];
    }

    /**
     * Get commit statuses
     *
     * @param string $owner Owner of the repository
     * @param string $repositoryName Name of the repository
     * @param string $commitHash SHA of the commit
     * @return array<mixed> List of commit statuses
     */
    public function getCommitStatuses(string $owner, string $repositoryName, string $commitHash): array
    {
        $url = "/repos/{$owner}/{$repositoryName}/commits/{$commitHash}/statuses";

        $response = $this->call(self::METHOD_GET, $url, ['Authorization' => "token $this->accessToken"]);

        $responseHeaders = $response['headers'] ?? [];
        $responseHeadersStatusCode = $responseHeaders['status-code'] ?? 0;
        if ($responseHeadersStatusCode >= 400) {
            throw new Exception("Failed to get commit statuses: HTTP {$responseHeadersStatusCode}", $responseHeadersStatusCode);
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
                'context' => $status['context'] ?? '',
            ];
        }

        return $statuses;
    }
}
