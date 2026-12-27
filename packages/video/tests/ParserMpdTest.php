<?php

declare(strict_types=1);

namespace Utopia\Video\Tests;

use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\Attributes\TestDox;
use PHPUnit\Framework\TestCase;
use Utopia\Video\Exception\Runtime;
use Utopia\Video\Parser\Mpd;
use Utopia\Video\Track;

final class ParserMpdTest extends TestCase
{
    private string $dir;

    protected function setUp(): void
    {
        $dir = \sys_get_temp_dir().'/utopia-mpd-'.\bin2hex(\random_bytes(6));
        \mkdir($dir, 0o755, true);
        $this->dir = $dir;
    }

    protected function tearDown(): void
    {
        foreach (\glob($this->dir.'/*') ?: [] as $file) {
            \unlink($file);
        }

        @\rmdir($this->dir);
    }

    private function write(string $name, string $body): string
    {
        $path = $this->dir.'/'.$name;
        \file_put_contents($path, $body);

        return $path;
    }

    #[TestDox('Reads ISO 8601 durations')]
    public function testReadsIsoDurations(): void
    {
        $this->assertEqualsWithDelta(0.0, Mpd::seconds(''), PHP_FLOAT_EPSILON);
        $this->assertEqualsWithDelta(64.5, Mpd::seconds('PT1M4.5S'), PHP_FLOAT_EPSILON);
        $this->assertEqualsWithDelta(3725.0, Mpd::seconds('PT1H2M5.0S'), PHP_FLOAT_EPSILON);
        $this->assertEqualsWithDelta(6.0, Mpd::seconds('PT6S'), PHP_FLOAT_EPSILON);

        // The date half is legal too, and means the same thing.
        $this->assertEqualsWithDelta(64.5, Mpd::seconds('P0Y0M0DT0H1M4.50S'), PHP_FLOAT_EPSILON);
        $this->assertEqualsWithDelta(93784.0, Mpd::seconds('P1DT2H3M4S'), PHP_FLOAT_EPSILON);
        $this->assertEqualsWithDelta(604800.0, Mpd::seconds('P1W'), PHP_FLOAT_EPSILON);

        // Years and months have no fixed length, so they are refused, not guessed.
        $this->assertEqualsWithDelta(0.0, Mpd::seconds('P1Y'), PHP_FLOAT_EPSILON);
        $this->assertEqualsWithDelta(0.0, Mpd::seconds('P1M'), PHP_FLOAT_EPSILON);

        $this->assertEqualsWithDelta(0.0, Mpd::seconds('P'), PHP_FLOAT_EPSILON);
        $this->assertEqualsWithDelta(0.0, Mpd::seconds('nonsense'), PHP_FLOAT_EPSILON);
    }

    public function testExpandsSegmentNamePatterns(): void
    {
        $this->assertSame(
            'chunk-stream0-00007.m4s',
            Mpd::expand('chunk-stream$RepresentationID$-$Number%05d$.m4s', '0', 7),
        );

        $this->assertSame(
            'seg-3.m4s',
            Mpd::expand('seg-$Number$.m4s', '0', 3),
        );

        $this->assertSame(
            'init-stream1.m4s',
            Mpd::expand('init-stream$RepresentationID$.m4s', '1', 0),
        );
    }

    /**
     * A manifest is free to address its segments by bitrate instead of by id,
     * and a reader that dropped the identifier would look for the wrong file.
     */
    public function testExpandsTheBandwidthIdentifier(): void
    {
        $this->assertSame(
            'chunk-2538000-4.m4s',
            Mpd::expand('chunk-$Bandwidth$-$Number$.m4s', '0', 4, 2538000),
        );

        $this->assertSame(
            'seg-0002538000.m4s',
            Mpd::expand('seg-$Bandwidth%010d$.m4s', '0', 1, 2538000),
        );
    }

