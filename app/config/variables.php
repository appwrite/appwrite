<?php

use Appwrite\Network\TrustedProxies;
use Utopia\Config\Config;

$variables = \json_decode((string) \file_get_contents(__DIR__ . '/variables.json'), true, 512, JSON_THROW_ON_ERROR);
$runtimes = \implode(', ', \array_keys(Config::getParam('runtimes')));

foreach ($variables as &$category) {
    foreach ($category['variables'] as &$variable) {
        if (($variable['default'] ?? null) === '{trustedProxiesDefault}') {
            $variable['default'] = TrustedProxies::DEFAULT;
        }
        if (\is_string($variable['description'] ?? null) && \str_contains($variable['description'], '{runtimes}')) {
            $variable['description'] = \str_replace('{runtimes}', $runtimes, $variable['description']);
        }
    }
}
unset($category, $variable);

return $variables;
