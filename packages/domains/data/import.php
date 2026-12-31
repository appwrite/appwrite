<?php

$data = file_get_contents('https://publicsuffix.org/list/public_suffix_list.dat');
if ($data === false) {
    throw new RuntimeException('Could not download public suffix list');
}

$list = explode("\n", $data);

$type = null;
$comments = [];
$domains = [];

foreach ($list as $key => $line) {
    if (mb_strpos($line, '===BEGIN ICANN DOMAINS===')) {
        $type = 'ICANN';
        $comments = [];

        continue;
    }

    if (mb_strpos($line, '===END ICANN DOMAINS===')) {
        $type = null;

        continue;
    }

    if (mb_strpos($line, '===BEGIN PRIVATE DOMAINS===')) {
        $type = 'PRIVATE';
        $comments = [];

        continue;
    }

    if (mb_strpos($line, '===END PRIVATE DOMAINS===')) {
        $type = null;

        continue;
    }

    if (empty($line)) {
        continue;
    }

    if (mb_substr($line, 0, mb_strlen('// ')) === '// ') {
        $comments[] = mb_substr($line, mb_strlen('// '));

        continue;
    }

    $domains[$line] = [
        'suffix' => $line,
        'type' => $type,
        'comments' => $comments,
    ];

    $comments = [];
}

if (! isset($domains['com'])) {
    throw new RuntimeException('.com is missing from public suffix list; it must be corrupted');
}

// The list's own licence notice, which its header carries above the first section.
$output = "#\tThis Source Code Form is subject to the terms of the Mozilla Public\n" .
    "#\tLicense, v. 2.0. If a copy of the MPL was not distributed with this\n" .
    "#\tfile, You can obtain one at https://mozilla.org/MPL/2.0/.\n";
foreach ($domains as $rule => $entry) {
    foreach ($entry['comments'] as $comment) {
        $output .= "#\t" . $comment . "\n";
    }
    $output .= match ($entry['type']) {
        'ICANN' => 'ICANN',
        'PRIVATE' => 'PRIVATE',
        default => '-',
    } . "\t" . $rule . "\n";
}

$target = dirname(__DIR__, 3) . '/crates/utopia/domains/data/public-suffix-list.txt';
if (file_put_contents($target, $output) === false) {
    throw new RuntimeException('Could not write public suffix list to ' . $target);
}
