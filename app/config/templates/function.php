<?php

use Utopia\Config\Config;
use Utopia\System\System;

$templateRuntimes = Config::getParam('template-runtimes');
// The templates' SDKs need Node 18.17+ (node-appwrite 29) and Python 3.9+ (appwrite 23)
$templateRuntimes['NODE'] = \array_diff($templateRuntimes['NODE'], ['node-14.5', 'node-16.0']);
$templateRuntimes['PYTHON'] = \array_diff($templateRuntimes['PYTHON'], ['python-3.8']);
// node-appwrite 32 (alert templates) and mongodb 7 (query-mongo-atlas) need Node 20+
$templateRuntimes['NODE20'] = \array_filter($templateRuntimes['NODE'], fn (string $runtime) => \version_compare(\explode('-', $runtime)[1], '20', '>='));
$allowList = \array_map('trim', \explode(',', System::getEnv('_APP_FUNCTIONS_RUNTIMES', '')));

class FunctionUseCases
{
    public const STARTER = 'starter';
    public const DATABASES = 'databases';
    public const AI = 'ai';
    public const MESSAGING = 'messaging';
    public const UTILITIES = 'utilities';
    public const DEV_TOOLS = 'dev-tools';
    public const AUTH = 'auth';
    public const MONITORING = 'monitoring';

    public static function getAll(): array
    {
        return [
            self::STARTER,
            self::DATABASES,
            self::AI,
            self::MESSAGING,
            self::UTILITIES,
            self::DEV_TOOLS,
            self::AUTH,
            self::MONITORING,
        ];
    }
}

$templates = \json_decode((string) \file_get_contents(__DIR__ . '/function.json'), true, 512, JSON_THROW_ON_ERROR);

foreach ($templates as &$template) {
    $expanded = [];
    foreach ($template['runtimes'] as $spec) {
        $runtimes = isset($spec['group'])
            ? $templateRuntimes[$spec['group']]
            : $spec['runtimes'];
        if (! empty($spec['exclude'])) {
            $runtimes = \array_diff($runtimes, $spec['exclude']);
        }
        foreach ($runtimes as $runtime) {
            if (\in_array($runtime, $allowList)) {
                $expanded[] = [
                    'name' => $runtime,
                    'commands' => $spec['commands'],
                    'entrypoint' => $spec['entrypoint'],
                    'providerRootDirectory' => $spec['providerRootDirectory'],
                ];
            }
        }
    }
    $template['runtimes'] = $expanded;
}
unset($template);

return $templates;
