<?php

namespace Appwrite\Utopia\Database\Validator\Queries;

class ErrorReleases extends Base
{
    public const ALLOWED_ATTRIBUTES = [
        'version',
        'environment',
        'deploymentId',
        'commit',
        'status',
        'dateReleased',
        'ordinal',
        'search',
    ];

    public function __construct()
    {
        parent::__construct('errorReleases', self::ALLOWED_ATTRIBUTES);
    }
}
