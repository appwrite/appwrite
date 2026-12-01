<?php

// Parity corpus for packages/http's Router: diff its stdout on the extension (`http-router`
// switched on) and on the PHP class (off, the default). Appwrite's real route table
// (fixtures/http-router/appwrite.json, made by record.php) and any other table HTTP_ROUTER_TABLES
// names (colon separated, such as Cloud's) are registered call by call as the server registers
// them, then matched against every route's path filled with generated params, its neighbours and
// misses; a generated table covers placeholders, wildcards, aliases, overrides, methods and odd
// paths. Each match prints the route (by registration), its params and what RouteMatch holds.

require __DIR__ . '/../../../vendor/autoload.php';

use Utopia\Http\Route;
use Utopia\Http\RouteMatch;
use Utopia\Http\Router;

$internal = (new ReflectionClass(Router::class))->isInternal();
fwrite(STDERR, 'Utopia\\Http\\Router: ' . ($internal ? 'utopia extension' : 'PHP') . PHP_EOL);
// A run meant for the extension that gets the PHP class would compare PHP with PHP and pass.
$libraries = array_filter(array_map(trim(...), explode(',', (string) ini_get('utopia.libraries'))), fn (string $name): bool => $name !== '');
$switched = array_map(trim(...), explode(',', (string) getenv('_APP_EXTENSION_LIBRARIES')));
$requested = $libraries === [] ? in_array('http-router', $switched, true) : in_array('http-router', $libraries, true);
if ($internal !== $requested) {
    fwrite(STDERR, 'http-router is ' . ($requested ? '' : 'not ') . 'switched on, but the other implementation loaded' . PHP_EOL);
    exit(1);
}

/** Warnings, notices and deprecations raised by the current case, and not silenced. */
$warnings = [];
set_error_handler(function (int $level, string $message) use (&$warnings): bool {
    if (!(error_reporting() & $level)) {
        return true;
    }
    $warnings[] = $message;

    return true;
});

/** Every Route the corpus made, so a match prints which one it found. */
$made = new SplObjectStorage();

function route(string|array $methods, string $path, string $class = Route::class): Route
{
    global $made;
    $route = new $class($methods, $path);
    $made[$route] = count($made);

    return $route;
}

/** $value with routes named by when they were made, floats and non-UTF-8 strings spelled out. */
function exported(mixed $value): mixed
{
    global $made;
    if ($value instanceof Route) {
        return ['route' => isset($made[$value]) ? $made[$value] : 'unknown ' . $value::class];
    }
    if ($value instanceof RouteMatch) {
        return ['match' => exported($value->route), 'params' => exported($value->params), 'class' => $value::class];
    }
    if (is_object($value)) {
        return ['object' => $value::class];
    }
    if (is_array($value)) {
        $out = [];
        foreach ($value as $key => $item) {
            $out[] = [exported($key), exported($item)];
        }

        return ['array' => $out];
    }
    if (is_float($value)) {
        return ['float' => var_export($value, true)];
    }
    if (is_string($value) && !mb_check_encoding($value, 'UTF-8')) {
        return ['bytes' => bin2hex($value)];
    }

    return $value;
}

/** The observable outcome of $run: its value or exception, and the warnings it raised. */
function outcome(callable $run): array
{
    global $warnings;
    $warnings = [];
    try {
        $result = ['value' => exported($run())];
    } catch (Throwable $e) {
        $message = $e->getMessage();
        $result = ['throws' => $e::class, 'message' => mb_check_encoding($message, 'UTF-8') ? $message : bin2hex($message), 'code' => $e->getCode()];
    }
    if ($warnings !== []) {
        $result['warnings'] = $warnings;
    }

    return $result;
}

function emit(string $case, array $result): void
{
    echo json_encode([$case, $result], JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_PARTIAL_OUTPUT_ON_ERROR | JSON_INVALID_UTF8_SUBSTITUTE), PHP_EOL;
}

function check(string $case, callable $run): void
{
    emit($case, outcome($run));
}

/** What the router holds: getRoutes() (routes by when they were made) and the static properties. */
function table(): array
{
    $state = ['routes' => exported(Router::getRoutes())];
    foreach (['params', 'allowOverride', 'wildcard'] as $name) {
        $state[$name] = exported((new ReflectionProperty(Router::class, $name))->getValue());
    }
    $state['getAllowOverride'] = Router::getAllowOverride();

    return $state;
}

