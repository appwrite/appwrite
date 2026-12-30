<?php

namespace Appwrite\Utopia\Database\Validator\Queries;

use Utopia\Database\Attribute;

class FunctionTemplates extends StaticQueries
{
    public const array ALLOWED_ATTRIBUTES = [
        'id',
        'name',
        'useCases',
        'runtimes',
    ];

    /**
     * `runtimes` holds the runtime names, since each runtime is a nested object in the response.
     *
     * @return list<Attribute>
     */
    public static function attributes(): array
    {
        return [
            Attribute::string(key: 'id', size: 128),
            Attribute::string(key: 'name', size: 256),
            Attribute::string(key: 'useCases', size: 128, array: true),
            Attribute::string(key: 'runtimes', size: 128, array: true),
        ];
    }
}
