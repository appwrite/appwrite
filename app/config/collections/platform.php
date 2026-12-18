<?php

$collections = include __DIR__ . '/../collections.php';
$keys = \json_decode((string) \file_get_contents(__DIR__ . '/platform.json'), true, 512, JSON_THROW_ON_ERROR);

return \array_intersect_key($collections['console'], $keys);
