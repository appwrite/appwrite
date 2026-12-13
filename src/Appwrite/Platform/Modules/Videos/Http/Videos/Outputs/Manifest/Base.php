<?php

namespace Appwrite\Platform\Modules\Videos\Http\Videos\Outputs\Manifest;

use Appwrite\Extend\Exception;
use Appwrite\Platform\Modules\Videos\Base as VideosAction;
use Appwrite\Utopia\Database\Documents\User;
use Appwrite\Utopia\Request;
use Appwrite\Utopia\Response;
use Appwrite\Video\Dash;
use Appwrite\Video\Provider;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Query;
use Utopia\Database\Validator\Authorization;
use Utopia\Span\Span;
use Utopia\Video\Protection;

/**
 * Shared behaviour for the master-manifest and stream-playlist endpoints.
 *
 * HLS, DASH, and CMAF get their own routes rather than one `:output` route because
 * the master manifest is the single URL an application hands straight to a player,
 * and Android's ExoPlayer (`Util.inferContentType`) and iOS `AVURLAsset` both
 * infer the container from the URI extension. Keeping `master.m3u8`/`master.mpd`
 * in the path means no client needs an explicit mime-type override.
 *
 * `Base.php` inside an `Http/` directory follows the precedent set by
 * `Modules/Console/Http/Redirects/Base.php` and
 * `Modules/Health/Http/Health/Queue/Base.php`.
 */
abstract class Base extends VideosAction
{
    /**
     * Ready renditions for this video and output, or throws when there are none.
     *
     * Never mix codecs in one ABR playlist. Prefer h264 when present; otherwise
     * serve the single remaining codec.
     *
     * Taken from the video's `renditions` list when it carries one. The list is
     * read with no default: null means the column is not on this project yet,
     * and the query runs instead. An empty array means the video has no ready
     * rendition.
     *
     * @return array<Document>
     */
    protected function getReadyRenditions(
        Database $dbForProject,
        Authorization $authorization,
        Document $video,
        string $output
    ): array {
        $renditions = $video->getAttribute('renditions');

        if ($renditions === null) {
            $renditions = $authorization->skip(fn () => $dbForProject->skipFilters(
                fn () => $dbForProject->find('videosRenditions', [
                    Query::equal('videoInternalId', [$video->getSequence()]),
                    Query::equal('output', [$output]),
                    Query::equal('status', [self::STATUS_READY]),
                    Query::orderAsc('height'),
                    Query::orderAsc('width'),
                    Query::orderAsc('videoBitRate'),
                    Query::limit(APP_LIMIT_SUBQUERY),
                ]),
                APP_VIDEOS_SUBQUERIES,
            ));
        } else {
            // The list holds every output; a manifest serves one.
            $renditions = \array_values(\array_filter(
                $renditions,
                fn (Document $rendition) => $rendition->getAttribute('output') === $output
            ));
            // Cache order can lag create order; keep the ladder lowest-first.
            \usort($renditions, self::compareRenditionSize(...));
        }

        // A protected video lists only encrypted renditions, and a clear one only
        // clear renditions: a manifest never mixes media a licence opens with
        // media anyone can take.
        $protected = $this->isProtected($video);
        $renditions = \array_values(\array_filter(
            $renditions,
            fn (Document $rendition) => ((string) $rendition->getAttribute('encryption', '') !== '') === $protected
        ));

        if (empty($renditions)) {
            throw new Exception(Exception::VIDEO_RENDITION_NOT_FOUND);
        }

        $byCodec = [];
        foreach ($renditions as $rendition) {
            $codec = self::normalizeCodec($rendition->getAttribute('codec'));
            $byCodec[$codec][] = $rendition;
        }

        if (isset($byCodec[self::CODEC_H264])) {
            return $byCodec[self::CODEC_H264];
        }

        // $renditions was non-empty, so a codec bucket exists.
        return \reset($byCodec);
    }

    protected function isProtected(Document $video): bool
    {
        return $video->getAttribute('protection', self::PROTECTION_NONE) === self::PROTECTION_DRM;
    }

