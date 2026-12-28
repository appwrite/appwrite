<?php

namespace Appwrite\Utopia\Response\Filters;

use Appwrite\Utopia\Response;
use Appwrite\Utopia\Response\Filter;

// Convert 2.9.0 Data format to 2.8.0 format
class V31 extends Filter
{
    /**
     * The auth method IDs in the 2.8.0 SDKs' ProjectAuthMethodId enum.
     */
    private const array AUTH_METHODS = [
        'email-password',
        'magic-url',
        'email-otp',
        'anonymous',
        'invites',
        'jwt',
        'phone',
        'passkey',
        'ldap',
    ];

    public function parse(array $content, string $model): array
    {
        return match ($model) {
            Response::MODEL_PROJECT => $this->parseProject($content),
            Response::MODEL_PROJECT_LIST => $this->handleList($content, 'projects', fn ($item) => $this->parseProject($item)),
            default => $content,
        };
    }

    // Older SDKs reject auth method IDs outside their enum, the one Appwrite-to-Appwrite migrations use included
    protected function parseProject(array $content): array
    {
        if (isset($content['authMethods'])) {
            $content['authMethods'] = \array_values(\array_filter(
                $content['authMethods'],
                fn ($method) => \in_array($method['$id'] ?? '', self::AUTH_METHODS, true),
            ));
        }

        return $content;
    }
}
