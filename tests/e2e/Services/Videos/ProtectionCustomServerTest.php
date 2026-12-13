<?php

declare(strict_types=1);

namespace Tests\E2E\Services\Videos;

use PHPUnit\Framework\Attributes\Group;
use Swoole\Coroutine;
use Tests\E2E\Client;
use Tests\E2E\Scopes\Scope;
use Tests\E2E\Scopes\SideServer;
use Tests\E2E\Scopes\VideoCustom;
use Utopia\Console\Command;
use Utopia\Console\Console;
use Utopia\Database\Id;
use Utopia\Database\Query;
use Utopia\Database\Validator\Authorization;
use Utopia\Video\DRM\PlayReady;

use function Swoole\Coroutine\run;

/**
 * The whole loop for a protected video: it is encrypted when encoded, its
 * manifests name the systems the project can license, a device gets a licence
 * only from the routes and only for the key of that video, and the media
 * really is locked to that key.
 *
 * Licence servers are mocks on the instance itself: Clear Key needs none, and
 * Widevine and PlayReady are pointed at the Mock module through the address
 * the API has in the stack's network, which the checked client may reach.
 */
final class ProtectionCustomServerTest extends Scope
{
    use SideServer;
    use VideoCustom;

    /** Where the API answers inside the stack's network (docker-compose.override.yml). */
    private const SELF = 'http://172.16.238.250/v1/mock/tests/videos';

    /** Google's published test account, which the Widevine mock checks signatures with. */
    private const WIDEVINE_SECRET = '1ae8ccd0e7985cc0b6203a55855a1034afc252980e970ca90e5202689f947ab9';

    private const WIDEVINE_IV = 'd58ce954203b7c9a9a9d467f59839249';

    /** Microsoft's published test key seed. */
    private const PLAYREADY_SEED = 'XVBovsmzhP9gRIZxWfFta3VVRPzVEWmJsazEJ46I';

    /** The secret the FairPlay key server mock checks signatures with. */
    private const FAIRPLAY_SECRET = 'e2e-fairplay-key-server-shared-secret';

