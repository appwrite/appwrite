<?php

namespace Utopia\VCS\Adapter\Git;

use Ahc\Jwt\JWT;
use Exception;
use Utopia\Cache\Cache;
use Utopia\Console\Command;
use Utopia\VCS\Adapter\Git;
use Utopia\VCS\Exception\FileNotFound;
use Utopia\VCS\Exception\OwnerNotFound;
use Utopia\VCS\Exception\RepositoryNotFound;

class GitHub extends Git
{
    public const EVENT_PUSH = 'push';

    public const EVENT_PULL_REQUEST = 'pull_request';

    public const EVENT_INSTALLATION = 'installation';

    public const EVENT_INSTALLATION_REPOSITORIES = 'installation_repositories';

    public const EVENT_ISSUE_COMMENT = 'issue_comment';

    public const EVENT_PULL_REQUEST_REVIEW_COMMENT = 'pull_request_review_comment';

    public const CONTENTS_DIRECTORY = 'dir';

    public const CONTENTS_FILE = 'file';

    /**
     * GitHub App JWT expiry in seconds. GitHub allows a maximum of 10 minutes;
     * we use 9 minutes to leave a 1-minute safety margin for clock drift.
     *
     * @see https://docs.github.com/en/apps/creating-github-apps/authenticating-with-a-github-app/generating-a-json-web-token-jwt-for-a-github-app
     * "The time must be no more than 10 minutes into the future."
     */
    public const GITHUB_APP_JWT_EXPIRY = 60 * 9;

    protected const string APP_JWT_ALGORITHM = 'RS256';

    #[\Override]
    protected string $endpoint = 'https://api.github.com';

    #[\Override]
    protected string $accessToken = '';

    protected string $jwtToken;

    protected string $installationId;

    /**
     * Owners by installation ID. Looking one up counts against the rate limit all installations of the app share.
     *
     * @var array<string, string>
     */
    private array $owners = [];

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

    /**
     * Get Adapter Name
     */
    public function getName(): string
    {
        return 'github';
    }

    /**
     * GitHub Initialisation with access token generation.
     */
    public function initializeVariables(string $installationId, string $privateKey, ?string $appId = null, ?string $accessToken = null, ?string $refreshToken = null): void
    {
        $this->installationId = $installationId;
        $this->owners = [];

        // Cache for 1 minute less than the JWT expiry so we refresh before the token actually expires.
        $response = $this->cache->load($installationId, self::GITHUB_APP_JWT_EXPIRY - 60);
        if ($response == false) {
            $this->generateAccessToken($privateKey, $appId);

            $tokens = json_encode(['accessToken' => $this->accessToken]) ?: '{}';

            $this->cache->save($installationId, $tokens, ttl: self::GITHUB_APP_JWT_EXPIRY - 60);
        } else {
            $parsed = json_decode((string) $response, true);
            // The app JWT acts for every installation, so it is signed again and never cached
            $this->jwtToken = $this->generateAppJwt($privateKey, $appId);
            $this->accessToken = $parsed['accessToken'] ?? '';
        }
    }

    /**
     * Create new repository
     *
     * @return array<mixed> Details of new repository
     */
    public function createRepository(string $owner, string $repositoryName, bool $private): array
    {
        $url = "/orgs/{$owner}/repos";

        $response = $this->call(self::METHOD_POST, $url, ['Authorization' => "Bearer $this->accessToken"], [
            'name' => $repositoryName,
            'private' => $private,
        ]);

        $responseHeaders = $response['headers'] ?? [];
        $statusCode = $responseHeaders['status-code'] ?? 0;
        if ($statusCode >= 400) {
            throw new Exception("Creating repository {$repositoryName} failed with status code {$statusCode}", $statusCode);
        }

        return $response['body'] ?? [];
    }
    /**
     * Create a pull request
     *
     * @param  string  $owner  Owner of the repository
     * @param  string  $repositoryName  Name of the repository
     * @param  string  $title  PR title
     * @param  string  $head  Source branch
     * @param  string  $base  Target branch
     * @param  string  $body  PR description (optional)
     * @return array<mixed> Created PR details
     */
    public function createPullRequest(string $owner, string $repositoryName, string $title, string $head, string $base, string $body = ''): array
    {
        throw new Exception('Not implemented');
    }

