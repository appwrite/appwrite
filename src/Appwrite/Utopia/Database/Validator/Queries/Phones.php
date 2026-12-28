<?php

namespace Appwrite\Utopia\Database\Validator\Queries;

use Utopia\Database\Attribute;

class Phones extends StaticQueries
{
    public const array ALLOWED_ATTRIBUTES = [
        'code',
        'countryCode',
        'countryName',
    ];

    /**
     * @return list<Attribute>
     */
    public static function attributes(): array
    {
        return [
            Attribute::string(key: 'code', size: 16),
            Attribute::string(key: 'countryCode', size: 8),
            Attribute::string(key: 'countryName', size: 128),
        ];
    }
}
