<?php

namespace Appwrite\Utopia\Database\Validator\Queries;

use Utopia\Database\Attribute;

class VideoCodecs extends StaticQueries
{
    public const array ALLOWED_ATTRIBUTES = [
        'name',
        'outputs',
    ];

    /**
     * @return list<Attribute>
     */
    public static function attributes(): array
    {
        return [
            Attribute::string(key: 'name', size: 128),
            Attribute::string(key: 'outputs', size: 128, array: true),
        ];
    }
}
