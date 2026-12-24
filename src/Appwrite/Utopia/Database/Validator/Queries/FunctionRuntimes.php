<?php

namespace Appwrite\Utopia\Database\Validator\Queries;

use Utopia\Database\Attribute;

class FunctionRuntimes extends StaticQueries
{
    public const array ALLOWED_ATTRIBUTES = [
        'key',
        'name',
        'version',
        'base',
        'image',
        'logo',
        'supports',
        'stage',
    ];

    /**
     * @return list<Attribute>
     */
    public static function attributes(): array
    {
        return [
            Attribute::string(key: 'key', size: 128),
            Attribute::string(key: 'name', size: 128),
            Attribute::string(key: 'version', size: 128),
            Attribute::string(key: 'base', size: 256),
            Attribute::string(key: 'image', size: 256),
            Attribute::string(key: 'logo', size: 128),
            Attribute::string(key: 'supports', size: 128, array: true),
            Attribute::string(key: 'stage', size: 32),
        ];
    }
}