/** Matches of `match()`, counted for the summary on stderr: a route, the wildcard route, none. */
$counts = ['route' => 0, 'wildcard' => 0, 'none' => 0];

function matched(string $method, string $path): array
{
    global $counts;
    $found = null;
    $result = outcome(function () use ($method, $path, &$found) {
        return $found = Router::match($method, $path);
    });
    $wildcard = (new ReflectionProperty(Router::class, 'wildcard'))->getValue();
    $counts[$found === null ? 'none' : ($found->route === $wildcard ? 'wildcard' : 'route')]++;

    return $result;
}

// Reflection -------------------------------------------------------------------------------

$class = new ReflectionClass(Router::class);
check('class', fn () => [$class->getName(), $class->isFinal(), $class->isAbstract(), $class->getParentClass() === false, $class->getInterfaceNames()]);
check('constants', fn () => array_map(fn (ReflectionClassConstant $c): array => [$c->getName(), $c->getValue(), (string) $c->getType(), $c->isPublic(), $c->isFinal()], $class->getReflectionConstants()));
$public = array_values(array_filter($class->getMethods(), fn (ReflectionMethod $m): bool => $m->isPublic()));
check('public methods', fn () => array_map(fn (ReflectionMethod $m): array => [
    $m->getName(),
    $m->isStatic(),
    $m->isFinal(),
    (string) $m->getReturnType(),
    $m->getNumberOfParameters(),
    $m->getNumberOfRequiredParameters(),
    array_map(fn (ReflectionParameter $p): array => [$p->getName(), (string) $p->getType(), $p->allowsNull(), $p->isOptional(), $p->isDefaultValueAvailable()], $m->getParameters()),
], $public));
check('static properties', fn () => array_map(fn (ReflectionProperty $p): array => [
    $p->getName(),
    $p->isStatic(),
    $p->isProtected(),
    (string) $p->getType(),
    $p->hasDefaultValue(),
    exported($p->getDefaultValue()),
], $class->getProperties()));

// Arguments --------------------------------------------------------------------------------

Router::reset();
$target = route('GET', '/args/:id');
Router::addRoute($target);
$stringable = new class () {
    public function __toString(): string
    {
        return '/args/stringable';
    }
};
check('match() without arguments', fn () => Router::match());
check('match() with one argument', fn () => Router::match('GET'));
check('match() int method', fn () => Router::match(1, '/args/1'));
check('match() int path', fn () => Router::match('GET', 7));
check('match() float path', fn () => Router::match('GET', 1.5));
check('match() bool path', fn () => Router::match('GET', true));
check('match() null method', fn () => Router::match(null, '/args/1'));
check('match() array path', fn () => Router::match('GET', ['/args/1']));
check('match() Stringable path', fn () => Router::match('GET', $stringable));
check('match() extra argument', fn () => Router::match('GET', '/args/x', 'extra'));
check('match() named arguments', fn () => Router::match(path: '/args/named', method: 'GET'));
check('match() unknown named argument', fn () => Router::match(method: 'GET', url: '/args/x'));
check('addRoute() without arguments', fn () => Router::addRoute());
check('addRoute() string', fn () => Router::addRoute('/x'));
check('addRoute() null', fn () => Router::addRoute(null));
check('addRoute() object', fn () => Router::addRoute(new stdClass()));
check('addRouteAlias() one argument', fn () => Router::addRouteAlias('/x'));
check('addRouteAlias() swapped', fn () => Router::addRouteAlias($target, '/x'));
check('addRouteAlias() int path', fn () => Router::addRouteAlias(5, $target));
check('setWildcard() without arguments', fn () => Router::setWildcard());
check('setWildcard() string', fn () => Router::setWildcard('x'));
check('setAllowOverride() without arguments', fn () => Router::setAllowOverride());
check('setAllowOverride() string', fn () => [Router::setAllowOverride('yes'), Router::getAllowOverride()]);
check('setAllowOverride() int', fn () => [Router::setAllowOverride(0), Router::getAllowOverride()]);
check('setAllowOverride() array', fn () => Router::setAllowOverride([]));
check('setAllowOverride() null', fn () => Router::setAllowOverride(null));
check('preparePath() without arguments', fn () => Router::preparePath());
check('preparePath() int', fn () => Router::preparePath(12));
check('preparePath() array', fn () => Router::preparePath([]));
check('getRoutes() extra argument', fn () => count(Router::getRoutes(1)));
check('called as a callable', fn () => call_user_func([Router::class, 'match'], 'GET', '/args/callable'));
check('called by name', fn () => call_user_func('Utopia\\Http\\Router::match', 'GET', '/args/by-name'));
check('called with a spread', fn () => Router::match(...['GET', '/args/spread']));
check('first-class callable', fn () => (Router::match(...))('GET', '/args/fcc'));
check('arguments state', table(...));

