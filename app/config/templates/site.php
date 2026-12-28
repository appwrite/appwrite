<?php

use Appwrite\Functions\Runtimes;
use Utopia\Config\Config;
use Utopia\System\System;

/**
 * List of Appwrite Sites templates
 */

$protocol = System::getEnv('_APP_OPTIONS_FORCE_HTTPS') === 'disabled' ? 'http' : 'https';
$platform = Config::getParam('platform', []);
$hostname = $platform['consoleHostname'] ?? '';
$url = $protocol . '://' . $hostname;
$catalog = Config::getParam('runtimes', []);
$enabled = Runtimes::allowList(System::getEnv('_APP_SITES_RUNTIMES', ''));

class SiteUseCases
{
    public const PORTFOLIO = 'portfolio';
    public const STARTER = 'starter';
    public const EVENTS = 'events';
    public const ECOMMERCE = 'ecommerce';
    public const DOCUMENTATION = 'documentation';
    public const BLOG = 'blog';
    public const AI = 'ai';
    public const FORMS = 'forms';
    public const DASHBOARD = 'dashboard';

    public static function getAll(): array
    {
        return [
            self::PORTFOLIO,
            self::STARTER,
            self::EVENTS,
            self::ECOMMERCE,
            self::DOCUMENTATION,
            self::BLOG,
            self::AI,
            self::FORMS,
            self::DASHBOARD,
        ];
    }
}

$templates = \json_decode((string) \file_get_contents(__DIR__ . '/site.json'), true, 512, JSON_THROW_ON_ERROR);

foreach ($templates as &$template) {
    if (isset($template['screenshotDark']) && \str_starts_with($template['screenshotDark'], '/')) {
        $template['screenshotDark'] = $url . $template['screenshotDark'];
    }
    if (isset($template['screenshotLight']) && \str_starts_with($template['screenshotLight'], '/')) {
        $template['screenshotLight'] = $url . $template['screenshotLight'];
    }
    // A default that isn't enabled falls back to the newest enabled version of its runtime.
    foreach ($template['frameworks'] as &$framework) {
        $framework['buildRuntime'] = Runtimes::resolve($framework['buildRuntime'], $catalog, $enabled) ?? $framework['buildRuntime'];
    }
    unset($framework);
}
unset($template);

return $templates;
