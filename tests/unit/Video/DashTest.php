<?php

declare(strict_types=1);

namespace Tests\Unit\Video;

use Appwrite\Video\Dash;
use PHPUnit\Framework\TestCase;

final class DashTest extends TestCase
{
    /**
     * @return array<string, mixed>
     */
    private function signalling(): array
    {
        return [
            'scheme' => 'cbcs',
            'kid' => '9f3c1a0e5b7d4c2a8e6f0d1b2a3c4d5e',
            'issuer' => '',
            'systems' => [
                'widevine' => ['pssh' => 'V0lERVZJTkU='],
                'playready' => ['pssh' => 'UFJCT1g=', 'pro' => 'UFJP'],
                'clearkey' => ['pssh' => 'Q09NTU9O'],
            ],
        ];
    }

    public function testProtectionNamesTheSchemeAndKeyFirst(): void
    {
        $elements = Dash::protection($this->signalling(), ['widevine' => 'https://example.test/licenses/widevine']);

        $this->assertSame([
            'schemeIdUri' => 'urn:mpeg:dash:mp4protection:2011',
            'value' => 'cbcs',
            'defaultKid' => '9f3c1a0e-5b7d-4c2a-8e6f-0d1b2a3c4d5e',
        ], $elements[0]);
    }

    public function testProtectionSignalsEachLicensableSystemWithItsLicenceUrl(): void
    {
        $elements = Dash::protection($this->signalling(), [
            'playready' => 'https://example.test/licenses/playready?project=p',
            'clearkey' => 'https://example.test/licenses/clearkey',
        ]);

        $this->assertCount(3, $elements);
        $this->assertSame([
            'schemeIdUri' => 'urn:uuid:9a04f079-9840-4286-ab92-e65be0885f95',
            'value' => 'MSPR 2.0',
            'pssh' => 'UFJCT1g=',
            'pro' => 'UFJP',
            'laurl' => 'https://example.test/licenses/playready?project=p',
        ], $elements[1]);
        $this->assertSame('urn:uuid:e2719d58-a985-b3c9-781a-b030af78d30e', $elements[2]['schemeIdUri']);
        $this->assertSame('Q09NTU9O', $elements[2]['pssh']);
    }

    public function testProtectionLeavesOutSystemsNobodyLicenses(): void
    {
        $elements = Dash::protection($this->signalling(), []);

        $this->assertCount(1, $elements);
    }

    /**
     * FairPlay has no DASH signalling; it is named in the HLS playlists only.
     */
    public function testProtectionNeverNamesFairPlay(): void
    {
        $elements = Dash::protection($this->signalling(), ['fairplay' => 'https://example.test/licenses/fairplay']);

        $this->assertCount(1, $elements);
    }

    public function testProtectionSignalsASystemThePackagerWroteNothingFor(): void
    {
        $signalling = $this->signalling();
        unset($signalling['systems']['widevine']);

        $elements = Dash::protection($signalling, ['widevine' => 'https://example.test/licenses/widevine']);

        $this->assertSame('https://example.test/licenses/widevine', $elements[1]['laurl']);
        $this->assertArrayNotHasKey('pssh', $elements[1]);
    }

    public function testGroupsVideoRungsIntoOneSet(): void
    {
        $sets = Dash::group([
            $this->entry('video', bandwidth: 800000, width: 1280, baseUrl: '/r720/'),
            $this->entry('video', bandwidth: 400000, width: 640, baseUrl: '/r360/'),
        ]);

        $this->assertCount(1, $sets);
        $this->assertSame(0, $sets[0]['id']);
        $this->assertSame('video', $sets[0]['attributes']['contentType']);
        $this->assertSame('true', $sets[0]['attributes']['segmentAlignment']);
        $this->assertSame('1', $sets[0]['attributes']['startWithSAP']);
        $this->assertArrayNotHasKey('bitstreamSwitching', $sets[0]['attributes']);
        $this->assertCount(2, $sets[0]['representations']);
        $this->assertSame('400000', $sets[0]['representations'][0]['attributes']['bandwidth']);
        $this->assertSame('800000', $sets[0]['representations'][1]['attributes']['bandwidth']);
        $this->assertSame('/r360/', $sets[0]['representations'][0]['baseUrl']);
        $this->assertSame('/r720/', $sets[0]['representations'][1]['baseUrl']);
    }