// Generated table --------------------------------------------------------------------------

/** The paths requested of every generated table: the templates' own neighbourhoods and odd ones. */
$requests = [
    '', '/', '//', '///', '/0', '/0/', '/00', '/*', '/**', '/:::', '/a/:::', '?', '/?a=b', '/#x', '/%2F', '/a%2Fb',
    '/users', '/users/', '//users//', '/users/identities', '/users/identities/', '/users/abc', '/users/abc/',
    '/users/abc/sessions', '/users/identities/sessions', '/users/abc/sessions/def', '/users/0', '/users/0/sessions',
    '/users/ab%20c', '/users/ñandú', '/users/日本', "/users/\xff\xfe", "/users/a\0b", '/users/:userId', '/users/*',
    '/users/abc?x=1', '/users/abc#frag', '/users/abc/../def', '/users/./abc', '/USERS/abc', '/users/abc/sessions/',
    '/blog', '/blog/authors', '/blog/authors/comments', '/blog/test', '/blog/test/comments', '/blog/test/comments/1',
    '/blog/test/comments/:comment', '/blog/authors/comments/1', '/blog/0/comments', '/blog//comments',
    '/v1/databases/db/collections/col/attributes/enum/relationship', '/v1/databases/db/collections/col/attributes/enum/key',
    '/v1/databases/db/collections/col/attributes/key/relationship', '/v1/databases/db/collections/col/attributes/x/y',
    '/assets', '/assets/', '/assets/a', '/assets/a/b/c', '/assets/img', '/assets/img/a.png', '/assets/img/a/b',
    '/assets/*', '/assets/img/*', '/files/1/x', '/files/1/x/y', '/files/1/*', '/files/:id/*', '/files',
    '/target', '/alias1', '/alias2', '/alias/1', '/alias/one/two', '/al/1/2', '/al/1', '/unadded', '/unadded/x',
    '/café/1', '/caf%C3%A9/1', '/日本/語', '/a%20b/1', '/a b/1', "/\xff/1", "/a\0b/1", '/123', '/123/4', '/-1', '/007',
    '/dup/1/2', '/dup/1', '/colon/x', '/colon/::x', '/x/y/z', '/deep/' . str_repeat('s/', 99) . 'end',
    '/' . implode('/', range(0, 13)), '/' . implode('/', array_fill(0, 14, 'p')), '/' . str_repeat('long/', 200),
    '/' . str_repeat('x', 5000), '/multi', '/multi/1', '/m/1/2/3/4/5/6/7/8/9/10/11/12',
];
$methods = ['GET', 'POST', 'PUT', 'PATCH', 'DELETE', 'HEAD', 'OPTIONS', 'get', '', 'CONNECT', "G\0ET", '*'];

Router::reset();
check('empty state', table(...));
foreach (['GET', 'HEAD', 'get'] as $method) {
    emit("empty match {$method} /", matched($method, '/'));
}

/** Registers `$route` (with its aliases), printing the outcome of each call. */
function register(string $case, Route $route, array $aliases = []): Route
{
    check("{$case}: addRoute", fn () => Router::addRoute($route));
    foreach ($aliases as $alias) {
        check("{$case}: alias {$alias}", fn () => Router::addRouteAlias($alias, $route));
    }

    return $route;
}