    #[TestDox('A literal dollar sign survives expansion')]
    public function testLiteralDollarSignSurvives(): void
    {
        $this->assertSame('odd$name-3.m4s', Mpd::expand('odd$$name-$Number$.m4s', '0', 3, 800));
    }

    public function testReadsATemplatedManifestAddressedByBandwidth(): void
    {
        $this->write('init-800000.m4s', 'init');
        $this->write('chunk-800000-00001.m4s', 'a');
        $this->write('chunk-800000-00002.m4s', 'b');

        $manifest = $this->write('manifest.mpd', <<<'XML'
            <?xml version="1.0" encoding="utf-8"?>
            <MPD xmlns="urn:mpeg:dash:schema:mpd:2011" type="static" mediaPresentationDuration="PT10.0S">
              <Period>
                <AdaptationSet id="0" contentType="video">
                  <Representation id="0" mimeType="video/mp4" bandwidth="800000">
                    <SegmentTemplate timescale="1000" duration="6000" startNumber="1"
                                     initialization="init-$Bandwidth$.m4s"
                                     media="chunk-$Bandwidth$-$Number%05d$.m4s"/>
                  </Representation>
                </AdaptationSet>
              </Period>
            </MPD>
            XML);

        $variant = Mpd::read($manifest, $this->dir)['variants'][0];

        $this->assertSame(800000, $variant->bandwidth);
        $this->assertCount(3, $variant->segments);
        $this->assertSame('init-800000.m4s', $variant->segments[0]->file);
        $this->assertSame('chunk-800000-00001.m4s', $variant->segments[1]->file);
        $this->assertSame('chunk-800000-00002.m4s', $variant->segments[2]->file);
    }

    /**
     * maxSegmentDuration is an ISO 8601 duration, and it is declared once on the
     * MPD root. Read off an AdaptationSet, or cast with (float), it is silently 0.
     */
    public function testAVariantCarriesTheSegmentLengthTheManifestDeclares(): void
    {
        $this->write('init-0.m4s', 'init');
        $this->write('chunk-0-1.m4s', 'aaaa');

        $manifest = $this->write('manifest.mpd', <<<'XML'
            <?xml version="1.0" encoding="utf-8"?>
            <MPD type="static" mediaPresentationDuration="PT8.0S" maxSegmentDuration="PT6.0S">
              <Period>
                <AdaptationSet id="0" contentType="video">
                  <Representation id="0" mimeType="video/mp4" bandwidth="2538000" width="1280" height="720">
                    <SegmentList timescale="1000000" duration="6000000" startNumber="1">
                      <Initialization sourceURL="init-0.m4s"/>
                      <SegmentURL media="chunk-0-1.m4s"/>
                    </SegmentList>
                  </Representation>
                </AdaptationSet>
              </Period>
            </MPD>
            XML);

        $read = Mpd::read($manifest, $this->dir);

        $this->assertEqualsWithDelta(6.0, $read['variants'][0]->target, PHP_FLOAT_EPSILON);
    }

    /**
     * With no maximum declared, the longest segment is what a target means.
     */
    public function testAVariantFallsBackToItsLongestSegment(): void
    {
        $this->write('chunk-0-1.m4s', 'aaaa');

        $manifest = $this->write('manifest.mpd', <<<'XML'
            <?xml version="1.0" encoding="utf-8"?>
            <MPD type="static" mediaPresentationDuration="PT4.0S">
              <Period>
                <AdaptationSet id="0" contentType="video">
                  <Representation id="0" mimeType="video/mp4" bandwidth="1000" width="640" height="360">
                    <SegmentList timescale="1000000" duration="4000000" startNumber="1">
                      <SegmentURL media="chunk-0-1.m4s"/>
                    </SegmentList>
                  </Representation>
                </AdaptationSet>
              </Period>
            </MPD>
            XML);

        $read = Mpd::read($manifest, $this->dir);

        $this->assertEqualsWithDelta(4.0, $read['variants'][0]->target, PHP_FLOAT_EPSILON);
    }

