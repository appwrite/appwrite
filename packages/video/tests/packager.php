<?php

declare(strict_types=1);

/**
 * A stand-in for Shaka Packager's command line, for the unit suite.
 *
 * It records how it was called, the key file included, into `.record.json`
 * beside the manifest, then writes what Shaka would: an init segment and two
 * media segments per stream, a static manifest naming them, and HLS playlists
 * when asked. Audio tracks are listed in reverse, the way Shaka reorders
 * tracks when it groups them by language. A stream read from a path containing
 * "broken" makes it fail the way Shaka does.
 */
/** @var list<string> $command How Shaka was called, its own path first. */
$command = $_SERVER['argv'];
$args = \array_slice($command, 1);
$streams = [];
$flags = [];

for ($i = 0; $i < \count($args); $i++) {
    $arg = $args[$i];

    if (! \str_starts_with($arg, '--')) {
        $fields = [];

        foreach (\explode(',', $arg) as $field) {
            [$name, $value] = \explode('=', $field, 2) + [1 => ''];
            $fields[$name] = $value;
        }

        $streams[] = $fields;

        continue;
    }

    $name = \substr($arg, 2);
    $next = $args[$i + 1] ?? null;

    if ($next !== null && ! \str_starts_with($next, '--') && ! \str_contains($next, 'in=')) {
        $flags[$name] = $next;
        $i++;
    } else {
        $flags[$name] = true;
    }
}

$mpd = \is_string($flags['mpd_output'] ?? null) ? $flags['mpd_output'] : '';
$dir = \dirname($mpd);
$secret = \is_string($flags['flagfile'] ?? null) ? $flags['flagfile'] : null;

\file_put_contents($dir.'/.record.json', (string) \json_encode([
    'argv' => $args,
    'flags' => $flags,
    'streams' => $streams,
    'secret' => $secret === null ? null : [
        'content' => (string) \file_get_contents($secret),
        'mode' => \fileperms($secret) & 0o777,
    ],
]));

foreach ($streams as $stream) {
    if (\str_contains($stream['in'] ?? '', 'broken')) {
        \fwrite(STDERR, "E1208 packager_main.cc] Packaging Error: file is broken\n");

        exit(1);
    }
}

$key = '';

if ($secret !== null) {
    foreach (\explode("\n", (string) \file_get_contents($secret)) as $line) {
        if (\str_starts_with($line, '--keys=')) {
            foreach (\explode(':', \substr($line, \strlen('--keys='))) as $part) {
                if (\str_starts_with($part, 'key_id=')) {
                    $key = \substr($part, \strlen('key_id='));
                }
            }
        }
    }
}

$scheme = \is_string($flags['protection_scheme'] ?? null) ? $flags['protection_scheme'] : null;
$uuid = \substr($key, 0, 8).'-'.\substr($key, 8, 4).'-'.\substr($key, 12, 4).'-'.\substr($key, 16, 4).'-'.\substr($key, 20);

$protection = $scheme === null ? '' : <<<XML
      <ContentProtection value="{$scheme}" schemeIdUri="urn:mpeg:dash:mp4protection:2011" cenc:default_KID="{$uuid}"/>
      <ContentProtection schemeIdUri="urn:uuid:edef8ba9-79d6-4ace-a3c8-27dcd51d21ed"><cenc:pssh>V0lERVZJTkU=</cenc:pssh></ContentProtection>
      <ContentProtection value="MSPR 2.0" schemeIdUri="urn:uuid:9a04f079-9840-4286-ab92-e65be0885f95"><cenc:pssh>UFJCT1g=</cenc:pssh><mspr:pro>UFJP</mspr:pro></ContentProtection>
XML;

$sets = [];

foreach ($streams as $number => $stream) {
    $init = $stream['init_segment'] ?? '';
    $template = $stream['segment_template'] ?? '';

    \file_put_contents($init, 'init '.$number);

    foreach ([1, 2] as $segment) {
        \file_put_contents(\str_replace('$Number%05d$', \sprintf('%05d', $segment), $template), 'segment '.$number.'/'.$segment);
        \usleep(250000);
    }

    $type = ($stream['stream'] ?? '') === 'video' ? 'video' : 'audio';
    $media = \basename($template);
    $initialization = \basename($init);

    $sets[] = ['type' => $type, 'xml' => <<<XML
        <AdaptationSet contentType="{$type}">
    {$protection}
          <Representation id="{$number}" mimeType="{$type}/mp4" bandwidth="100000">
            <SegmentTemplate timescale="1000" initialization="{$initialization}" media="{$media}" startNumber="1">
              <SegmentTimeline><S t="0" d="4000" r="1"/></SegmentTimeline>
            </SegmentTemplate>
          </Representation>
        </AdaptationSet>
    XML];

    if (isset($stream['playlist_name'])) {
        \file_put_contents($dir.'/'.$stream['playlist_name'], "#EXTM3U\n");
    }
}

$video = \array_filter($sets, static fn (array $set): bool => $set['type'] === 'video');
$audio = \array_reverse(\array_filter($sets, static fn (array $set): bool => $set['type'] === 'audio'));
$body = \implode("\n", \array_map(static fn (array $set): string => $set['xml'], [...$video, ...$audio]));

\file_put_contents($mpd, <<<XML
<?xml version="1.0" encoding="UTF-8"?>
<MPD xmlns="urn:mpeg:dash:schema:mpd:2011" xmlns:cenc="urn:mpeg:cenc:2013" xmlns:mspr="urn:microsoft:playready" profiles="urn:mpeg:dash:profile:isoff-live:2011" type="static" mediaPresentationDuration="PT8S" minBufferTime="PT2S">
  <Period id="0">
{$body}
  </Period>
</MPD>
XML);

if (\is_string($flags['hls_master_playlist_output'] ?? null)) {
    \file_put_contents($flags['hls_master_playlist_output'], "#EXTM3U\n");
}

echo "Packaging completed successfully.\n";
