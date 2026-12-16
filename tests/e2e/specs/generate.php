<?php

use Appwrite\Platform\Appwrite;

require_once __DIR__ . '/../../../app/init.php';

if (($_SERVER['argv'][1] ?? '') !== 'specs') {
    throw new LogicException('Rust metadata is only available to specs');
}

if (in_array('--legacy', $_SERVER['argv'], true)) {
    array_pop($_SERVER['argv']);
    $specPlatform = new Appwrite();
    require __DIR__ . '/../../../app/cli.php';
    return;
}

// A fallback to the ordinary platform would otherwise compare PHP with itself.
spl_autoload_register(function (string $class): void {
    foreach (['Teams', 'Users', 'Account', 'Storage', 'Messaging'] as $module) {
        if (str_starts_with($class, "Appwrite\\Platform\\Modules\\{$module}\\Http\\")) {
            throw new LogicException("$module actions must not load during Rust spec generation");
        }
    }
}, prepend: true);

require __DIR__ . '/../../../app/cli.php';
