<?php

namespace Appwrite\Utopia\Response\Model;

use Appwrite\Utopia\Response;
use Appwrite\Utopia\Response\Model;
use Utopia\Database\Document;

class Video extends Model
{
    public function __construct()
    {
        parent::__construct(Response::MODEL_VIDEO);
    }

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
}
