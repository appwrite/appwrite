<?php

namespace Appwrite\Utopia\Database\Validator\Queries;

class VideoDrmProviders extends Base
{
    public const ALLOWED_ATTRIBUTES = [
        'name',
        'provider',
        'enabled',
        'search',
    ];

    /**
     * Expression constructor
     *
     */
    public function __construct()
    {
        parent::__construct('videosDrmProviders', self::ALLOWED_ATTRIBUTES);
    }
}
