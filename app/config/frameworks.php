<?php

use Utopia\Config\Config;

/**
 * List of Appwrite Sites frameworks
 */

$templateRuntimes = Config::getParam('template-runtimes');
$frameworks = \json_decode((string) \file_get_contents(__DIR__ . '/frameworks.json'), true, 512, JSON_THROW_ON_ERROR);

foreach ($frameworks as &$framework) {
    if (isset($framework['runtimes'])) {
        $expanded = [];
        foreach ($framework['runtimes'] as $entry) {
            if (isset($templateRuntimes[$entry])) {
                $expanded = \array_merge($expanded, $templateRuntimes[$entry]);
            } else {
                $expanded[] = $entry;
            }
        }
        $framework['runtimes'] = $expanded;
    }
}
unset($framework);

return $frameworks;