    /**
     * A descendant search run from an AdaptationSet walks into its Representations,
     * so a rung that declares its own addressing must not be handed a sibling's.
     */
    public function testARungKeepsItsOwnSegmentsWhenASiblingAddressesThemDifferently(): void
    {
        foreach (['a_init.m4s', 'a_1.m4s', 'b_init.m4s', 'b_1.m4s'] as $file) {
            $this->write($file, 'x');
        }

        $manifest = $this->write('manifest.mpd', <<<'XML'
            <?xml version="1.0" encoding="utf-8"?>
            <MPD type="static" mediaPresentationDuration="PT2.0S" maxSegmentDuration="PT2.0S">
              <Period>
                <AdaptationSet contentType="video" mimeType="video/mp4">
                  <Representation id="a" bandwidth="1000" width="640" height="360">
                    <SegmentTemplate timescale="1" duration="2" startNumber="1"
                                     initialization="a_init.m4s" media="a_$Number$.m4s"/>
                  </Representation>
                  <Representation id="b" bandwidth="2000" width="1280" height="720">
                    <SegmentList timescale="1" duration="2">
                      <Initialization sourceURL="b_init.m4s"/>
                      <SegmentURL media="b_1.m4s"/>
                    </SegmentList>
                  </Representation>
                </AdaptationSet>
              </Period>
            </MPD>
            XML);

        $read = Mpd::read($manifest, $this->dir);

        $this->assertCount(2, $read['variants']);
        $this->assertSame(
            ['a_init.m4s', 'a_1.m4s'],
            \array_map(static fn (\Utopia\Video\Segment $segment): string => $segment->file, $read['variants'][0]->segments),
        );
        $this->assertSame(
            ['b_init.m4s', 'b_1.m4s'],
            \array_map(static fn (\Utopia\Video\Segment $segment): string => $segment->file, $read['variants'][1]->segments),
        );
    }

    public function testReadsAListedManifest(): void
    {
        $this->write('init-0.m4s', 'init');
        $this->write('chunk-0-1.m4s', 'aaaa');
        $this->write('chunk-0-2.m4s', 'bb');

        $manifest = $this->write('manifest.mpd', <<<'XML'
            <?xml version="1.0" encoding="utf-8"?>
            <MPD xmlns="urn:mpeg:dash:schema:mpd:2011" profiles="urn:mpeg:dash:profile:isoff-on-demand:2011"
                 type="static" mediaPresentationDuration="PT8.0S" maxSegmentDuration="PT6.0S"
                 minBufferTime="PT6.0S">
              <Period>
                <AdaptationSet id="0" contentType="video" maxWidth="1280" maxHeight="720" par="16:9">
                  <Representation id="0" mimeType="video/mp4" codecs="avc1.64001f" bandwidth="2538000"
                                  width="1280" height="720" sar="1:1">
                    <SegmentList timescale="1000000" duration="6000000" startNumber="1">
                      <Initialization sourceURL="init-0.m4s"/>
                      <SegmentURL media="chunk-0-1.m4s"/>
                      <SegmentURL media="chunk-0-2.m4s"/>
                    </SegmentList>
                  </Representation>
                </AdaptationSet>
              </Period>
            </MPD>
            XML);

        $read = Mpd::read($manifest, $this->dir);

        $this->assertSame('static', $read['metadata']['type']);
        $this->assertEqualsWithDelta(8.0, $read['metadata']['duration'], PHP_FLOAT_EPSILON);
        $this->assertSame('PT6.0S', $read['metadata']['maxSegmentDuration']);

        $this->assertCount(1, $read['variants']);
        $variant = $read['variants'][0];

        $this->assertSame('0', $variant->id);
        $this->assertSame(Track::VIDEO, $variant->type);
        $this->assertSame('avc1.64001f', $variant->codecs);
        $this->assertSame(2538000, $variant->bandwidth);
        $this->assertSame(1280, $variant->width);
        $this->assertSame('1:1', $variant->sar);
        $this->assertSame(1000000, $variant->timescale);
        $this->assertSame(1, $variant->startNumber);

        $this->assertCount(3, $variant->segments);
        $this->assertTrue($variant->segments[0]->init);
        $this->assertEqualsWithDelta(6.0, $variant->segments[1]->duration, PHP_FLOAT_EPSILON);
        $this->assertSame(1, $variant->segments[1]->number);
        $this->assertSame(2, $variant->segments[2]->number);
    }

