<?php

declare(strict_types=1);

namespace Tests\E2E\Services\Videos;

use Tests\E2E\Client;
use Tests\E2E\Scopes\Scope;
use Tests\E2E\Scopes\SideClient;
use Tests\E2E\Scopes\VideoCustom;
use Tests\E2E\Services\Realtime\RealtimeBase;
use Utopia\Database\Id;

/**
 * Licences from the viewer's side: whoever may read a protected video gets a
 * licence for it, and nobody else learns that it exists.
 */
final class ProtectionCustomClientTest extends Scope
{
    // Only the websocket helpers are wanted here: demoting the trait's own
    // tests below public keeps PHPUnit from running them in this class.
    use RealtimeBase {
        testConnection as protected;
        testConnectionSuccessMissingChannels as protected;
        testConnectionFailureUnknownProject as protected;
        testConnectionFailureInvalidChannels as protected;
        testConnectionFailureWrongRegion as protected;
        testConnectionRegionCheck as protected;
    }
    use SideClient;
    use VideoCustom;

    /**
     * @return array<string, string>
     */
    private function server(): array
    {
        return [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];
    }

    /**
     * @return array<string, string>
     */
    private function guest(): array
    {
        return [
            'content-type' => 'application/json',
            'origin' => 'http://localhost',
            'x-appwrite-project' => $this->getProject()['$id'],
        ];
    }

