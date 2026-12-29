<?php

namespace Appwrite\Utopia\Database\Validator\Queries;

class IntegrityDebugTokens extends Base
{
    public const ALLOWED_ATTRIBUTES = [
        'name',
        'expire',
    ];

    public function __construct()
    {
        parent::__construct('integrityDebugTokens', self::ALLOWED_ATTRIBUTES);
    }
}
