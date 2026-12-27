<?php

declare(strict_types=1);

use Rector\Config\RectorConfig;
use Rector\Privatization\Rector\MethodCall\PrivatizeLocalGetterToPropertyRector;

return RectorConfig::configure()
    ->withPaths([__DIR__ . '/src', __DIR__ . '/tests'])
    ->withPhpSets()
    ->withPreparedSets(
        deadCode: true,
        codeQuality: true,
        typeDeclarations: true,
        typeDeclarationDocblocks: true,
        earlyReturn: true,
        privatization: true,
        instanceOf: true,
    )
    ->withSkip([
        // run() reads isRunning() rather than the property so PHPStan does not
        // narrow the flag across the handler call, which may call stop().
        PrivatizeLocalGetterToPropertyRector::class => [__DIR__ . '/src/Scheduler.php'],
    ]);
