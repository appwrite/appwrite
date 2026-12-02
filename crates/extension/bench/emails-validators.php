<?php

// Times packages/emails' validators (Utopia\Emails\Validator\*), as Appwrite's account, users and
// messaging routes run `Email` on every address they take: `python3 crates/extension/bench/run.py
// crates/extension/bench/emails-validators.php . <utopia.so> 5`.

require __DIR__ . '/../../../vendor/autoload.php';

use Utopia\Emails\Validator\Email;
use Utopia\Emails\Validator\EmailCorporate;
use Utopia\Emails\Validator\EmailDomain;
use Utopia\Emails\Validator\EmailLocal;
use Utopia\Emails\Validator\EmailNotDisposable;

// A run meant for the extension that gets the PHP classes would time PHP against PHP.
$internal = (new ReflectionClass(Email::class))->isInternal();
$libraries = array_filter(array_map(trim(...), explode(',', (string) ini_get('utopia.libraries'))), fn (string $name): bool => $name !== '');
$switched = array_map(trim(...), explode(',', (string) getenv('_APP_EXTENSION_LIBRARIES')));
$requested = $libraries === [] ? in_array('emails-validators', $switched, true) : in_array('emails-validators', $libraries, true);
if ($internal !== $requested) {
    fwrite(STDERR, 'emails-validators is ' . ($requested ? '' : 'not ') . 'switched on, but the other implementation loaded' . PHP_EOL);
    exit(1);
}

/** Nanoseconds per call of $run, the best of 7 batches of $n. */
function measure(int $n, callable $run): float
{
    $run();
    $best = INF;
    for ($batch = 0; $batch < 7; $batch++) {
        $start = hrtime(true);
        for ($i = 0; $i < $n; $i++) {
            $run();
        }
        $best = min($best, (hrtime(true) - $start) / $n);
    }

    return $best;
}

$email = new Email();
$allowEmpty = new Email(true);
$domain = new EmailDomain();
$local = new EmailLocal();
$corporate = new EmailCorporate();
$notDisposable = new EmailNotDisposable();
$long = str_repeat('a', 64) . '@' . str_repeat('sub.', 40) . 'example.com';

$results = [
    'new Email()' => measure(500000, fn () => new Email()),
    'Email->isValid(plain)' => measure(200000, fn () => $email->isValid('user@example.com')),
    'Email->isValid(plus, gmail)' => measure(200000, fn () => $email->isValid('john.doe+tag@gmail.com')),
    'Email->isValid(subdomain)' => measure(200000, fn () => $email->isValid('first.last@mail.company.co.uk')),
    'Email->isValid(long)' => measure(100000, fn () => $email->isValid($long)),
    'Email->isValid(no @)' => measure(500000, fn () => $email->isValid('plainaddress')),
    'Email->isValid(padded)' => measure(500000, fn () => $email->isValid(' user@example.com')),
    'Email->isValid(int)' => measure(1000000, fn () => $email->isValid(5)),
    'Email(true)->isValid("")' => measure(1000000, fn () => $allowEmpty->isValid('')),
    'new Email()->isValid' => measure(200000, fn () => (new Email())->isValid('user@example.com')),
    'Email->getDescription' => measure(1000000, fn () => $email->getDescription()),
    'EmailDomain->isValid' => measure(200000, fn () => $domain->isValid('user@mail.company.co.uk')),
    'EmailLocal->isValid' => measure(200000, fn () => $local->isValid('user.name+tag@example.com')),
    'EmailCorporate->isValid(free)' => measure(200000, fn () => $corporate->isValid('user@gmail.com')),
    'EmailCorporate->isValid(corp)' => measure(200000, fn () => $corporate->isValid('user@company.org')),
    'EmailNotDisposable->isValid' => measure(200000, fn () => $notDisposable->isValid('user@x.mailinator.com')),
];
$results['peak memory MB'] = round(memory_get_peak_usage() / 1048576, 1);

echo json_encode($results), PHP_EOL;