    /**
     * The test user's session.
     *
     * @return array<string, string>
     */
    private function session(): array
    {
        return \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders());
    }

    /**
     * A protected video with a ready CMAF rendition, readable by $permissions.
     *
     * @param list<string> $permissions
     */
    private function protectedVideo(array $permissions): string
    {
        $videoId = $this->video($permissions);
        $this->createReadyRendition($videoId, 'cmaf');

        return $videoId;
    }

    /**
     * A protected video, probed and without renditions, readable by $permissions.
     *
     * @param list<string> $permissions
     */
    private function video(array $permissions): string
    {
        $list = $this->client->call(Client::METHOD_GET, '/project/videos/providers', $this->server());
        if (!\in_array('clearkey', \array_column($list['body']['providers'] ?? [], 'provider'), true)) {
            $created = $this->client->call(Client::METHOD_POST, '/project/videos/providers/clearkey', $this->server(), [
                'providerId' => Id::unique(),
                'name' => 'Clear Key',
            ]);
            $this->assertSame(201, $created['headers']['status-code']);
        }

        $video = $this->client->call(Client::METHOD_POST, '/videos', $this->server(), [
            'videoId' => Id::unique(),
            'bucketId' => $this->getVideoBucket()['$id'],
            'fileId' => $this->getVideoFile()['$id'],
            'protection' => 'drm',
            'permissions' => $permissions,
        ]);
        $this->assertSame(201, $video['headers']['status-code'], \json_encode($video['body']) ?: '');

        $videoId = $video['body']['$id'];
        $this->waitForVideoProbed($videoId);

        return $videoId;
    }

    /**
     * @param array<string, string> $headers
     * @return array<string, mixed>
     */
    private function license(string $videoId, array $headers): array
    {
        return $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/outputs/cmaf/licenses/clearkey', $headers, [
            'kids' => ['AAAAAAAAAAAAAAAAAAAAAA'],
        ]);
    }

    /**
     * The key ID the CMAF manifest names, as the caller with $headers reads it.
     *
     * @param array<string, string> $headers
     */
    private function kid(string $videoId, array $headers): string
    {
        $mpd = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/outputs/cmaf/master.mpd', $headers, decode: false);
        $this->assertSame(200, $mpd['headers']['status-code']);
        $this->assertStringContainsString('urn:uuid:e2719d58-a985-b3c9-781a-b030af78d30e', (string) $mpd['body']);

        $kid = '';
        $document = new \DOMDocument();
        $document->loadXML((string) $mpd['body']);
        foreach ($document->getElementsByTagName('ContentProtection') as $element) {
            if ($element->getAttribute('schemeIdUri') === 'urn:mpeg:dash:mp4protection:2011') {
                $kid = \str_replace('-', '', $element->getAttributeNS('urn:mpeg:cenc:2013', 'default_KID'));
                break;
            }
        }
        $this->assertSame(32, \strlen($kid));

        return $kid;
    }

    /**
     * A Clear Key request for one key ID: the ID goes base64url encoded.
     *
     * @return array{kids: list<string>}
     */
    private function request(string $kid): array
    {
        return ['kids' => [\rtrim(\strtr(\base64_encode((string) \hex2bin($kid)), '+/', '-_'), '=')]];
    }

    public function testAGuestReadingAPublicVideoIsLicensed(): void
    {
        $videoId = $this->protectedVideo(['read("any")']);
        $kid = $this->kid($videoId, $this->guest());

        $licence = $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/outputs/cmaf/licenses/clearkey', $this->guest(), $this->request($kid));
        $this->assertSame(200, $licence['headers']['status-code'], \json_encode($licence['body']) ?: '');
        $this->assertCount(1, $licence['body']['keys']);

        // The same request from a site the project does not know is refused.
        $foreign = $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/outputs/cmaf/licenses/clearkey', \array_merge($this->guest(), [
            'origin' => 'https://unknown.example.com',
        ]), $this->request($kid));
        $this->assertSame(403, $foreign['headers']['status-code']);
        $this->assertSame('general_unknown_origin', $foreign['body']['type']);
    }

    /**
     * A reader follows the encode in realtime. Every event carries the stored
     * rendition, and none of them carries the key it was encrypted with.
     */
    public function testRealtimeNeverCarriesTheKey(): void
    {
        $user = $this->getUser();
        $websocket = $this->getWebsocket(['videos'], $this->getHeaders());
        $connected = \json_decode($websocket->receive(), true);
        $this->assertSame('connected', $connected['type'] ?? '');

        $videoId = $this->video(['read("user:' . $user['$id'] . '")']);
        $renditionId = $this->createRendition($videoId, 'cmaf');

        $frames = [];
        $ready = $this->receiveUntilEvent($websocket, function (array $message) use ($renditionId, &$frames): bool {
            $frames[] = $message;

            return ($message['type'] ?? '') === 'event'
                && ($message['data']['payload']['$id'] ?? '') === $renditionId
                && ($message['data']['payload']['status'] ?? '') === 'ready';
        }, 300000);
        $websocket->close();
        $this->assertSame('cbcs', $ready['data']['payload']['encryption'] ?? '');

        $licence = $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/outputs/cmaf/licenses/clearkey', $this->session(), $this->request($this->kid($videoId, $this->session())));
        $this->assertSame(200, $licence['headers']['status-code'], \json_encode($licence['body']) ?: '');
        $key = (string) \base64_decode(\strtr($licence['body']['keys'][0]['k'], '-_', '+/'), true);
        $this->assertSame(16, \strlen($key));

        $sent = (string) \json_encode($frames, JSON_UNESCAPED_SLASHES);
        foreach ([\bin2hex($key), \strtoupper(\bin2hex($key)), \base64_encode($key), \rtrim(\strtr(\base64_encode($key), '+/', '-_'), '=')] as $form) {
            $this->assertStringNotContainsString($form, $sent);
        }
    }

    public function testAViewerWhoCannotReadTheVideoLearnsNothing(): void
    {
        $videoId = $this->protectedVideo([]);

        $guest = $this->license($videoId, $this->guest());
        $this->assertSame(404, $guest['headers']['status-code']);
        $this->assertSame('video_not_found', $guest['body']['type']);

        $session = $this->license($videoId, $this->session());
        $this->assertSame(404, $session['headers']['status-code']);
    }

    public function testAReaderIsLicensedAndAnotherUserIsNot(): void
    {
        $videoId = $this->protectedVideo(['read("user:' . $this->getUser()['$id'] . '")']);

        // A request for another key still proves the gate was passed: it fails on the key, not the video.
        $reader = $this->license($videoId, $this->session());
        $this->assertSame(400, $reader['headers']['status-code']);
        $this->assertSame('video_license_not_valid', $reader['body']['type']);

        $guest = $this->license($videoId, $this->guest());
        $this->assertSame(404, $guest['headers']['status-code']);
    }

    public function testASessionCannotProtectAVideo(): void
    {
        $response = $this->client->call(Client::METHOD_POST, '/videos', $this->session(), [
            'videoId' => Id::unique(),
            'bucketId' => $this->getVideoBucket()['$id'],
            'fileId' => $this->getVideoFile()['$id'],
            'protection' => 'drm',
        ]);

        $this->assertSame(401, $response['headers']['status-code']);
    }

    public function testAnotherProjectsKeyIsRefused(): void
    {
        $project = $this->getProject();
        $videoId = $this->protectedVideo(['read("any")']);

        $other = $this->getProject(true);

        $response = $this->license($videoId, [
            'content-type' => 'application/json',
            'x-appwrite-project' => $project['$id'],
            'x-appwrite-key' => $other['apiKey'],
        ]);

        $this->assertSame(401, $response['headers']['status-code']);
    }
}
