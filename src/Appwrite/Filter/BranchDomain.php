<?php

namespace Appwrite\Filter;

use Utopia\Validator\Domain as DomainValidator;
use Utopia\Validator\Text;

class BranchDomain implements Filter
{
    /**
     * Maximum length for branch prefix in domain name
     */
    public const BRANCH_PREFIX_MAX_LENGTH = 16;

    /**
     * Length of hash suffix when branch name exceeds max length
     */
    public const HASH_SUFFIX_LENGTH = 7;

    /**
     * Length of the hash identifying the resource and project
     */
    public const RESOURCE_HASH_LENGTH = 16;

    /**
     * Build the preview domain for a branch, e.g. branch-feature-login-1a2b3c4d5e6f7a8b.appwrite.network
     *
     * The full branch name is part of the hash. Without it, "feature/login" and
     * "feature-login" would get the same domain.
     *
     * Input should be an array with:
     * - 'branch' (string): The branch name
     * - 'resourceId' (string): The resource ID (site or function)
     * - 'projectId' (string): The project ID
     * - 'sitesDomain' (string): The base sites domain
     *
     * @throws \InvalidArgumentException When the domain is not a valid hostname
     */
    public function apply(mixed $input): mixed
    {
        $projectId = $input['projectId'] ?? '';
        $resourceId = $input['resourceId'] ?? '';
        $branch = $input['branch'] ?? '';

        return $this->domain($input, "{$projectId}:{$resourceId}:{$branch}", self::RESOURCE_HASH_LENGTH);
    }

    /**
     * We changed how the hash is built twice. This returns the domains the two old
     * formats would produce for a branch, so we can check if it already uses one.
     *
     * Don't use these for new preview rules.
     *
     * @param array<string, string> $input Same as for apply()
     * @return list<string>
     *
     * @throws \InvalidArgumentException When a domain is not a valid hostname
     */
    public function oldDomains(array $input): array
    {
        $projectId = $input['projectId'] ?? '';
        $resourceId = $input['resourceId'] ?? '';

        return [
            // First format: 7-character hash
            $this->domain($input, $resourceId . $projectId, self::HASH_SUFFIX_LENGTH),
            // Second format: 16-character hash, without the branch name
            $this->domain($input, "{$projectId}:{$resourceId}", self::RESOURCE_HASH_LENGTH),
        ];
    }

    /**
     * @param array<string, string> $input
     */
    private function domain(array $input, string $key, int $length): string
    {
        $prefix = $this->generateBranchPrefix($input['branch'] ?? '');
        $hash = substr(hash('sha256', $key), 0, $length);
        $sitesDomain = $input['sitesDomain'] ?? '';
        $domain = \strtolower("branch-{$prefix}-{$hash}.{$sitesDomain}");

        // The branch name is user input. Before it was sanitized, a "/" in it was
        // stored as part of the rule's domain, which no browser, edge or CDN can
        // address. Refuse to return such a name so it never reaches a rule.
        if (!(new DomainValidator())->isValid($domain)) {
            throw new \InvalidArgumentException("Branch domain \"{$domain}\" is not a valid hostname.");
        }

        return $domain;
    }

    /**
     * Generate a branch prefix for domain name from a branch name.
     * Takes up to 16 characters, sanitizes them for domain use,
     * and appends a hash suffix if the branch name is longer than 16 characters.
     *
     * @param string $branch The branch name
     * @return string The branch prefix for domain name
     */
    private function generateBranchPrefix(string $branch): string
    {
        $branchPrefix = substr($branch, 0, self::BRANCH_PREFIX_MAX_LENGTH);
        $branchPrefix = $this->sanitizeBranchName($branchPrefix);

        if (strlen($branch) > self::BRANCH_PREFIX_MAX_LENGTH) {
            $remainingChars = substr($branch, self::BRANCH_PREFIX_MAX_LENGTH);
            $branchPrefix .= '-' . substr(hash('sha256', $remainingChars), 0, self::HASH_SUFFIX_LENGTH);
        }

        return $branchPrefix;
    }

    /**
     * Sanitize a branch name for use in a domain name.
     * Replaces any characters that are not alphanumeric or hyphens with hyphens,
     * and removes leading/trailing hyphens.
     *
     * @param string $branch The branch name to sanitize
     * @return string The sanitized branch name
     */
    private function sanitizeBranchName(string $branch): string
    {
        $allowedChars = array_merge(
            Text::NUMBERS,
            Text::ALPHABET_UPPER,
            Text::ALPHABET_LOWER,
            ['-']
        );
        $allowedCharsFlip = array_flip($allowedChars);

        $sanitized = '';
        for ($i = 0; $i < \strlen($branch); $i++) {
            $char = $branch[$i];

            if (isset($allowedCharsFlip[$char])) {
                $sanitized .= $char;
            } else {
                // Prevents two -- or more in a row
                if (strlen($sanitized) > 0 && $sanitized[strlen($sanitized) - 1] !== '-') {
                    $sanitized .= '-';
                }
            }
        }

        return trim($sanitized, '-');
    }
}
