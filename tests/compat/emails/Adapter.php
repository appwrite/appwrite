<?php

namespace Tests\Compat\Emails;

require_once __DIR__ . '/../messaging/Adapter.php';

final class Adapter extends \Tests\Compat\Messaging\Adapter
{
    protected const FILE = __DIR__ . '/replay.json';
}