    /**
     * Create a webhook on a repository
     */
    public function createWebhook(string $owner, string $repositoryName, string $url, string $secret, array $events = ['push', 'pull_request']): int
    {
        $response = $this->call(
            self::METHOD_POST,
            "/repos/{$owner}/{$repositoryName}/hooks",
            ['Authorization' => "Bearer $this->accessToken"],
            [
                'name' => 'web',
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

        $id = $response['body']['id'] ?? null;
        if ($id === null) {
            throw new Exception('Webhook created but response did not include an id');
        }

        return (int) $id;
    }

    /**
     * Create a file in a repository
     *
     * @param  string  $owner  Owner of the repository
     * @param  string  $repositoryName  Name of the repository
     * @param  string  $filepath  Path where file should be created
     * @param  string  $content  Content of the file
     * @param  string  $message  Commit message
     * @param  string  $branch  Branch to create file on (optional)
     * @return array<mixed> Response from API
     */
    public function createFile(string $owner, string $repositoryName, string $filepath, string $content, string $message = 'Add file', string $branch = ''): array
    {
        $url = "/repos/{$owner}/{$repositoryName}/contents/{$filepath}";

        $payload = [
            'message' => $message,
            'content' => base64_encode($content),
        ];

        // GitHub supports branch parameter
        if ($branch !== '' && $branch !== '0') {
            $payload['branch'] = $branch;
        }

        $response = $this->call(
            self::METHOD_PUT,
            $url,
            ['Authorization' => "Bearer $this->accessToken"],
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
        $latestCommit = $this->getLatestCommit($owner, $repositoryName, $oldBranchName);
        $sha = $latestCommit['commitHash'];

        $response = $this->call(self::METHOD_POST, "/repos/$owner/$repositoryName/git/refs", ['Authorization' => "Bearer $this->accessToken"], [
            'ref' => "refs/heads/$newBranchName",
            'sha' => $sha,
        ]);

        return $response['body'] ?? [];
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
        $url = '/app/installations/' . $this->installationId;
        $response = $this->call(self::METHOD_GET, $url, ['Authorization' => "Bearer $this->jwtToken"]);
        $responseBody = $response['body'] ?? [];
        return ($responseBody['repository_selection'] ?? '') === 'all';
    }

    /**
     * Search repositories for GitHub App
     * @param string $owner Name of user or org
     * @param int $page page number
     * @param int $per_page number of results per page
     * @param string $search Query to be searched to filter repo names
     * @return array<mixed>
     *
     * @throws Exception
     */
    public function searchRepositories(string $owner, int $page, int $per_page, string $search = ''): array
    {
        // Installation has access to all repositories, use the search API which supports filtering.
        if ($this->hasAccessToAllRepositories()) {
            $url = '/search/repositories';

            $response = $this->call(self::METHOD_GET, $url, ['Authorization' => "Bearer $this->accessToken"], [
                'q' => "{$search} user:{$owner} fork:true",
                'page' => $page,
                'per_page' => $per_page,
                'sort' => 'updated',
            ]);
            $responseHeaders = $response['headers'] ?? [];
            $statusCode = $responseHeaders['status-code'] ?? 0;

            if ($statusCode !== 422) {
                if ($statusCode >= 400) {
                    throw new Exception("Failed to search repositories: HTTP {$statusCode}", $statusCode);
                }

                $responseBody = $response['body'] ?? [];

                return [
                    'items' => $responseBody['items'] ?? [],
                    'total' => $responseBody['total_count'] ?? 0,
                ];
            }

            // Private profiles cannot be searched, but their installation can
            // still list repositories. Keep unknown owners returning no results.
            if (strcasecmp($owner, $this->getOwnerName($this->installationId)) !== 0) {
                return ['items' => [], 'total' => 0];
            }
        }

        // Restricted installations and unsearchable owners use the installation API.
        $url = '/installation/repositories';
        $repositories = [];

        // When no search query is provided, delegate pagination to the GitHub API.
        if ($search === '') {
            $response = $this->call(self::METHOD_GET, $url, ['Authorization' => "Bearer $this->accessToken"], [
                'page' => $page,
                'per_page' => $per_page,
            ]);

            $responseHeaders = $response['headers'] ?? [];
            $statusCode = $responseHeaders['status-code'] ?? 0;
            if ($statusCode >= 400) {
                throw new Exception("Failed to list installation repositories: HTTP {$statusCode}", $statusCode);
            }

            $responseBody = $response['body'] ?? [];

            return [
                'items' => $responseBody['repositories'] ?? [],
                'total' => $responseBody['total_count'] ?? 0,
            ];
        }

        // When search query is provided, fetch all repositories accessible by the installation and filter them locally.
        $currentPage = 1;
        while (true) {
            $response = $this->call(self::METHOD_GET, $url, ['Authorization' => "Bearer $this->accessToken"], [
                'page' => $currentPage,
                'per_page' => 100, // Maximum allowed by GitHub API
            ]);

            $responseHeaders = $response['headers'] ?? [];
            $statusCode = $responseHeaders['status-code'] ?? 0;
            if ($statusCode >= 400) {
                throw new Exception("Failed to list installation repositories: HTTP {$statusCode}", $statusCode);
            }

            $responseBody = $response['body'] ?? [];

            // Filter repositories to only include those that match the search query.
            $filteredRepositories = array_filter($responseBody['repositories'] ?? [], fn (array $repo): bool => stripos($repo['name'] ?? '', $search) !== false);

            // Merge with result so far.
            $repositories = array_merge($repositories, $filteredRepositories);

            // If less than 100 repositories are returned, we have fetched all repositories.
            if (\count($responseBody['repositories'] ?? []) < 100) {
                break;
            }

            // Increment page number to fetch next page.
            $currentPage++;
        }

        $repositoriesInRequestedPage = \array_slice($repositories, ($page - 1) * $per_page, $per_page);

        return [
            'items' => $repositoriesInRequestedPage,
            'total' => \count($repositories),
        ];
    }

    /**
     * How many repositories the installation covers, as its own token lists them.
     *
     * @throws Exception
     */
    public function getInstallationRepositoryCount(): int
    {
        $response = $this->call(self::METHOD_GET, '/installation/repositories', ['Authorization' => "Bearer $this->accessToken"], [
            'per_page' => 1,
        ]);

        $responseHeaders = $response['headers'] ?? [];
        $statusCode = \is_array($responseHeaders) ? ($responseHeaders['status-code'] ?? 0) : 0;
        $statusCode = \is_int($statusCode) ? $statusCode : 0;
        $responseBody = $response['body'] ?? [];

        if ($statusCode >= 400 || !\is_array($responseBody) || !\is_int($responseBody['total_count'] ?? null)) {
            throw new Exception("Failed to count installation repositories: HTTP {$statusCode}", $statusCode);
        }

        return $responseBody['total_count'];
    }

    public function getInstallationRepository(string $repositoryName): array
    {
        $currentPage = 1;
        $perPage = 100;
        $url = '/installation/repositories';

        // No page cap: a selected repository past any cap would be reported as not selected
        while (true) {
            $response = $this->call(self::METHOD_GET, $url, ['Authorization' => "Bearer $this->accessToken"], [
                'page' => $currentPage,
                'per_page' => $perPage,
            ]);

            $responseBody = $response['body'] ?? [];

            if (!\array_key_exists('repositories', $responseBody)) {
                throw new Exception('Repositories list missing in the response.');
            }

            foreach (($responseBody['repositories'] ?? []) as $repo) {
                if (strtolower($repo['name'] ?? '') === strtolower($repositoryName)) {
                    return $repo;
                }
            }

            if (\count($responseBody['repositories'] ?? []) < $perPage) {
                break;
            }

            $currentPage++;
        }

        throw new RepositoryNotFound('Repository not found.');
    }

    /**
     * Get GitHub repository
     *
     * @return array<mixed>
     *
     * @throws Exception
     */
    public function getRepository(string $owner, string $repositoryName): array
    {
        $url = "/repos/{$owner}/{$repositoryName}";
        $response = $this->call(self::METHOD_GET, $url, ['Authorization' => "Bearer $this->accessToken"]);

        $responseHeaders = $response['headers'] ?? [];
        $responseHeadersStatusCode = $responseHeaders['status-code'] ?? 0;
        if ($responseHeadersStatusCode === 404 || $responseHeadersStatusCode === 422) {
            throw new RepositoryNotFound('Repository not found.');
        }

        return $response['body'] ?? [];
    }

    /**
     * Fetches repository name using repository id
     *
     * @param  string  $repositoryId ID of GitHub Repository
     * @return string name of GitHub repository
     */
    public function getRepositoryName(string $repositoryId): string
    {
        $url = '/repositories/' . $this->encodeRepositoryId($repositoryId);
        $response = $this->call(self::METHOD_GET, $url, ['Authorization' => "Bearer $this->accessToken"]);

        $responseBody = $response['body'] ?? [];

        if (!\array_key_exists('name', $responseBody)) {
            throw new RepositoryNotFound('Repository not found');
        }

        return $responseBody['name'] ?? '';
    }

    /**
     * Get repository tree
     *
     * @param string $owner Owner name of the repository
     * @param string $repositoryName Name of the GitHub repository
     * @param string $branch Name of the branch
     * @param bool $recursive Whether to fetch the tree recursively
     * @return array<string> List of files in the repository
     */
    public function getRepositoryTree(string $owner, string $repositoryName, string $branch, bool $recursive = false): array
    {
        // if recursive is true, add optional query param to url
        $url = "/repos/$owner/$repositoryName/git/trees/" . $this->encodeReference($branch) . ($recursive ? '?recursive=1' : '');
        $response = $this->call(self::METHOD_GET, $url, ['Authorization' => "Bearer $this->accessToken"]);

        $responseHeaders = $response['headers'] ?? [];
        $responseHeadersStatusCode = $responseHeaders['status-code'] ?? 0;
        if ($responseHeadersStatusCode == 404) {
            return [];
        }

        $responseBody = $response['body'] ?? [];

        return array_column($responseBody['tree'] ?? [], 'path');
    }

    /**
     * Get repository languages
     *
     * @param  string  $owner Owner name of the repository
     * @param  string  $repositoryName Name of the GitHub repository
     * @return array<mixed> List of repository languages
     */
    public function listRepositoryLanguages(string $owner, string $repositoryName): array
    {
        $url = "/repos/$owner/$repositoryName/languages";

        $response = $this->call(self::METHOD_GET, $url, ['Authorization' => "Bearer $this->accessToken"]);

        $responseBody = $response['body'] ?? [];

        if (!empty($responseBody)) {
            return array_keys($responseBody);
        }

        return [];
    }

    /**
     * Get contents of the specified file.
     *
     * @param  string  $owner Owner name
     * @param  string  $repositoryName Name of the repository
     * @param  string  $path Path to the file
     * @param  string  $ref The name of the commit/branch/tag
     * @return array<string, mixed> File details
     */
    public function getRepositoryContent(string $owner, string $repositoryName, string $path, string $ref = ''): array
    {
        $url = "/repos/$owner/$repositoryName/contents/" . $this->encodeRepositoryPath($path);
        if ($ref !== '' && $ref !== '0') {
            $url .= '?ref=' . rawurlencode($ref);
        }

        $response = $this->call(self::METHOD_GET, $url, ['Authorization' => "Bearer $this->accessToken"]);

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

    /**
     * List contents of the specified root directory.
     *
     * @param  string  $owner Owner name of the repository
     * @param  string  $repositoryName Name of the GitHub repository
     * @param  string  $path Path to list contents from
     * @param  string  $ref The name of the commit/branch/tag
     * @return array<mixed> List of contents at the specified path
     */
    public function listRepositoryContents(string $owner, string $repositoryName, string $path = '', string $ref = ''): array
    {
        try {
            $path = $this->encodeRepositoryPath($path);
        } catch (FileNotFound) {
            return [];
        }

        $url = "/repos/$owner/$repositoryName/contents";
        if ($path !== '' && $path !== '0') {
            $url .= "/$path";
        }
        if ($ref !== '' && $ref !== '0') {
            $url .= '?ref=' . rawurlencode($ref);
        }

        $response = $this->call(self::METHOD_GET, $url, ['Authorization' => "Bearer $this->accessToken"]);

        $responseHeaders = $response['headers'] ?? [];
        $responseHeadersStatusCode = $responseHeaders['status-code'] ?? 0;
        if ($responseHeadersStatusCode == 404) {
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

        $response = $this->call(self::METHOD_DELETE, $url, ['Authorization' => "Bearer $this->accessToken"]);

        $responseHeaders = $response['headers'] ?? [];
        $responseHeadersStatusCode = $responseHeaders['status-code'] ?? 0;
        if ($responseHeadersStatusCode >= 400) {
            throw new Exception("Deleting repository $repositoryName failed with status code $responseHeadersStatusCode", $responseHeadersStatusCode);
        }
        return true;
    }

    /**
     * Add Comment to Pull Request
     *
     *
     * @throws Exception
     */
    public function createComment(string $owner, string $repositoryName, int $pullRequestNumber, string $comment): string
    {
        $url = '/repos/' . $owner . '/' . $repositoryName . '/issues/' . $pullRequestNumber . '/comments';

        $response = $this->call(self::METHOD_POST, $url, ['Authorization' => "Bearer $this->accessToken"], ['body' => $comment]);

        $responseBody = $response['body'] ?? [];

        if (!\array_key_exists('id', $responseBody)) {
            throw new Exception('Comment creation response is missing comment ID.');
        }

        return $responseBody['id'] ?? '';
    }

    /**
     * Get Comment of Pull Request
     *
     * @param string $owner       The owner of the repository
     * @param string $repositoryName    The name of the repository
     * @param string $commentId   The ID of the comment to retrieve
     * @return string              The retrieved comment
     *
     * @throws Exception
     */
    public function getComment(string $owner, string $repositoryName, string $commentId): string
    {
        $url = '/repos/' . $owner . '/' . $repositoryName . '/issues/comments/' . $commentId;

        $response = $this->call(self::METHOD_GET, $url, ['Authorization' => "Bearer $this->accessToken"]);

        $responseBody = $response['body'] ?? [];

        return $responseBody['body'] ?? '';
    }

    /**
     * Update Pull Request Comment
     *
     * @param string $owner      The owner of the repository
     * @param string $repositoryName   The name of the repository
     * @param string $commentId  The ID of the comment to update
     * @param string $comment    The updated comment content
     * @return string            The ID of the updated comment
     *
     * @throws Exception
     */
    public function updateComment(string $owner, string $repositoryName, string $commentId, string $comment): string
    {
        $url = '/repos/' . $owner . '/' . $repositoryName . '/issues/comments/' . $commentId;

        $response = $this->call(self::METHOD_PATCH, $url, ['Authorization' => "Bearer $this->accessToken"], ['body' => $comment]);

        $responseBody = $response['body'] ?? [];

        if (!\array_key_exists('id', $responseBody)) {
            throw new Exception('Comment update response is missing comment ID.');
        }

        return $responseBody['id'] ?? '';
    }

    /**
     * Generate Access Token
     */
    protected function generateAccessToken(string $privateKey, ?string $appId): void
    {
        $this->jwtToken = $this->generateAppJwt($privateKey, $appId);
        $response = $this->call(self::METHOD_POST, '/app/installations/' . $this->installationId . '/access_tokens', ['Authorization' => 'Bearer ' . $this->jwtToken]);
        $responseBody = $response['body'] ?? [];
        $statusCode = $response['headers']['status-code'] ?? 0;
        if (!\array_key_exists('token', $responseBody)) {
            $safeBody = json_encode(array_intersect_key($responseBody, array_flip(['message', 'documentation_url'])));
            throw new Exception('Failed to retrieve access token from GitHub API. Status: ' . $statusCode . '. Response: ' . $safeBody, $statusCode);
        }
        $this->accessToken = $responseBody['token'] ?? '';
    }

    /**
     * Signs the JWT that authenticates as the GitHub App itself.
     */
    protected function generateAppJwt(string $privateKey, ?string $appId): string
    {
        // Some env files can't hold a multiline PEM, so also accept it base64-encoded or with escaped newlines.
        // Strict decoding rejects the '-' in a raw PEM, so a working key is never decoded.
        $decoded = base64_decode($privateKey, true);
        if ($decoded !== false && str_contains($decoded, '-----BEGIN')) {
            $privateKey = $decoded;
        }
        if (str_contains($privateKey, '-----BEGIN')) {
            $privateKey = str_replace('\n', "\n", $privateKey);
        }

        // adhocore/jwt treats a string key as a file path, so it must receive the parsed key object
        $privateKeyObj = openssl_pkey_get_private($privateKey);
        if ($privateKeyObj === false) {
            throw new Exception('Failed to read the GitHub App private key');
        }

        $iat = time();
        $exp = $iat + self::GITHUB_APP_JWT_EXPIRY;
        $payload = [
            'iat' => $iat,
            'exp' => $exp,
            // GitHub 401s a numeric App ID encoded as a JSON string.
            'iss' => \is_string($appId) && ctype_digit($appId) ? (int) $appId : $appId,
        ];

        $jwt = new JWT($privateKeyObj, self::APP_JWT_ALGORITHM);

        return $jwt->encode($payload);
    }

    /**
     * Create an installation access token for a service that acts on the installation's
     * repositories itself, limited to the given repositories and permissions when any are named.
     *
     * @param array<int> $repositoryIds
     * @param array<string, string> $permissions GitHub permission name to access level, such as ['contents' => 'read']
     * @return array{token: string, expiresAt: string}
     *
     * @throws Exception
     */
    public function createAccessToken(array $repositoryIds = [], array $permissions = []): array
    {
        $params = [];
        if ($repositoryIds !== []) {
            $params['repository_ids'] = $repositoryIds;
        }
        if ($permissions !== []) {
            $params['permissions'] = $permissions;
        }

        $response = $this->call(self::METHOD_POST, '/app/installations/' . $this->installationId . '/access_tokens', ['Authorization' => 'Bearer ' . $this->jwtToken], $params);
        $responseBody = $response['body'] ?? [];
        $responseHeaders = $response['headers'] ?? [];
        $statusCode = \is_array($responseHeaders) ? ($responseHeaders['status-code'] ?? 0) : 0;
        $statusCode = \is_int($statusCode) ? $statusCode : 0;

        if (!\is_array($responseBody) || !\is_string($responseBody['token'] ?? null) || !\is_string($responseBody['expires_at'] ?? null)) {
            $safeBody = \is_array($responseBody) ? json_encode(array_intersect_key($responseBody, array_flip(['message', 'documentation_url']))) : '';
            throw new Exception('Failed to create access token from GitHub API. Status: ' . $statusCode . '. Response: ' . $safeBody, $statusCode);
        }

        return [
            'token' => $responseBody['token'],
            'expiresAt' => $responseBody['expires_at'],
        ];
    }

    /**
     * Get user
     *
     * @return array<mixed>
     *
     * @throws Exception
     */
    public function getUser(string $username): array
    {
        return $this->call(self::METHOD_GET, '/users/' . $username);
    }

    /**
     * Get owner name of the GitHub installation
     *
     * @param string $installationId GitHub App installation ID
     * @param int|null $repositoryId Not used by GitHub (parameter exists for this adapter compatibility)
     * @return string Owner login/username
     */
    public function getOwnerName(string $installationId, ?int $repositoryId = null): string
    {
        if (isset($this->owners[$installationId])) {
            return $this->owners[$installationId];
        }

        // GitHub doesn't use $repositoryId - only installationId
        $url = '/app/installations/' . $installationId;
        $response = $this->call(self::METHOD_GET, $url, ['Authorization' => "Bearer $this->jwtToken"]);

        // Only a missing installation is permanent; rate limits and server errors stay retryable failures
        $responseHeaders = $response['headers'] ?? [];
        $statusCode = \is_array($responseHeaders) ? ($responseHeaders['status-code'] ?? 0) : 0;
        $statusCode = \is_int($statusCode) ? $statusCode : 0;
        if ($statusCode === 404) {
            throw new OwnerNotFound("Installation '{$installationId}' was not found.");
        }

        $responseBody = $response['body'] ?? [];
        $account = \is_array($responseBody) ? ($responseBody['account'] ?? []) : [];
        $owner = \is_array($account) ? ($account['login'] ?? null) : null;

        if (!\is_string($owner)) {
            $message = \is_array($responseBody) && \is_string($responseBody['message'] ?? null) ? $responseBody['message'] : '';
            throw new Exception("Owner name retrieval response is missing account login. Status: {$statusCode}. Response: {$message}", $statusCode);
        }

        return $this->owners[$installationId] = $owner;
    }

    /**
     * Get Pull Request
     *
     * @return array<mixed> The retrieved pull request
     */
    public function getPullRequest(string $owner, string $repositoryName, int $pullRequestNumber): array
    {
        $url = "/repos/{$owner}/{$repositoryName}/pulls/{$pullRequestNumber}";

        $response = $this->call(self::METHOD_GET, $url, ['Authorization' => "Bearer $this->accessToken"]);

        $responseHeaders = $response['headers'] ?? [];
        $statusCode = $responseHeaders['status-code'] ?? 0;
        if ($statusCode >= 400) {
            throw new Exception("Failed to get pull request: HTTP {$statusCode}", $statusCode);
        }

        return $response['body'] ?? [];
    }

    /**
     * Get a user's permission on a repository
     *
     * @return string admin, write, read or none; none also for a user GitHub does not know
     *
     * @throws Exception
     */
    public function getCollaboratorPermission(string $owner, string $repositoryName, string $username): string
    {
        $url = "/repos/{$owner}/{$repositoryName}/collaborators/{$username}/permission";

        $response = $this->call(self::METHOD_GET, $url, ['Authorization' => "Bearer $this->accessToken"]);

        $responseHeaders = $response['headers'] ?? [];
        $statusCode = \is_array($responseHeaders) ? ($responseHeaders['status-code'] ?? 0) : 0;
        $statusCode = \is_int($statusCode) ? $statusCode : 0;
        if ($statusCode === 404) {
            return 'none';
        }
        if ($statusCode >= 400) {
            throw new Exception('Failed to get collaborator permission: HTTP ' . $statusCode, $statusCode);
        }

        $body = $response['body'] ?? [];
        $permission = \is_array($body) ? ($body['permission'] ?? 'none') : 'none';

        return \is_string($permission) ? $permission : 'none';
    }

    /**
     * Get files changed in a pull request
     *
     * @return array<mixed> List of files changed in the pull request
     */
    public function getPullRequestFiles(string $owner, string $repositoryName, int $pullRequestNumber): array
    {
        $allFiles = [];
        $perPage = 100;
        $currentPage = 1;

        while (true) {
            $url = "/repos/{$owner}/{$repositoryName}/pulls/{$pullRequestNumber}/files";

            $response = $this->call(self::METHOD_GET, $url, ['Authorization' => "Bearer $this->accessToken"], [
                'per_page' => $perPage,
                'page' => $currentPage,
            ]);

            $statusCode = $response['headers']['status-code'] ?? 0;
            if ($statusCode >= 400) {
                throw new Exception("Failed to get pull request files: HTTP {$statusCode}", $statusCode);
            }

            $files = $response['body'] ?? [];
            if (!\is_array($files)) {
                throw new Exception("Failed to get pull request files: HTTP {$statusCode} returned a non-JSON body");
            }

            $allFiles = array_merge($allFiles, $files);

            if (\count($files) < $perPage) {
                break;
            }

            $currentPage++;
        }

        return $allFiles;
    }

    /**
     * Get latest opened pull request with specific base branch
     * @return array<mixed>
     */
    public function getPullRequestFromBranch(string $owner, string $repositoryName, string $branch): array
    {
        $head = "{$owner}:{$branch}";
        $url = "/repos/{$owner}/{$repositoryName}/pulls?head={$head}&state=open&sort=updated&per_page=1";

        $response = $this->call(self::METHOD_GET, $url, ['Authorization' => "Bearer $this->accessToken"]);

        $responseBody = $response['body'] ?? [];

        return $responseBody[0] ?? [];
    }

    /**
     * Lists branches for a given repository, optionally filtered by a search prefix.
     *
     * When $search is provided, uses GET /repos/{owner}/{repo}/git/matching-refs/heads/{prefix}
     * to perform server-side prefix filtering. This endpoint ignores per_page/page params and
     * always returns all matching refs in one call; results are then paginated client-side.
     * When $search is empty, uses GET /repos/{owner}/{repo}/branches with GitHub's native pagination.
     *
     * @param  int  $perPage Clamped to [1, 100]
     * @param  int  $page Page number (1-based)
     * @param  string  $search Prefix filter; empty returns all branches
     * @return array<string> List of branch names
     */
    public function listBranches(string $owner, string $repositoryName, int $perPage = 100, int $page = 1, string $search = ''): array
    {
        $perPage = min(max($perPage, 1), 100);

        if ($search !== '') {
            $url = "/repos/$owner/$repositoryName/git/matching-refs/heads/" . str_replace('%2F', '/', rawurlencode($search));
            $response = $this->call(self::METHOD_GET, $url, ['Authorization' => "Bearer $this->accessToken"]);

            $statusCode = $response['headers']['status-code'] ?? 0;
            $responseBody = $response['body'] ?? [];

            if ($statusCode < 200 || $statusCode >= 300 || !\is_array($responseBody)) {
                return [];
            }

            $branches = array_map(fn (array $ref): string|array => str_replace('refs/heads/', '', $ref['ref'] ?? ''), $responseBody);
            $offset = ($page - 1) * $perPage;

            return array_values(\array_slice($branches, $offset, $perPage));
        }

        $url = "/repos/$owner/$repositoryName/branches";
        $response = $this->call(self::METHOD_GET, $url, ['Authorization' => "Bearer $this->accessToken"], [
            'page' => $page,
            'per_page' => $perPage,
        ]);

        $statusCode = $response['headers']['status-code'] ?? 0;
        $responseBody = $response['body'] ?? [];

        if ($statusCode < 200 || $statusCode >= 300 || !\is_array($responseBody)) {
            return [];
        }

        return array_values(array_map(fn (array $branch) => $branch['name'] ?? '', $responseBody));
    }

    /**
     * Lists tags for a given repository, optionally filtered by a glob pattern.
     *
     * Uses GET /repos/{owner}/{repo}/git/matching-refs/tags to fetch every tag ref
     * in a single call, then filters client-side with the glob pattern.
     *
     * @param  string  $search Glob pattern (e.g. 'v1.*'); empty returns all tags
     * @return array<string> List of tag names
     */
    public function listTags(string $owner, string $repositoryName, string $search = ''): array
    {
        $url = "/repos/$owner/$repositoryName/git/matching-refs/tags/";
        $headers = $this->accessToken === '' || $this->accessToken === '0' ? [] : ['Authorization' => "Bearer $this->accessToken"];
        $response = $this->call(self::METHOD_GET, $url, $headers);

        $statusCode = $response['headers']['status-code'] ?? 0;
        $responseBody = $response['body'] ?? [];

        if ($statusCode < 200 || $statusCode >= 300 || !\is_array($responseBody)) {
            return [];
        }

        $tags = array_map(fn (array $ref): string|array => str_replace('refs/tags/', '', $ref['ref'] ?? ''), $responseBody);

        return $this->matchGlob($tags, $search);
    }

    /**
     * Get details of a commit using commit hash
     *
     * @param  string  $owner Owner name of the repository
     * @param  string  $repositoryName Name of the GitHub repository
     * @param  string  $commitHash SHA of the commit
     * @return array<mixed> Details of the commit
     */
    public function getCommit(string $owner, string $repositoryName, string $commitHash): array
    {
        $url = "/repos/$owner/$repositoryName/commits/" . $this->encodeReference($commitHash);

        $response = $this->call(self::METHOD_GET, $url, ['Authorization' => "Bearer $this->accessToken"]);

        $responseHeaders = $response['headers'] ?? [];
        $responseHeadersStatusCode = $responseHeaders['status-code'] ?? 0;
        if ($responseHeadersStatusCode === 404) {
            throw new RepositoryNotFound('Commit not found.');
        }
        if ($responseHeadersStatusCode === 422) {
            throw new Exception('Commit not found or inaccessible.');
        }

        $responseBody = $response['body'] ?? [];
        $responseBodyAuthor = $responseBody['author'] ?? [];
        $responseBodyCommit = $responseBody['commit'] ?? [];
        $responseBodyCommitAuthor = $responseBodyCommit['author'] ?? [];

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
     * @param  string  $owner Owner name of the repository
     * @param  string  $repositoryName Name of the GitHub repository
     * @param  string  $branch Name of the branch
     * @return array<mixed> Details of the commit
     */
    public function getLatestCommit(string $owner, string $repositoryName, string $branch): array
    {
        $url = "/repos/$owner/$repositoryName/commits/" . $this->encodeReference($branch) . '?per_page=1';

        $response = $this->call(self::METHOD_GET, $url, ['Authorization' => "Bearer $this->accessToken"]);

        $responseHeaders = $response['headers'] ?? [];
        $responseHeadersStatusCode = $responseHeaders['status-code'] ?? 0;
        if ($responseHeadersStatusCode === 404) {
            throw new RepositoryNotFound("Branch not found: {$branch}");
        }
        if ($responseHeadersStatusCode >= 400) {
            throw new Exception("Failed to get latest commit: HTTP {$responseHeadersStatusCode}", $responseHeadersStatusCode);
        }

        $responseBody = $response['body'] ?? [];
        $responseBodyCommit = $responseBody['commit'] ?? [];
        $responseBodyCommitAuthor = $responseBodyCommit['author'] ?? [];
        $responseBodyAuthor = \is_array($responseBody['author'] ?? null) ? $responseBody['author'] : [];

        return [
            'commitAuthor' => $responseBodyCommitAuthor['name'] ?? '',
            'commitMessage' => $responseBodyCommit['message'] ?? '',
            'commitHash' => $responseBody['sha'] ?? '',
            'commitUrl' => $responseBody['html_url'] ?? '',
            'commitAuthorAvatar' => $responseBodyAuthor['avatar_url'] ?? '',
            'commitAuthorUrl' => $responseBodyAuthor['html_url'] ?? '',
        ];
    }

    /**
     * Get a short-lived presigned URL to download the repository archive.
     *
     * GitHub answers its tarball/zipball endpoints with a temporary redirect to a
     * signed codeload URL. We capture that URL instead of following the redirect,
     * so callers can download the archive directly without proxying the token.
     *
     * @param  string  $owner Owner name of the repository
     * @param  string  $repositoryName Name of the repository
     * @param  string  $ref Branch, tag or commit to download (defaults to the default branch)
     * @param  string  $format Archive format: 'tarball' or 'zipball'
     * @return string Presigned download URL
     */
    public function getRepositoryPresignedUrl(string $owner, string $repositoryName, string $ref = '', string $format = 'tarball'): string
    {
        if (!\in_array($format, ['tarball', 'zipball'], true)) {
            throw new Exception("Invalid archive format: {$format}. Use 'tarball' or 'zipball'.");
        }

        $url = "/repos/$owner/$repositoryName/$format";
        if ($ref !== '' && $ref !== '0') {
            // Encode the ref but keep slashes so nested branch names (e.g. feature/foo) still resolve
            $url .= '/' . str_replace('%2F', '/', rawurlencode($ref));
        }

        $response = $this->call(self::METHOD_GET, $url, ['Authorization' => "Bearer $this->accessToken"], [], false, false);

        $responseHeaders = $response['headers'] ?? [];
        $responseHeadersStatusCode = $responseHeaders['status-code'] ?? 0;
        if ($responseHeadersStatusCode === 404) {
            throw new RepositoryNotFound('Repository or ref not found.');
        }
        if ($responseHeadersStatusCode === 401 || $responseHeadersStatusCode === 403) {
            throw new Exception('Access denied to repository archive; check the access token and its permissions.', $responseHeadersStatusCode);
        }

        $presignedUrl = $responseHeaders['location'] ?? '';
        if (empty($presignedUrl)) {
            throw new Exception("Failed to get presigned URL: HTTP {$responseHeadersStatusCode}", $responseHeadersStatusCode);
        }

        return $presignedUrl;
    }

    /**
     * Updates status check of each commit
     * state can be one of: error, failure, pending, success
     */
    public function updateCommitStatus(string $repositoryName, string $commitHash, string $owner, string $state, string $description = '', string $target_url = '', string $context = ''): void
    {
        $url = "/repos/$owner/$repositoryName/statuses/" . $this->encodeReference($commitHash);

        $body = [
            // A commit status knows no queue or cancellation
            'state' => match ($state) {
                'queued', 'in_progress' => 'pending',
                'cancelled' => 'error',
                default => $state,
            },
            'target_url' => $target_url,
            'description' => $description,
            'context' => $context,
        ];

        $response = $this->call(self::METHOD_POST, $url, ['Authorization' => "Bearer $this->accessToken"], $body);
        $responseHeaders = $response['headers'] ?? [];
        $statusCode = $responseHeaders['status-code'] ?? 0;
        if ($statusCode >= 400) {
            throw new Exception("Failed to update commit status: HTTP {$statusCode}", $statusCode);
        }
    }

    /**
     * Creates a check run for a commit.
     * status can be one of: queued, in_progress, completed
     * conclusion (required when status=completed) can be one of: action_required, cancelled, failure, neutral, success, skipped, timed_out
     *
     * @param array<mixed> $annotations
     * @param array<mixed> $images
     * @param array<mixed> $actions
     * @return array<mixed>
     */
    public function createCheckRun(
        string $owner,
        string $repositoryName,
        string $headSha,
        string $name,
        string $status = 'queued',
        string $conclusion = '',
        string $title = '',
        string $summary = '',
        string $text = '',
        array $annotations = [],
        array $images = [],
        array $actions = [],
        string $detailsUrl = '',
        string $externalId = '',
        string $startedAt = '',
        string $completedAt = '',
    ): array {
        $url = "/repos/$owner/$repositoryName/check-runs";

        if ($status === 'completed' && ($conclusion === '' || $conclusion === '0')) {
            throw new Exception("conclusion is required when status is 'completed'");
        }

        // Conclusion requires status=completed; auto-set completed_at if not provided.
        if ($conclusion !== '' && $conclusion !== '0') {
            $status = 'completed';
            if ($completedAt === '' || $completedAt === '0') {
                $completedAt = gmdate('Y-m-d\TH:i:s\Z');
            }
        }

        $body = array_merge(
            [
                'name' => $name,
                'head_sha' => $headSha,
                'status' => $status,
            ],
            array_filter([
                'conclusion' => $conclusion,
                'completed_at' => $completedAt,
                'details_url' => $detailsUrl,
                'external_id' => $externalId,
                'started_at' => $startedAt,
            ], fn (string $value): bool => $value !== '' && $value !== '0'),
        );

        // Output requires both title and summary.
        if ($title !== '' && $title !== '0' && ($summary !== '' && $summary !== '0')) {
            $output = array_filter(['title' => $title, 'summary' => $summary, 'text' => $text], fn (string $value): bool => $value !== '' && $value !== '0');
            if ($annotations !== []) {
                $output['annotations'] = $annotations;
            }
            if ($images !== []) {
                $output['images'] = $images;
            }
            $body['output'] = $output;
        }

        if ($actions !== []) {
            $body['actions'] = $actions;
        }

        $response = $this->call(self::METHOD_POST, $url, ['Authorization' => "Bearer $this->accessToken"], $body);

        $responseHeadersStatusCode = $response['headers']['status-code'] ?? 0;
        if ($responseHeadersStatusCode >= 400) {
            throw new Exception("Failed to create check run: HTTP $responseHeadersStatusCode", $responseHeadersStatusCode);
        }

        $checkRun = $response['body'] ?? [];
        $checkRun['id'] = (string) ($checkRun['id'] ?? '');

        return $checkRun;
    }

    /**
     * Gets a check run by ID.
     *
     * @return array<mixed>
     */
    public function getCheckRun(string $owner, string $repositoryName, string $checkRunId): array
    {
        $url = "/repos/$owner/$repositoryName/check-runs/$checkRunId";

        $response = $this->call(self::METHOD_GET, $url, ['Authorization' => "Bearer $this->accessToken"]);

        $responseHeadersStatusCode = $response['headers']['status-code'] ?? 0;
        if ($responseHeadersStatusCode >= 400) {
            throw new Exception("Failed to get check run $checkRunId: HTTP $responseHeadersStatusCode", $responseHeadersStatusCode);
        }

        $checkRun = $response['body'] ?? [];
        $checkRun['id'] = (string) ($checkRun['id'] ?? '');

        return $checkRun;
    }

    /**
     * Updates an existing check run.
     * status can be one of: queued, in_progress, completed
     * conclusion (required when status=completed) can be one of: action_required, cancelled, failure, neutral, success, skipped, timed_out
     *
     * @param array<mixed> $annotations
     * @param array<mixed> $images
     * @return array<mixed>
     */
    public function updateCheckRun(
        string $owner,
        string $repositoryName,
        string $checkRunId,
        string $name = '',
        string $status = '',
        string $conclusion = '',
        string $title = '',
        string $summary = '',
        string $text = '',
        array $annotations = [],
        array $images = [],
        array $actions = [],
        string $detailsUrl = '',
        string $externalId = '',
        string $startedAt = '',
        string $completedAt = '',
    ): array {
        $url = "/repos/$owner/$repositoryName/check-runs/$checkRunId";

        if ($status === 'completed' && ($conclusion === '' || $conclusion === '0')) {
            throw new Exception("conclusion is required when status is 'completed'");
        }

        // Conclusion requires status=completed; auto-set completed_at if not provided.
        if ($conclusion !== '' && $conclusion !== '0') {
            $status = 'completed';
            if ($completedAt === '' || $completedAt === '0') {
                $completedAt = gmdate('Y-m-d\TH:i:s\Z');
            }
        }

        $body = array_filter([
            'name' => $name,
            'status' => $status,
            'details_url' => $detailsUrl,
            'external_id' => $externalId,
            'started_at' => $startedAt,
            'conclusion' => $conclusion,
            'completed_at' => $completedAt,
        ], fn (string $value): bool => $value !== '' && $value !== '0');

        // Output requires both title and summary.
        if ($title !== '' && $title !== '0' && ($summary !== '' && $summary !== '0')) {
            $output = array_filter(['title' => $title, 'summary' => $summary, 'text' => $text], fn (string $value): bool => $value !== '' && $value !== '0');
            if ($annotations !== []) {
                $output['annotations'] = $annotations;
            }
            if ($images !== []) {
                $output['images'] = $images;
            }
            $body['output'] = $output;
        }

        if ($actions !== []) {
            $body['actions'] = $actions;
        }

        $response = $this->call(self::METHOD_PATCH, $url, ['Authorization' => "Bearer $this->accessToken"], $body);

        $responseHeadersStatusCode = $response['headers']['status-code'] ?? 0;
        if ($responseHeadersStatusCode >= 400) {
            throw new Exception("Failed to update check run $checkRunId: HTTP $responseHeadersStatusCode", $responseHeadersStatusCode);
        }

        $checkRun = $response['body'] ?? [];
        $checkRun['id'] = (string) ($checkRun['id'] ?? '');

        return $checkRun;
    }

    /**
     * GitHub reports a build as a check run, so it shows queued and running
     * apart. A run cannot be named into a suite, so the suite joins the name
     * as it does for a commit status, and the key finds the run again as its
     * external id. A rebuild starts a new run instead of reopening a finished
     * one. An installation that has not granted checks keeps getting commit
     * statuses.
     */
    public function updateCheck(string $owner, string $repositoryName, string $SHA, string $state, string $name, string $title, string $summary = '', string $detailsUrl = '', string $suite = '', string $key = '', string $suiteKey = ''): void
    {
        $name = $suite === '' ? $name : "{$name} ({$suite})";
        $key = $key === '' ? $name : $key;
        [$status, $conclusion] = match ($state) {
            'queued' => ['queued', ''],
            'pending' => ['in_progress', ''],
            'success' => ['completed', 'success'],
            'cancelled' => ['completed', 'cancelled'],
            'neutral' => ['completed', 'neutral'],
            'action_required' => ['completed', 'action_required'],
            default => ['completed', 'failure'],
        };

        $response = $this->call(self::METHOD_GET, "/repos/$owner/$repositoryName/commits/" . $this->encodeReference($SHA) . '/check-runs', ['Authorization' => "Bearer $this->accessToken"], [
            'check_name' => $name,
            'filter' => 'latest',
        ]);
        $headers = \is_array($response['headers'] ?? null) ? $response['headers'] : [];
        $statusCode = \is_numeric($headers['status-code'] ?? null) ? (int) $headers['status-code'] : 0;
        if ($statusCode === 403) {
            parent::updateCheck($owner, $repositoryName, $SHA, $state, $name, $title, '', $detailsUrl);
            return;
        }
        // An unread list would start a second run beside the existing one
        if ($statusCode >= 400) {
            throw new Exception("Failed to list check runs: HTTP $statusCode", $statusCode);
        }

        $body = \is_array($response['body'] ?? null) ? $response['body'] : [];
        $checkRuns = \is_array($body['check_runs'] ?? null) ? $body['check_runs'] : [];
        $checkRunId = '';
        foreach ($checkRuns as $checkRun) {
            if (\is_array($checkRun) && ($checkRun['external_id'] ?? '') === $key && \is_scalar($checkRun['id'] ?? null)) {
                if (($checkRun['status'] ?? '') !== 'completed' || $status === 'completed') {
                    $checkRunId = (string) $checkRun['id'];
                }
                break;
            }
        }

        try {
            if ($checkRunId === '') {
                $this->createCheckRun($owner, $repositoryName, $SHA, $name, $status, $conclusion, $title, $summary, detailsUrl: $detailsUrl, externalId: $key);
            } else {
                $this->updateCheckRun($owner, $repositoryName, $checkRunId, $name, $status, $conclusion, $title, $summary, detailsUrl: $detailsUrl, externalId: $key);
            }
        } catch (Exception $e) {
            // Read access to checks lists runs but cannot write them
            if ($e->getCode() !== 403) {
                throw $e;
            }
            parent::updateCheck($owner, $repositoryName, $SHA, $state, $name, $title, '', $detailsUrl);
        }
    }

    /**
     * Generates a clone command using app access token
     */
    public function generateCloneCommand(string $owner, string $repositoryName, string $version, string $versionType, string $directory, string $rootDirectory): Command
    {
        // URL encode the components for the clone URL
        $owner = urlencode($owner);
        $repositoryName = urlencode($repositoryName);
        $accessToken = $this->accessToken === '' || $this->accessToken === '0' ? '' : ':' . urlencode($this->accessToken);

        $cloneUrl = "https://{$owner}{$accessToken}@github.com/{$owner}/{$repositoryName}";

        return $this->cloneCommand($cloneUrl, $version, $versionType, $directory, $rootDirectory);
    }

    public function getEventHeaderName(): string
    {
        return 'x-github-event';
    }

    public function getSignatureHeaderName(): string
    {
        return 'x-hub-signature-256';
    }

    public function getSupportedWebhookScopes(): array
    {
        return [self::WEBHOOK_SCOPE_INSTALLATION, self::WEBHOOK_SCOPE_REPOSITORY];
    }

    public function getRepositoryUrl(string $owner, string $repositoryName): string
    {
        return "https://github.com/{$owner}/{$repositoryName}";
    }

    public function getOrganizationUrl(string $owner): string
    {
        return "https://github.com/{$owner}";
    }

    public function getBranchUrl(string $owner, string $repositoryName, string $branch): string
    {
        return $this->getRepositoryUrl($owner, $repositoryName) . "/tree/{$branch}";
    }

    public function getCommitUrl(string $owner, string $repositoryName, string $commitHash): string
    {
        return $this->getRepositoryUrl($owner, $repositoryName) . "/commit/{$commitHash}";
    }

    public function getFileUrl(string $owner, string $repositoryName, string $reference): string
    {
        return $this->getRepositoryUrl($owner, $repositoryName) . "/blob/{$reference}";
    }

    /**
     * Parses webhook event payload
     *
     * @param  string  $event Type of event: push, pull_request etc
     * @param  string  $payload The webhook payload received from GitHub
     * @return array<array<mixed>> Parsed payloads as json objects
     */
    public function getEvents(string $event, string $payload): array
    {
        $payload = json_decode($payload, true);

        if ($payload === null || !\is_array($payload)) {
            throw new Exception('Invalid payload.');
        }

        $payloadInstallation = $payload['installation'] ?? [];

        $installationId = \strval($payloadInstallation['id'] ?? '');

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
                $branchUrl = !empty($repositoryUrl) && !empty($branch) ? $repositoryUrl . '/tree/' . $branch : '';
                $commitHash = $payload['after'] ?? '';
                $owner = $payloadRepositoryOwner['name'] ?? '';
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
                    'installationId' => $installationId,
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
                $payloadPullRequestHeadUser = $payloadPullRequestHead['user'] ?? [];
                $payloadPullRequestUser = $payloadPullRequest['user'] ?? [];
                $payloadPullRequestBase = $payloadPullRequest['base'] ?? [];
                $payloadPullRequestBaseUser = $payloadPullRequestBase['user'] ?? [];

                $repositoryId = \strval($payloadRepository['id'] ?? '');
                $branch = $payloadPullRequestHead['ref'] ?? '';
                $repositoryName = $payloadRepository['name'] ?? '';
                $repositoryUrl = $payloadRepository['html_url'] ?? '';
                $branchUrl = !empty($repositoryUrl) && !empty($branch) ? $repositoryUrl . '/tree/' . $branch : '';
                $pullRequestNumber = $payload['number'] ?? '';
                $action = $payload['action'] ?? '';
                $owner = $payloadRepositoryOwner['login'] ?? '';
                $authorUrl = $payloadSender['html_url'] ?? '';
                $authorAvatarUrl = $payloadPullRequestUser['avatar_url'] ?? '';
                $commitHash = $payloadPullRequestHead['sha'] ?? '';
                $headCommitUrl = $repositoryUrl ? $repositoryUrl . '/commits/' . $commitHash : '';
                $headLogin = $payloadPullRequestHeadUser['login'] ?? '';
                $baseLogin = $payloadPullRequestBaseUser['login'] ?? '';
                $external = $headLogin !== $baseLogin;

                return [[
                    'branch' => $branch,
                    'branchUrl' => $branchUrl,
                    'repositoryId' => $repositoryId,
                    'repositoryName' => $repositoryName,
                    'repositoryUrl' => $repositoryUrl,
                    'installationId' => $installationId,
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
            case 'pull_request_review_comment':
                $payloadRepository = $payload['repository'] ?? [];
                $payloadRepository = \is_array($payloadRepository) ? $payloadRepository : [];
                $payloadRepositoryOwner = $payloadRepository['owner'] ?? [];
                $payloadRepositoryOwner = \is_array($payloadRepositoryOwner) ? $payloadRepositoryOwner : [];
                $payloadComment = $payload['comment'] ?? [];
                $payloadComment = \is_array($payloadComment) ? $payloadComment : [];
                $payloadCommentUser = $payloadComment['user'] ?? [];
                $payloadCommentUser = \is_array($payloadCommentUser) ? $payloadCommentUser : [];

                if ($event === 'issue_comment') {
                    $payloadIssue = $payload['issue'] ?? [];
                    $payloadIssue = \is_array($payloadIssue) ? $payloadIssue : [];
                    // Issues and pull requests share the conversation; only pull requests are of interest.
                    if (empty($payloadIssue['pull_request'])) {
                        return [];
                    }
                    $pullRequestNumber = $payloadIssue['number'] ?? 0;
                    $payloadPullRequestUser = $payloadIssue['user'] ?? [];
                } else {
                    $payloadPullRequest = $payload['pull_request'] ?? [];
                    $payloadPullRequest = \is_array($payloadPullRequest) ? $payloadPullRequest : [];
                    $pullRequestNumber = $payloadPullRequest['number'] ?? 0;
                    $payloadPullRequestUser = $payloadPullRequest['user'] ?? [];
                }
                $payloadPullRequestUser = \is_array($payloadPullRequestUser) ? $payloadPullRequestUser : [];

                $repositoryId = $payloadRepository['id'] ?? '';
                $commentId = $payloadComment['id'] ?? 0;
                // The first comment of a review thread; empty for a thread's first comment.
                $commentReplyToId = $payloadComment['in_reply_to_id'] ?? 0;

                return [[
                    'repositoryId' => \is_int($repositoryId) || \is_string($repositoryId) ? \strval($repositoryId) : '',
                    'repositoryName' => $payloadRepository['name'] ?? '',
                    'owner' => $payloadRepositoryOwner['login'] ?? '',
                    'installationId' => $installationId,
                    'pullRequestNumber' => \is_int($pullRequestNumber) ? $pullRequestNumber : 0,
                    // Who opened the pull request: the issue's author on a conversation comment.
                    'pullRequestAuthor' => $payloadPullRequestUser['login'] ?? '',
                    'action' => $payload['action'] ?? '',
                    'commentId' => \is_int($commentId) ? $commentId : 0,
                    'commentKind' => $event === 'issue_comment' ? 'issue' : 'review',
                    'commentReplyToId' => \is_int($commentReplyToId) ? $commentReplyToId : 0,
                    'commentBody' => $payloadComment['body'] ?? '',
                    'commentUrl' => $payloadComment['html_url'] ?? '',
                    'commentAuthor' => $payloadCommentUser['login'] ?? '',
                    'commentAuthorType' => $payloadCommentUser['type'] ?? '',
                    'commentAuthorAssociation' => $payloadComment['author_association'] ?? '',
                ]];
            case 'installation':
            case 'installation_repositories':
                $payloadInstallation = $payload['installation'] ?? [];
                $payloadInstallationAccount = $payloadInstallation['account'] ?? [];

                $action = $payload['action'] ?? '';
                $userName = $payloadInstallationAccount['login'] ?? '';

                // Repositories that joined or left the installation: chosen in its settings, or
                // created in an account the installation covers in full.
                $repositoryIds = static function (mixed $repositories): array {
                    $ids = [];
                    foreach (\is_array($repositories) ? $repositories : [] as $repository) {
                        $id = \is_array($repository) ? ($repository['id'] ?? null) : null;
                        if (\is_int($id) || (\is_string($id) && \ctype_digit($id))) {
                            $ids[] = \strval($id);
                        }
                    }

                    return $ids;
                };

                return [[
                    'action' => $action,
                    'installationId' => $installationId,
                    'userName' => $userName,
                    'repositoriesAdded' => $repositoryIds($payload['repositories_added'] ?? []),
                    'repositoriesRemoved' => $repositoryIds($payload['repositories_removed'] ?? []),
                ]];
        }

        return [];
    }


    /**
     * Validate webhook event
     *
     * @param  string  $payload Raw body of HTTP request
     * @param  string  $signature Signature provided by GitHub in header
     * @param  string  $signatureKey Webhook secret configured on GitHub
     */
    #[\Override]
    public function validateWebhookEvent(string $payload, string $signature, string $signatureKey): bool
    {
        $expected = 'sha256=' . hash_hmac('sha256', $payload, $signatureKey);

        return hash_equals($expected, $signature);
    }

    public function createTag(string $owner, string $repositoryName, string $tagName, string $target, string $message = ''): array
    {
        throw new Exception('createTag() is not implemented for GitHub');
    }

    public function getCommitStatuses(string $owner, string $repositoryName, string $commitHash): array
    {
        throw new Exception('getCommitStatuses() is not implemented for GitHub');
    }
}