    /**
     * A manifest that only describes a formula still has to come back as a
     * concrete list of segments; expanding it here means callers never have to
     * care which addressing mode was used.
     */
    public function testExpandsATemplatedManifestWithATimeline(): void
    {
        $this->write('init-stream0.m4s', 'init');
        $this->write('chunk-stream0-00001.m4s', 'a');
        $this->write('chunk-stream0-00002.m4s', 'b');
        $this->write('chunk-stream0-00003.m4s', 'c');

        $manifest = $this->write('manifest.mpd', <<<'XML'
            <?xml version="1.0" encoding="utf-8"?>
            <MPD xmlns="urn:mpeg:dash:schema:mpd:2011" type="static" mediaPresentationDuration="PT14.0S">
              <Period>
                <AdaptationSet id="0" contentType="video">
                  <Representation id="0" mimeType="video/mp4" bandwidth="800000" width="640" height="360">
                    <SegmentTemplate timescale="1000" duration="6000" startNumber="1"
                                     initialization="init-stream$RepresentationID$.m4s"
                                     media="chunk-stream$RepresentationID$-$Number%05d$.m4s">
                      <SegmentTimeline>
                        <S t="0" d="6000" r="1"/>
                        <S d="2000"/>
                      </SegmentTimeline>
                    </SegmentTemplate>
                  </Representation>
                </AdaptationSet>
              </Period>
            </MPD>
            XML);

        $read = Mpd::read($manifest, $this->dir);
        $variant = $read['variants'][0];

        $this->assertCount(4, $variant->segments);
        $this->assertTrue($variant->segments[0]->init);
        $this->assertSame('chunk-stream0-00001.m4s', $variant->segments[1]->file);
        $this->assertEqualsWithDelta(6.0, $variant->segments[1]->duration, PHP_FLOAT_EPSILON);
        $this->assertSame('chunk-stream0-00002.m4s', $variant->segments[2]->file);
        $this->assertSame('chunk-stream0-00003.m4s', $variant->segments[3]->file);
        $this->assertEqualsWithDelta(2.0, $variant->segments[3]->duration, PHP_FLOAT_EPSILON);
    }

    public function testExpandsATemplatedManifestWithoutATimeline(): void
    {
        $this->write('init-stream0.m4s', 'init');
        $this->write('chunk-stream0-00001.m4s', 'a');
        $this->write('chunk-stream0-00002.m4s', 'b');

        $manifest = $this->write('manifest.mpd', <<<'XML'
            <?xml version="1.0" encoding="utf-8"?>
            <MPD xmlns="urn:mpeg:dash:schema:mpd:2011" type="static" mediaPresentationDuration="PT10.0S">
              <Period>
                <AdaptationSet id="0" contentType="video">
                  <Representation id="0" mimeType="video/mp4" bandwidth="800000">
                    <SegmentTemplate timescale="1000" duration="6000" startNumber="1"
                                     initialization="init-stream$RepresentationID$.m4s"
                                     media="chunk-stream$RepresentationID$-$Number%05d$.m4s"/>
                  </Representation>
                </AdaptationSet>
              </Period>
            </MPD>
            XML);

        $variant = Mpd::read($manifest, $this->dir)['variants'][0];

        $this->assertCount(3, $variant->segments);
        $this->assertSame('chunk-stream0-00002.m4s', $variant->segments[2]->file);
    }

