<?php

namespace Appwrite\Utopia\Database\Validator\Queries;

use Utopia\Database\Attribute;

class SiteFrameworks extends StaticQueries
{
    public const array ALLOWED_ATTRIBUTES = [
        'key',
        'name',
        'buildRuntime',
        'runtimes',
    ];

    /**
     * @return list<Attribute>
     */
    public static function attributes(): array
    {
        return [
            Attribute::string(key: 'key', size: 128),
            Attribute::string(key: 'name', size: 128),
            Attribute::string(key: 'buildRuntime', size: 128),
            Attribute::string(key: 'runtimes', size: 128, array: true),
        ];
    }
}