    public function testKeepsAudioLanguagesInSeparateSets(): void
    {
        $sets = Dash::group([
            $this->entry('audio', bandwidth: 64000, lang: 'eng', baseUrl: '/a-en/'),
            $this->entry('audio', bandwidth: 64000, lang: 'fra', baseUrl: '/a-fr/'),
            $this->entry('video', bandwidth: 400000, width: 640, baseUrl: '/v/'),
        ]);

        $this->assertCount(3, $sets);

        $byType = [];
        foreach ($sets as $set) {
            $contentType = $set['attributes']['contentType'];
            $lang = $set['attributes']['lang'] ?? '';
            $byType[$contentType . ':' . $lang] = $set;
        }

        $this->assertArrayHasKey('video:', $byType);
        $this->assertArrayHasKey('audio:eng', $byType);
        $this->assertArrayHasKey('audio:fra', $byType);
        $this->assertCount(1, $byType['video:']['representations']);
        $this->assertCount(1, $byType['audio:eng']['representations']);
        $this->assertCount(1, $byType['audio:fra']['representations']);
        $this->assertSame('/a-en/', $byType['audio:eng']['representations'][0]['baseUrl']);
        $this->assertSame('/a-fr/', $byType['audio:fra']['representations'][0]['baseUrl']);
    }

    public function testGroupsSameLanguageAudioByBandwidth(): void
    {
        $sets = Dash::group([
            $this->entry('audio', bandwidth: 128000, lang: 'eng', baseUrl: '/a-hi/', track: '1'),
            $this->entry('audio', bandwidth: 64000, lang: 'eng', baseUrl: '/a-lo/', track: '1'),
        ]);

        $this->assertCount(1, $sets);
        $this->assertSame('audio', $sets[0]['attributes']['contentType']);
        $this->assertSame('eng', $sets[0]['attributes']['lang']);
        $this->assertCount(2, $sets[0]['representations']);
        $this->assertSame('64000', $sets[0]['representations'][0]['attributes']['bandwidth']);
        $this->assertSame('128000', $sets[0]['representations'][1]['attributes']['bandwidth']);
        $this->assertSame('/a-lo/', $sets[0]['representations'][0]['baseUrl']);
        $this->assertSame('/a-hi/', $sets[0]['representations'][1]['baseUrl']);
    }

    public function testKeepsSameLanguageAudioTracksSeparate(): void
    {
        $sets = Dash::group([
            $this->entry('audio', bandwidth: 128000, lang: 'eng', baseUrl: '/main-hi/', track: '1'),
            $this->entry('audio', bandwidth: 64000, lang: 'eng', baseUrl: '/commentary/', track: '2'),
            $this->entry('audio', bandwidth: 64000, lang: 'eng', baseUrl: '/main-lo/', track: '1'),
        ]);

        $this->assertCount(2, $sets);
        $this->assertSame(0, $sets[0]['id']);
        $this->assertSame(1, $sets[1]['id']);
        $this->assertSame('eng', $sets[0]['attributes']['lang']);
        $this->assertSame('eng', $sets[1]['attributes']['lang']);
        $this->assertCount(2, $sets[0]['representations']);
        $this->assertCount(1, $sets[1]['representations']);
        $this->assertSame('64000', $sets[0]['representations'][0]['attributes']['bandwidth']);
        $this->assertSame('128000', $sets[0]['representations'][1]['attributes']['bandwidth']);
        $this->assertSame('/main-lo/', $sets[0]['representations'][0]['baseUrl']);
        $this->assertSame('/main-hi/', $sets[0]['representations'][1]['baseUrl']);
        $this->assertSame('/commentary/', $sets[1]['representations'][0]['baseUrl']);
    }

