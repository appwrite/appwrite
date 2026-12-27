<?php

namespace Appwrite\Utopia\Database\Validator\Queries;

class Platforms extends Base
{
    public const ALLOWED_ATTRIBUTES = [
        'type',
        'name',
        'hostname',
        'bundleIdentifier',
        'applicationId',
        'packageIdentifierName',
        'packageName',
    ];

    /** The API names the identifier after the platform; the column is `key`. */
    public const ALIASES = [
        'bundleIdentifier' => 'key',
        'applicationId' => 'key',
        'packageIdentifierName' => 'key',
        'packageName' => 'key',
    ];

    /**
     * Expression constructor
     *
     */
    public function __construct()
    {
        parent::__construct('platforms', self::ALLOWED_ATTRIBUTES, self::ALIASES);
    }
}
