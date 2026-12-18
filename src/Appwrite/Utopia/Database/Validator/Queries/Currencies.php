<?php

namespace Appwrite\Utopia\Database\Validator\Queries;

use Utopia\Database\Attribute;

class Currencies extends StaticQueries
{
    public const array ALLOWED_ATTRIBUTES = [
        'symbol',
        'name',
        'symbolNative',
        'decimalDigits',
        'rounding',
        'code',
        'namePlural',
    ];

    /**
     * @return list<Attribute>
     */
    public static function attributes(): array
    {
        return [
            Attribute::string(key: 'symbol', size: 16),
            Attribute::string(key: 'name', size: 128),
            Attribute::string(key: 'symbolNative', size: 16),
            Attribute::integer(key: 'decimalDigits'),
            Attribute::float(key: 'rounding'),
            Attribute::string(key: 'code', size: 8),
            Attribute::string(key: 'namePlural', size: 128),
        ];
    }
}
