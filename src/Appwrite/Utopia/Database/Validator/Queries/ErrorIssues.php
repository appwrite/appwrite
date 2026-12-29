<?php

namespace Appwrite\Utopia\Database\Validator\Queries;

class ErrorIssues extends Base
{
    public const ALLOWED_ATTRIBUTES = [
        'status',
        'substatus',
        'level',
        'platform',
        'assigneeId',
        'resourceType',
        'resourceId',
        'firstRelease',
        'lastRelease',
        'firstSeen',
        'lastSeen',
        'count',
        'userCount',
        'search',
    ];

    public function __construct()
    {
        parent::__construct('errorIssues', self::ALLOWED_ATTRIBUTES);
    }
}