// Placeholders, and static segments preferred where templates differ.
register('users', route('GET', '/users'));
register('users get', route('GET', '/users/:userId'));
register('users identities', route('GET', '/users/identities'));
register('users delete identity', route('DELETE', '/users/identities/:identityId'));
register('users sessions', route(['GET', 'DELETE'], '/users/:userId/sessions'));
register('users session', route('GET', '/users/:userId/sessions/:sessionId'));
register('users zero', route('GET', '/users/0'));
register('blog', route('GET', '/blog'));
register('blog authors', route('GET', '/blog/authors'));
register('blog authors comments', route('GET', '/blog/authors/comments'));
register('blog post', route('GET', '/blog/:post'));
register('blog post comments', route('GET', '/blog/:post/comments'));
register('blog comment', route('GET', '/blog/:post/comments/:comment'));
foreach (['enum' => '/v1/databases/:databaseId/collections/:collectionId/attributes/enum/:key', 'relationship' => '/v1/databases/:databaseId/collections/:collectionId/attributes/:key/relationship'] as $name => $path) {
    register("attributes {$name}", route('PATCH', $path));
}
// Wildcards: the root, prefixes, a prefix under a param, and another method's root.
register('assets', route('GET', '/assets/*'));
register('assets img', route('GET', '/assets/img/*'));
register('files', route('GET', '/files/:id/*'));
register('root wildcard post', route('POST', '*'));
register('root wildcard put', route('PUT', '/*'));
// Aliases: several, with params, on a route never added, and onto a taken template.
register('target', route('GET', '/target'), ['/alias1', '/alias2', '/alias/:x', '/al/:a/:b', '/alias1']);
$unadded = route(['GET', 'POST'], '/unadded/:never');
check('alias of a route never added', fn () => Router::addRouteAlias('/unadded', $unadded));
check('alias with a placeholder of a route never added', fn () => Router::addRouteAlias('/unadded/:other', $unadded));
check('alias onto a taken template', fn () => Router::addRouteAlias('/users/:anything', route('GET', '/elsewhere')));
check('alias with an unsupported method', fn () => Router::addRouteAlias('/nowhere', route(['GET', 'HEAD'], '/nowhere-else')));
check('alias with no methods', fn () => Router::addRouteAlias('/no-methods/:p', route([], '/no-methods')));
check('alias to the empty path', fn () => Router::addRouteAlias('', route('PATCH', '/empty-alias')));
// Paths PHP splits its own way: unicode, encodings, '0' segments, numeric templates, colons.
register('unicode', route('GET', '/café/:id'));
register('cjk', route('GET', '/日本/:word'));
register('encoded', route('GET', '/a%20b/:id'));
register('space', route('GET', '/a b/:id'));
register('bytes', route('GET', "/\xff/:id"));
register('nul', route('GET', "/a\0b/:id"));
register('numeric', route('GET', '/123'));
register('numeric param', route('GET', '/123/:n'));
register('negative', route('GET', '/-1'));
register('leading zero', route('GET', '/007'));
register('zero segments', route('POST', '/0/zero/0/:z'));
register('duplicate names', route('GET', '/dup/:a/:a'));
register('colons', route('GET', '/colon/::x'));
register('empty name', route('GET', '/colon/:'));
register('trailing slash', route('GET', '/x/y/z/'));
register('doubled slashes', route('PUT', '//x//y//'));
register('deep', route('GET', '/deep/' . str_repeat('s/', 99) . ':last'));
// Params at 13 distinct depths: a 14-segment path tries 2^13 templates.
for ($depth = 0; $depth < 13; $depth++) {
    register("depth {$depth}", route('PATCH', '/' . implode('/', array_fill(0, $depth, 'p')) . '/:q' . $depth . '/tail'));
}
register('many params', route('GET', '/m/:a/:b/:c/:d/:e/:f/:g/:h/:i/:j/:k/:l/:m'));
register('multiple methods', route(['GET', 'POST', 'PUT'], '/multi/:id'));
register('multiple methods duplicate', route(['GET', 'GET'], '/multi'));
// Refused registrations: methods, duplicates, the wildcard path with more methods.
register('unsupported method', route('HEAD', '/head'));
register('lowercase method', route('get', '/lower'));
register('empty method', route('', '/empty-method'));
register('no methods', route([], '/no-methods-added'));
register('unsupported additional method', route(['GET', 'OPTIONS'], '/additional'));
register('additional on the wildcard path', route(['GET', 'POST'], ''));
register('additional on the empty path', route(['DELETE', 'PATCH'], ''));
register('duplicate', route('GET', '/users/:other'));
register('duplicate additional', route(['POST', 'GET'], '/blog/:different'));
register('int method', route([5], '/int-method'));
register('bool method', route([true], '/bool-method'));
class KeyedRoute extends Route
{
    public function getMethods(): array
    {
        return [1 => 'POST', 2 => 'PUT'];
    }
}
register('methods keyed from 1', route('POST', '/keyed', KeyedRoute::class));
check('generated state', table(...));
foreach ($methods as $method) {
    foreach ($requests as $path) {
        emit("match {$method} {$path}", matched($method, $path));
    }
}

