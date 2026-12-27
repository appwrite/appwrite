<?php

// ruleid: php.appwrite.regular-expression
if (preg_match('/^[a-z0-9]+$/', $value)) {
}

// ruleid: php.appwrite.regular-expression
$clean = \preg_replace('/[^a-z]/', '', $value);

// ruleid: php.appwrite.regular-expression
$parts = \preg_split('/\s+/', $line);

// ruleid: php.appwrite.regular-expression
\preg_match_all('/{([^}]+)}/', $template, $matches);

// ruleid: php.appwrite.regular-expression
$clean = mb_ereg_replace('[^a-z]', '', $value);

// ruleid: php.appwrite.regular-expression
$clean = \mb_eregi_replace('[^a-z]', '', $value);

// ruleid: php.appwrite.regular-expression
\mb_ereg_search_init($value, '[a-z]+');

// ok: php.appwrite.regular-expression
$valid = \ctype_alnum($value);

// ok: php.appwrite.regular-expression
$parts = \explode(' ', $line);

// ok: php.appwrite.regular-expression
$matches = \str_starts_with($value, 'v') && \str_contains($value, '.');