    /**
     * The licence URL of every system the project can license a protected
     * video's $output in, by system, for the systems the manifest can name.
     *
     * A provider that makes the keys licenses only its own, so the systems of
     * one are named only for a video whose key it made. A video keyed before
     * the provider made keys stays on the other systems.
     *
     * A protected manifest with no system to ask is refused rather than served:
     * a player would download media it can never open.
     *
     * @param array<string, mixed> $signalling What the video's renditions were packaged with.
     * @param list<string> $named Systems the manifest format can signal.
     * @return array<string, string>
     */
    protected function licenses(
        Database $dbForProject,
        Authorization $authorization,
        Request $request,
        Document $video,
        string $output,
        array $signalling,
        array $named
    ): array {
        $enabled = $authorization->skip(fn () => $dbForProject->find('videosDrmProviders', [
            Query::equal('enabled', [true]),
            Query::limit(APP_LIMIT_SUBQUERY),
        ]));

        $issuer = \is_string($signalling['issuer'] ?? null) ? $signalling['issuer'] : '';
        $served = [];

        foreach ($enabled as $document) {
            $provider = new Provider($document);

            if (!Provider::allowed($provider->type()) || ($provider->issues() && $provider->id() !== $issuer)) {
                continue;
            }

            foreach ($provider->systems() as $system) {
                $served[$system] = true;
            }
        }

        $licenses = [];

        foreach (Protection::PLAYS[self::encryption($output)] ?? [] as $system) {
            if (isset($served[$system]) && \in_array($system, $named, true)) {
                $licenses[$system] = $this->withProject(
                    $this->origin($request) . $this->baseUri($video, $output) . '/licenses/' . $system,
                    $request,
                    $video
                );
            }
        }

        if ($licenses === []) {
            throw new Exception(Exception::VIDEO_PROTECTION_UNAVAILABLE);
        }

        return $licenses;
    }

    /**
     * The scheme, host and port the request reached the API on. A licence URL
     * is used as written: a player posts to it from the page, not relative to
     * the manifest, so it carries its own origin.
     */
    protected function origin(Request $request): string
    {
        $protocol = $request->getProtocol();
        $port = $request->getPort();
        $default = $protocol === 'https' ? '443' : '80';

        return $protocol . '://' . $request->getHostname() . ($port !== '' && $port !== $default ? ':' . $port : '');
    }

    /**
     * The signalling a protected rendition was packaged with, from the first
     * rendition that carries it. Every rendition of one output shares the key.
     *
     * @param array<Document> $renditions
     * @return array<string, mixed>
     */
    protected function signalling(array $renditions): array
    {
        foreach ($renditions as $rendition) {
            $protection = $rendition->getAttribute('metadata', [])['protection'] ?? null;

            if (\is_array($protection)) {
                return $protection;
            }
        }

        throw new Exception(Exception::VIDEO_PROTECTION_UNAVAILABLE, 'The protected video has no signalling to name.');
    }

    /**
     * EXT-X-KEY attributes of a protected CMAF stream, one per system the
     * project can license that HLS players read. FairPlay names its key by an
     * `skd://` URI with the key ID in UUID form: the device copies the URI into
     * its licence request as the asset ID, and key servers that find the key
     * by it read a UUID. Widevine and PlayReady carry their signalling inline.
     *
     * @param array<string, mixed> $signalling
     * @param array<string, string> $licenses
     * @return list<string>
     */
    protected function keys(array $signalling, array $licenses): array
    {
        $kid = \strtolower((string) ($signalling['kid'] ?? ''));
        $systems = \is_array($signalling['systems'] ?? null) ? $signalling['systems'] : [];
        $keys = [];

        if (\strlen($kid) !== 32 || !\ctype_xdigit($kid)) {
            return [];
        }

        $uuid = \substr($kid, 0, 8) . '-' . \substr($kid, 8, 4) . '-' . \substr($kid, 12, 4) . '-' . \substr($kid, 16, 4) . '-' . \substr($kid, 20);

        foreach (\array_keys($licenses) as $system) {
            $written = \is_array($systems[$system] ?? null) ? $systems[$system] : [];
            $pssh = \is_string($written['pssh'] ?? null) && self::isBase64($written['pssh']) ? $written['pssh'] : null;
            $pro = \is_string($written['pro'] ?? null) && self::isBase64($written['pro']) ? $written['pro'] : null;

            $key = match ($system) {
                Protection::FAIRPLAY => 'METHOD=SAMPLE-AES,URI="skd://' . $uuid . '",KEYFORMAT="com.apple.streamingkeydelivery",KEYFORMATVERSIONS="1"',
                Protection::WIDEVINE => $pssh === null ? null : 'METHOD=SAMPLE-AES,URI="data:text/plain;base64,' . $pssh . '",KEYID=0x' . \strtoupper($kid) . ',KEYFORMAT="urn:uuid:edef8ba9-79d6-4ace-a3c8-27dcd51d21ed",KEYFORMATVERSIONS="1"',
                Protection::PLAYREADY => $pro === null ? null : 'METHOD=SAMPLE-AES,URI="data:text/plain;charset=UTF-16;base64,' . $pro . '",KEYFORMAT="com.microsoft.playready",KEYFORMATVERSIONS="1"',
                default => null,
            };

            if ($key !== null) {
                $keys[] = $key;
            }
        }

        return $keys;
    }

