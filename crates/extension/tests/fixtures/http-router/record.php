<?php

// Records the route table an Appwrite (or Cloud) checkout registers for its HTTP server: every
// Router::addRoute(), addRouteAlias(), setWildcard() and setAllowOverride() call, in order, as
// tests/http-router.php replays them. Run from the checkout's root, with the utopia extension
// loaded and `utopia.libraries` naming every library but `http-router` (tests/run.sh's `$every`
// without it), so the calls are logged from a copy of Router.php:
//
//     php -d utopia.libraries=<every library but http-router> \
//         crates/extension/tests/fixtures/http-router/record.php > crates/extension/tests/fixtures/http-router/appwrite.json
//
// Cloud's table (not kept here) is recorded the same way from its image's /usr/src/code, and
// passed to the corpus with HTTP_ROUTER_TABLES.

error_reporting(E_ALL & ~E_DEPRECATED);

$root = getcwd();
$loader = require $root . '/vendor/autoload.php';
if (class_exists('Utopia\\Http\\Router', false)) {
    fwrite(STDERR, 'Utopia\\Http\\Router is the extension\'s: leave http-router out of utopia.libraries' . PHP_EOL);
    exit(1);
}
$source = $loader->findFile('Utopia\\Http\\Router');
if ($source === false) {
    fwrite(STDERR, 'Router.php not found' . PHP_EOL);
    exit(1);
}

// Router.php, each registering method logging its call first.
$code = file_get_contents($source);
$log = [
    'public static function setAllowOverride(bool $value): void' => "['override', \$value]",
    'public static function addRoute(Route $route): void' => "['route', \$route->getMethods(), \$route->getPath(), spl_object_id(\$route)]",
    'public static function addRouteAlias(string $path, Route $route): void' => "['alias', \$path, spl_object_id(\$route), \$route->getMethods(), \$route->getPath()]",
    'public static function setWildcard(?Route $route): void' => "['wildcard', \$route === null ? null : spl_object_id(\$route), \$route?->getMethods(), \$route?->getPath()]",
];
foreach ($log as $signature => $entry) {
    $at = strpos($code, $signature);
    if ($at === false) {
        fwrite(STDERR, "Router.php no longer declares {$signature}" . PHP_EOL);
        exit(1);
    }
    $body = strpos($code, '{', $at) + 1;
    $code = substr($code, 0, $body) . "\n        \$GLOBALS['routerCalls'][] = {$entry};" . substr($code, $body);
}
$copy = tempnam(sys_get_temp_dir(), 'router');
file_put_contents($copy, $code);
$GLOBALS['routerCalls'] = [];
require $copy;
unlink($copy);

$_SERVER['_APP_ENV'] = 'production';
ob_start();
require $root . '/app/init.php';
// Cloud's app/http.php lets its routes override Appwrite's before it loads them.
if (str_contains((string) file_get_contents($root . '/app/http.php'), 'Http::setAllowOverride(true)')) {
    Utopia\Http\Http::setAllowOverride(true);
}
require $root . '/app/controllers/general.php';
ob_end_clean();

echo "{\"calls\": [\n";
foreach ($GLOBALS['routerCalls'] as $i => $call) {
    echo ($i === 0 ? '' : ",\n"), json_encode($call, JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE);
}
echo "\n]}\n";