    public function testKeepsUntaggedAudioTracksSeparate(): void
    {
        $sets = Dash::group([
            $this->entry('audio', bandwidth: 64000, baseUrl: '/a0/', track: '1'),
            $this->entry('audio', bandwidth: 128000, baseUrl: '/a0-hi/', track: '1'),
            $this->entry('audio', bandwidth: 64000, baseUrl: '/a1/', track: '2'),
        ]);

        $this->assertCount(2, $sets);
        $this->assertArrayNotHasKey('lang', $sets[0]['attributes']);
        $this->assertArrayNotHasKey('lang', $sets[1]['attributes']);
        $this->assertCount(2, $sets[0]['representations']);
        $this->assertCount(1, $sets[1]['representations']);
        $this->assertSame('/a0/', $sets[0]['representations'][0]['baseUrl']);
        $this->assertSame('/a0-hi/', $sets[0]['representations'][1]['baseUrl']);
        $this->assertSame('/a1/', $sets[1]['representations'][0]['baseUrl']);
    }

    public function testTimelineKeepsEachSegmentDuration(): void
    {
        $timeline = Dash::timeline([3.9, 3.9, 4.2, 2.1], 10);

        $this->assertSame([
            ['t' => 0, 'd' => 39, 'r' => 1],
            ['d' => 42],
            ['d' => 21],
        ], $timeline);
    }

    public function testTimelineRepeatsEqualDurations(): void
    {
        // 29.97 fps lands on 120120 ticks at 30 kHz, not on a flat 4.000s.
        $this->assertSame([
            ['t' => 0, 'd' => 120120, 'r' => 4],
        ], Dash::timeline([4.004, 4.004, 4.004, 4.004, 4.004], 30000));
    }

    public function testTimelineRoundTripsStoredDurations(): void
    {
        $seconds = [];

        foreach ([191488, 192512, 192512, 192512, 190976] as $ticks) {
            $seconds[] = Dash::duration($ticks / 48000);
        }

        $this->assertSame([
            ['t' => 0, 'd' => 191488],
            ['d' => 192512, 'r' => 2],
            ['d' => 190976],
        ], Dash::timeline($seconds, 48000));
    }

    public function testTimelineSkippedWhenADurationIsMissing(): void
    {
        $this->assertSame([], Dash::timeline([4.0, 0, 4.0], 1000000));
        $this->assertSame([], Dash::timeline([4.0, '', 4.0], 1000000));
        $this->assertSame([], Dash::timeline([], 1000000));
        $this->assertSame([], Dash::timeline([4.0], 0));
    }

    public function testDropsBitstreamSwitchingFromAttributes(): void
    {
        $entry = $this->entry('video', bandwidth: 400000, width: 640, baseUrl: '/r/');
        $entry['attributes']['bitstreamSwitching'] = 'true';

        $sets = Dash::group([$entry]);

        $this->assertArrayNotHasKey('bitstreamSwitching', $sets[0]['attributes']);
        $this->assertSame('true', $sets[0]['attributes']['segmentAlignment']);
        $this->assertSame('1', $sets[0]['attributes']['startWithSAP']);
    }

    /**
     * @return array{
     *     attributes: array<string, string>,
     *     representation: array{attributes: array<string, string>, segmentList: array<string, mixed>},
     *     baseUrl: string,
     *     track?: string
     * }
     */
    private function entry(
        string $contentType,
        int $bandwidth,
        string $baseUrl,
        ?int $width = null,
        ?string $lang = null,
        ?string $track = null,
    ): array {
        $attributes = ['contentType' => $contentType];
        if ($lang !== null) {
            $attributes['lang'] = $lang;
        }

        $representationAttributes = [
            'id' => $contentType . '-' . $bandwidth,
            'bandwidth' => (string) $bandwidth,
        ];
        if ($width !== null) {
            $representationAttributes['width'] = (string) $width;
        }

        $entry = [
            'attributes' => $attributes,
            'representation' => [
                'attributes' => $representationAttributes,
                'segmentList' => [
                    'attributes' => ['timescale' => '1000000', 'duration' => '4000000'],
                    'init' => 'init.mp4',
                    'media' => ['seg-0.m4s'],
                ],
            ],
            'baseUrl' => $baseUrl,
        ];
        if ($track !== null) {
            $entry['track'] = $track;
        }

        return $entry;
    }
}
