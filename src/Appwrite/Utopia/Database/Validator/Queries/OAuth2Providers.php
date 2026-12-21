<?php

namespace Appwrite\Utopia\Database\Validator\Queries;

use Utopia\Database\Attribute;

class OAuth2Providers extends StaticQueries
{
    public const array ALLOWED_ATTRIBUTES = [
        '$id',
        'enabled',
    ];

    /**
     * Credential and prompt fields differ by provider, so only the shared ones are queryable.
     *
     * @return list<Attribute>
     */
    public static function attributes(): array
    {
        return [
            Attribute::boolean(key: 'enabled'),
        ];
    }
}
