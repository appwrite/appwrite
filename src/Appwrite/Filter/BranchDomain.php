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
     * Pre-process branch name to a valid domain name.
     *
     * Input should be an array with:
     * - 'branch' (string): The branch name
     * - 'resourceId' (string): The resource ID (site or function)
     * - 'projectId' (string): The project ID
     * - 'sitesDomain' (string): The base sites domain
     * - 'legacy' (bool, optional): Use the shorter, unseparated resource hash of rules created before it was widened
     * - 'unique' (bool, optional): Add the branch name to the hash, for when another branch holds the domain
     *
     * @throws \InvalidArgumentException When the result is not a valid hostname
     */
    public function apply(mixed $input): mixed
    {
        $branch = $input['branch'] ?? '';
        $resourceId = $input['resourceId'] ?? '';
        $projectId = $input['projectId'] ?? '';
        $sitesDomain = $input['sitesDomain'] ?? '';
        $legacy = $input['legacy'] ?? false;

        $branchPrefix = $this->generateBranchPrefix($branch);
        $unique = $input['unique'] ?? false;
        $hashKey = $unique ? "{$projectId}:{$resourceId}:{$branch}" : "{$projectId}:{$resourceId}";
        $resourceProjectHash = $legacy
            ? substr(hash('sha256', $resourceId . $projectId), 0, self::HASH_SUFFIX_LENGTH)
            : substr(hash('sha256', $hashKey), 0, self::RESOURCE_HASH_LENGTH);
        $domain = \strtolower("branch-{$branchPrefix}-{$resourceProjectHash}.{$sitesDomain}");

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
