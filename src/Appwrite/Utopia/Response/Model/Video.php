<?php

namespace Appwrite\Utopia\Response\Model;

use Appwrite\Utopia\Response;
use Appwrite\Utopia\Response\Model;
use Utopia\Database\Document;

class Video extends Model
{
    /**
     * The probe stores frame and sample rates as strings: a frame rate may be a
     * fraction such as `30000/1001`, and older probes wrote sample rates such as
     * `48.0 kHz`. Both are returned as numbers.
     */
    public function filter(Document $document): Document
    {
        $frameRate = \trim((string) $document->getAttribute('videoFrameRate', ''));
        $fps = 0.0;
        if (\is_numeric($frameRate)) {
            $fps = (float) $frameRate;
        } elseif (\substr_count($frameRate, '/') === 1) {
            [$numerator, $denominator] = \array_map('trim', \explode('/', $frameRate));
            if (\is_numeric($numerator) && \is_numeric($denominator) && (float) $denominator > 0) {
                $fps = (float) $numerator / (float) $denominator;
            }
        }

        $sampleRate = \trim((string) $document->getAttribute('audioSampleRate', ''));
        $hertz = 0;
        if (\is_numeric($sampleRate)) {
            $hertz = (int) \round((float) $sampleRate);
        } elseif (\str_ends_with(\strtolower($sampleRate), 'khz')) {
            $kilohertz = \trim(\substr($sampleRate, 0, -3));
            if (\is_numeric($kilohertz)) {
                $hertz = (int) \round((float) $kilohertz * 1000);
            }
        }

        return $document
            ->setAttribute('videoFrameRate', \round($fps, 3))
            ->setAttribute('audioSampleRate', $hertz);
    }

