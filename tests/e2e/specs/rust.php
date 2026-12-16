<?php

use Appwrite\SDK\Specification\SpecPlatform;

require_once __DIR__ . '/../../../app/init.php';

if (($_SERVER['argv'][1] ?? '') !== 'specs') {
    throw new LogicException('Rust metadata is only available to specs');
}

// A fallback to the ordinary platform would otherwise compare PHP with itself.
spl_autoload_register(function (string $class): void {
    if (str_starts_with($class, 'Appwrite\\Platform\\Modules\\Teams\\Http\\')) {
        throw new LogicException('Teams actions must not load during Rust spec generation');
    }
}, prepend: true);

$specPlatform = new SpecPlatform(json_decode(stream_get_contents(STDIN), true, flags: JSON_THROW_ON_ERROR));
require __DIR__ . '/../../../app/cli.php';