    /**
     * Whether a value is plain base64, so it can sit inside a quoted playlist
     * attribute as it is.
     */
    private static function isBase64(string $value): bool
    {
        return $value !== '' && \base64_decode($value, true) !== false && \str_replace(['+', '/', '='], '', $value) !== '' && \ctype_alnum(\str_replace(['+', '/', '='], '', $value));
    }

    /**
     * Ladder order: height, then width, then video bitrate — lowest first.
     */
    private static function compareRenditionSize(Document $a, Document $b): int
    {
        foreach (['height', 'width', 'videoBitRate'] as $attribute) {
            $left = (int) $a->getAttribute($attribute, 0);
            $right = (int) $b->getAttribute($attribute, 0);
            if ($left !== $right) {
                return $left <=> $right;
            }
        }

        return 0;
    }

    /**
     * Ready caption tracks for this video.
     *
     * Taken from the video's `captions` list when it carries one, with the
     * same null rule as the renditions. The list holds captions of every
     * status, so only the ready ones are kept.
     *
     * @return array<Document>
     */
    protected function getReadyCaptions(
        Database $dbForProject,
        Authorization $authorization,
        Document $video
    ): array {
        $captions = $video->getAttribute('captions');

        if ($captions === null) {
            return $authorization->skip(fn () => $dbForProject->skipFilters(
                fn () => $dbForProject->find('videosCaptions', [
                    Query::equal('videoInternalId', [$video->getSequence()]),
                    Query::equal('status', [self::STATUS_READY]),
                    Query::limit(APP_LIMIT_SUBQUERY),
                ]),
                APP_VIDEOS_SUBQUERIES,
            ));
        }

        return \array_values(\array_filter(
            $captions,
            fn (Document $caption) => $caption->getAttribute('status') === self::STATUS_READY
        ));
    }

    /**
     * Segments of one stream of a rendition, ordered by `$sequence`.
     *
     * Taken from the rendition's `segments` list when it carries one. That list
     * holds every stream in order, and a playlist serves one. Null means the
     * list was not loaded, and the query runs instead.
     *
     * @return array<Document>
     */
    protected function getStreamSegments(
        Database $dbForProject,
        Authorization $authorization,
        Document $rendition,
        int $streamId
    ): array {
        $segments = $rendition->getAttribute('segments');

        if ($segments === null) {
            return $this->getSegments($dbForProject, $authorization, 'videosRenditionsSegments', [
                Query::equal('renditionInternalId', [$rendition->getSequence()]),
                Query::equal('streamId', [$streamId]),
            ]);
        }

        return \array_values(\array_filter(
            $segments,
            fn (Document $segment) => (int) $segment->getAttribute('streamId', 0) === $streamId
        ));
    }