    /**
     * $Time$ is the one identifier only a timeline can resolve: a segment is
     * named for the media time it starts at, which is the running total of the
     * durations declared before it rather than anything on the segment itself.
     */
    public function testExpandsATemplateNamedByTime(): void
    {
        $this->write('init-stream0.m4s', 'init');
        $this->write('chunk-stream0-0.m4s', 'a');
        $this->write('chunk-stream0-6000.m4s', 'b');
        $this->write('chunk-stream0-12000.m4s', 'c');

        $manifest = $this->write('manifest.mpd', <<<'XML'
            <?xml version="1.0" encoding="utf-8"?>
            <MPD xmlns="urn:mpeg:dash:schema:mpd:2011" type="static" mediaPresentationDuration="PT18.0S">
              <Period>
                <AdaptationSet id="0" contentType="video">
                  <Representation id="0" mimeType="video/mp4" bandwidth="800000" width="640" height="360">
                    <SegmentTemplate timescale="1000" startNumber="1"
                                     initialization="init-stream$RepresentationID$.m4s"
                                     media="chunk-stream$RepresentationID$-$Time$.m4s">
                      <SegmentTimeline>
                        <S t="0" d="6000" r="2"/>
                      </SegmentTimeline>
                    </SegmentTemplate>
                  </Representation>
                </AdaptationSet>
              </Period>
            </MPD>
            XML);

        $variant = Mpd::read($manifest, $this->dir)['variants'][0];

        $this->assertCount(4, $variant->segments);
        $this->assertSame('chunk-stream0-0.m4s', $variant->segments[1]->file);
        $this->assertSame('chunk-stream0-6000.m4s', $variant->segments[2]->file);
        $this->assertSame('chunk-stream0-12000.m4s', $variant->segments[3]->file);
    }

    /**
     * A timeline may restart its clock, and a segment named for its start time
     * has to follow the declaration rather than counting on from the last run.
     */
    public function testATimelineRestartingItsClockIsFollowed(): void
    {
        $this->write('chunk-0-0.m4s', 'a');
        $this->write('chunk-0-9000.m4s', 'b');

        $manifest = $this->write('manifest.mpd', <<<'XML'
            <?xml version="1.0" encoding="utf-8"?>
            <MPD xmlns="urn:mpeg:dash:schema:mpd:2011" type="static" mediaPresentationDuration="PT12.0S">
              <Period>
                <AdaptationSet id="0" contentType="video">
                  <Representation id="0" mimeType="video/mp4" bandwidth="800000">
                    <SegmentTemplate timescale="1000" startNumber="1"
                                     media="chunk-$RepresentationID$-$Time$.m4s">
                      <SegmentTimeline>
                        <S t="0" d="3000"/>
                        <S t="9000" d="3000"/>
                      </SegmentTimeline>
                    </SegmentTemplate>
                  </Representation>
                </AdaptationSet>
              </Period>
            </MPD>
            XML);

        $variant = Mpd::read($manifest, $this->dir)['variants'][0];

        $this->assertCount(2, $variant->segments);
        $this->assertSame('chunk-0-0.m4s', $variant->segments[0]->file);
        $this->assertSame('chunk-0-9000.m4s', $variant->segments[1]->file);
    }

    public function testAudioAdaptationSetIsRecognised(): void
    {
        $this->write('init-1.m4s', 'init');
        $this->write('chunk-1-1.m4s', 'a');

        $manifest = $this->write('manifest.mpd', <<<'XML'
            <?xml version="1.0" encoding="utf-8"?>
            <MPD xmlns="urn:mpeg:dash:schema:mpd:2011" type="static" mediaPresentationDuration="PT6.0S">
              <Period>
                <AdaptationSet id="1" contentType="audio" lang="eng">
                  <Representation id="1" mimeType="audio/mp4" codecs="mp4a.40.2" bandwidth="128000"
                                  audioSamplingRate="48000">
                    <SegmentList timescale="1000" duration="6000" startNumber="1">
                      <Initialization sourceURL="init-1.m4s"/>
                      <SegmentURL media="chunk-1-1.m4s"/>
                    </SegmentList>
                  </Representation>
                </AdaptationSet>
              </Period>
            </MPD>
            XML);

        $variant = Mpd::read($manifest, $this->dir)['variants'][0];

        $this->assertSame(Track::AUDIO, $variant->type);
        $this->assertSame('eng', $variant->language);
        $this->assertSame(48000, $variant->sampleRate);
        $this->assertSame('audio/mp4', $variant->mimeType);
        $this->assertNull($variant->resolution());
    }

