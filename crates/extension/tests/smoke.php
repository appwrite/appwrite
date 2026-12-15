<?php

declare(strict_types=1);

use Utopia\Auth\Hashes\Argon2;
use Utopia\Domains\Domain;
use Utopia\Emails\Email;
use Utopia\Validator\Text;

// Runs on stock PHP with no Composer autoloader.
$fail = static function (string $message): never {
    fwrite(STDERR, $message . PHP_EOL);
    exit(1);
};

if (!extension_loaded('utopia')) {
    $fail('utopia did not load');
}

$version = phpversion('utopia');
$stamp = (string) getenv('STAMP');
if ($stamp !== '' && $version !== $stamp) {
    $fail("phpversion(utopia) is $version, expected $stamp");
}

$checks = [
    'domain' => class_exists(Domain::class) && (new Domain('www.example.co.uk'))->getRegisterable() === 'example.co.uk',
    'email' => class_exists(Email::class) && (new Email('someone@example.com'))->getDomain() === 'example.com',
    'hash' => class_exists(Argon2::class) && (new ReflectionClass(Argon2::class))->isInternal(),
    'validator' => class_exists(Text::class) && (new ReflectionClass(Text::class))->isInternal(),
];
foreach ($checks as $name => $ok) {
    if (!$ok) {
        $fail("$name check failed");
    }
}

echo "utopia $version loads on ", PHP_VERSION, ' (', php_uname('m'), ')', PHP_EOL;
