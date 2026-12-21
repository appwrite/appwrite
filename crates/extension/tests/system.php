<?php

// Parity corpus for utopia-php/system's System. The PHP class is gone, so it runs on the utopia
// extension's and its stdout is diffed against system.expected.jsonl, what it printed on the PHP class
// (appwrite/appwrite main ef387da2b9) before it was removed: every line must match. What depends on
// the machine is compared with what PHP's own functions read (the host name, memory, disk sizes, PATH
// and HOME), or by type, keys and range (the CPU, and what changes between two calls); the rest,
// x86_64 Linux's architecture included, exactly.

require __DIR__ . '/../../../vendor/autoload.php';

use Utopia\System\System;

if (!class_exists(System::class) || !(new ReflectionClass(System::class))->isInternal()) {
    fwrite(STDERR, 'Utopia\\System\\System is not the utopia extension\'s: this corpus checks the extension against pinned PHP output' . PHP_EOL);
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

/** $value, with floats and strings that are not UTF-8 spelled out. */
function exported(mixed $value): mixed
{
    if (is_array($value)) {
        $out = [];
        foreach ($value as $key => $item) {
            $out[] = [$key, exported($item)];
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

/** $line with this file's path as `(file)` and its line numbers as `(line)`, so the pinned output survives edits to it. */
function unplaced(string $line): string
{
    $out = '';
    $at = 0;
    while (($found = strpos($line, __FILE__, $at)) !== false) {
        $out .= substr($line, $at, $found - $at) . '(file)';
        $at = $found + strlen(__FILE__);
        foreach ([':', ' on line '] as $separator) {
            $digits = strspn($line, '0123456789', $at + strlen($separator));
            if (substr($line, $at, strlen($separator)) !== $separator || $digits === 0) {
                continue;
            }
            $out .= $separator . '(line)';
            $at += strlen($separator) + $digits;
            while (substr($line, $at, 2) === '}:' && ($digits = strspn($line, '0123456789', $at + 2)) > 0) {
                $out .= '}:(line)';
                $at += 2 + $digits;
            }
            break;
        }
    }

    return $out . substr($line, $at);
}

function emit(string $case, array $result): void
{
    echo unplaced((string) json_encode([$case, $result], JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_PARTIAL_OUTPUT_ON_ERROR | JSON_INVALID_UTF8_SUBSTITUTE)), PHP_EOL;
}

function check(string $case, callable $run): void
{
    emit($case, outcome($run));
}

/** A reading of this machine: its type, and whether it is what $php, PHP's own functions, read. */
function reading(string $case, callable $run, callable $php): void
{
    check($case, function () use ($run, $php): array {
        $value = $run();

        return [get_debug_type($value), $value === $php()];
    });
}

/** /proc/meminfo's $field in MiB, as PHP read it. */
function meminfo(string $field): ?int
{
    foreach (explode("\n", (string) file_get_contents('/proc/meminfo')) as $line) {
        if (str_starts_with($line, $field . ':')) {
            return intval(intval(trim(substr($line, strlen($field) + 1))) / 1024);
        }
    }

    return null;
}

/** What `php -r $code` prints and exits with, in a child process loading the same autoloader. */
function child(string $code, bool $strict = false): array
{
    $prelude = ($strict ? 'declare(strict_types=1); ' : '') . 'require ' . var_export(__DIR__ . '/../../../vendor/autoload.php', true) . '; use Utopia\System\System;';
    $process = proc_open([PHP_BINARY, '-d', 'display_errors=stderr', '-d', 'log_errors=0', '-r', $prelude . $code], [1 => ['pipe', 'w'], 2 => ['pipe', 'w']], $pipes);
    $stdout = stream_get_contents($pipes[1]);
    $stderr = stream_get_contents($pipes[2]);
    fclose($pipes[1]);
    fclose($pipes[2]);

    // Exceptions name the file and line, which differ: only the first line is compared.
    $stderr = trim($stderr);
    foreach ([' in /', ' in Command line code'] as $marker) {
        $at = strpos($stderr, $marker);
        if ($at !== false) {
            $stderr = substr($stderr, 0, $at);
        }
    }

    return ['stdout' => $stdout, 'stderr' => $stderr, 'exit' => proc_close($process)];
}

/**
 * A parameter as reflection shows it. `$directory` (default `__DIR__`) is only shown optional: an
 * internal method cannot declare that default, so the extension's has none (see README).
 */
function parameter(ReflectionParameter $p): array
{
    $shown = [$p->getName(), $p->getPosition(), (string) $p->getType(), $p->allowsNull(), $p->isOptional(), $p->isVariadic(), $p->isPassedByReference()];
    if ($p->getName() !== 'directory') {
        $shown[] = $p->isDefaultValueAvailable();
        $shown[] = $p->isDefaultValueAvailable() ? exported($p->getDefaultValue()) : null;
    }

    return $shown;
}

/**
 * The shape of a usage array: whether `total` comes last, the distinct keys and value types of the
 * rows (one per disk or interface of this machine, then the total), and whether every value is a
 * non-negative number.
 */
function shape(array $usage): array
{
    $rows = [];
    $sane = true;
    foreach ($usage as $row) {
        $types = [];
        foreach ($row as $column => $value) {
            $types[$column] = in_array(get_debug_type($value), ['int', 'float'], true) ? 'number' : get_debug_type($value);
            $sane = $sane && is_numeric($value) && $value >= 0;
        }
        if (!in_array($types, $rows, true)) {
            $rows[] = $types;
        }
    }

    return ['total last' => array_key_last($usage) === 'total', 'rows' => $rows, 'non-negative numbers' => $sane];
}

class Subsystem extends System
{
    public const ARM64 = 'redeclared';

    public static function getArch(): string
    {
        return 'riscv64';
    }
}

// Reflection -------------------------------------------------------------------------------

$class = new ReflectionClass(System::class);
check('class', fn () => [$class->getName(), $class->isFinal(), $class->isAbstract(), $class->getParentClass(), $class->getInterfaceNames(), $class->getStaticProperties(), $class->getDefaultProperties()]);
check('constants', fn () => $class->getConstants());
foreach ($class->getReflectionConstants() as $constant) {
    check("constant {$constant->getName()}", fn () => [$constant->isPublic(), $constant->isPrivate(), $constant->isFinal(), (string) $constant->getType()]);
}
$methods = array_values(array_filter($class->getMethods(), fn (ReflectionMethod $m): bool => $m->isPublic()));
check('public methods', fn () => array_map(fn (ReflectionMethod $m): string => $m->getName(), $methods));
foreach ($methods as $method) {
    check("method {$method->getName()}", fn () => [
        $method->isStatic(), $method->isFinal(), $method->isAbstract(), (string) $method->getReturnType(),
        $method->getNumberOfParameters(), $method->getNumberOfRequiredParameters(),
        array_map(parameter(...), $method->getParameters()),
    ]);
}

// Exact ----------------------------------------------------------------------------------------

check('getOS', fn () => System::getOS());
check('getArch', fn () => System::getArch());
check('getArchEnum', fn () => System::getArchEnum());
reading('getHostname', fn () => System::getHostname(), fn () => php_uname('n'));
reading('getCPUCores', fn () => System::getCPUCores(), fn () => count(array_filter(explode("\n", (string) file_get_contents('/proc/cpuinfo')), fn (string $line): bool => str_starts_with($line, 'processor'))));
check('getCPU', fn () => [get_debug_type($cpu = System::getCPU()), $cpu > 0 && $cpu <= System::getCPUCores()]);
reading('getMemoryTotal', fn () => System::getMemoryTotal(), fn () => meminfo('MemTotal'));
check('getMemory', fn () => [get_debug_type($memory = System::getMemory()), $memory >= 0 && $memory <= System::getMemoryTotal()]);
$packages = __DIR__ . '/../../../packages/system/src';
reading('getDiskTotal()', fn () => System::getDiskTotal(), fn () => intval(disk_total_space($packages) / 1024 / 1024));
reading('getDiskTotal(/)', fn () => System::getDiskTotal('/'), fn () => intval(disk_total_space('/') / 1024 / 1024));
reading('getDiskTotal(packages)', fn () => System::getDiskTotal($packages), fn () => intval(disk_total_space($packages) / 1024 / 1024));
check('getDiskTotal() is packages', fn () => System::getDiskTotal() === System::getDiskTotal(dirname((new ReflectionClass(\Composer\Autoload\ClassLoader::class))->getFileName(), 3) . '/packages/system/src'));
check('getDiskTotal(missing)', fn () => System::getDiskTotal('/no/such/directory'));
check('getDiskTotal(NUL)', fn () => System::getDiskTotal("/tmp\0x"));
check('getDiskTotal(int)', fn () => System::getDiskTotal(1));
check('getDiskTotal(array)', fn () => System::getDiskTotal([]));
check('getDiskFree(missing)', fn () => System::getDiskFree('/no/such/directory'));
check('getDiskFree(NUL)', fn () => System::getDiskFree("/tmp\0x"));
foreach (['isArm64', 'isArmV7', 'isArmV8', 'isX86', 'isPPC'] as $method) {
    check($method, fn () => System::$method());
}
foreach ([System::X86, System::PPC, System::ARM64, System::ARMV7, System::ARMV8, 'throw', '', 'X86', 'x86_64', "\xff", "x86\0"] as $arch) {
    check('isArch(' . bin2hex($arch) . ')', fn () => System::isArch($arch));
}
check('isArch()', fn () => System::isArch(...[]));
check('isArch(null)', fn () => System::isArch(null));
check('isArch(array)', fn () => System::isArch([]));
check('isArch(int)', fn () => System::isArch(86));
check('isArch(Stringable)', fn () => System::isArch(new class () {
    public function __toString(): string
    {
        return 'x86';
    }
}));
check('getOS(extra)', fn () => System::getOS(1, 2));
check('Subsystem', fn () => [Subsystem::getArchEnum(), Subsystem::isArch(System::X86), Subsystem::ARM64, Subsystem::X86, Subsystem::getArch()]);

// getEnv ---------------------------------------------------------------------------------------

putenv('UTOPIA_SYSTEM_SET=value');
putenv('UTOPIA_SYSTEM_EMPTY=');
putenv('UTOPIA_SYSTEM_ZERO=0');
putenv('UTOPIA_SYSTEM_ZEROS=00');
putenv('UTOPIA_SYSTEM_SPACE= ');
putenv('UTOPIA_SYSTEM_FALSE=false');
putenv('UTOPIA_SYSTEM_BYTES=' . "\xff\xfe");
putenv('UTOPIA_SYSTEM_LONG=' . str_repeat('x', 100000));
putenv('UTOPIA_SYSTEM_EQUALS=a=b');
putenv('UTOPIA_SYSTEM_UNSET=gone');
putenv('UTOPIA_SYSTEM_UNSET');
putenv('123=numeric');
$names = ['UTOPIA_SYSTEM_SET', 'UTOPIA_SYSTEM_EMPTY', 'UTOPIA_SYSTEM_ZERO', 'UTOPIA_SYSTEM_ZEROS', 'UTOPIA_SYSTEM_SPACE', 'UTOPIA_SYSTEM_FALSE',
    'UTOPIA_SYSTEM_BYTES', 'UTOPIA_SYSTEM_LONG', 'UTOPIA_SYSTEM_EQUALS', 'UTOPIA_SYSTEM_UNSET', 'UTOPIA_SYSTEM_MISSING', 'utopia_system_set',
    'UTOPIA_SYSTEM_EQUALS=a', 'UTOPIA_SYSTEM_SET=value', "UTOPIA_SYSTEM_SET\0junk", '', '123', 'PATH', 'HOME'];
foreach ($names as $name) {
    $label = bin2hex($name);
    foreach (['' => [], ', default' => ['default'], ', null' => [null], ", ''" => [''], ", '0'" => ['0']] as $suffix => $default) {
        $run = fn () => System::getEnv($name, ...$default);
        // PATH and HOME differ between machines: compared with getenv().
        if (in_array($name, ['PATH', 'HOME'], true)) {
            reading("getEnv($label$suffix)", $run, fn () => getenv($name) ?: ($default[0] ?? null));
        } else {
            check("getEnv($label$suffix)", $run);
        }
    }
}
check('getEnv(int)', fn () => System::getEnv(123));
check('getEnv(float)', fn () => System::getEnv(1.5));
check('getEnv(bool)', fn () => System::getEnv(true));
check('getEnv(null)', fn () => System::getEnv(null));
check('getEnv(array)', fn () => System::getEnv([]));
check('getEnv(object)', fn () => System::getEnv(new stdClass()));
check('getEnv(Stringable)', fn () => System::getEnv(new class () {
    public function __toString(): string
    {
        return 'UTOPIA_SYSTEM_SET';
    }
}));
check('getEnv()', fn () => System::getEnv(...[]));
check('getEnv(missing, int default)', fn () => System::getEnv('UTOPIA_SYSTEM_MISSING', 5));
check('getEnv(missing, float default)', fn () => System::getEnv('UTOPIA_SYSTEM_MISSING', 1.5));
check('getEnv(missing, bool default)', fn () => System::getEnv('UTOPIA_SYSTEM_MISSING', false));
check('getEnv(missing, array default)', fn () => System::getEnv('UTOPIA_SYSTEM_MISSING', []));
check('getEnv(set, array default)', fn () => System::getEnv('UTOPIA_SYSTEM_SET', []));
check('getEnv(missing, Stringable default)', fn () => System::getEnv('UTOPIA_SYSTEM_MISSING', new class () {
    public function __toString(): string
    {
        return 'from object';
    }
}));
check('getEnv(named)', fn () => System::getEnv(default: 'd', name: 'UTOPIA_SYSTEM_MISSING'));
check('getEnv(named name)', fn () => System::getEnv(name: 'UTOPIA_SYSTEM_SET'));
check('getEnv(unknown named)', fn () => System::getEnv('UTOPIA_SYSTEM_SET', fallback: 'x'));
check('getEnv(extra)', fn () => System::getEnv('UTOPIA_SYSTEM_SET', 'd', 'extra'));
check('getEnv(callable)', fn () => array_map([System::class, 'getEnv'], ['UTOPIA_SYSTEM_SET', 'UTOPIA_SYSTEM_ZERO'], ['a', 'b']));
check('getEnv(call_user_func)', fn () => call_user_func('Utopia\System\System::getEnv', 'UTOPIA_SYSTEM_MISSING', 'cuf'));
check('getEnv(first-class)', fn () => (System::getEnv(...))('UTOPIA_SYSTEM_SET'));
check('getEnv(subclass)', fn () => Subsystem::getEnv('UTOPIA_SYSTEM_SET'));
check('getEnv(putenv between)', function () {
    $seen = [System::getEnv('UTOPIA_SYSTEM_CHANGING', 'unset')];
    putenv('UTOPIA_SYSTEM_CHANGING=first');
    $seen[] = System::getEnv('UTOPIA_SYSTEM_CHANGING', 'unset');
    putenv('UTOPIA_SYSTEM_CHANGING=second');
    $seen[] = System::getEnv('UTOPIA_SYSTEM_CHANGING', 'unset');
    putenv('UTOPIA_SYSTEM_CHANGING=0');
    $seen[] = System::getEnv('UTOPIA_SYSTEM_CHANGING', 'unset');
    putenv('UTOPIA_SYSTEM_CHANGING');
    $seen[] = System::getEnv('UTOPIA_SYSTEM_CHANGING', 'unset');

    return $seen;
});
check('getEnv(returned default is the same)', function () {
    $default = str_repeat('d', 3);

    return System::getEnv('UTOPIA_SYSTEM_MISSING', $default) === $default;
});
check('getEnv strict int name', fn () => child('var_dump(System::getEnv(123));', true));
check('getEnv strict int default', fn () => child('var_dump(System::getEnv("UTOPIA_SYSTEM_MISSING", 5));', true));
check('getEnv strict null default', fn () => child('var_dump(System::getEnv("UTOPIA_SYSTEM_MISSING", null));', true));
check('getEnv weak int default', fn () => child('var_dump(System::getEnv("UTOPIA_SYSTEM_MISSING", 5));'));
check('getEnv child environment', fn () => child('var_dump(System::getEnv("UTOPIA_SYSTEM_SET"), System::getEnv("UTOPIA_SYSTEM_ZERO", "z"));'));
check('isArch strict int', fn () => child('var_dump(System::isArch(86));', true));
check('getCPUUsage strict string', fn () => child('var_dump(System::getCPUUsage("1"));', true));

// Changes between calls: type, keys and range ---------------------------------------------------

check('getMemoryFree', fn () => [get_debug_type($free = System::getMemoryFree()), $free >= 0 && $free <= System::getMemoryTotal()]);
check('getMemoryAvailable', fn () => [get_debug_type($available = System::getMemoryAvailable()), $available >= 0 && $available <= System::getMemoryTotal()]);
check('getDiskFree()', fn () => [get_debug_type($free = System::getDiskFree()), $free >= 0 && $free <= System::getDiskTotal()]);
check('getDiskFree(/)', fn () => [get_debug_type($free = System::getDiskFree('/')), $free >= 0 && $free <= System::getDiskTotal('/')]);
check('getCPUUsage', fn () => [get_debug_type($usage = System::getCPUUsage()), $usage >= 0 && $usage <= 100]);
check('getCPUUsage(1)', fn () => [get_debug_type($usage = System::getCPUUsage(1)), $usage >= 0 && $usage <= 100]);
check('getCPUUsage(true)', fn () => [get_debug_type($usage = System::getCPUUsage(true)), $usage >= 0 && $usage <= 100]);
check('getCPUUsage(-1)', fn () => System::getCPUUsage(-1));
check('getCPUUsage(1.5)', fn () => [get_debug_type($usage = System::getCPUUsage(1.5)), $usage >= 0 && $usage <= 100]);
check('getCPUUsage(abc)', fn () => System::getCPUUsage('abc'));
check('getCPUUsage(null)', fn () => System::getCPUUsage(null));
check('getIOUsage', function () {
    $start = hrtime(true);
    $usage = System::getIOUsage();

    return [shape($usage), (hrtime(true) - $start) >= 0.9e9];
});
check('getIOUsage(0)', fn () => shape(System::getIOUsage(0)));
check('getIOUsage(-1)', fn () => System::getIOUsage(-1));
check('getIOUsage(abc)', fn () => System::getIOUsage('abc'));
check('getNetworkUsage', function () {
    $start = hrtime(true);
    $usage = System::getNetworkUsage();

    // One second per interface, then the total.
    return [shape($usage), array_map(get_debug_type(...), array_merge(...array_values($usage))), (hrtime(true) - $start) >= (count($usage) - 1) * 0.9e9];
});
check('getNetworkUsage(0)', fn () => shape(System::getNetworkUsage(0)));
check('getNetworkUsage(-1)', fn () => System::getNetworkUsage(-1));
check('getNetworkUsage(array)', fn () => System::getNetworkUsage([]));

// The waits are PHP's sleep(): under Swoole's hooks they yield to the other coroutines -----------

if (extension_loaded('swoole')) {
    check('coroutines', function () {
        $order = [];
        $start = hrtime(true);
        Swoole\Coroutine::set(['hook_flags' => SWOOLE_HOOK_ALL]);
        Swoole\Coroutine\run(function () use (&$order) {
            Swoole\Coroutine::create(function () use (&$order) {
                $order[] = 'cpu start';
                System::getCPUUsage(1);
                $order[] = 'cpu end';
            });
            Swoole\Coroutine::create(function () use (&$order) {
                $order[] = 'io start';
                System::getIOUsage(1);
                $order[] = 'io end';
            });
            Swoole\Coroutine::create(function () use (&$order) {
                $order[] = 'other ran while they slept';
            });
        });
        Swoole\Coroutine::set(['hook_flags' => 0]);

        $ends = \array_slice($order, 3);
        \sort($ends);

        // Blocking waits would take two seconds, and run the third coroutine last.
        return [[...\array_slice($order, 0, 3), ...$ends], (hrtime(true) - $start) < 1.8e9];
    });
}
