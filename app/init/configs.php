<?php

use Appwrite\Functions\RuntimeStages;
use Utopia\Config\Config;
use Utopia\System\System;

$json = static fn (string $file): array => \json_decode((string) \file_get_contents(__DIR__ . '/../config/' . $file), true, 512, JSON_THROW_ON_ERROR);

/**
 * A catalog of files that ship with the config: its paths are relative to app/config, and are
 * resolved here, against wherever this copy of the code is installed.
 */
$assets = static function (string $file) use ($json): array {
    $catalog = $json($file);
    \array_walk_recursive($catalog, static function (mixed &$value, string|int $key) use ($catalog): void {
        if (\is_string($value) && ($key === 'path' || !\is_array(\reset($catalog)))) {
            $value = \dirname(__DIR__) . '/config/' . $value;
        }
    });

    return $catalog;
};

require_once __DIR__ . '/../config/storage/resource_limits.php';

Config::setParam('runtimes', include __DIR__ . '/../config/runtimes.php');
Config::setParam('runtimes-v2', include __DIR__ . '/../config/runtimes-v2.php');
Config::setParam('template-runtimes', include __DIR__ . '/../config/template-runtimes.php');
Config::setParam('runtime-stages', RuntimeStages::load(
    System::getEnv('_APP_COMPUTE_RUNTIME_STAGES', 'disabled'),
    __DIR__ . '/../config/runtime-stages.json',
    System::getEnv('_APP_COMPUTE_RUNTIME_STAGES_OVERRIDES', ''),
));
Config::setParam('events', $json('events.json'));
Config::setParam('auth', include __DIR__ . '/../config/auth.php');
Config::setParam('protocols', $json('protocols.json'));
Config::setParam('errors', $json('errors.json'));
Config::setParam('oAuthProviders', $json('oAuthProviders.json'));
Config::setParam('vcs', include __DIR__ . '/../config/vcs.php');
Config::setParam('sdks', include __DIR__ . '/../config/sdks.php');
Config::setParam('platform', include __DIR__ . '/../config/platform.php');
Config::setParam('console', include __DIR__ . '/../config/console.php');
Config::setParam('collections', include __DIR__ . '/../config/collections.php');
Config::setParam('frameworks', include __DIR__ . '/../config/frameworks.php');
Config::setParam('functionFrameworks', include __DIR__ . '/../config/function-frameworks.php');
Config::setParam('usage', $json('usage.json'));
Config::setParam('alerts', $json('alerts.json')); // Alert rule resources and metrics
Config::setParam('roles', include __DIR__ . '/../config/roles.php');  // User roles and scopes
Config::setParam('projectScopes', $json('scopes/project.json'));
Config::setParam('organizationScopes', $json('scopes/organization.json'));
Config::setParam('accountScopes', $json('scopes/account.json'));
Config::setParam('computeScopes', include __DIR__ . '/../config/scopes/compute.php');
Config::setParam('services', $json('services.json'));  // List of services
Config::setParam('workers', include __DIR__ . '/../config/workers.php');  // Queue workers (name → queue / coroutines)
Config::setParam('onboarding', $json('onboarding.json'));  // Project onboarding stages → routes
Config::setParam('variables', include __DIR__ . '/../config/variables.php');  // List of env variables
Config::setParam('regions', $json('regions.json')); // List of available regions
Config::setParam('avatar-browsers', $assets('avatars/browsers.json'));
Config::setParam('avatar-credit-cards', $assets('avatars/credit-cards.json'));
Config::setParam('avatar-flags', $assets('avatars/flags.json'));
Config::setParam('locale-codes', $json('locale/codes.json'));
Config::setParam('locale-currencies', $json('locale/currencies.json'));
Config::setParam('locale-eu', $json('locale/eu.json'));
Config::setParam('locale-languages', $json('locale/languages.json'));
Config::setParam('locale-phones', $json('locale/phones.json'));
Config::setParam('locale-countries', $json('locale/countries.json'));
Config::setParam('locale-continents', $json('locale/continents.json'));
Config::setParam('locale-templates', $json('locale/templates.json'));
Config::setParam('storage-logos', $assets('storage/logos.json'));
Config::setParam('storage-mimes', $json('storage/mimes.json'));
Config::setParam('storage-inputs', $json('storage/inputs.json'));
Config::setParam('storage-outputs', $json('storage/outputs.json'));
Config::setParam('storage-outputs-auto', $json('storage/outputs-auto.json'));
Config::setParam('storage-formats', $json('storage/formats.json'));
Config::setParam('videos-codecs', $json('videos-codecs.json'));
Config::setParam('specifications', include __DIR__ . '/../config/specifications.php');
Config::setParam('templates-function', include __DIR__ . '/../config/templates/function.php');
Config::setParam('templates-site', include __DIR__ . '/../config/templates/site.php');
Config::setParam('cors', $json('cors.json'));