    /**
     * Every segment matching `$filters`, ordered by `$sequence`.
     *
     * Playlists must ship the full ladder — a single `APP_LIMIT_SUBQUERY` page
     * would truncate a long encode (~100 min at 6s segments). Count first, find
     * with that limit, and refuse a partial page rather than serve a corrupt
     * playlist. No cursor pagination: callers need the entire ordered list.
     *
     * @param array<Query> $filters Equality filters only (no limit/order/cursor)
     * @return array<Document>
     */
    protected function getSegments(
        Database $dbForProject,
        Authorization $authorization,
        string $collection,
        array $filters
    ): array {
        $total = $authorization->skip(fn () => $dbForProject->count($collection, $filters));
        if ($total === 0) {
            return [];
        }

        $segments = $authorization->skip(fn () => $dbForProject->find($collection, [
            ...$filters,
            Query::orderAsc('$sequence'),
            Query::limit($total),
        ]));

        if (\count($segments) !== $total) {
            throw new Exception(Exception::GENERAL_SERVER_ERROR);
        }

        return $segments;
    }

    /**
     * Root for every URL inside a manifest.
     *
     * An absolute path rather than an absolute URL: the pre-merge code built these
     * from a hard-coded `TMP_HOST` constant ('http://127.0.0.1/'), which broke
     * behind any proxy, custom domain or TLS terminator. A path is resolved by the
     * player against the manifest's own scheme and authority, so it is correct
     * everywhere without configuration.
     */
    protected function baseUri(Document $video, string $output): string
    {
        return '/v1/videos/' . $video->getId() . '/outputs/' . $output;
    }

    /**
     * Renders a template from `app/views/videos/` and sends it with an explicit
     * content type.
     */
    protected function sendManifest(Response $response, string $body, string $contentType): void
    {
        $response
            ->setContentType($contentType)
            // Manifests change as renditions come and go, so they must not be cached
            // the way segment bytes are.
            ->addHeader('Cache-Control', 'no-store, no-cache, must-revalidate')
            ->send($body);
    }

    /**
     * Loads the video enforcing document `$permissions` for sessions.
     */
    protected function authorizeVideo(
        Database $dbForProject,
        Authorization $authorization,
        User $user,
        string $videoId
    ): Document {
        return self::getAuthorizedVideo($dbForProject, $authorization, $user, $videoId);
    }