// Overrides.
check('override on', fn () => Router::setAllowOverride(true));
register('override get', route('GET', '/users/:replaced'));
register('override with more methods', route(['DELETE', 'GET'], '/users/identities'));
register('override wildcard', route('GET', '/assets/*'));
register('override root', route('POST', '*'));
register('override alias', route('GET', '/override-alias'), ['/alias1', '/target']);
check('override off', fn () => Router::setAllowOverride(false));
register('override refused again', route('GET', '/users/:again'));
check('overridden state', table(...));
foreach (['GET', 'DELETE', 'POST'] as $method) {
    foreach (['/users/abc', '/users/identities', '/assets/x', '/alias1', '/target', '/anything', '/al/1/2'] as $path) {
        emit("overridden match {$method} {$path}", matched($method, $path));
    }
}

// The method-agnostic wildcard.
$wildcard = route('', '');
check('setWildcard', fn () => Router::setWildcard($wildcard));
foreach (['GET', 'HEAD', 'OPTIONS', 'get', ''] as $method) {
    foreach (['/', '/nothing/here', '/users/abc', '/assets/x'] as $path) {
        emit("wildcard match {$method} {$path}", matched($method, $path));
    }
}
check('setWildcard again', fn () => Router::setWildcard(route('', '')));
emit('wildcard replaced match HEAD /', matched('HEAD', '/'));
check('setWildcard null', fn () => Router::setWildcard(null));
emit('wildcard removed match HEAD /', matched('HEAD', '/'));
emit('wildcard removed match GET /nothing', matched('GET', '/nothing'));
check('wildcard state', table(...));

// preparePath(), which records positions as addRoute() does.
foreach (['', '/', '/:a', 'a/:b', '/a/:b/c/:d', '/0/:x', '/:a/:a', '/::x', '/:', '/*', '/a/*', '/x/' . str_repeat('y/', 40) . ':z', "/\xff/:é", '/:123', '/:-1', '/:007'] as $path) {
    check("preparePath {$path}", fn () => Router::preparePath($path));
}
check('preparePath state', table(...));

// getRoutes() returns a copy: changing it changes nothing, and an earlier copy stays as it was.
$before = Router::getRoutes();
check('getRoutes copy changed', function () {
    $routes = Router::getRoutes();
    $routes['GET']['users/:::'] = 'changed';
    $routes['HEAD'] = [];

    return [count(Router::getRoutes()), exported(Router::getRoutes()['GET']['users/:::'])];
});
register('after copy', route('GET', '/after-copy'));
check('earlier copy', fn () => [count($before['GET']), isset($before['GET']['after-copy']), isset(Router::getRoutes()['GET']['after-copy'])]);

// Route subclasses: PHP calls their getPath(), getMethods(), setPathParam() and resolveParams().
// (Not getPath(): Router.php calls it once more for each additional method, the extension once.)
class LoggingRoute extends Route
{
    public static array $calls = [];

    public function getMethods(): array
    {
        self::$calls[] = ['getMethods'];

        return parent::getMethods();
    }

    public function setPathParam(int|string $key, int $index, string $path = ''): void
    {
        self::$calls[] = ['setPathParam', $key, $index, $path];
        parent::setPathParam((string) $key, $index, $path);
    }

    public function resolveParams(string $url, string $matchedTemplate = ''): array
    {
        self::$calls[] = ['resolveParams', $url, $matchedTemplate];

        return ['resolved' => $url] + parent::resolveParams($url, $matchedTemplate);
    }
}
$logging = register('logging', route(['GET', 'POST'], '/log/:a/:1/x/:007/:a', LoggingRoute::class), ['/log/:b', '/log2/*']);
foreach (['/log/1/2/x/3/4', '/log/1', '/log2/a', '/log/1/2/x/3'] as $path) {
    emit("logging match {$path}", matched('GET', $path));
}
check('logging calls', fn () => LoggingRoute::$calls);

class ThrowingRoute extends Route
{
    public static string $throwIn = '';

    public function getPath(): string
    {
        return self::$throwIn === 'getPath' ? throw new RuntimeException('from getPath') : parent::getPath();
    }

    public function getMethods(): array
    {
        return self::$throwIn === 'getMethods' ? throw new LogicException('from getMethods') : parent::getMethods();
    }

