<?php

namespace Appwrite\Utopia\Database\Validator\Queries;

use Utopia\Database\Attribute;

class Policies extends StaticQueries
{
    public const array ALLOWED_ATTRIBUTES = [
        '$id',
    ];

    /**
     * Each policy has its own fields, so only the ID is shared.
     *
     * @return list<Attribute>
     */
    public static function attributes(): array
    {
        return [];
    }
}