    /**
     * Build and send an HLS (or CMAF-HLS) master playlist for ready renditions.
     */
    protected function sendHlsMaster(
        string $videoId,
        string $output,
        Response $response,
        Database $dbForProject,
        Request $request,
        User $user,
        Authorization $authorization
    ): void {
        // The master is built from the video's own renditions and captions lists.
        $video = self::getAuthorizedVideo($dbForProject, $authorization, $user, $videoId, nested: true);
        Span::add('video.nested', $video->getAttribute('renditions') !== null);

        $renditions = $this->getReadyRenditions($dbForProject, $authorization, $video, $output);
        $captions = $this->getReadyCaptions($dbForProject, $authorization, $video);

        // A protected video names its key in the master too, so an Apple device
        // can ask for its licence before the first segment.
        $keys = [];
        if ($this->isProtected($video)) {
            $signalling = $this->signalling($renditions);
            $keys = $this->keys(
                $signalling,
                $this->licenses($dbForProject, $authorization, $request, $video, $output, $signalling, [Protection::FAIRPLAY, Protection::WIDEVINE, Protection::PLAYREADY])
            );
        }

        $baseUri = $this->baseUri($video, $output);

        $audios = [];
        $streams = [];
        $seenAudio = [];

        // Two passes: collect alternate-audio groups first so every video
        // STREAM-INF can reference them. ffmpeg's STREAM-INF CODECS only lists
        // the video codec when audio is demuxed into an EXT-X-MEDIA group;
        // Safari still requires the group's audio codec (AAC → mp4a.40.2).
        foreach ($renditions as $rendition) {
            $metadata = $rendition->getAttribute('metadata', []);

            foreach ($metadata['hls'] ?? [] as $stream) {
                if (($stream['type'] ?? '') !== 'audio') {
                    continue;
                }

                // One EXT-X-MEDIA entry per source track. A ladder repeats that
                // track at every quality, and language is not an identity:
                // several streams can share a tag, and streams with none all
                // share the empty key. The packaged stream id is the track —
                // every rendition lists the source tracks in the same order.
                $language = $stream['language'] ?? null;
                if (!\is_string($language) || $language === '') {
                    $language = null;
                }

                $trackId = (string) ($stream['id'] ?? '');
                // A missing id cannot tell tracks apart, so fall back to language.
                // Prefix the key so a numeric id is not coerced onto an integer slot.
                $key = $trackId !== '' ? 'id:' . $trackId : 'lang:' . ($language ?? '');

                if (isset($seenAudio[$key])) {
                    continue;
                }

                $seenAudio[$key] = true;

                $name = $stream['name'] ?? $language;
                if (!\is_string($name) || $name === '') {
                    $name = null;
                }

                $audios[] = [
                    'name' => $name,
                    'language' => $language,
                    'uri' => $this->withProject(
                        $baseUri . '/renditions/' . $rendition->getId() . '/streams/' . ($stream['id'] ?? 0) . '/playlist.m3u8',
                        $request,
                        $video
                    ),
                ];
            }
        }

        $names = $this->audioNames(\array_map(fn (array $audio) => $audio['name'], $audios));

        foreach ($names as $index => $name) {
            $audios[$index]['name'] = $name;
        }

        $hasAudioGroup = !empty($audios);

        foreach ($renditions as $rendition) {
            $metadata = $rendition->getAttribute('metadata', []);

            foreach ($metadata['hls'] ?? [] as $stream) {
                if (($stream['type'] ?? '') === 'audio') {
                    continue;
                }

                $codecs = $stream['codecs'] ?? null;
                if ($hasAudioGroup) {
                    $codecs = $this->withAudioCodec($codecs);
                }

                // HLS requires WIDTH x HEIGHT when RESOLUTION is present.
                // Audio-only variants have no frame size, so the attribute is omitted.
                $resolution = $stream['resolution'] ?? null;
                if (!\is_string($resolution) || $resolution === '') {
                    $resolution = null;
                }

                $streams[] = [
                    'bandwidth' => $stream['bandwidth'] ?? 0,
                    'resolution' => $resolution,
                    'name' => $rendition->getAttribute('name', ''),
                    'codecs' => $codecs,
                    'subs' => empty($captions) ? null : 'subs',
                    'audio' => $hasAudioGroup ? 'group_audio' : null,
                    'uri' => $this->withProject(
                        $baseUri . '/renditions/' . $rendition->getId() . '/streams/' . ($stream['id'] ?? 0) . '/playlist.m3u8',
                        $request,
                        $video
                    ),
                ];
            }
        }

        $captionEntries = [];

        // CMAF-DASH fetches /outputs/cmaf/captions/{id}/manifest as text/vtt.
        // The subtitle playlist for CMAF-HLS therefore lives on the hls output.
        $captionOutput = $output === self::OUTPUT_CMAF ? self::OUTPUT_HLS : $output;

        foreach ($captions as $caption) {
            $captionEntries[] = [
                'name' => $caption->getAttribute('name', ''),
                'code' => $caption->getAttribute('code', ''),
                'default' => $caption->getAttribute('default', false) ? 'YES' : 'NO',
                'uri' => $this->withProject(
                    $this->baseUri($video, $captionOutput) . '/captions/' . $caption->getId() . '/manifest',
                    $request,
                    $video
                ),
            ];
        }

        $manifest = $this->renderView('hls-master', [
            'keys' => $keys,
            'audios' => $audios,
            'captions' => $captionEntries,
            'renditions' => $streams,
        ]);

        $this->sendManifest($response, $manifest, 'application/x-mpegurl');
    }

