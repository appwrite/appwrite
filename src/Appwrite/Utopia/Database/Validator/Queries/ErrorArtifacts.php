<?php

namespace Appwrite\Utopia\Database\Validator\Queries;

class ErrorArtifacts extends Base
{
    public const ALLOWED_ATTRIBUTES = [
        'type',
        'name',
        'debugId',
        'size',
    ];

    public function __construct()
    {
        parent::__construct('errorArtifacts', self::ALLOWED_ATTRIBUTES);
    }
}
