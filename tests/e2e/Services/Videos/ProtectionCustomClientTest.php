<?php

declare(strict_types=1);

namespace Tests\E2E\Services\Videos;

use Tests\E2E\Client;
use Tests\E2E\Scopes\Scope;
use Tests\E2E\Scopes\SideClient;
use Tests\E2E\Scopes\VideoCustom;
use Utopia\Database\Id;

/**
 * Licences from the viewer's side: whoever may read a protected video gets a
 * licence for it, and nobody else learns that it exists.
 */
final class ProtectionCustomClientTest extends Scope
{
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
     * A protected video with a ready CMAF rendition, readable by $permissions.
     *
     * @param list<string> $permissions
     */
    private function protectedVideo(array $permissions): string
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
        $this->createReadyRendition($videoId, 'cmaf');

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

    public function testAGuestReadingAPublicVideoIsLicensed(): void
    {
        $videoId = $this->protectedVideo(['read("any")']);

        $mpd = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/outputs/cmaf/master.mpd', $this->guest(), decode: false);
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

        $licence = $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/outputs/cmaf/licenses/clearkey', $this->guest(), [
            'kids' => [\rtrim(\strtr(\base64_encode((string) \hex2bin($kid)), '+/', '-_'), '=')],
        ]);
        $this->assertSame(200, $licence['headers']['status-code'], \json_encode($licence['body']) ?: '');
        $this->assertCount(1, $licence['body']['keys']);
    }

    public function testAViewerWhoCannotReadTheVideoLearnsNothing(): void
    {
        $videoId = $this->protectedVideo([]);

        $guest = $this->license($videoId, $this->guest());
        $this->assertSame(404, $guest['headers']['status-code']);
        $this->assertSame('video_not_found', $guest['body']['type']);

        $session = $this->license($videoId, \array_merge(['content-type' => 'application/json', 'x-appwrite-project' => $this->getProject()['$id']], $this->getHeaders()));
        $this->assertSame(404, $session['headers']['status-code']);
    }

    public function testAReaderIsLicensedAndAnotherUserIsNot(): void
    {
        $videoId = $this->protectedVideo(['read("user:' . $this->getUser()['$id'] . '")']);
        $headers = \array_merge(['content-type' => 'application/json', 'x-appwrite-project' => $this->getProject()['$id']], $this->getHeaders());

        // A request for another key still proves the gate was passed: it fails on the key, not the video.
        $reader = $this->license($videoId, $headers);
        $this->assertSame(400, $reader['headers']['status-code']);
        $this->assertSame('video_license_not_valid', $reader['body']['type']);

        $guest = $this->license($videoId, $this->guest());
        $this->assertSame(404, $guest['headers']['status-code']);
    }

    public function testASessionCannotProtectAVideo(): void
    {
        $response = $this->client->call(Client::METHOD_POST, '/videos', \array_merge(['content-type' => 'application/json', 'x-appwrite-project' => $this->getProject()['$id']], $this->getHeaders()), [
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

        // A fresh project replaces the cached one; the video stays in the first.
        $other = $this->getProject(true);

        $response = $this->license($videoId, [
            'content-type' => 'application/json',
            'x-appwrite-project' => $project['$id'],
            'x-appwrite-key' => $other['apiKey'],
        ]);

        $this->assertSame(401, $response['headers']['status-code']);
    }
}