    /**
     * Build and send a DASH (or CMAF-DASH) MPD for ready renditions.
     */
    protected function sendDashMaster(
        string $videoId,
        string $output,
        Response $response,
        Database $dbForProject,
        Request $request,
        User $user,
        Authorization $authorization
    ): void {
        // The MPD is built from the video's own renditions and captions lists.
        $video = self::getAuthorizedVideo($dbForProject, $authorization, $user, $videoId, nested: true);
        $listed = $video->getAttribute('renditions') !== null;
        Span::add('video.nested', $listed);

        $renditions = $this->getReadyRenditions($dbForProject, $authorization, $video, $output);
        $captions = $this->getReadyCaptions($dbForProject, $authorization, $video);

        // One key serves every rendition of the output, so one set of elements
        // describes every adaptation set.
        $protection = [];
        if ($this->isProtected($video)) {
            $signalling = $this->signalling($renditions);
            $protection = Dash::protection(
                $signalling,
                $this->licenses($dbForProject, $authorization, $request, $video, $output, $signalling, [Protection::WIDEVINE, Protection::PLAYREADY, Protection::CLEARKEY])
            );
        }

        $baseUri = $this->baseUri($video, $output);

        $mpd = [];
        $entries = [];

        foreach ($renditions as $rendition) {
            $metadata = $rendition->getAttribute('metadata', []);
            $parsed = $metadata['mpd'] ?? null;

            if (empty($parsed)) {
                continue;
            }

            // Renditions inside the video carry no segments, so each one is read
            // for its own list. Only when the list was used: the query path
            // already holds the rows it needs and makes no extra read.
            if ($listed) {
                $renditionId = $rendition->getId();
                $rendition = $authorization->skip(fn () => $dbForProject->getDocument('videosRenditions', $renditionId));

                // Deleted since the video's list was cached.
                if ($rendition->isEmpty()) {
                    continue;
                }
            }

            // Presentation-level attributes are identical across renditions of the
            // same video, so the last one wins.
            $mpd = $parsed['attributes'] ?? $mpd;

            foreach ($parsed['adaptations'] ?? [] as $adaptation) {
                $streamId = (int) ($adaptation['id'] ?? 0);

                $segments = $this->getStreamSegments($dbForProject, $authorization, $rendition, $streamId);

                $init = '';
                $media = [];
                $seconds = [];

                foreach ($segments as $segment) {
                    // Relative to <BaseURL>, which is what the MPD resolves against.
                    $uri = $this->withProject($segment->getId(), $request, $video);

                    if ((int) $segment->getAttribute('isInit', 0) === 1) {
                        $init = $uri;
                        continue;
                    }

                    $media[] = $uri;
                    $seconds[] = $segment->getAttribute('duration', 0);
                }

                $representation = $adaptation['representation'] ?? [];
                $representation['segmentList'] = ($representation['segmentList'] ?? []) + ['attributes' => []];
                $representation['segmentList']['init'] = $init;
                $representation['segmentList']['media'] = $media;

                $segAttrs = $representation['segmentList']['attributes'] ?? [];
                $timescale = (int) ($segAttrs['timescale'] ?? 0);
                $assumedTimescale = false;

                if ($timescale <= 0) {
                    $timescale = 1000000;
                    $assumedTimescale = true;
                }

                // Each segment's own length. A single @duration is the longest
                // segment repeated, and dash.js seeks with it.
                $timeline = Dash::timeline($seconds, $timescale);

                if ($timeline !== []) {
                    $segAttrs['timescale'] = (string) $timescale;
                    unset($segAttrs['duration']);
                    $representation['segmentList']['timeline'] = $timeline;
                } elseif (empty($segAttrs['duration'])) {
                    // Older encodes stored no per-segment duration.
                    if ($assumedTimescale) {
                        $segAttrs['timescale'] = (string) $timescale;
                    }

                    $target = (float) $rendition->getAttribute('targetDuration', 0);

                    if ($target > 0) {
                        $segAttrs['duration'] = (string) (int) \round($target * $timescale);
                    } elseif (\count($media) > 0) {
                        $presentation = (string) ($mpd['mediaPresentationDuration'] ?? '');
                        // PT32.8S → seconds; split evenly across media segments.
                        $presentationSeconds = $this->presentationDurationSeconds($presentation);
                        if ($presentationSeconds > 0) {
                            $segAttrs['duration'] = (string) (int) \round(($presentationSeconds / \count($media)) * $timescale);
                        }
                    }
                }

                $representation['segmentList']['attributes'] = $segAttrs;

                // Each Appwrite rendition is packed alone, so stream indexes restart at 0.
                // Representation/@id must still be unique across the merged master.
                $representation['attributes'] = ($representation['attributes'] ?? []);
                $representation['attributes']['id'] = (string) ($representation['attributes']['id'] ?? $streamId)
                    . '-' . $rendition->getId();

                $entries[] = [
                    'attributes' => $adaptation['attributes'] ?? [],
                    'representation' => $representation,
                    // Adaptation id is the source track. Every rendition repeats it
                    // in the same order, so quality rungs of one track share a set
                    // and a second track with the same language does not.
                    'track' => (string) $streamId,
                    // Trailing slash matters: the init/media values above are resolved
                    // against this as a directory.
                    'baseUrl' => $baseUri . '/renditions/' . $rendition->getId() . '/segments/',
                ];
            }
        }

        if (empty($entries)) {
            throw new Exception(Exception::VIDEO_RENDITION_NOT_FOUND);
        }

        $adaptations = Dash::group($entries);

        // DASH asks for no title, and a player tells audio tracks apart by their
        // language. Tracks that share one, or have none, look the same to it and
        // it keeps a single one of them, so those carry the title the HLS master
        // gives them. A lone track, or a language no other track has, needs none.
        $languages = [];

        foreach ($adaptations as $index => $adaptation) {
            if (($adaptation['attributes']['contentType'] ?? '') === 'audio') {
                $languages[$index] = $adaptation['attributes']['lang'] ?? null;
            }
        }

        $names = $this->audioNames(\array_values($languages));

        foreach (\array_keys($languages) as $position => $index) {
            if (\count($names) > 1 && $names[$position] !== $languages[$index]) {
                $adaptations[$index]['label'] = $names[$position];
            }
        }

        // AdaptationSet@id is an unsignedInt unique within the Period, so caption
        // sets continue after the media sets.
        $adaptationId = \count($adaptations);
        $captionEntries = [];

        foreach ($captions as $caption) {
            $captionEntries[] = [
                'adaptationId' => $adaptationId++,
                'id' => $caption->getId(),
                'name' => $caption->getAttribute('code', ''),
                'baseUrl' => $this->withProject($baseUri . '/captions/' . $caption->getId() . '/manifest', $request, $video),
            ];
        }

        $manifest = $this->renderView('dash', [
            'mpd' => $mpd,
            'protection' => $protection,
            'renditions' => $adaptations,
            'captions' => $captionEntries,
        ]);

        $this->sendManifest($response, $manifest, 'application/dash+xml');
    }

