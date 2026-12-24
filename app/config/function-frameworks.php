<?php

use Utopia\Config\Config;

// Function frameworks are separate from Sites frameworks. Express and NestJS
// share the Express helper, which starts any Node HTTP server.
$templateRuntimes = Config::getParam('template-runtimes');
$frameworks = \json_decode((string) \file_get_contents(__DIR__ . '/function-frameworks.json'), true, 512, JSON_THROW_ON_ERROR);

// Keep every version in the family as runtimes are added and deprecated.
foreach ($frameworks as &$framework) {
    $framework['runtimes'] = $templateRuntimes[$framework['runtimes']];
}
unset($framework);

return $frameworks;
