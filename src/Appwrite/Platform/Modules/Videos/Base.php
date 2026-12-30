<?php

namespace Appwrite\Platform\Modules\Videos;

use Appwrite\Extend\Exception;
use Appwrite\Platform\Action;
use Utopia\Config\Config;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Query;
use Utopia\Query\Method as QueryMethod;

/**
 * What the project's video profiles, the deletes worker and the database filters share about
 * videos. The Rust API serves the Videos routes.
 */
abstract class Base extends Action
{
    public const OUTPUT_HLS = 'hls';
    public const OUTPUT_DASH = 'dash';
    public const OUTPUT_CMAF = 'cmaf';

    /** Outputs a rendition can be packaged into. */
    public const OUTPUTS = [self::OUTPUT_HLS, self::OUTPUT_DASH, self::OUTPUT_CMAF];

    public const CODEC_H264 = 'h264';
    public const CODEC_HEVC = 'hevc';
    public const CODEC_VP9 = 'vp9';

    /**
     * Codec ids known to videos-codecs.php. Prefer reading the config at runtime;
     * this list is the compile-time fallback for WhiteList defaults.
     *
     * @var list<string>
     */
    public const CODECS = [self::CODEC_H264, self::CODEC_HEVC, self::CODEC_VP9];

    /**
     * All codec ids declared in videos-codecs.php.
     *
     * @return list<string>
     */
    public static function codecIds(): array
    {
        $codecs = Config::getParam('videos-codecs', []);
        if (!\is_array($codecs) || empty($codecs)) {
            return self::CODECS;
        }

        return \array_values(\array_map('strval', \array_keys($codecs)));
    }

    /**
     * Codec ids with enabled === true.
     *
     * @return list<string>
     */
    public static function enabledCodecs(): array
    {
        $enabled = [];
        foreach (Config::getParam('videos-codecs', []) as $id => $codec) {
            if (\is_array($codec) && ($codec['enabled'] ?? false) === true) {
                $enabled[] = (string) $id;
            }
        }

        return $enabled;
    }

    /**
     * Normalize a stored codec; empty/missing becomes h264 for pre-migration rows.
     */
    public static function normalizeCodec(?string $codec): string
    {
        $codec = \strtolower(\trim((string) $codec));

        return $codec === '' ? self::CODEC_H264 : $codec;
    }

    /**
     * Reject a codec that is not enabled in config.
     */
    protected function assertCodecEnabled(string $codec): void
    {
        if (!\in_array($codec, self::enabledCodecs(), true)) {
            throw new Exception(Exception::VIDEO_CODEC_DISABLED);
        }
    }

    /**
     * Lifecycle of a rendition or caption, shared with the videos worker.
     *
     * Endpoints create rows as `pending`; the worker advances them and settles on
     * `ready` or `error`.
     */
    public const STATUS_PENDING = 'pending';
    public const STATUS_STARTED = 'started';
    public const STATUS_ENDED = 'ended';
    public const STATUS_READY = 'ready';
    public const STATUS_ABORTED = 'aborted';

    public const JOB_RENDITION = 'rendition';

    /** Flat root for video worker scratch directories under videos-tmp. */
    public static function tmpJobsRoot(): string
    {
        return \rtrim(APP_STORAGE_VIDEOS_TMP, '/') . '/jobs';
    }

    /**
     * True when a job folder belongs to `$projectId`, and to `$videoId` when set.
     *
     * Names are `{YmdHi}~{projectId}~{videoId}~{type}-{jobId}`. The stamp and
     * the `~` after each id are required, so a shorter id cannot match a
     * longer neighbor. An empty `$videoId` matches every job in the project.
     * When `$job` is set (for example `rendition-{id}`), the folder must end
     * with that exact job segment after the video id.
     */
    public static function jobMatches(string $name, string $projectId, string $videoId = '', string $job = ''): bool
    {
        if ($projectId === '' || \strlen($name) < 13 || $name[12] !== '~') {
            return false;
        }

        if (!\ctype_digit(\substr($name, 0, 12))) {
            return false;
        }

        $rest = \substr($name, 13);
        $projectPrefix = $projectId . '~';
        if (!\str_starts_with($rest, $projectPrefix)) {
            return false;
        }

        if ($videoId === '') {
            return $job === '';
        }

        $afterProject = \substr($rest, \strlen($projectPrefix));
        $videoPrefix = $videoId . '~';
        if (!\str_starts_with($afterProject, $videoPrefix)) {
            return false;
        }

        if ($job === '') {
            return true;
        }

        return \substr($afterProject, \strlen($videoPrefix)) === $job;
    }

    /**
     * Bounds for video profile parameters, in kilobits per second and pixels.
     *
     * One set shared by create and update: the pre-merge controller validated
     * create against 32-5000/6-3000 and update against 64-4000/100-2000, so a
     * profile could be created with values its own update endpoint rejected.
     * The range covers common ladder bitrates (360p at 890/64 up to 1080p at
     * 4800/128) with headroom for 8K.
     */
    public const MIN_VIDEO_BITRATE = 32;
    public const MAX_VIDEO_BITRATE = 20000;
    public const MIN_AUDIO_BITRATE = 32;
    public const MAX_AUDIO_BITRATE = 512;
    public const MIN_DIMENSION = 16;
    public const MAX_DIMENSION = 4320;