    public function setPathParam(string $key, int $index, string $path = ''): void
    {
        self::$throwIn === 'setPathParam' ? throw new DomainException('from setPathParam') : parent::setPathParam($key, $index, $path);
    }

    public function resolveParams(string $url, string $matchedTemplate = ''): array
    {
        return self::$throwIn === 'resolveParams' ? throw new UnexpectedValueException('from resolveParams') : parent::resolveParams($url, $matchedTemplate);
    }
}
foreach (['getPath', 'getMethods', 'setPathParam', 'resolveParams'] as $at) {
    ThrowingRoute::$throwIn = '';
    $throwing = route('GET', "/throwing/{$at}/:p", ThrowingRoute::class);
    ThrowingRoute::$throwIn = $at;
    check("throws in {$at}: addRoute", fn () => Router::addRoute($throwing));
    ThrowingRoute::$throwIn = '';
    check("throws in {$at}: addRoute again", fn () => Router::addRoute($throwing));
    ThrowingRoute::$throwIn = $at;
    emit("throws in {$at}: match", matched('GET', "/throwing/{$at}/1"));
    check("throws in {$at}: alias", fn () => Router::addRouteAlias("/throwing-alias/{$at}", $throwing));
}
ThrowingRoute::$throwIn = '';

// A route whose methods call the router back, as nothing should stop them doing.
class ReentrantRoute extends Route
{
    public function setPathParam(string $key, int $index, string $path = ''): void
    {
        parent::setPathParam($key, $index, $path);
        Router::preparePath('/reentrant/' . $key . '/:inner');
    }

    public function resolveParams(string $url, string $matchedTemplate = ''): array
    {
        $inner = Router::match('GET', '/users/inner');

        return parent::resolveParams($url, $matchedTemplate) + ['inner' => $inner?->params['replaced'] ?? null, 'count' => count(Router::getRoutes()['GET'])];
    }
}
register('reentrant', route('GET', '/reentrant/:outer', ReentrantRoute::class));

// A setPathParam() that registers the same template: Router.php stores the outer route over it.
class NestingRoute extends Route
{
    public static bool $nested = false;

    public function setPathParam(string $key, int $index, string $path = ''): void
    {
        parent::setPathParam($key, $index, $path);
        if (!self::$nested) {
            self::$nested = true;
            Router::addRoute(route('GET', '/nesting/:inner'));
            Router::addRouteAlias('/nesting-alias/:inner', route('POST', '/nesting-target'));
        }
    }
}
register('nesting', route(['GET', 'POST'], '/nesting/:outer', NestingRoute::class), ['/nesting-alias/:alias']);
foreach (['GET', 'POST'] as $method) {
    emit("nesting match {$method}", matched($method, '/nesting/x'));
    emit("nesting alias match {$method}", matched($method, '/nesting-alias/y'));
}
emit('reentrant match', matched('GET', '/reentrant/x'));
check('reentrant state', table(...));

// A Route keeps its params across reset(): an alias '/' of a route reads them, as PHP does.
$kept = route('GET', '/kept/:id');
register('kept', $kept, ['/']);
emit('kept match /', matched('GET', '/'));
check('reset', fn () => Router::reset());
check('reset state', table(...));
emit('after reset match', matched('GET', '/users/abc'));
register('kept again', $kept, ['/:other']);
emit('kept again match /', matched('GET', '/'));
emit('kept again match /x', matched('GET', '/x'));
emit('kept again match /kept/1', matched('GET', '/kept/1'));

// Forked processes, as Swoole's workers: each goes on with its own copy of the table.
if (class_exists(Swoole\Process::class)) {
    Router::reset();
    register('before fork', route('GET', '/forked/:id'));
    $children = [];
    for ($child = 0; $child < 2; $child++) {
        $process = new Swoole\Process(function (Swoole\Process $worker) use ($child): void {
            $seen = ['addRoute' => outcome(fn () => Router::addRoute(route('GET', '/child/' . ['first', 'second'][$child] . '/:x')))];
            foreach (['/forked/1', '/child/first/a', '/child/second/a'] as $path) {
                $seen[$path] = outcome(fn () => Router::match('GET', $path));
            }
            $seen['templates'] = array_keys(Router::getRoutes()['GET']);
            $worker->write(json_encode($seen, JSON_UNESCAPED_SLASHES));
        });
        $process->start();
        $children[] = [$process->read(), array_intersect_key(Swoole\Process::wait(), ['code' => 0, 'signal' => 0])];
    }
    check('fork children', fn () => $children);
    foreach (['/forked/1', '/child/first/a', '/child/second/a'] as $path) {
        emit("fork parent match {$path}", matched('GET', $path));
    }
    check('fork parent state', table(...));
}

