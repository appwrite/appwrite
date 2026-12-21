<?php

use Utopia\System\System;

$platforms = \json_decode((string) \file_get_contents(__DIR__ . '/sdks.json'), true, 512, JSON_THROW_ON_ERROR);
$preview = System::getEnv('_APP_SDK_PREVIEW', 'disabled') === 'enabled';

foreach ($platforms as $platformKey => $platform) {
    foreach ($platform['sdks'] as $index => $sdk) {
        foreach (['source', 'changelog', 'gettingStarted'] as $pathKey) {
            if (\is_string($sdk[$pathKey] ?? null)) {
                $platforms[$platformKey]['sdks'][$index][$pathKey] = \realpath(__DIR__ . $sdk[$pathKey]);
            }
        }
        if ($preview) {
            unset($platforms[$platformKey]['sdks'][$index]['exclude']);
        }
    }
}

return $platforms;