    public function __construct()
    {
        $this
            ->addRule('$id', [
                'type' => self::TYPE_STRING,
                'description' => 'Video ID.',
                'default' => '',
                'example' => '5e5ea5c16897e',
            ])
            ->addRule('$createdAt', [
                'type' => self::TYPE_DATETIME,
                'description' => 'Video creation time in ISO 8601 format.',
                'default' => '',
                'example' => self::TYPE_DATETIME_EXAMPLE,
            ])
            ->addRule('$updatedAt', [
                'type' => self::TYPE_DATETIME,
                'description' => 'Video update date in ISO 8601 format.',
                'default' => '',
                'example' => self::TYPE_DATETIME_EXAMPLE,
            ])
            ->addRule('$permissions', [
                'type' => self::TYPE_STRING,
                'description' => 'Video permissions. [Learn more about permissions](https://appwrite.io/docs/permissions).',
                'default' => [],
                'example' => ['read("any")'],
                'array' => true,
            ])
            ->addRule('bucketId', [
                'type' => self::TYPE_STRING,
                'description' => 'Storage bucket ID holding the source file.',
                'default' => '',
                'example' => '5e5ea5c16897e',
            ])
            ->addRule('fileId', [
                'type' => self::TYPE_STRING,
                'description' => 'Source file ID.',
                'default' => '',
                'example' => 'd5fg5ehg1c168g7c',
            ])
            ->addRule('name', [
                'type' => self::TYPE_STRING,
                'description' => 'Video name.',
                'default' => '',
                'example' => 'Product demo',
            ])
            ->addRule('size', [
                'type' => self::TYPE_INTEGER,
                'description' => 'Source file size in bytes.',
                'default' => 0,
                'example' => 23647142,
            ])
            ->addRule('format', [
                'type' => self::TYPE_STRING,
                'description' => 'Container format.',
                'default' => '',
                'example' => 'MPEG-4',
            ])
            // Milliseconds, matching the VAR_INTEGER column the metadata probe writes.
            ->addRule('duration', [
                'type' => self::TYPE_INTEGER,
                'description' => 'Video duration in milliseconds.',
                'default' => 0,
                'example' => 92810,
            ])
            ->addRule('width', [
                'type' => self::TYPE_INTEGER,
                'description' => 'Video width in pixels.',
                'default' => 0,
                'example' => 960,
            ])
            ->addRule('height', [
                'type' => self::TYPE_INTEGER,
                'description' => 'Video height in pixels.',
                'default' => 0,
                'example' => 544,
            ])
            ->addRule('aspectRatio', [
                'type' => self::TYPE_STRING,
                'description' => 'Video aspect ratio.',
                'default' => '',
                'example' => '16:9',
            ])
            ->addRule('videoCodec', [
                'type' => self::TYPE_STRING,
                'description' => 'Video codec.',
                'default' => '',
                'example' => 'h264',
            ])
            ->addRule('videoFormat', [
                'type' => self::TYPE_STRING,
                'description' => 'Video format.',
                'default' => '',
                'example' => 'AVC',
            ])
            ->addRule('videoFormatProfile', [
                'type' => self::TYPE_STRING,
                'description' => 'Video format profile.',
                'default' => '',
                'example' => 'Baseline@L3.1',
            ])
            ->addRule('videoBitRate', [
                'type' => self::TYPE_INTEGER,
                'description' => 'Video bitrate in bits per second.',
                'default' => 0,
                'example' => 564790,
            ])
            ->addRule('videoFrameRate', [
                'type' => self::TYPE_FLOAT,
                'description' => 'Video frame rate in frames per second.',
                'default' => 0,
                'example' => 29.97,
            ])
            ->addRule('videoFrameRateMode', [
                'type' => self::TYPE_STRING,
                'description' => 'Video frame rate mode.',
                'default' => '',
                'example' => 'CFR',
            ])
            ->addRule('audioCodec', [
                'type' => self::TYPE_STRING,
                'description' => 'Audio codec.',
                'default' => '',
                'example' => 'aac',
            ])
            ->addRule('audioFormat', [
                'type' => self::TYPE_STRING,
                'description' => 'Audio format.',
                'default' => '',
                'example' => 'AAC',
            ])
            ->addRule('audioBitRate', [
                'type' => self::TYPE_INTEGER,
                'description' => 'Audio bitrate in bits per second.',
                'default' => 0,
                'example' => 127999,
            ])
            ->addRule('audioSampleRate', [
                'type' => self::TYPE_INTEGER,
                'description' => 'Audio sample rate in hertz.',
                'default' => 0,
                'example' => 48000,
            ])
            ->addRule('timelineStatus', [
                'type' => self::TYPE_ENUM,
                'description' => 'Thumbnail timeline job status: one of `pending`, `started`, `ready`, `skipped` (source has no video track) or `error`.',
                'default' => 'pending',
                'example' => 'ready',
                'enum' => ['pending', 'started', 'ready', 'skipped', 'error'],
                'enumSDKName' => 'VideoTimelineStatus',
            ])
            ->addRule('timelineError', [
                'type' => self::TYPE_STRING,
                'description' => 'Why the timeline job failed. Empty unless `timelineStatus` is `error`.',
                'default' => '',
                'example' => 'The requested file is not a valid video or audio file (ffprobe: Invalid data found when processing input)',
            ])
            ->addRule('renditions', [
                'type' => Response::MODEL_VIDEO_RENDITION,
                'description' => 'Ready renditions of the video, lowest resolution first.',
                'default' => [],
                'example' => [],
                'array' => true,
            ])
            ->addRule('protection', [
                'type' => self::TYPE_ENUM,
                'description' => 'How the video is protected: `none`, or `drm` when its renditions are encrypted and play only with a licence from one of the project\'s video providers.',
                'default' => 'none',
                'example' => 'none',
                'enum' => ['none', 'drm'],
                'enumSDKName' => 'VideoProtection',
            ])
        ;
    }

    /**
     * Get Name
     *
     * @return string
     */
    public function getName(): string
    {
        return 'Video';
    }

    /**
     * Get Type
     *
     * @return string
     */
    public function getType(): string
    {
        return Response::MODEL_VIDEO;
    }
}