// Real tables ------------------------------------------------------------------------------

/** Replays a recorded table's calls; returns the routes made, by recorded id. */
function replay(array $calls): array
{
    $routes = [];
    $get = function (?int $id, ?array $methods, ?string $path) use (&$routes): ?Route {
        if ($id === null) {
            return null;
        }

        return $routes[$id] ??= route($methods, $path);
    };
    foreach ($calls as $call) {
        match ($call[0]) {
            'override' => Router::setAllowOverride($call[1]),
            'route' => Router::addRoute($get($call[3], $call[1], $call[2])),
            'alias' => Router::addRouteAlias($call[1], $get($call[2], $call[3], $call[4])),
            'wildcard' => Router::setWildcard($get($call[1], $call[2], $call[3])),
        };
    }

    return $routes;
}

/** A param value, from a fixed pseudo-random sequence (the same on both sides). */
function value(): string
{
    $values = ['abc123', '0', '1', 'ñandú', '日本', 'a%2Fb', 'a b', '-', '_', ':::', '*', 'x.y', "\xff", '', 'unique()', str_repeat('z', 300), '6578c4fd2e3e0d37a1b2'];

    return $values[mt_rand(0, count($values) - 1)];
}

$tables = [__DIR__ . '/fixtures/http-router/appwrite.json'];
foreach (array_filter(explode(':', (string) getenv('HTTP_ROUTER_TABLES'))) as $extra) {
    $tables[] = $extra;
}
$summary = [];
foreach ($tables as $file) {
    $name = basename($file, '.json');
    $calls = json_decode(file_get_contents($file), true, flags: JSON_THROW_ON_ERROR)['calls'];
    mt_srand(7);
    $counts = ['route' => 0, 'wildcard' => 0, 'none' => 0];
    Router::reset();
    check("{$name}: replay", fn () => count(replay($calls)));
    check("{$name}: state", table(...));
    // Every path registered (routes and aliases) with each of its methods and the ones PHP refuses.
    $paths = [];
    foreach ($calls as $call) {
        if ($call[0] === 'route') {
            $paths[] = [$call[1], $call[2]];
        } elseif ($call[0] === 'alias') {
            $paths[] = [$call[3], $call[1]];
        }
    }
    $requested = 0;
    foreach ($paths as [$routeMethods, $path]) {
        $segments = explode('/', $path);
        $requestsFor = [];
        for ($variant = 0; $variant < 4; $variant++) {
            $filled = array_map(fn (string $segment): string => match (true) {
                str_starts_with($segment, ':') => value(),
                $segment === '*' => ['', 'a', 'a/b/c', '*'][$variant],
                default => $segment,
            }, $segments);
            $requestsFor[] = implode('/', $filled);
        }
        $base = $requestsFor[0];
        $requestsFor[] = $base . '/';
        $requestsFor[] = '/' . $base;
        $requestsFor[] = $base . '?project=console&x=1';
        $requestsFor[] = $base . '/extra';
        $requestsFor[] = substr($base, 0, (int) strrpos($base, '/'));
        $requestsFor[] = strtoupper($base);
        foreach (array_unique([...$routeMethods, 'HEAD', 'OPTIONS']) as $method) {
            foreach ($requestsFor as $request) {
                emit("{$name}: match {$method} {$request}", matched($method, $request));
                $requested++;
            }
        }
        emit("{$name}: match get {$base}", matched(strtolower($routeMethods[0] ?? 'get'), $base));
    }
    foreach (['/', '/v1', '/v1/', '/v1/nothing', '/v1/databases/x/collections/y/documents/z/extra/more', '/console/x/y', '/.well-known/acme-challenge/token', '/robots.txt', '/' . str_repeat('v1/', 50)] as $miss) {
        foreach (['GET', 'POST', 'DELETE'] as $method) {
            emit("{$name}: match {$method} {$miss}", matched($method, $miss));
        }
    }
    $summary[$name] = ['calls' => count($calls), 'templates' => array_sum(array_map(count(...), Router::getRoutes())), 'requests' => array_sum($counts)] + $counts;
}
fwrite(STDERR, json_encode($summary) . PHP_EOL);
