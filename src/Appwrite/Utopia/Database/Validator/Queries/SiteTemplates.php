<?php

namespace Appwrite\Utopia\Database\Validator\Queries;

use Utopia\Database\Attribute;

class SiteTemplates extends StaticQueries
{
    public const array ALLOWED_ATTRIBUTES = [
        'key',
        'name',
        'useCases',
        'frameworks',
    ];

    /**
     * `frameworks` holds the framework keys, since each framework is a nested object in the response.
     *
     * @return list<Attribute>
     */
    public static function attributes(): array
    {
        return [
            Attribute::string(key: 'key', size: 128),
            Attribute::string(key: 'name', size: 256),
            Attribute::string(key: 'useCases', size: 128, array: true),
            Attribute::string(key: 'frameworks', size: 128, array: true),
        ];
    }
}
