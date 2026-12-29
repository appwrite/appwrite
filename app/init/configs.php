<?php

use Appwrite\Functions\Runtimes;
use Appwrite\Functions\RuntimeStages;
use Utopia\Config\Config;
use Utopia\Console\Console;
use Utopia\System\System;

$json = static fn (string $file): array => \json_decode((string) \file_get_contents(__DIR__ . '/../config/' . $file), true, 512, JSON_THROW_ON_ERROR);

require_once __DIR__ . '/../config/storage/resource_limits.php';

Config::setParam('runtimes', include __DIR__ . '/../config/runtimes.php');
$runtimesFile = System::getEnv('_APP_COMPUTE_RUNTIMES_FILE', '');
$functionsRuntimes = System::getEnv('_APP_FUNCTIONS_RUNTIMES', '');
$sitesRuntimes = System::getEnv('_APP_SITES_RUNTIMES', '');
if ($runtimesFile !== '' && (Runtimes::allowList($functionsRuntimes) !== [] || Runtimes::allowList($sitesRuntimes) !== [])) {
    Console::warning("_APP_COMPUTE_RUNTIMES_FILE is set, so _APP_FUNCTIONS_RUNTIMES and _APP_SITES_RUNTIMES are ignored; the enabled runtimes come from {$runtimesFile}.");
}
Config::setParam('runtimes-enabled', Runtimes::enabled($functionsRuntimes, $sitesRuntimes, $runtimesFile));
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
Config::setParam('locale-codes', $json('locale/codes.json'));
Config::setParam('locale-currencies', $json('locale/currencies.json'));
Config::setParam('locale-eu', $json('locale/eu.json'));
Config::setParam('locale-languages', $json('locale/languages.json'));
Config::setParam('locale-phones', $json('locale/phones.json'));
Config::setParam('locale-countries', $json('locale/countries.json'));
Config::setParam('locale-continents', $json('locale/continents.json'));
Config::setParam('locale-templates', $json('locale/templates.json'));
Config::setParam('storage-mimes', $json('storage/mimes.json'));
Config::setParam('storage-outputs', $json('storage/outputs.json'));
Config::setParam('storage-outputs-auto', $json('storage/outputs-auto.json'));
Config::setParam('videos-codecs', $json('videos-codecs.json'));
Config::setParam('specifications', include __DIR__ . '/../config/specifications.php');
Config::setParam('templates-function', include __DIR__ . '/../config/templates/function.php');
Config::setParam('templates-site', include __DIR__ . '/../config/templates/site.php');
Config::setParam('cors', $json('cors.json'));