    public function testARepresentationWithoutMediaSegmentsIsAFailure(): void
    {
        $manifest = $this->write('manifest.mpd', <<<'XML'
            <?xml version="1.0" encoding="utf-8"?>
            <MPD xmlns="urn:mpeg:dash:schema:mpd:2011" type="static" mediaPresentationDuration="PT6.0S">
              <Period>
                <AdaptationSet id="0" contentType="video">
                  <Representation id="empty" bandwidth="800000"/>
                </AdaptationSet>
              </Period>
            </MPD>
            XML);

        $this->expectException(Runtime::class);
        $this->expectExceptionMessage('Representation "empty" contains no media segments');

        Mpd::read($manifest, $this->dir);
    }

    #[DataProvider('repeating')]
    public function testANameThatComesBackIsAFailure(string $template): void
    {
        $this->write('part.m4s', 'x');

        $manifest = $this->write('manifest.mpd', <<<XML
            <?xml version="1.0" encoding="utf-8"?>
            <MPD type="static" mediaPresentationDuration="PT8.0S">
              <Period>
                <AdaptationSet contentType="video">
                  <Representation id="0" mimeType="video/mp4">
                    {$template}
                  </Representation>
                </AdaptationSet>
              </Period>
            </MPD>
            XML);

        $this->expectException(Runtime::class);
        $this->expectExceptionMessage('names segment "part.m4s" more than once');

        Mpd::read($manifest, $this->dir);
    }

    /**
     * @return array<string, array{string}>
     */
    public static function repeating(): array
    {
        return [
            'on a timeline' => ['<SegmentTemplate media="part.m4s" timescale="1">'
                .'<SegmentTimeline><S d="4" r="1"/></SegmentTimeline></SegmentTemplate>'],
            'without one' => ['<SegmentTemplate media="part.m4s" timescale="1" duration="4"/>'],
            'in a list' => ['<SegmentList timescale="1" duration="4">'
                .'<SegmentURL media="part.m4s"/><SegmentURL media="part.m4s"/></SegmentList>'],
        ];
    }

    public function testMissingSegmentIsAFailure(): void
    {
        $manifest = $this->write('manifest.mpd', <<<'XML'
            <?xml version="1.0" encoding="utf-8"?>
            <MPD xmlns="urn:mpeg:dash:schema:mpd:2011" type="static" mediaPresentationDuration="PT6.0S">
              <Period>
                <AdaptationSet id="0" contentType="video">
                  <Representation id="0" bandwidth="1">
                    <SegmentList timescale="1000" duration="6000">
                      <SegmentURL media="gone.m4s"/>
                    </SegmentList>
                  </Representation>
                </AdaptationSet>
              </Period>
            </MPD>
            XML);

        $this->expectException(Runtime::class);
        $this->expectExceptionMessage('gone.m4s');

        Mpd::read($manifest, $this->dir);
    }

    public function testShippedSegmentsAreDescribedFromTheirLedger(): void
    {
        $this->write('stream_chunk_0_00002.m4s', 'bb');
        $manifest = $this->write('manifest.mpd', <<<'XML'
            <?xml version="1.0" encoding="utf-8"?>
            <MPD xmlns="urn:mpeg:dash:schema:mpd:2011" type="static" mediaPresentationDuration="PT4.0S">
              <Period>
                <AdaptationSet id="0" contentType="video">
                  <Representation id="0" bandwidth="1">
                    <SegmentTemplate timescale="1000" duration="2000" startNumber="1"
                        initialization="stream_init_$RepresentationID$.m4s"
                        media="stream_chunk_$RepresentationID$_$Number%05d$.m4s"/>
                  </Representation>
                </AdaptationSet>
              </Period>
            </MPD>
            XML);

        $read = Mpd::read($manifest, $this->dir, [
            'stream_init_0.m4s' => 800,
            'stream_chunk_0_00001.m4s' => 4096,
        ]);
        $segments = $read['variants'][0]->segments;

        $this->assertCount(3, $segments);
        $this->assertTrue($segments[0]->init);
        $this->assertSame(800, $segments[0]->size);
        $this->assertSame(4096, $segments[1]->size);
        $this->assertSame(2, $segments[2]->size);
    }

