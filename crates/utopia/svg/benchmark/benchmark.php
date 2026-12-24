<?php

/**
 * The PHP half of the comparison; `src/main.rs` is the other, with the same commands.
 *
 *   clean <library> <from> <to>   sanitize the drawings of a directory into another
 *   time <library> <from>         print how long it takes, once they are in memory
 */

declare(strict_types=1);

require __DIR__ . '/vendor/autoload.php';

use enshrined\svgSanitize\Sanitizer;
use MathiasReker\PhpSvgOptimizer\RuleSet;
use MathiasReker\PhpSvgOptimizer\SvgOptimizer;
use Rhukster\DomSanitizer\DOMSanitizer;

[, $command, $library, $from] = $argv;

$sanitize = match ($library) {
    'svg-sanitize' => function (string $svg): string|false {
        $sanitizer = new Sanitizer();
        $sanitizer->removeRemoteReferences(true);
        return $sanitizer->sanitize($svg);
    },
    'dom-sanitizer' => fn (string $svg): string|false => (new DOMSanitizer(DOMSanitizer::SVG))->sanitize($svg),
    'php-svg-optimizer' => fn (string $svg): string => (new SvgOptimizer())->withRuleSets(RuleSet::Security)->optimizeString($svg)->getContent(),
};

libxml_use_internal_errors(true);

$drawings = [];
foreach (glob($from . '/*.svg') as $path) {
    $drawings[basename($path)] = file_get_contents($path);
}

$clean = function (string $svg) use ($sanitize): string|false {
    try {
        return $sanitize($svg);
    } catch (Throwable) {
        return false;
    }
};

if ($command === 'clean') {
    @mkdir($argv[4], recursive: true);
    foreach ($drawings as $name => $svg) {
        $result = $clean($svg);
        if ($result !== false && $result !== '') {
            file_put_contents($argv[4] . '/' . $name, $result);
        }
    }
    return;
}

$round = function () use ($drawings, $clean): int {
    $start = hrtime(true);
    foreach ($drawings as $svg) {
        $clean($svg);
    }
    return hrtime(true) - $start;
};

// The best of the rounds that fit in three seconds, after one to warm up.
$best = $round();
$start = hrtime(true);
while (hrtime(true) - $start < 3e9) {
    $best = min($best, $round());
}

printf("%.1f MB/s, %.1f µs a drawing\n", array_sum(array_map(strlen(...), $drawings)) / 1e6 / ($best / 1e9), $best / 1e3 / count($drawings));