    /**
     * Build and send an HLS media playlist for one stream of a ready rendition.
     *
     * When the stream has an fMP4 initialisation segment (CMAF), the playlist
     * includes `#EXT-X-MAP` so players can decode media segments.
     */
    protected function sendStreamPlaylist(
        string $videoId,
        string $renditionId,
        int $streamId,
        string $output,
        Response $response,
        Database $dbForProject,
        Request $request,
        User $user,
        Authorization $authorization
    ): void {
        $video = $this->authorizeVideo($dbForProject, $authorization, $user, $videoId);

        // Loaded by id and then checked against the video, rather than the
        // pre-merge `Query::equal('_uid', ...)` which reached for a raw internal
        // column and never verified the rendition belonged to this video.
        // The playlist is built from the rendition's own segments list, so this
        // read keeps the list filters on.
        $rendition = $authorization->skip(fn () => $dbForProject->getDocument('videosRenditions', $renditionId));
        Span::add('video.nested', $rendition->getAttribute('segments') !== null);

        // Unpublished until ready, and only on the output this rendition was
        // packaged for. A mismatch would advertise the other container's segments.
        // Nor, like the masters, a clear rendition of a protected video or the reverse.
        $encrypted = (string) $rendition->getAttribute('encryption', '') !== '';

        if (
            $rendition->isEmpty()
            || $rendition->getAttribute('videoInternalId') !== $video->getSequence()
            || $rendition->getAttribute('status') !== self::STATUS_READY
            || $rendition->getAttribute('output') !== $output
            || $encrypted !== $this->isProtected($video)
        ) {
            throw new Exception(Exception::VIDEO_RENDITION_NOT_FOUND);
        }

        $keys = [];
        if ($encrypted) {
            $signalling = $this->signalling([$rendition]);
            $keys = $this->keys(
                $signalling,
                $this->licenses($dbForProject, $authorization, $request, $video, $output, $signalling, [Protection::FAIRPLAY, Protection::WIDEVINE, Protection::PLAYREADY])
            );
        }

        $segments = $this->getStreamSegments($dbForProject, $authorization, $rendition, $streamId);

        if (empty($segments)) {
            throw new Exception(Exception::VIDEO_RENDITION_SEGMENT_NOT_FOUND);
        }

        $baseUri = $this->baseUri($video, $output)
            . '/renditions/' . $rendition->getId() . '/segments/';

        $map = null;
        $entries = [];

        foreach ($segments as $segment) {
            if ((int) $segment->getAttribute('isInit', 0) === 1) {
                $map = $this->withProject($baseUri . $segment->getId(), $request, $video);
                continue;
            }

            $entries[] = [
                'duration' => $segment->getAttribute('duration', 0),
                'url' => $this->withProject($baseUri . $segment->getId(), $request, $video),
            ];
        }

        $manifest = $this->renderView('hls', [
            'targetDuration' => $rendition->getAttribute('targetDuration', 0),
            'keys' => $keys,
            'map' => $map,
            'segments' => $entries,
        ]);

        $this->sendManifest($response, $manifest, 'application/x-mpegurl');
    }