    public function testASegmentNeitherOnDiskNorShippedIsStillMissing(): void
    {
        $manifest = $this->write('manifest.mpd', <<<'XML'
            <?xml version="1.0" encoding="utf-8"?>
            <MPD xmlns="urn:mpeg:dash:schema:mpd:2011" type="static" mediaPresentationDuration="PT6.0S">
              <Period>
                <AdaptationSet id="0" contentType="video">
                  <Representation id="0" bandwidth="1">
                    <SegmentList timescale="1000" duration="6000">
                      <SegmentURL media="gone.m4s"/>
                    </SegmentList>
                  </Representation>
                </AdaptationSet>
              </Period>
            </MPD>
            XML);

        $this->expectException(Runtime::class);
        $this->expectExceptionMessage('gone.m4s');

        Mpd::read($manifest, $this->dir, ['other.m4s' => 10]);
    }

    public function testUnreadableManifestIsAFailure(): void
    {
        $this->expectException(Runtime::class);

        Mpd::read($this->dir.'/nothing.mpd', $this->dir);
    }

    public function testMalformedManifestIsAFailure(): void
    {
        $manifest = $this->write('manifest.mpd', '<MPD><unclosed>');

        $this->expectException(Runtime::class);

        Mpd::read($manifest, $this->dir);
    }

    /**
     * The shape Shaka Packager writes: the generic Common Encryption element
     * with the scheme and key ID, then one element per system.
     */
    private function protected(string $representation = ''): string
    {
        $this->write('init_0.mp4', 'init');
        $this->write('chunk_0_00001.m4s', 'a');
        $this->write('init_1.mp4', 'init');
        $this->write('chunk_1_00001.m4s', 'b');

        return $this->write('manifest.mpd', <<<XML
            <?xml version="1.0" encoding="UTF-8"?>
            <MPD xmlns="urn:mpeg:dash:schema:mpd:2011" xmlns:cenc="urn:mpeg:cenc:2013" xmlns:mspr="urn:microsoft:playready" type="static" mediaPresentationDuration="PT4S">
              <Period id="0">
                <AdaptationSet id="0" contentType="video">
                  <ContentProtection value="cbcs" schemeIdUri="urn:mpeg:dash:mp4protection:2011" cenc:default_KID="9f3c1a0e-5b7d-4c2a-8e6f-0d1b2a3c4d5e"/>
                  <ContentProtection value="MSPR 2.0" schemeIdUri="urn:uuid:9a04f079-9840-4286-ab92-e65be0885f95">
                    <cenc:pssh>UFJCT1g=</cenc:pssh>
                    <mspr:pro>UFJP</mspr:pro>
                  </ContentProtection>
                  <ContentProtection schemeIdUri="urn:uuid:edef8ba9-79d6-4ace-a3c8-27dcd51d21ed">
                    <cenc:pssh> V1ZCT1g= </cenc:pssh>
                  </ContentProtection>
                  <ContentProtection schemeIdUri="urn:uuid:5e629af5-38da-4063-8977-97ffbd9902d4"/>
                  <Representation id="0" mimeType="video/mp4" bandwidth="800000">
                    {$representation}
                    <SegmentTemplate timescale="1000" initialization="init_0.mp4" media="chunk_0_\$Number%05d\$.m4s" startNumber="1">
                      <SegmentTimeline><S t="0" d="4000"/></SegmentTimeline>
                    </SegmentTemplate>
                  </Representation>
                </AdaptationSet>
                <AdaptationSet id="1" contentType="audio">
                  <ContentProtection value="cbcs" schemeIdUri="urn:mpeg:dash:mp4protection:2011" cenc:default_KID="9f3c1a0e-5b7d-4c2a-8e6f-0d1b2a3c4d5e"/>
                  <Representation id="1" mimeType="audio/mp4" bandwidth="128000">
                    <SegmentTemplate timescale="1000" initialization="init_1.mp4" media="chunk_1_\$Number%05d\$.m4s" startNumber="1">
                      <SegmentTimeline><S t="0" d="4000"/></SegmentTimeline>
                    </SegmentTemplate>
                  </Representation>
                </AdaptationSet>
              </Period>
            </MPD>
            XML);
    }

