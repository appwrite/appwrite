<?php

declare(strict_types=1);

require __DIR__ . '/../../../vendor/autoload.php';

use Utopia\Auth\Enums\Prompt;
use Utopia\Auth\OAuth2\Prompts;

function record(string $name, string $input): void
{
    try {
        $prompts = Prompts::fromString($input);
        $serialized = serialize($prompts);
        $copy = clone unserialize($serialized, ['allowed_classes' => [Prompts::class, Prompt::class]]);
        $result = [
            'case' => $name,
            'serialized' => $serialized,
            'round_trip' => $copy->toString(),
            'array' => $prompts->toArray(),
            'string' => $prompts->toString(),
            'contains_login' => $prompts->contains(Prompt::Login),
        ];
    } catch (Throwable $error) {
        $result = ['case' => $name, 'error' => $error::class, 'message' => $error->getMessage()];
    }
    echo json_encode($result, JSON_THROW_ON_ERROR | JSON_UNESCAPED_SLASHES), "\n";
}

record('empty', '');
record('duplicates', 'login consent select_account consent');
record('none', 'none');
record('unknown', 'login unknown');
record('none_with_other', 'none consent');
