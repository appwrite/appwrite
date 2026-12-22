<?php

// Parity corpus for packages/emails' validators (Utopia\Emails\Validator\*). The PHP classes are
// gone, so it runs on the utopia extension's and its stdout is diffed against
// emails-validators.expected.jsonl, what it printed on the PHP classes (appwrite/appwrite main
// ef387da2b9) before they were removed: every line must match.

require __DIR__ . '/../../../vendor/autoload.php';

use Utopia\Emails\Validator\Email;
use Utopia\Emails\Validator\EmailCorporate;
use Utopia\Emails\Validator\EmailDomain;
use Utopia\Emails\Validator\EmailLocal;
use Utopia\Emails\Validator\EmailNotDisposable;
use Utopia\Validator\Validator;

const CLASSES = [Email::class, EmailCorporate::class, EmailDomain::class, EmailLocal::class, EmailNotDisposable::class];

foreach (CLASSES as $class) {
    if (!(new ReflectionClass($class))->isInternal()) {
        fwrite(STDERR, $class . ' is not the utopia extension\'s: this corpus checks the extension against pinned PHP output' . PHP_EOL);
        exit(1);
    }
}
// The PHP classes parsed with the extension's Email and Domain: what the pinned output was made with.
if (!(new ReflectionClass(\Utopia\Emails\Email::class))->isInternal() || !(new ReflectionClass(\Utopia\Domains\Domain::class))->isInternal()) {
    fwrite(STDERR, 'Utopia\\Emails\\Email and Utopia\\Domains\\Domain are the extension\'s' . PHP_EOL);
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

/** Object ids, numbered in the order a case first shows them: handles differ between runs. */
$ids = null;

/** $value with every object as its class, a stable id and its properties. */
function exported(mixed $value, int $depth = 0): mixed
{
    global $ids;
    if (is_array($value)) {
        $out = [];
        foreach ($value as $key => $item) {
            $out[] = [$key, exported($item, $depth)];
        }

        return ['array' => $out];
    }
    if ($value instanceof UnitEnum) {
        return ['enum' => $value::class . '::' . $value->name];
    }
    if (is_object($value)) {
        $ids ??= new SplObjectStorage();
        if (!isset($ids[$value])) {
            $ids[$value] = count($ids) + 1;
        }
        $shown = ['class' => get_debug_type($value), 'id' => $ids[$value]];
        if ($depth < 3) {
            $properties = [];
            foreach ((array) $value as $key => $item) {
                $at = strrpos($key, "\0");
                $properties[] = [$at === false ? $key : substr($key, $at + 1), exported($item, $depth + 1)];
            }
            $shown['properties'] = $properties;
        }

        return $shown;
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
    global $warnings, $ids;
    $warnings = [];
    $ids = null;
    try {
        $result = ['value' => exported($run())];
    } catch (Throwable $e) {
        $message = $e->getMessage();
        $result = ['throws' => $e::class, 'message' => mb_check_encoding($message, 'UTF-8') ? $message : bin2hex($message), 'code' => $e->getCode()];
        if ($e->getPrevious() !== null) {
            $result['previous'] = [$e->getPrevious()::class, $e->getPrevious()->getMessage(), $e->getPrevious()->getCode()];
        }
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

/** $dump with each object handle ("#12 ") dropped: handles differ between runs. */
function withoutHandles(string $dump): string
{
    $parts = explode('#', $dump);
    foreach ($parts as $i => $part) {
        $digits = strspn($part, '0123456789');
        if ($i > 0 && $digits > 0 && ($part[$digits] ?? '') === ' ') {
            $parts[$i] = substr($part, $digits);
        }
    }

    return implode('#', $parts);
}

/** What `php -r $code` prints and exits with, in a child process loading the same autoloader. */
function child(string $code, bool $strict = false): array
{
    $prelude = ($strict ? 'declare(strict_types=1); ' : '') . 'require ' . var_export(__DIR__ . '/../../../vendor/autoload.php', true) . '; use Utopia\Emails\Validator\{Email, EmailCorporate, EmailDomain, EmailLocal, EmailNotDisposable};';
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

    // Object handles depend on how many objects the autoloader made first, so they are dropped.
    $stdout = preg_replace('/#\d+ /', '# ', $stdout);

    return ['stdout' => $stdout, 'stderr' => $stderr, 'exit' => proc_close($process)];
}

/** A parameter as reflection shows it. */
function parameter(ReflectionParameter $p): array
{
    $default = null;
    if ($p->isDefaultValueAvailable()) {
        $default = [exported($p->getDefaultValue()), $p->isDefaultValueConstant() ? $p->getDefaultValueConstantName() : null];
    }

    return [
        $p->getName(), $p->getPosition(), (string) $p->getType(), $p->hasType(), $p->allowsNull(), $p->isOptional(), $p->isVariadic(),
        $p->isPassedByReference(), $p->isPromoted(), $p->isDefaultValueAvailable(), $default,
    ];
}

// PHP subclasses, declared before the cases use them -----------------------------------------

/** An email validator that also accepts one keyword, as Appwrite's CustomId does for keys. */
class KeywordEmail extends Email
{
    public function __construct(private readonly string $keyword, bool $allowEmpty = false)
    {
        parent::__construct($allowEmpty);
    }

    public function isValid($value): bool
    {
        return $value === $this->keyword || parent::isValid($value);
    }

    public function getDescription(): string
    {
        return parent::getDescription() . ', or ' . $this->keyword;
    }

    public function state(): bool
    {
        return $this->allowEmpty;
    }
}

/** An email validator that never calls the parent's constructor. */
class UnconstructedEmail extends Email
{
    public function __construct()
    {
    }
}

/** An email validator that sets the property itself. */
class SelfInitializedEmail extends Email
{
    public function __construct()
    {
        $this->allowEmpty = true;
    }
}

/** An email validator that redeclares the property public, with a default. */
class PublicAllowEmpty extends Email
{
    public bool $allowEmpty = true;
}

/** A corporate validator that is also strict about the local part, through the parent's code. */
class StrictCorporate extends EmailCorporate
{
    public function isValid($value): bool
    {
        return parent::isValid($value) && (new EmailLocal())->isValid($value);
    }

    public function getDescription(): string
    {
        return 'strict: ' . parent::getDescription();
    }
}

/** A domain validator with a constructor of its own. */
class NamedDomain extends EmailDomain
{
    public function __construct(public string $name = 'domain')
    {
    }
}

/** Not disposable, and not the one blocked address. */
class BlockingNotDisposable extends EmailNotDisposable
{
    public function isValid(mixed $value): bool
    {
        return $value !== 'blocked@example.com' && parent::isValid($value);
    }
}

/** A local validator that overrides isArray() and getType(). */
class ArrayLocal extends EmailLocal
{
    public function isArray(): bool
    {
        return true;
    }

    public function getType(): string
    {
        return self::TYPE_ARRAY;
    }
}

// 1. The classes, as reflection shows them. `isInternal()`, the file and the doc comments differ by
// construction.
foreach (CLASSES as $name) {
    $class = new ReflectionClass($name);
    check('class ' . $name, fn () => [
        'abstract' => $class->isAbstract(), 'final' => $class->isFinal(), 'parent' => ($class->getParentClass() ?: null)?->getName(),
        'interfaces' => $class->getInterfaceNames(), 'constructor' => $class->getConstructor()?->getName(),
        'instantiable' => $class->isInstantiable(), 'cloneable' => $class->isCloneable(), 'modifiers' => Reflection::getModifierNames($class->getModifiers()),
        'constants' => $class->getConstants(), 'static' => $class->getStaticProperties(), 'defaults' => $class->getDefaultProperties(),
        'methods' => get_class_methods($name), 'short' => $class->getShortName(), 'namespace' => $class->getNamespaceName(),
        'subclass of Validator' => $class->isSubclassOf(Validator::class), 'readonly' => $class->isReadOnly(),
        'attributes' => array_map(fn ($a) => $a->getName(), $class->getAttributes()),
    ]);
    foreach ($class->getProperties() as $property) {
        check('property ' . $name . '::$' . $property->getName(), fn () => [
            $property->getDeclaringClass()->getName(), Reflection::getModifierNames($property->getModifiers()), (string) $property->getType(),
            $property->hasType(), $property->getType()?->allowsNull(), $property->hasDefaultValue(), $property->getDefaultValue(),
            $property->isPromoted(), $property->isReadOnly(), $property->isStatic(), $property->isPrivate(), $property->isProtected(),
        ]);
    }
    check('property order ' . $name, fn () => array_map(fn ($p) => $p->getName(), $class->getProperties()));
    foreach ($class->getMethods() as $method) {
        check('method ' . $name . '::' . $method->getName(), fn () => [
            $method->getDeclaringClass()->getName(), Reflection::getModifierNames($method->getModifiers()), $method->isStatic(), $method->isAbstract(),
            (string) $method->getReturnType(), $method->getReturnType()?->allowsNull(), $method->hasTentativeReturnType(), $method->returnsReference(),
            $method->getNumberOfParameters(), $method->getNumberOfRequiredParameters(), array_map(parameter(...), $method->getParameters()),
            $method->isConstructor(), $method->isPublic(), $method->isPrivate(), $method->isFinal(),
        ]);
    }
}

// 2. isValid() over every validator and value ------------------------------------------------

/** The validators, as the package and Appwrite build them. */
$validators = [
    'Email()' => fn () => new Email(),
    'Email(true)' => fn () => new Email(true),
    'Email(allowEmpty: true)' => fn () => new Email(allowEmpty: true),
    'Email(false)' => fn () => new Email(false),
    'EmailCorporate()' => fn () => new EmailCorporate(),
    'EmailDomain()' => fn () => new EmailDomain(),
    'EmailLocal()' => fn () => new EmailLocal(),
    'EmailNotDisposable()' => fn () => new EmailNotDisposable(),
];

/** Strings, valid and not, for each rule and boundary. */
$locals = [
    'a', 'user', 'User.Name', 'user.name+tag', 'user+tag+more', 'user-name', 'user_name', 'u123', '0', '00', 'a0',
    'first.last', '.user', 'user.', 'us..er', 'a.b.c.d', '+', '+tag', 'user+', '-', '_', 'a!b', "a'b", 'a#b', 'a$b', 'a%b', 'a&b',
    'a*b', 'a/b', 'a=b', 'a?b', 'a^b', 'a`b', 'a{b}', 'a|b', 'a~b', '"john doe"', '"a@b"', '"a\\"b"', '"a\\\\b"', '""', '"a..b"', '"a"b',
    'a"b"', '(comment)john', 'john(comment)', 'a b', 'ä', 'äb', 'Ünïcødé', '用户', '😀', "\xff", "a\xffb", "a\0b", "a\nb", "a\tb",
    str_repeat('a', 63), str_repeat('a', 64), str_repeat('a', 65), str_repeat('ä', 33), str_repeat('ä', 64), str_repeat('ä', 65),
    str_repeat('a.', 32) . 'a', 'ABC', 'MiXeD.CaSe',
];
$domains = [
    'example.com', 'EXAMPLE.COM', 'Example.Com', 'gmail.com', 'googlemail.com', 'outlook.com', 'hotmail.com', 'yahoo.com', 'yahoo.co.uk',
    'icloud.com', 'protonmail.com', 'proton.me', 'fastmail.com', 'walla.com', 'yandex.ru', 'mailinator.com', 'x.mailinator.com',
    '10minutemail.com', 'guerrillamail.com', 'temp-mail.org', 'yopmail.com', '6s.lucktaro.com', 'lucktaro.com', 'company.org', 'appwrite.io',
    'mail.company.co.uk', 'company.co.uk', 'co.uk', 'uk', 'com', 'localhost', 'example.test', 'test', 'example.localhost', 'example.invalid',
    'example.example', 'example.invalidtld', 'example.c', 'example.museum', 'example.xn--p1ai', 'xn--bcher-kva.de', 'bücher.de', 'пример.рф',
    '例え.jp', 'münchen.de', '0.example.com', 'a.0', '0', 'a.b', 'a-b.com', '-ab.com', 'ab-.com', 'a_b.com', 'a..com', '.example.com',
    'example.com.', 'example..com', 'example.com..', 'ex ample.com', 'example.com/path', 'http://x.com', 'HTTP://x.com', 'https://x.com/a',
    '[127.0.0.1]', '[IPv6:::1]', '[IPv6:2001:db8::1]', '[300.0.0.1]', '127.0.0.1', '192.168.0.1', '[127.0.0.1', '::1', 'it.com', 'x.it.com',
    'blogspot.com', 'user.blogspot.com', 'github.io', 'appwrite.github.io', 'compute.amazonaws.com', 'ec2.compute.amazonaws.com', 's3.amazonaws.com',
    str_repeat('a', 63) . '.com', str_repeat('a', 64) . '.com', str_repeat('a.', 125) . 'com', str_repeat('a.', 126) . 'com', str_repeat('ab.', 84) . 'com',
    str_repeat('ä', 10) . '.com', "exa\0mple.com", "example.com\n", "\xff.com", 'ex%ample.com', 'exa$mple.com', '*.example.com', 'example.co.jp',
];
$strings = ['', ' ', '0', '@', '@@', 'a@', '@a', 'a', 'plainaddress', 'a@b@c.com', '@example.com', 'a@@example.com', 'mailto:a@example.com'];
foreach ($locals as $local) {
    $strings[] = $local . '@example.com';
}
foreach ($domains as $domain) {
    $strings[] = 'user@' . $domain;
    $strings[] = 'first.last+tag@' . $domain;
}
foreach (['user@example.com', 'User.Name+Tag@Gmail.COM', 'a@mailinator.com', 'a@company.org'] as $base) {
    foreach (['', ' ', '  ', "\t", "\n", "\r", "\r\n", "\0", "\x0B", "\x0C", "\x01", "\x1F", "\x7F", "\xA0", "\xC2\xA0", "\u{2003}", "\u{FEFF}", "\u{200B}", 'x'] as $pad) {
        $strings[] = $pad . $base;
        $strings[] = $base . $pad;
        $strings[] = $pad . $base . $pad;
    }
    $at = strpos($base, '@');
    foreach ([' ', "\t", "\0", "\n", "\x7F"] as $inside) {
        $strings[] = substr($base, 0, $at) . $inside . substr($base, $at);
        $strings[] = substr($base, 0, $at + 1) . $inside . substr($base, $at + 1);
    }
}
$strings[] = str_repeat('a', 10000) . '@example.com';
$strings[] = 'a@' . str_repeat('b', 10000) . '.com';
$strings[] = str_repeat('a@', 5000);
$strings[] = str_repeat("\0", 300);
$strings[] = str_repeat(' ', 300) . 'a@example.com';
$strings[] = str_repeat('😀', 100) . '@example.com';
$strings = array_values(array_unique($strings));

/** Values that are not strings: isValid() refuses them before anything else. */
$others = [
    'int' => 123, 'zero' => 0, 'negative' => -5, 'float' => 1.5, 'true' => true, 'false' => false, 'null' => null,
    'array' => ['a@example.com'], 'empty array' => [], 'object' => new stdClass(), 'stringable' => new class () {
        public function __toString(): string
        {
            return 'a@example.com';
        }
    },
    'enum' => \Utopia\Query\Method::Equal, 'closure' => fn () => 'a@example.com', 'NAN' => NAN, 'INF' => INF,
];

foreach ($validators as $label => $make) {
    check("$label built", function () use ($make) {
        $validator = $make();

        return [$validator, $validator->getDescription(), $validator->isArray(), $validator->getType()];
    });
    $validator = $make();
    $results = [];
    foreach ($strings as $s) {
        $results[bin2hex($s)] = $validator->isValid($s);
    }
    check("$label isValid strings", fn () => $results);
    foreach ($others as $name => $value) {
        check("$label isValid $name", fn () => $validator->isValid($value));
    }
}

// Seeded random strings over the pieces the rules look at, against every validator.
mt_srand(2026);
$pieces = [
    'a', 'Z', '0', '9', '.', '..', '+', '-', '_', '@', '@', '@', ' ', '"', '\\', '(', ')', '[', ']', ':', ',', ';', '<', '>', '!', '#', '%',
    'ä', 'ü', '用', '😀', "\0", "\n", "\r", "\t", "\x0B", "\x01", "\x7F", "\xff", "\xc3", "\xC2\xA0", 'user', 'john.doe', 'tag',
    'gmail.com', 'googlemail.com', 'mailinator.com', 'example.com', 'company.org', 'co.uk', '.test', '.localhost', 'xn--', 'bücher',
    '127.0.0.1', 'IPv6:', '::1', 'com', 'io', 'museum', 'http://', '0', '-',
];
$generated = [];
for ($i = 0; $i < 20000; $i++) {
    $s = '';
    $length = mt_rand(0, 10);
    for ($j = 0; $j < $length; $j++) {
        $s .= $pieces[mt_rand(0, count($pieces) - 1)];
    }
    switch (mt_rand(0, 9)) {
        case 0:
            $s = str_repeat('k', mt_rand(55, 70)) . $s;
            break;
        case 1:
            $s .= '@' . str_repeat('d.', mt_rand(100, 130)) . 'com';
            break;
        case 2:
            $s = 'user@' . $s;
            break;
        case 3:
            $s .= '@example.com';
            break;
    }
    $generated[] = $s;
}
foreach ($validators as $label => $make) {
    $validator = $make();
    $accepted = [];
    foreach ($generated as $i => $s) {
        if ($validator->isValid($s)) {
            $accepted[] = $i;
        }
    }
    check("$label generated", fn () => [count($accepted), md5(implode(',', $accepted))]);
}

// Every byte on its own, and in each position of an address.
foreach ($validators as $label => $make) {
    $validator = $make();
    $accepted = [];
    for ($byte = 0; $byte < 256; $byte++) {
        $c = chr($byte);
        foreach ([$c, "$c@example.com", "a{$c}b@example.com", "ab@ex{$c}ample.com", "ab@example.com$c", "{$c}ab@example.com", "ab@{$c}example.com"] as $k => $s) {
            if ($validator->isValid($s)) {
                $accepted[] = "$byte/$k";
            }
        }
    }
    check("$label bytes", fn () => [count($accepted), implode(' ', $accepted)]);
}

// 3. The constructor: coercion, names, errors -----------------------------------------------

$arguments = [
    'none' => [], 'true' => [true], 'false' => [false], '"1"' => ['1'], '"0"' => ['0'], '""' => [''], '1' => [1], '0' => [0], '2' => [2],
    '1.0' => [1.0], '0.5' => [0.5], '0.0' => [0.0], 'NAN' => [NAN], '"yes"' => ['yes'], '"false"' => ['false'], 'null' => [null],
    'array' => [[]], 'object' => [new stdClass()], 'two' => [true, 'extra'], 'three' => [false, 1, 2],
];
foreach ($arguments as $label => $args) {
    check("new Email $label", function () use ($args) {
        $email = new Email(...$args);

        return [$email, $email->getDescription(), $email->isValid(''), $email->isValid('a@example.com'), $email->isValid(' a@example.com')];
    });
}
foreach (CLASSES as $name) {
    check("new $name with arguments", fn () => [new $name(true), new $name(1, 2, 3)]);
}
check('Email named', fn () => [new Email(allowEmpty: true), new Email(allowEmpty: false)]);
check('Email unknown named', fn () => new Email(other: true));
check('EmailLocal unknown named', fn () => new EmailLocal(other: true));
check('Email spread', fn () => new Email(...['allowEmpty' => true]));
check('Email strict bool', fn () => child('var_dump(new Email(1));', true));
check('Email strict string', fn () => child('var_dump(new Email("1"));', true));
check('Email strict null', fn () => child('var_dump(new Email(null));', true));
check('Email strict valid', fn () => child('var_dump((new Email(true))->isValid(""), (new Email())->isValid(1), (new EmailLocal())->isValid(1.5), (new EmailDomain())->getDescription());', true));
check('Email weak', fn () => child('var_dump(new Email("0"), new Email(1.0), new Email(""));'));
foreach (CLASSES as $name) {
    $short = (new ReflectionClass($name))->getShortName();
    check("$short isValid no argument", fn () => (new $name())->isValid());
    check("$short isValid extra arguments", fn () => (new $name())->isValid('a@example.com', 'b'));
    check("$short isValid named", fn () => (new $name())->isValid(value: 'a@example.com'));
    check("$short isValid unknown named", fn () => (new $name())->isValid(other: 'a@example.com'));
    check("$short isValid spread", fn () => (new $name())->isValid(...['a@example.com']));
    check("$short methods extra arguments", fn () => [(new $name())->getDescription(1), (new $name())->isArray(1), (new $name())->getType(1)]);
    check("$short isValid reference", function () use ($name) {
        $value = 'a@example.com';
        $ref = &$value;
        $array = ['user@company.org', ''];

        return [(new $name())->isValid($ref), (new $name())->isValid($array[0]), (new $name())->isValid($array[1])];
    });
    check("$short call_user_func", fn () => [call_user_func([new $name(), 'isValid'], 'a@example.com'), call_user_func_array([new $name(), 'isValid'], ['value' => 'a@b'])]);
    check("$short static call", fn () => $name::isValid('a@example.com'));
}
check('Email construct twice', function () {
    $email = new Email(true);
    $email->__construct(false);

    return [$email, $email->isValid('')];
});
check('Email construct twice, no argument', function () {
    $email = new Email(true);
    $email->__construct();

    return [$email, $email->isValid('')];
});
check('Email construct bad argument keeps state', function () {
    $email = new Email(true);
    $outcome = outcome(fn () => $email->__construct([]));

    return [$outcome, $email, $email->isValid('')];
});

// 4. Objects: without a constructor, dumps, copies, reflection ------------------------------

foreach (CLASSES as $name) {
    $short = (new ReflectionClass($name))->getShortName();
    check("$short without constructor", function () use ($name) {
        $object = (new ReflectionClass($name))->newInstanceWithoutConstructor();

        return [
            $object, outcome(fn () => $object->getDescription()), outcome(fn () => $object->isValid('a@example.com')), outcome(fn () => $object->isValid('')),
            outcome(fn () => $object->isValid(' a@example.com')), outcome(fn () => $object->isValid(5)), outcome(fn () => $object->isValid(null)),
            $object->isArray(), $object->getType(),
        ];
    });
    check("$short var_dump", function () use ($name) {
        ob_start();
        var_dump(new $name());

        return withoutHandles(ob_get_clean());
    });
    check("$short debug_zval and print_r var_export json", fn () => [print_r(new $name(), true), var_export(new $name(), true), json_encode(new $name()), get_object_vars(new $name())]);
    check("$short serialize", function () use ($name) {
        $serialized = serialize(new $name());
        $back = unserialize($serialized);

        return [$serialized, $back, $back->getDescription(), $back->isValid('a@example.com'), $back->isValid('')];
    });
    check("$short comparison and clone", function () use ($name) {
        $a = new $name();
        $b = clone $a;

        return [$a == $b, $a == new $name(), $b, $b->getDescription(), $b->isValid('a@example.com')];
    });
    check("$short array cast", fn () => array_map(fn ($key) => bin2hex($key), array_keys((array) new $name())));
    check("$short dynamic property", function () use ($name) {
        $object = new $name();
        $object->extra = 1;

        return $object;
    });
    check("$short protected property from outside", fn () => (new $name())->allowEmpty);
    check("$short protected write from outside", function () use ($name) {
        $object = new $name();
        $object->allowEmpty = true;

        return $object;
    });
    check("$short instanceof", fn () => [new $name() instanceof Validator, is_subclass_of($name, Validator::class), is_a(new $name(), $name)]);
}
check('Email properties through reflection', function () {
    $object = new Email();
    $property = new ReflectionProperty(Email::class, 'allowEmpty');
    $before = [$property->getValue($object), $property->isInitialized($object), $object->isValid('')];
    $property->setValue($object, true);
    $after = [$property->getValue($object), $object->isValid('')];
    $write = outcome(fn () => $property->setValue($object, 'yes'));
    $string = outcome(fn () => $property->setValue($object, []));

    return [$before, $after, $write, $string, $object, $object->isValid('')];
});
check('Email uninitialized through reflection', function () {
    $object = (new ReflectionClass(Email::class))->newInstanceWithoutConstructor();
    $property = new ReflectionProperty(Email::class, 'allowEmpty');
    $initialized = $property->isInitialized($object);
    $before = [outcome(fn () => $object->isValid('')), outcome(fn () => $object->isValid(1))];
    $property->setValue($object, true);

    return [$initialized, $before, $object->isValid(''), $object->isValid('a@example.com'), $object];
});
check('Email unset property', function () {
    $object = new Email(true);
    $unset = Closure::bind(function () {
        unset($this->allowEmpty);
    }, $object, KeywordEmail::class);

    return [outcome(fn () => $unset()), outcome(fn () => $object->isValid('')), outcome(fn () => $object->isValid(5)), $object];
});
check('Email property by reference', function () {
    $object = new KeywordEmail('k', false);
    $set = Closure::bind(function () {
        $ref = &$this->allowEmpty;
        $ref = true;

        return $ref;
    }, $object, KeywordEmail::class);

    return [$set(), $object->isValid(''), $object->state(), $object];
});

// 5. PHP subclasses (declared above) ---------------------------------------------------------

$subclasses = [
    'KeywordEmail' => fn () => new KeywordEmail('none'),
    'KeywordEmail(allowEmpty)' => fn () => new KeywordEmail('none', true),
    'SelfInitializedEmail' => fn () => new SelfInitializedEmail(),
    'PublicAllowEmpty' => fn () => new PublicAllowEmpty(),
    'StrictCorporate' => fn () => new StrictCorporate(),
    'NamedDomain' => fn () => new NamedDomain(),
    'BlockingNotDisposable' => fn () => new BlockingNotDisposable(),
    'ArrayLocal' => fn () => new ArrayLocal(),
];
$sample = array_slice($strings, 0, 400);
$sample[] = 'none';
$sample[] = 'blocked@example.com';
foreach ($subclasses as $label => $make) {
    check("subclass $label", function () use ($make, $sample) {
        $validator = $make();
        $results = [];
        foreach ($sample as $s) {
            $results[bin2hex($s)] = $validator->isValid($s);
        }

        return [$validator, $validator->getDescription(), $validator->isArray(), $validator->getType(), $results, $validator->isValid(0), $validator->isValid(null)];
    });
}
check('KeywordEmail state', fn () => [(new KeywordEmail('k', true))->state(), (new KeywordEmail('k'))->state()]);
check('UnconstructedEmail', function () {
    $email = new UnconstructedEmail();

    return [$email, outcome(fn () => $email->isValid('')), outcome(fn () => $email->isValid('a@example.com')), $email->isValid(1), $email->getDescription()];
});
check('UnconstructedEmail parent constructor', function () {
    $email = new UnconstructedEmail();
    $construct = Closure::bind(fn () => Email::__construct(true), $email, UnconstructedEmail::class);
    $construct();

    return [$email, $email->isValid(''), $email->isValid('a@example.com')];
});
check('PublicAllowEmpty written', function () {
    $email = new PublicAllowEmpty();
    $email->allowEmpty = false;
    $first = $email->isValid('');
    $email->__construct(true);

    return [$first, $email->isValid(''), $email];
});
check('subclass serialize', fn () => unserialize(serialize(new KeywordEmail('none', true))));
check('subclass clone', function () {
    $a = new KeywordEmail('x', true);
    $b = clone $a;

    return [$a == $b, $b->getDescription(), $b->isValid(''), $b->isValid('x')];
});
check('subclass reads parent property', fn () => Closure::bind(fn () => $this->allowEmpty, new KeywordEmail('x', true), KeywordEmail::class)());

// 6. As Appwrite uses them: a route parameter's validator ----------------------------------

check('Appwrite param', function () {
    $validator = new Email();
    $results = [];
    foreach (['user@appwrite.io', 'USER@APPWRITE.IO', 'user+1@appwrite.io', 'user@appwrite', 'user@localhost', 'user@appwrite.io ', '', 'user@[127.0.0.1]'] as $value) {
        $results[] = [$value, $validator->isValid($value), $validator->getDescription(), $validator->getType()];
    }

    return $results;
});

$differences = [];
// A closure cannot be bound to the scope of an internal class.
$differences['bind'] = @Closure::bind(fn () => 1, new Email(), Email::class) === null;
// An internal class has no file.
$differences['file'] = (new ReflectionClass(Email::class))->getFileName() === false;
if (in_array(false, $differences, true)) {
    fwrite(STDERR, 'a known difference changed: ' . json_encode($differences) . PHP_EOL);
    exit(1);
}