    /**
     * Profiles store kilobits per second, the unit encoders take; the API takes
     * bits per second, the unit a video's probed bitrates are reported in.
     */
    protected static function toKilobits(string $param, int $bitsPerSecond): int
    {
        if ($bitsPerSecond % 1000 !== 0) {
            throw new Exception(Exception::GENERAL_ARGUMENT_INVALID, 'Invalid `' . $param . '` param: Value must be in bits per second and a multiple of 1000');
        }

        return \intdiv($bitsPerSecond, 1000);
    }

    /**
     * Profiles and renditions store kilobits per second; filters arrive in bits per
     * second, like the response. Logical queries hold their children in their values.
     *
     * @param array<Query> $queries
     */
    protected function toStoredBitRates(array $queries): void
    {
        foreach ($queries as $query) {
            $method = $query->getMethod();
            if (\in_array($method, [QueryMethod::And, QueryMethod::Or], true)) {
                $this->toStoredBitRates($query->getValues());
                continue;
            }

            if (!\in_array($query->getAttribute(), ['videoBitRate', 'audioBitRate'], true)) {
                continue;
            }

            $values = $query->getValues();
            foreach ($values as $index => $value) {
                if (!\is_int($value)) {
                    continue;
                }

                $lower = $method === QueryMethod::GreaterThanEqual
                    || $method === QueryMethod::LessThan
                    || (\in_array($method, [QueryMethod::Between, QueryMethod::NotBetween], true) && $index === 0);
                $upper = $method === QueryMethod::GreaterThan
                    || $method === QueryMethod::LessThanEqual
                    || \in_array($method, [QueryMethod::Between, QueryMethod::NotBetween], true);

                $values[$index] = match (true) {
                    $value % 1000 === 0 => \intdiv($value, 1000),
                    $lower => (int) \ceil($value / 1000),
                    $upper => (int) \floor($value / 1000),
                    // No stored rate is that large, so equal never matches and notEqual always does.
                    default => PHP_INT_MAX,
                };
            }
            $query->setValues($values);
        }
    }

    /**
     * Conditional write of one document. Locks the row, then updates it only
     * when every query still matches, so a pending→started claim cannot race
     * a delete.
     *
     * @param array<Query> $queries
     */
    public static function updateDocumentIf(
        Database $dbForProject,
        string $collection,
        string $id,
        array $queries,
        Document $data
    ): ?Document {
        return $dbForProject->skipFilters(
            fn () => $dbForProject->withTransaction(function () use ($dbForProject, $collection, $id, $queries, $data): ?Document {
                $current = $dbForProject->getDocument($collection, $id, forUpdate: true);
                if ($current->isEmpty() || !self::matches($current, $queries)) {
                    return null;
                }

                return $dbForProject->updateDocument($collection, $id, $data);
            }),
            APP_VIDEOS_SUBQUERIES,
        );
    }

    /**
     * Deletes every document matching `$queries` one row at a time.
     *
     * @param array<Query> $queries
     */
    public static function deleteMatchingDocuments(
        Database $dbForProject,
        string $collection,
        array $queries
    ): int {
        return $dbForProject->skipFilters(function () use ($dbForProject, $collection, $queries): int {
            $deleted = 0;

            while (true) {
                $documents = $dbForProject->find($collection, [
                    ...$queries,
                    Query::limit(1000),
                ]);
                if ($documents === []) {
                    return $deleted;
                }

                foreach ($documents as $document) {
                    if ($dbForProject->deleteDocument($collection, $document->getId())) {
                        $deleted++;
                    }
                }
            }
        }, APP_VIDEOS_SUBQUERIES);
    }

    /**
     * @param array<Query> $queries
     */
    private static function matches(Document $document, array $queries): bool
    {
        foreach ($queries as $query) {
            if (!self::match($document, $query)) {
                return false;
            }
        }

        return true;
    }

    private static function match(Document $document, Query $query): bool
    {
        $attribute = $query->getAttribute();
        $actual = match ($attribute) {
            '$id' => $document->getId(),
            '$updatedAt' => $document->getUpdatedAt(),
            default => $document->getAttribute($attribute),
        };
        $values = $query->getValues();
        $method = $query->getMethod();

        // A document carries its dates with a `T` and an offset, a cutoff from
        // DateTime::addSeconds() with a space and none. Compared as strings the
        // two disagree whenever they share a calendar day, so compare instants.
        if (
            \in_array($attribute, ['$createdAt', '$updatedAt'], true)
            && \in_array($method, [QueryMethod::LessThan, QueryMethod::LessThanEqual, QueryMethod::GreaterThan, QueryMethod::GreaterThanEqual], true)
            && \is_string($actual)
            && \is_string($values[0] ?? null)
        ) {
            $utc = new \DateTimeZone('UTC');
            $actual = new \DateTime($actual, $utc);
            $values = [new \DateTime($values[0], $utc)];
        }

        return match ($method) {
            QueryMethod::Equal => self::inValues($actual, $values),
            QueryMethod::NotEqual => !self::inValues($actual, $values),
            QueryMethod::LessThanEqual => $values !== [] && $actual <= $values[0],
            QueryMethod::LessThan => $values !== [] && $actual < $values[0],
            QueryMethod::GreaterThanEqual => $values !== [] && $actual >= $values[0],
            QueryMethod::GreaterThan => $values !== [] && $actual > $values[0],
            default => false,
        };
    }

    /**
     * @param array<mixed> $values
     */
    private static function inValues(mixed $actual, array $values): bool
    {
        foreach ($values as $expected) {
            if ($actual === $expected) {
                return true;
            }
            if (\is_bool($expected) && (bool) $actual === $expected) {
                return true;
            }
        }

        return false;
    }
}
