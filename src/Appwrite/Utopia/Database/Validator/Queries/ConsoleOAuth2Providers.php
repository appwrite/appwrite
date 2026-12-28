<?php

namespace Appwrite\Utopia\Database\Validator\Queries;

use Utopia\Database\Attribute;

class ConsoleOAuth2Providers extends StaticQueries
{
    public const array ALLOWED_ATTRIBUTES = [
        '$id',
    ];

    /**
     * Each provider has its own parameters, so only the ID is shared.
     *
     * @return list<Attribute>
     */
    public static function attributes(): array
    {
        return [];
    }
}