    /**
     * Titles for a video's audio tracks, in track order.
     *
     * HLS requires NAME and DASH players read Label. Both show it as the title
     * of the track, and a player cannot tell apart two tracks that share one.
     * An unnamed track is `Audio {n}`, and a label that repeats gets ` {n}`
     * appended, where `n` is the track's place among the audio tracks. The
     * place is the same in every manifest of a video. The packaged stream id is
     * not: DASH and CMAF count the video stream first.
     *
     * @param list<?string> $labels
     * @return list<string>
     */
    private function audioNames(array $labels): array
    {
        $counts = [];

        foreach ($labels as $label) {
            $label = (string) $label;
            $counts[$label] = ($counts[$label] ?? 0) + 1;
        }

        $names = [];

        foreach ($labels as $position => $label) {
            $label = (string) $label;

            // HLS requires NAME on EXT-X-MEDIA. A single unnamed track used to
            // omit it and players (hls.js, Safari) refuse the master.
            if ($label === '') {
                $names[] = 'Audio ' . $position;
            } elseif ($counts[$label] > 1) {
                $names[] = $label . ' ' . $position;
            } else {
                $names[] = $label;
            }
        }

        return $names;
    }

    /**
     * Ensure STREAM-INF CODECS lists AAC when an alternate AUDIO group is used.
     *
     * Encodes always use AAC (`mp4a.40.2`). ffmpeg omits it from CODECS when
     * audio is packaged as EXT-X-MEDIA; Safari rejects the variant without it.
     */
    private function withAudioCodec(?string $codecs): string
    {
        $audio = 'mp4a.40.2';

        if ($codecs === null || $codecs === '') {
            return $audio;
        }

        foreach (\explode(',', $codecs) as $part) {
            $part = \trim($part);
            if ($part !== '' && \str_starts_with($part, 'mp4a')) {
                return $codecs;
            }
        }

        return $codecs . ',' . $audio;
    }

    /**
     * Parse an MPD mediaPresentationDuration (`PT1H2M3.5S`) into seconds.
     *
     * Walks the string with digit/unit tokens instead of preg_* (AGENTS.md).
     * Returns 0 when the value is missing or malformed.
     */
    private function presentationDurationSeconds(string $presentation): float
    {
        if (!\str_starts_with($presentation, 'PT') || \strlen($presentation) < 3) {
            return 0.0;
        }

        $rest = \substr($presentation, 2);
        $seconds = 0.0;
        $number = '';
        $length = \strlen($rest);

        for ($i = 0; $i < $length; $i++) {
            $ch = $rest[$i];
            if (($ch >= '0' && $ch <= '9') || $ch === '.') {
                $number .= $ch;
                continue;
            }
            // Same shape as the old ISO-8601 fragment: digits, optional fraction.
            if (
                $number === ''
                || \str_starts_with($number, '.')
                || \str_ends_with($number, '.')
                || \substr_count($number, '.') > 1
            ) {
                return 0.0;
            }

            $value = (float) $number;
            $number = '';

            if ($ch === 'H') {
                $seconds += $value * 3600;
            } elseif ($ch === 'M') {
                $seconds += $value * 60;
            } elseif ($ch === 'S') {
                $seconds += $value;
            } else {
                return 0.0;
            }
        }

        if ($number !== '') {
            return 0.0;
        }

        return $seconds;
    }
}