    /**
     * @return array<string, string>
     */
    private function headers(): array
    {
        return \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders());
    }

    private function clearProviders(): void
    {
        $list = $this->client->call(Client::METHOD_GET, '/project/videos/providers', $this->headers());

        foreach ($list['body']['providers'] as $provider) {
            $this->client->call(Client::METHOD_DELETE, '/project/videos/providers/' . $provider['$id'], $this->headers());
        }
    }

    /**
     * @param array<string, mixed> $params
     */
    private function connect(string $type, array $params = []): string
    {
        $response = $this->client->call(Client::METHOD_POST, '/project/videos/providers/' . $type, $this->headers(), \array_merge([
            'providerId' => Id::unique(),
            'name' => $type,
        ], $params));

        $this->assertSame(201, $response['headers']['status-code'], \json_encode($response['body']) ?: '');

        return $response['body']['$id'];
    }

    private function connectWidevine(): string
    {
        return $this->connect('widevine', [
            'signer' => 'widevine_test',
            'secret' => self::WIDEVINE_SECRET,
            'iv' => self::WIDEVINE_IV,
            'endpoint' => self::SELF . '/widevine',
            'duration' => 3600,
        ]);
    }

    private function connectPlayReady(): string
    {
        return $this->connect('playready', [
            'endpoint' => self::SELF . '/playready/rightsmanager.asmx?cfg=(kid:{kid},contentkey:{key:base64},ckt:{type})',
        ]);
    }

    private function connectFairPlay(): string
    {
        return $this->connect('fairplay', [
            'certificate' => \base64_encode('fairplay certificate'),
            'endpoint' => self::SELF . '/fairplay/licenses',
            'secret' => self::FAIRPLAY_SECRET,
            'duration' => 3600,
        ]);
    }

    private function protectedVideo(): string
    {
        $response = $this->client->call(Client::METHOD_POST, '/videos', $this->headers(), [
            'videoId' => Id::unique(),
            'bucketId' => $this->getVideoBucket()['$id'],
            'fileId' => $this->getVideoFile()['$id'],
            'protection' => 'drm',
        ]);

        $this->assertSame(201, $response['headers']['status-code'], \json_encode($response['body']) ?: '');
        $this->assertSame('drm', $response['body']['protection']);

        $videoId = $response['body']['$id'];
        $this->assertGreaterThan(0, (int) $this->waitForVideoProbed($videoId)['duration']);

        return $videoId;
    }

    /**
     * The 360p profile, which the project was created with.
     */
    private function profile(): string
    {
        $profiles = $this->client->call(Client::METHOD_GET, '/project/videos/profiles', $this->headers());

        foreach ($profiles['body']['profiles'] as $profile) {
            if ($profile['name'] === '360p') {
                return $profile['$id'];
            }
        }

        $this->fail('360p profile missing');
    }

    /**
     * @return array<string, mixed>
     */
    private function rendition(string $videoId, string $output): array
    {
        return $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/renditions', $this->headers(), [
            'profileId' => $this->profile(),
            'output' => $output,
        ]);
    }

    private function readyRendition(string $videoId, string $output): string
    {
        $created = $this->rendition($videoId, $output);
        $this->assertSame(202, $created['headers']['status-code'], \json_encode($created['body']) ?: '');

        $body = $this->waitForRenditionTerminalState($videoId, $created['body']['$id']);
        $this->assertSame('ready', $body['status'], 'The protected rendition did not become ready: ' . ($body['error'] ?? ''));

        return $created['body']['$id'];
    }

    private function mpd(string $videoId, string $output): \DOMDocument
    {
        $response = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/outputs/' . $output . '/master.mpd', $this->headers(), decode: false);
        $this->assertSame(200, $response['headers']['status-code'], (string) $response['body']);

        $document = new \DOMDocument();
        $this->assertTrue($document->loadXML((string) $response['body']));

        return $document;
    }

    /**
     * Every ContentProtection element of the first adaptation set, keyed by scheme ID.
     *
     * @return array<string, \DOMElement>
     */
    private function protection(\DOMDocument $mpd): array
    {
        $set = $mpd->getElementsByTagName('AdaptationSet')->item(0);
        $this->assertInstanceOf(\DOMElement::class, $set);

        $elements = [];

        foreach ($set->getElementsByTagName('ContentProtection') as $element) {
            $elements[$element->getAttribute('schemeIdUri')] = $element;
        }

        return $elements;
    }

    private function kid(\DOMDocument $mpd): string
    {
        $generic = $this->protection($mpd)['urn:mpeg:dash:mp4protection:2011'] ?? null;
        $this->assertInstanceOf(\DOMElement::class, $generic);

        return \str_replace('-', '', $generic->getAttributeNS('urn:mpeg:cenc:2013', 'default_KID'));
    }

    /**
     * The video's init segment and first media segment, as the manifest addresses them.
     *
     * @return array{0: string, 1: string}
     */
    private function firstSegments(\DOMDocument $mpd): array
    {
        foreach ($mpd->getElementsByTagName('AdaptationSet') as $set) {
            if ($set->getAttribute('contentType') !== 'video') {
                continue;
            }

            $representation = $set->getElementsByTagName('Representation')->item(0);
            $this->assertInstanceOf(\DOMElement::class, $representation);

            $base = \trim((string) $representation->getElementsByTagName('BaseURL')->item(0)?->textContent);
            $init = (string) $representation->getElementsByTagName('Initialization')->item(0)?->getAttribute('sourceURL');
            $media = (string) $representation->getElementsByTagName('SegmentURL')->item(0)?->getAttribute('media');

            return [$this->download($base . $init), $this->download($base . $media)];
        }

        $this->fail('The manifest has no video');
    }

    /**
     * The IV a cbcs init segment decrypts every sample with: the constant IV of
     * its `tenc` box, as 32 hex characters. FairPlay delivers it with the key.
     */
    private function constantIv(string $init): string
    {
        $tenc = \strpos($init, 'tenc');
        $this->assertNotFalse($tenc, 'The init segment has no tenc box');

        // After the box type: version and flags (4 bytes), reserved (1), pattern
        // (1), protected (1), per-sample IV size (1), key ID (16), then the
        // constant IV's size and the IV.
        $box = \substr($init, $tenc + 4);
        $this->assertSame(0, \ord($box[7]), 'cbcs uses one constant IV, not one per sample');

        return \str_pad(\bin2hex(\substr($box, 25, \ord($box[24]))), 32, '0');
    }

    private function download(string $url): string
    {
        $path = \str_starts_with($url, '/v1/') ? \substr($url, 3) : $url;
        $response = $this->client->call(Client::METHOD_GET, $path, $this->headers(), decode: false);
        $this->assertSame(200, $response['headers']['status-code'], $url);

        return (string) $response['body'];
    }

    /**
     * The key a Clear Key licence hands out, as hex.
     */
    private function clearKey(string $videoId, string $output, string $kid): string
    {
        $licence = $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/outputs/' . $output . '/licenses/clearkey', $this->headers(), [
            'kids' => [\rtrim(\strtr(\base64_encode((string) \hex2bin($kid)), '+/', '-_'), '=')],
            'type' => 'temporary',
        ]);

        $this->assertSame(200, $licence['headers']['status-code'], \json_encode($licence['body']) ?: '');
        $this->assertSame('no-store', $licence['headers']['cache-control']);
        $this->assertCount(1, $licence['body']['keys']);

        $key = $licence['body']['keys'][0];
        $this->assertSame('oct', $key['kty']);

        return \bin2hex((string) \base64_decode(\strtr($key['k'], '-_', '+/'), true));
    }

    /**
     * What ffmpeg says decoding the joined segments: nothing at all when the
     * key opens them, and errors about the picture when it does not.
     */
    private function decode(string $init, string $media, ?string $key): string
    {
        $file = \sys_get_temp_dir() . '/protected-' . \bin2hex(\random_bytes(6)) . '.mp4';
        \file_put_contents($file, $init . $media);

        $command = (new Command('ffmpeg'))->argument('-v')->argument('error');

        if ($key !== null) {
            $command = $command->argument('-decryption_key')->argument($key);
        }

        $command = $command->argument('-i')->argument($file)->argument('-map')->argument('0:v')->argument('-f')->argument('null')->argument('-');

        $stdout = '';
        $stderr = '';

        try {
            Console::execute($command, '', $stdout, $stderr, 120);
        } finally {
            @\unlink($file);
        }

        return $stderr;
    }

    /**
     * How many keys the project holds under a video ID. No API returns keys,
     * so this reads the project database.
     */
    private function keys(string $videoId): int
    {
        $count = 0;
        $read = function () use ($videoId, &$count): void {
            global $register;
            $authorization = new Authorization();
            $factory = $register->get('databaseFactory')($register->get('pools'), $register->get('cache'), $authorization);

            $authorization->skip(function () use ($factory, $videoId, &$count): void {
                $dbForProject = $factory->project($factory->platform()->getDocument('projects', $this->getProject()['$id']));
                $count = $dbForProject->count('videosDrmKeys', [Query::equal('videoId', [$videoId])]);
            });
        };

        if (Coroutine::getCid() >= 0) {
            $read();
        } else {
            run($read);
        }

        return $count;
    }

    /**
     * The s3 lane runs it against an S3 device: the source is read from it and
     * the encrypted segments are written to it.
     */
    #[Group('s3')]
    public function testAProtectedVideoIsEncryptedSoOnlyItsKeyOpensIt(): void
    {
        $this->clearProviders();
        $this->connect('clearkey');

        $videoId = $this->protectedVideo();
        $renditionId = $this->readyRendition($videoId, 'cmaf');

        $rendition = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/renditions/' . $renditionId, $this->headers());
        $this->assertSame('cbcs', $rendition['body']['encryption']);

        $mpd = $this->mpd($videoId, 'cmaf');
        $protection = $this->protection($mpd);
        $this->assertSame('cbcs', $protection['urn:mpeg:dash:mp4protection:2011']->getAttribute('value'));

        $clearKey = $protection['urn:uuid:e2719d58-a985-b3c9-781a-b030af78d30e'] ?? null;
        $this->assertInstanceOf(\DOMElement::class, $clearKey, 'the Clear Key provider is enabled, so its system is signalled');
        $laurl = \trim((string) $clearKey->getElementsByTagNameNS('https://dashif.org/CPS', 'Laurl')->item(0)?->textContent);
        $this->assertStringStartsWith('http', $laurl, 'a licence URL is absolute: players use it as written');
        $this->assertStringContainsString('/v1/videos/' . $videoId . '/outputs/cmaf/licenses/clearkey?project=' . $this->getProject()['$id'], $laurl);

        // Nothing else is signalled: no other provider is connected.
        $this->assertArrayNotHasKey('urn:uuid:edef8ba9-79d6-4ace-a3c8-27dcd51d21ed', $protection);

        $kid = $this->kid($mpd);
        $this->assertSame(32, \strlen($kid));

        $key = $this->clearKey($videoId, 'cmaf', $kid);
        [$init, $media] = $this->firstSegments($mpd);

        $this->assertSame('', $this->decode($init, $media, $key), 'the key from the licence decodes every frame');
        $this->assertNotSame('', $this->decode($init, $media, \str_repeat('0', 32)), 'any other key decodes garbage');
        $this->assertNotSame('', $this->decode($init, $media, null), 'without a key nothing decodes');
    }

    /**
     * DASH plays with cenc, so it has a key of its own; every rendition of one
     * output shares one.
     */
    public function testEachOutputHasItsOwnKey(): void
    {
        $this->clearProviders();
        $this->connect('clearkey');

        $videoId = $this->protectedVideo();
        $this->readyRendition($videoId, 'cmaf');
        $dash = $this->readyRendition($videoId, 'dash');

        $rendition = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/renditions/' . $dash, $this->headers());
        $this->assertSame('cenc', $rendition['body']['encryption']);

        $dashMpd = $this->mpd($videoId, 'dash');
        $this->assertSame('cenc', $this->protection($dashMpd)['urn:mpeg:dash:mp4protection:2011']->getAttribute('value'));

        $cmafKid = $this->kid($this->mpd($videoId, 'cmaf'));
        $dashKid = $this->kid($dashMpd);
        $this->assertNotSame($cmafKid, $dashKid);

        $dashKey = $this->clearKey($videoId, 'dash', $dashKid);
        [$init, $media] = $this->firstSegments($dashMpd);
        $this->assertSame('', $this->decode($init, $media, $dashKey));
        $this->assertNotSame($dashKey, $this->clearKey($videoId, 'cmaf', $cmafKid));
    }

    public function testWidevineAndPlayReadyLicenseTheSameKeyThroughTheirServers(): void
    {
        $this->clearProviders();
        $this->connect('clearkey');
        $this->connectWidevine();
        $this->connectPlayReady();

        $videoId = $this->protectedVideo();
        $this->readyRendition($videoId, 'cmaf');

        $mpd = $this->mpd($videoId, 'cmaf');
        $protection = $this->protection($mpd);
        $kid = $this->kid($mpd);
        $key = $this->clearKey($videoId, 'cmaf', $kid);

        $widevine = $protection['urn:uuid:edef8ba9-79d6-4ace-a3c8-27dcd51d21ed'] ?? null;
        $this->assertInstanceOf(\DOMElement::class, $widevine);
        $this->assertNotSame('', \trim((string) $widevine->getElementsByTagNameNS('urn:mpeg:cenc:2013', 'pssh')->item(0)?->textContent));

        $playready = $protection['urn:uuid:9a04f079-9840-4286-ab92-e65be0885f95'] ?? null;
        $this->assertInstanceOf(\DOMElement::class, $playready);
        $this->assertNotSame('', \trim((string) $playready->getElementsByTagNameNS('urn:microsoft:playready', 'pro')->item(0)?->textContent));

        // Widevine: the request is signed for the account and carries the key.
        $licence = $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/outputs/cmaf/licenses/widevine', \array_merge($this->headers(), [
            'content-type' => 'application/octet-stream',
        ]), "\x08\x01challenge", decode: false);
        $this->assertSame(200, $licence['headers']['status-code'], (string) $licence['body']);
        $this->assertSame('no-store', $licence['headers']['cache-control']);
        $this->assertSame('widevine ' . $kid . ' ' . $key . ' ' . \bin2hex("\x08\x01challenge") . ' 3600', $licence['body']);

        // A browser first asks whether it may send SOAPAction from another origin.
        $preflight = $this->client->call(Client::METHOD_OPTIONS, '/videos/' . $videoId . '/outputs/cmaf/licenses/playready', [
            'origin' => 'http://localhost',
            'access-control-request-method' => 'POST',
            'access-control-request-headers' => 'content-type,soapaction',
        ]);
        $this->assertSame(204, $preflight['headers']['status-code']);
        $this->assertContains('SOAPAction', \array_map('trim', \explode(',', $preflight['headers']['access-control-allow-headers'])));

        // PlayReady: the SOAP request goes up as it is, with the key in the URL template.
        $soap = $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/outputs/cmaf/licenses/playready', \array_merge($this->headers(), [
            'content-type' => 'text/xml; charset=utf-8',
            'soapaction' => '"http://schemas.microsoft.com/DRM/2007/03/protocols/AcquireLicense"',
        ]), '<challenge/>', decode: false);
        $this->assertSame(200, $soap['headers']['status-code'], (string) $soap['body']);
        $this->assertStringStartsWith('text/xml', $soap['headers']['content-type']);
        $uuid = \substr($kid, 0, 8) . '-' . \substr($kid, 8, 4) . '-' . \substr($kid, 12, 4) . '-' . \substr($kid, 16, 4) . '-' . \substr($kid, 20);
        $this->assertStringContainsString('playready (kid:' . $uuid . ',contentkey:' . \base64_encode((string) \hex2bin($key)) . ',ckt:aescbc) 12', (string) $soap['body']);
    }

    public function testALicenceServerThatRefusesIsAFailure(): void
    {
        $this->clearProviders();
        $this->connect('clearkey');
        $this->connectPlayReady();

        $videoId = $this->protectedVideo();
        $this->readyRendition($videoId, 'cmaf');

        // A request the server cannot read is faulted, as a real server would.
        $refused = $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/outputs/cmaf/licenses/playready', \array_merge($this->headers(), [
            'content-type' => 'text/xml; charset=utf-8',
        ]), '<other/>');
        $this->assertSame(424, $refused['headers']['status-code']);
        $this->assertSame('video_license_failed', $refused['body']['type']);

        $empty = $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/outputs/cmaf/licenses/playready', \array_merge($this->headers(), [
            'content-type' => 'text/xml; charset=utf-8',
        ]), '');
        $this->assertSame(400, $empty['headers']['status-code']);
        $this->assertSame('video_license_not_valid', $empty['body']['type']);

        $wrongKey = $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/outputs/cmaf/licenses/clearkey', $this->headers(), [
            'kids' => ['AAAAAAAAAAAAAAAAAAAAAA'],
        ]);
        $this->assertSame(400, $wrongKey['headers']['status-code']);
        $this->assertSame('video_license_not_valid', $wrongKey['body']['type']);
    }

    /**
     * Apple runs no licence service, so the account holder's key server builds
     * the licence. It is handed the device's request, the video's key and the
     * IV the media was packaged with, signed with the secret it shares.
     */
    public function testFairPlayLicensesTheKeyThroughTheAccountsKeyServer(): void
    {
        $this->clearProviders();
        $this->connect('clearkey');
        $fairplay = $this->connectFairPlay();

        $videoId = $this->protectedVideo();
        $this->readyRendition($videoId, 'cmaf');

        $mpd = $this->mpd($videoId, 'cmaf');
        $kid = $this->kid($mpd);
        $key = $this->clearKey($videoId, 'cmaf', $kid);
        [$init] = $this->firstSegments($mpd);

        // An Apple device fetches the certificate first, and encrypts its request to it.
        $certificate = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/outputs/cmaf/licenses/fairplay/certificate', $this->headers(), decode: false);
        $this->assertSame(200, $certificate['headers']['status-code']);
        $this->assertSame('fairplay certificate', $certificate['body']);

        $licence = $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/outputs/cmaf/licenses/fairplay', \array_merge($this->headers(), [
            'content-type' => 'application/octet-stream',
        ]), "spc\x01request", decode: false);
        $this->assertSame(200, $licence['headers']['status-code'], (string) $licence['body']);
        $this->assertSame('application/octet-stream', $licence['headers']['content-type']);
        $this->assertSame('no-store', $licence['headers']['cache-control']);
        $this->assertSame('fairplay ' . $kid . ' ' . $key . ' ' . $this->constantIv($init) . ' ' . \bin2hex("spc\x01request") . ' 3600', $licence['body']);

        // A key server that does not know the secret refuses, and so does Appwrite.
        $other = $this->client->call(Client::METHOD_PATCH, '/project/videos/providers/fairplay/' . $fairplay, $this->headers(), [
            'secret' => \str_repeat('x', 32),
        ]);
        $this->assertSame(200, $other['headers']['status-code']);

        $refused = $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/outputs/cmaf/licenses/fairplay', \array_merge($this->headers(), [
            'content-type' => 'application/octet-stream',
        ]), "spc\x01request");
        $this->assertSame(424, $refused['headers']['status-code']);
        $this->assertSame('video_license_failed', $refused['body']['type']);

        // FairPlay plays cbcs only, so it never licenses the DASH output.
        $dash = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/outputs/dash/licenses/fairplay/certificate', $this->headers());
        $this->assertSame(409, $dash['headers']['status-code']);

        // The HLS playlists name the FairPlay key by an skd:// URI holding its key ID as a UUID.
        $uuid = \substr($kid, 0, 8) . '-' . \substr($kid, 8, 4) . '-' . \substr($kid, 12, 4) . '-' . \substr($kid, 16, 4) . '-' . \substr($kid, 20);
        $master = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/outputs/cmaf/master.m3u8', $this->headers(), decode: false);
        $this->assertSame(200, $master['headers']['status-code']);
        $this->assertStringContainsString('#EXT-X-VERSION:7', (string) $master['body']);
        $this->assertStringContainsString('#EXT-X-SESSION-KEY:METHOD=SAMPLE-AES,URI="skd://' . $uuid . '",', (string) $master['body']);
        $this->assertStringContainsString('KEYFORMAT="com.apple.streamingkeydelivery"', (string) $master['body']);
    }

    public function testRenditionsOfAProtectedVideoNeedALicensableOutput(): void
    {
        $this->clearProviders();
        $this->connect('clearkey');
        $videoId = $this->protectedVideo();

        $hls = $this->rendition($videoId, 'hls');
        $this->assertSame(400, $hls['headers']['status-code']);
        $this->assertSame('video_protection_output_unsupported', $hls['body']['type']);

        $this->clearProviders();

        $unlicensable = $this->rendition($videoId, 'cmaf');
        $this->assertSame(409, $unlicensable['headers']['status-code']);
        $this->assertSame('video_protection_unavailable', $unlicensable['body']['type']);
    }

    public function testAManifestNoProviderCanLicenseIsRefused(): void
    {
        $this->clearProviders();
        $clearKey = $this->connect('clearkey');
        $videoId = $this->protectedVideo();
        $this->readyRendition($videoId, 'cmaf');

        $disabled = $this->client->call(Client::METHOD_PATCH, '/project/videos/providers/clearkey/' . $clearKey, $this->headers(), ['enabled' => false]);
        $this->assertSame(200, $disabled['headers']['status-code']);

        $mpd = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/outputs/cmaf/master.mpd', $this->headers());
        $this->assertSame(409, $mpd['headers']['status-code']);
        $this->assertSame('video_protection_unavailable', $mpd['body']['type']);
    }

    public function testProtectionChangesOnlyWithoutRenditions(): void
    {
        $this->clearProviders();
        $this->connect('clearkey');

        $videoId = $this->protectedVideo();
        $renditionId = $this->readyRendition($videoId, 'cmaf');

        $locked = $this->client->call(Client::METHOD_PATCH, '/videos/' . $videoId, $this->headers(), ['protection' => 'none']);
        $this->assertSame(409, $locked['headers']['status-code']);
        $this->assertSame('video_protection_in_use', $locked['body']['type']);

        $deleted = $this->client->call(Client::METHOD_DELETE, '/videos/' . $videoId . '/renditions/' . $renditionId, $this->headers());
        $this->assertSame(204, $deleted['headers']['status-code']);

        $this->assertEventually(function () use ($videoId) {
            $clear = $this->client->call(Client::METHOD_PATCH, '/videos/' . $videoId, $this->headers(), ['protection' => 'none']);
            $this->assertSame(200, $clear['headers']['status-code'], \json_encode($clear['body']) ?: '');
            $this->assertSame('none', $clear['body']['protection']);
        }, 60000, 1000);

        // In the clear, the video's renditions are clear again.
        $renditionId = $this->readyRendition($videoId, 'cmaf');
        $rendition = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/renditions/' . $renditionId, $this->headers());
        $this->assertSame('', $rendition['body']['encryption']);
    }

    /**
     * A PlayReady account given a key seed makes the keys itself: its licence
     * server derives each one from the key ID, so it can only be asked for the
     * keys that seed derives. The seed stays for as long as a video holds one.
     */
    public function testAKeySeedChangesOnlyWithoutKeysMadeFromIt(): void
    {
        $this->clearProviders();
        $this->connect('clearkey');
        $providerId = $this->connect('playready', [
            'endpoint' => self::SELF . '/playready/rightsmanager.asmx?cfg=(kid:{kid},contentkey:{key:base64},ckt:{type})',
            'seed' => self::PLAYREADY_SEED,
        ]);

        $path = '/project/videos/providers/playready/' . $providerId;
        $other = \base64_encode(\str_repeat('s', 30));

        // Test for SUCCESS

        // No video holds a key yet, so the seed is free to change.
        $free = $this->client->call(Client::METHOD_PATCH, $path, $this->headers(), ['seed' => $other]);
        $this->assertSame(200, $free['headers']['status-code'], \json_encode($free['body']) ?: '');

        $back = $this->client->call(Client::METHOD_PATCH, $path, $this->headers(), ['seed' => self::PLAYREADY_SEED]);
        $this->assertSame(200, $back['headers']['status-code'], \json_encode($back['body']) ?: '');

        $videoId = $this->protectedVideo();
        $this->readyRendition($videoId, 'cmaf');

        // The seed made the video's key, and the licence server is asked for that one.
        $mpd = $this->mpd($videoId, 'cmaf');
        $kid = $this->kid($mpd);
        $key = $this->clearKey($videoId, 'cmaf', $kid);
        $this->assertSame(PlayReady::derive((string) \base64_decode(self::PLAYREADY_SEED, true), $kid), $key);
        $this->assertArrayHasKey('urn:uuid:9a04f079-9840-4286-ab92-e65be0885f95', $this->protection($mpd));

        $license = fn () => $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/outputs/cmaf/licenses/playready', \array_merge($this->headers(), [
            'content-type' => 'text/xml; charset=utf-8',
            'soapaction' => '"http://schemas.microsoft.com/DRM/2007/03/protocols/AcquireLicense"',
        ]), '<challenge/>', decode: false);

        $licence = $license();
        $this->assertSame(200, $licence['headers']['status-code'], (string) $licence['body']);
        $this->assertStringContainsString('contentkey:' . \base64_encode((string) \hex2bin($key)) . ',ckt:aescbc', (string) $licence['body']);

        // Test for FAILURE

        // Another seed, or none, would leave the video's key with no server to ask.
        foreach ([$other, ''] as $seed) {
            $refused = $this->client->call(Client::METHOD_PATCH, $path, $this->headers(), ['seed' => $seed]);
            $this->assertSame(409, $refused['headers']['status-code'], \json_encode($refused['body']) ?: '');
            $this->assertSame('video_provider_in_use', $refused['body']['type']);
        }

        $this->assertSame(200, $license()['headers']['status-code'], 'a refused change leaves the video licensed');

        // Test for SUCCESS

        // The same seed is no change, and everything else still saves.
        $renamed = $this->client->call(Client::METHOD_PATCH, $path, $this->headers(), [
            'name' => 'Renamed',
            'seed' => self::PLAYREADY_SEED,
        ]);
        $this->assertSame(200, $renamed['headers']['status-code'], \json_encode($renamed['body']) ?: '');
        $this->assertSame('Renamed', $renamed['body']['name']);

        // Deleting the video destroys its key, which frees the seed.
        $deleted = $this->client->call(Client::METHOD_DELETE, '/videos/' . $videoId, $this->headers());
        $this->assertSame(204, $deleted['headers']['status-code']);

        $this->assertEventually(function () use ($videoId) {
            $this->assertSame(0, $this->keys($videoId), 'the deleted video still has keys');
        }, 60000, 500);

        $changed = $this->client->call(Client::METHOD_PATCH, $path, $this->headers(), ['seed' => $other]);
        $this->assertSame(200, $changed['headers']['status-code'], \json_encode($changed['body']) ?: '');
    }

    /**
     * A key seed given to a PlayReady account later makes the keys from then
     * on. A video keyed before it holds a key that seed does not derive, so
     * PlayReady is neither named nor licensed for it, and the video keeps
     * playing on the other systems.
     */
    public function testAVideoKeyedBeforeTheKeySeedStaysOnTheOtherSystems(): void
    {
        $this->clearProviders();
        $widevineId = $this->connectWidevine();
        $playreadyId = $this->connectPlayReady();

        $videoId = $this->protectedVideo();
        $this->readyRendition($videoId, 'cmaf');

        $widevine = 'urn:uuid:edef8ba9-79d6-4ace-a3c8-27dcd51d21ed';
        $playready = 'urn:uuid:9a04f079-9840-4286-ab92-e65be0885f95';
        $master = fn () => $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/outputs/cmaf/master.m3u8', $this->headers(), decode: false);

        // Without a seed the account licenses any key, so both manifests name it.
        $this->assertArrayHasKey($playready, $this->protection($this->mpd($videoId, 'cmaf')));
        $this->assertStringContainsString('KEYFORMAT="com.microsoft.playready"', (string) $master()['body']);

        $seeded = $this->client->call(Client::METHOD_PATCH, '/project/videos/providers/playready/' . $playreadyId, $this->headers(), ['seed' => self::PLAYREADY_SEED]);
        $this->assertSame(200, $seeded['headers']['status-code'], \json_encode($seeded['body']) ?: '');

        // Test for SUCCESS

        // Widevine licenses any key, so the video stays named and licensed for it.
        $protection = $this->protection($this->mpd($videoId, 'cmaf'));
        $this->assertArrayHasKey($widevine, $protection);
        $this->assertArrayNotHasKey($playready, $protection);

        $playlist = $master();
        $this->assertSame(200, $playlist['headers']['status-code']);
        $this->assertStringContainsString('KEYFORMAT="' . $widevine . '"', (string) $playlist['body']);
        $this->assertStringNotContainsString('com.microsoft.playready', (string) $playlist['body']);

        $licence = $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/outputs/cmaf/licenses/widevine', \array_merge($this->headers(), [
            'content-type' => 'application/octet-stream',
        ]), "\x08\x01challenge", decode: false);
        $this->assertSame(200, $licence['headers']['status-code'], (string) $licence['body']);

        // Test for FAILURE

        // The seed did not make this key, so its licence server is never asked for it.
        $refused = $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/outputs/cmaf/licenses/playready', \array_merge($this->headers(), [
            'content-type' => 'text/xml; charset=utf-8',
            'soapaction' => '"http://schemas.microsoft.com/DRM/2007/03/protocols/AcquireLicense"',
        ]), '<challenge/>');
        $this->assertSame(409, $refused['headers']['status-code']);
        $this->assertSame('video_protection_unavailable', $refused['body']['type']);

        // With no other system left, the manifest is refused: it names none it cannot license.
        $disabled = $this->client->call(Client::METHOD_PATCH, '/project/videos/providers/widevine/' . $widevineId, $this->headers(), ['enabled' => false]);
        $this->assertSame(200, $disabled['headers']['status-code'], \json_encode($disabled['body']) ?: '');

        $mpd = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/outputs/cmaf/master.mpd', $this->headers());
        $this->assertSame(409, $mpd['headers']['status-code']);
        $this->assertSame('video_protection_unavailable', $mpd['body']['type']);
    }

    /**
     * Deleting a video destroys its keys: a video made again under the same
     * ID is encrypted under a key of its own.
     */
    public function testAVideoMadeAgainUnderTheSameIdGetsANewKey(): void
    {
        $this->clearProviders();
        $this->connect('clearkey');

        $videoId = $this->protectedVideo();
        $this->readyRendition($videoId, 'cmaf');
        $first = $this->kid($this->mpd($videoId, 'cmaf'));
        $this->assertSame(1, $this->keys($videoId));

        $deleted = $this->client->call(Client::METHOD_DELETE, '/videos/' . $videoId, $this->headers());
        $this->assertSame(204, $deleted['headers']['status-code']);

        // The old video's keys and files go asynchronously, its files from a folder named by its ID.
        $this->waitUntilPathGone($this->videoStoragePath($videoId), 120);
        $this->assertEventually(function () use ($videoId) {
            $this->assertSame(0, $this->keys($videoId), 'the deleted video still has keys');
        }, 60000, 500);

        $this->assertEventually(function () use ($videoId) {
            $again = $this->client->call(Client::METHOD_POST, '/videos', $this->headers(), [
                'videoId' => $videoId,
                'bucketId' => $this->getVideoBucket()['$id'],
                'fileId' => $this->getVideoFile()['$id'],
                'protection' => 'drm',
            ]);
            $this->assertSame(201, $again['headers']['status-code'], \json_encode($again['body']) ?: '');
        }, 60000, 1000);

        $this->waitForVideoProbed($videoId);
        $this->readyRendition($videoId, 'cmaf');

        $this->assertNotSame($first, $this->kid($this->mpd($videoId, 'cmaf')));
    }

    public function testALicenceForAClearVideoIsNotFound(): void
    {
        $this->clearProviders();
        $this->connect('clearkey');

        $videoId = $this->createReadyVideo()['$id'];

        $licence = $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/outputs/cmaf/licenses/clearkey', $this->headers(), [
            'kids' => ['AAAAAAAAAAAAAAAAAAAAAA'],
        ]);
        $this->assertSame(404, $licence['headers']['status-code']);
        $this->assertSame('video_key_not_found', $licence['body']['type']);

        $hls = $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/outputs/hls/licenses/clearkey', $this->headers(), [
            'kids' => ['AAAAAAAAAAAAAAAAAAAAAA'],
        ]);
        $this->assertSame(400, $hls['headers']['status-code']);
        $this->assertSame('video_protection_output_unsupported', $hls['body']['type']);
    }

    /**
     * Licences are rate limited per caller and video.
     */
    #[Group('abuseEnabled')]
    public function testLicencesAreRateLimited(): void
    {
        $this->clearProviders();
        $this->connect('clearkey');
        $videoId = $this->protectedVideo();
        $this->readyRendition($videoId, 'cmaf');

        $headers = [
            'content-type' => 'application/json',
            'origin' => 'http://localhost',
            'x-appwrite-project' => $this->getProject()['$id'],
        ];

        $permission = $this->client->call(Client::METHOD_PATCH, '/videos/' . $videoId, $this->headers(), [
            'permissions' => ['read("any")'],
        ]);
        $this->assertSame(200, $permission['headers']['status-code']);

        $status = 0;

        for ($i = 0; $i <= 60; $i++) {
            $status = $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/outputs/cmaf/licenses/clearkey', $headers, [
                'kids' => ['AAAAAAAAAAAAAAAAAAAAAA'],
            ])['headers']['status-code'];
        }

        $this->assertSame(429, $status);
    }
}