    public function testReadsTheSchemeAndTheKeyIdOfEveryTrack(): void
    {
        $read = Mpd::read($this->protected(), $this->dir);

        $this->assertSame('cbcs', $read['protection']['scheme']);
        $this->assertCount(2, $read['variants']);

        foreach ($read['variants'] as $variant) {
            $this->assertSame('9f3c1a0e5b7d4c2a8e6f0d1b2a3c4d5e', $variant->kid);
        }
    }

    public function testReadsEachSystemsSignallingAndSkipsSystemsItDoesNotModel(): void
    {
        $pssh = Mpd::read($this->protected(), $this->dir)['protection']['pssh'];

        $this->assertCount(2, $pssh);
        $this->assertSame('playready', $pssh[0]->system);
        $this->assertSame('UFJCT1g=', $pssh[0]->box);
        $this->assertSame('UFJP', $pssh[0]->header);
        $this->assertSame('9a04f079-9840-4286-ab92-e65be0885f95', $pssh[0]->id());
        $this->assertSame('widevine', $pssh[1]->system);
        $this->assertSame('V1ZCT1g=', $pssh[1]->box);
        $this->assertSame('', $pssh[1]->header);
    }

    public function testARepresentationSpeaksForItselfWhenItCarriesProtection(): void
    {
        $read = Mpd::read($this->protected(
            '<ContentProtection value="cenc" schemeIdUri="urn:mpeg:dash:mp4protection:2011" xmlns:cenc="urn:mpeg:cenc:2013" cenc:default_KID="00000000-0000-0000-0000-000000000001"/>'
        ), $this->dir);

        $this->assertSame('00000000000000000000000000000001', $read['variants'][0]->kid);
        $this->assertSame('9f3c1a0e5b7d4c2a8e6f0d1b2a3c4d5e', $read['variants'][1]->kid);
    }

    public function testAManifestInTheClearReportsNoProtection(): void
    {
        $this->write('init-stream0.m4s', 'init');
        $this->write('chunk-stream0-00001.m4s', 'a');

        $manifest = $this->write('manifest.mpd', <<<'XML'
            <?xml version="1.0" encoding="utf-8"?>
            <MPD xmlns="urn:mpeg:dash:schema:mpd:2011" type="static" mediaPresentationDuration="PT4.0S">
              <Period>
                <AdaptationSet id="0" contentType="video">
                  <Representation id="0" mimeType="video/mp4" bandwidth="800000">
                    <SegmentTemplate timescale="1000" startNumber="1" initialization="init-stream$RepresentationID$.m4s" media="chunk-stream$RepresentationID$-$Number%05d$.m4s">
                      <SegmentTimeline><S t="0" d="4000"/></SegmentTimeline>
                    </SegmentTemplate>
                  </Representation>
                </AdaptationSet>
              </Period>
            </MPD>
            XML);

        $read = Mpd::read($manifest, $this->dir);

        $this->assertNull($read['protection']['scheme']);
        $this->assertSame([], $read['protection']['pssh']);
        $this->assertNull($read['variants'][0]->kid);
    }
}
