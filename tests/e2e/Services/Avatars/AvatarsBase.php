<?php

namespace Tests\E2E\Services\Avatars;

use Appwrite\Extend\Exception;
use Tests\E2E\Client;
use Utopia\Database\Id;
use Utopia\Image\Blank;
use Utopia\Image\Canvas;
use Utopia\Image\Font;
use Utopia\Image\Format;
use Utopia\Image\Text;
use Utopia\Image\Transform;
use Utopia\System\System;

trait AvatarsBase
{
    /**
     * Corner colour of every avatar Appwrite draws itself (#4F4F4F). The
     * initials square and the static fallback share one neutral surface, so
     * the corner says an image was drawn — never which provider drew it.
     */
    private const PHOTO_SURFACE_COLOR = ['r' => 79, 'g' => 79, 'b' => 79];

    private const string SCREENSHOT_URL = 'http://screenshot.webapp.com';

    private function avatarReadHeaders(): array
    {
        $headers = ['x-appwrite-project' => $this->getProject()['$id']];
        $rust = System::getEnv('_APP_E2E_RUST_ENDPOINT', '');
        if ($rust !== '') {
            $this->client->setEndpoint($rust);
            $headers['host'] = (string) \parse_url($this->endpoint, PHP_URL_HOST);
            $headers['x-appwrite-fallback'] = '1';
        }

        return $headers;
    }

    public function testGetInitialsRendering(): void
    {
        $user = $this->getUser();
        $headers = $this->avatarReadHeaders();
        $path = '/avatars/initials';
        $session = $headers + [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_' . $headers['x-appwrite-project'] . '=' . $user['session'],
        ];
        $profile = $this->client->call(Client::METHOD_GET, $path, $session);
        $this->assertSame(200, $profile['headers']['status-code']);
        $expected = $this->drawInitials('UN', 500, 500);
        $this->assertTrue($expected === $profile['body'], 'Missing name should use the current profile');

        foreach ([
            ['AB', ['name' => '@alpha_beta']],
            ['AG', ['name' => 'alpha_beta gamma', 'width' => 130, 'height' => 72, 'background' => 'abc123']],
            ['ABGD', ['name' => 'alpha beta gamma delta epsilon', 'width' => 0, 'height' => 72]],
            ['SA', ['name' => 'ßeta alpha', 'height' => 0, 'width' => 80]],
            ['I3', ['name' => 'ignored !word 3']],
            ['', ['name' => '!!!']],
        ] as [$initials, $params]) {
            $response = $this->client->call(Client::METHOD_GET, $path, $headers, $params);
            $this->assertSame(200, $response['headers']['status-code']);
            $this->assertSame('image/png', $response['headers']['content-type']);
            $this->assertSame('private, max-age=3888000', $response['headers']['cache-control']);
            // A side of 0 is the default one.
            $expected = $this->drawInitials($initials, ($params['width'] ?? 0) ?: 500, ($params['height'] ?? 0) ?: 500, $params['background'] ?? '4F4F4F');
            $this->assertTrue($expected === $response['body'], "Expected '{$initials}' for '{$params['name']}'");
        }

        foreach ([['width' => 2001], ['height' => -1], ['background' => 'invalid'], ['name' => \str_repeat('a', 129)]] as $params) {
            $response = $this->client->call(Client::METHOD_GET, $path, $headers, $params);
            $this->assertSame(400, $response['headers']['status-code']);
            $this->assertSame('general_argument_invalid', $response['body']['type']);
        }
    }

    public function testGetInitialsTransliterated(): void
    {
        $headers = $this->avatarReadHeaders();
        $path = '/avatars/initials';
        // The bundled Latin font lacks this initial, so its Latin form is drawn.
        $params = ['name' => '東京', 'width' => 80, 'height' => 72];
        $response = $this->client->call(Client::METHOD_GET, $path, $headers, $params);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame('image/png', $response['headers']['content-type']);
        $this->assertTrue($this->drawInitials('D', 80, 72) === $response['body'], "Expected 'D' for '{$params['name']}'");
    }

    /**
     * The avatar of `$initials`: white on a flat square, smaller the more letters there are.
     */
    private function drawInitials(string $initials, int $width, int $height, string $background = '4F4F4F'): string
    {
        $font = new Font(\dirname(__DIR__, 4) . '/app/assets/fonts/inter-v8-latin-regular.ttf');
        $size = \min($width, $height) * 1.6 / (2 + \strlen($initials));

        return (new Canvas(new Blank($width, $height, '#' . $background)))
            ->draw(new Text($initials, $font, $size, '#FFFFFF', $width / 1.97, $height / 2 + $size / 3))
            ->encode(Format::Png);
    }

    public function testGetStaticAvatar(): void
    {
        $headers = $this->avatarReadHeaders();
        $root = \dirname(__DIR__, 4) . '/app/config/';
        foreach (['flags' => 'us', 'browsers' => 'ch', 'credit-cards' => 'visa'] as $set => $code) {
            $catalog = \json_decode((string) \file_get_contents($root . "avatars/$set.json"), true, flags: JSON_THROW_ON_ERROR);
            $source = (string) \file_get_contents($root . $catalog[$code]['path']);
            $path = "/avatars/$set/" . \strtoupper($code);
            foreach ([[], ['width' => 113, 'height' => 0, 'quality' => 70], ['width' => 64, 'height' => 42, 'quality' => 0]] as $params) {
                $response = $this->client->call(Client::METHOD_GET, $path, $headers, $params);
                $this->assertSame(200, $response['headers']['status-code']);
                $this->assertSame('image/png', $response['headers']['content-type']);
                $hit = ($response['headers']['x-appwrite-cache'] ?? '') === 'hit';
                $this->assertSame($hit ? 'private, max-age=15552000' : 'private, max-age=2592000', $response['headers']['cache-control']);
                $expected = (new Canvas($source))
                    ->apply(new Transform(width: $params['width'] ?? 100, height: $params['height'] ?? 100))
                    ->encode(Format::Png, $params['quality'] ?? null);
                $this->assertTrue($expected === $response['body'], "Unexpected $set PNG");
            }

            foreach ([['width' => 2001], ['height' => -1], ['quality' => 101]] as $params) {
                $response = $this->client->call(Client::METHOD_GET, $path, $headers, $params);
                $this->assertSame(400, $response['headers']['status-code']);
                $this->assertSame('general_argument_invalid', $response['body']['type']);
            }
            $unknown = $this->client->call(Client::METHOD_GET, "/avatars/$set/unknown", $headers);
            $this->assertSame(400, $unknown['headers']['status-code']);
            $this->assertSame('general_argument_invalid', $unknown['body']['type']);
        }
    }

    public function testGetCreditCard(): array
    {
        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_GET, '/avatars/credit-cards/visa', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('image/png', $response['headers']['content-type']);
        $this->assertNotEmpty($response['body']);

        $response = $this->client->call(Client::METHOD_GET, '/avatars/credit-cards/visa', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'width' => 200,
            'height' => 200,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('image/png', $response['headers']['content-type']);
        $this->assertNotEmpty($response['body']);

        $response = $this->client->call(Client::METHOD_GET, '/avatars/credit-cards/visa', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'width' => 300,
            'height' => 300,
            'quality' => 30,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('image/png', $response['headers']['content-type']);
        $this->assertNotEmpty($response['body']);

        /**
         * Test for FAILURE
         */

        $response = $this->client->call(Client::METHOD_GET, '/avatars/credit-cards/unknown', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'width' => 300,
            'height' => 300,
            'quality' => 30,
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_GET, '/avatars/credit-cards/visa', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'width' => 2001,
            'height' => 300,
            'quality' => 30,
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);

        return [];
    }

    public function testGetBrowser(): array
    {
        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_GET, '/avatars/browsers/ch', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('image/png', $response['headers']['content-type']);
        $this->assertNotEmpty($response['body']);

        $response = $this->client->call(Client::METHOD_GET, '/avatars/browsers/ch', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'width' => 200,
            'height' => 200,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('image/png', $response['headers']['content-type']);
        $this->assertNotEmpty($response['body']);

        $response = $this->client->call(Client::METHOD_GET, '/avatars/browsers/ch', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'width' => 300,
            'height' => 300,
            'quality' => 30,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('image/png', $response['headers']['content-type']);
        $this->assertNotEmpty($response['body']);

        /**
         * Test for FAILURE
         */

        $response = $this->client->call(Client::METHOD_GET, '/avatars/browsers/unknown', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'width' => 300,
            'height' => 300,
            'quality' => 30,
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_GET, '/avatars/browsers/ch', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'width' => 2001,
            'height' => 300,
            'quality' => 30,
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);

        return [];
    }

    public function testGetFlag(): array
    {
        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_GET, '/avatars/flags/us', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('image/png', $response['headers']['content-type']);
        $this->assertNotEmpty($response['body']);

        $response = $this->client->call(Client::METHOD_GET, '/avatars/flags/us', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'width' => 200,
            'height' => 200,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('image/png', $response['headers']['content-type']);
        $this->assertNotEmpty($response['body']);

        $response = $this->client->call(Client::METHOD_GET, '/avatars/flags/us', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'width' => 300,
            'height' => 300,
            'quality' => 30,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('image/png', $response['headers']['content-type']);
        $this->assertNotEmpty($response['body']);

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_GET, '/avatars/flags/unknown', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'width' => 300,
            'height' => 300,
            'quality' => 30,
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_GET, '/avatars/flags/us', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'width' => 2001,
            'height' => 300,
            'quality' => 30,
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);

        return [];
    }

    public function testGetImage(): array
    {
        /**
         * Test for SUCCESS
         * Wrapped in assertEventually to handle transient external URL failures
         */
        $this->assertEventually(function () {
            $response = $this->client->call(Client::METHOD_GET, '/avatars/image', [
                'x-appwrite-project' => $this->getProject()['$id'],
            ], [
                'url' => 'https://cloud.appwrite.io/images/github.png',
            ]);

            $this->assertEquals(200, $response['headers']['status-code']);
            $this->assertEquals('image/png', $response['headers']['content-type']);
            $this->assertNotEmpty($response['body']);
        }, 30_000, 2_000);

        $this->assertEventually(function () {
            $response = $this->client->call(Client::METHOD_GET, '/avatars/image', [
                'x-appwrite-project' => $this->getProject()['$id'],
            ], [
                'url' => 'https://cloud.appwrite.io/images/github.png',
                'width' => 200,
                'height' => 200,
            ]);

            $this->assertEquals(200, $response['headers']['status-code']);
            $this->assertEquals('image/png', $response['headers']['content-type']);
            $this->assertNotEmpty($response['body']);
        }, 30_000, 2_000);

        $this->assertEventually(function () {
            $response = $this->client->call(Client::METHOD_GET, '/avatars/image', [
                'x-appwrite-project' => $this->getProject()['$id'],
            ], [
                'url' => 'https://cloud.appwrite.io/images/github.png',
                'width' => 300,
                'height' => 300,
                'quality' => 30,
            ]);

            $this->assertEquals(200, $response['headers']['status-code']);
            $this->assertEquals('image/png', $response['headers']['content-type']);
            $this->assertNotEmpty($response['body']);
        }, 30_000, 2_000);

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_GET, '/avatars/image', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'url' => 'https://cloud.appwrite.io/images/unknown.png',
            'width' => 300,
            'height' => 300,
            'quality' => 30,
        ]);

        $this->assertEquals(404, $response['headers']['status-code']);

        $this->assertEventually(function () {
            $response = $this->client->call(Client::METHOD_GET, '/avatars/image', [
                'x-appwrite-project' => $this->getProject()['$id'],
            ], [
                'url' => 'https://appwrite.io/robots.txt',
            ], timeout: 5);

            $this->assertEquals(404, $response['headers']['status-code']);
            $this->assertEquals(Exception::AVATAR_IMAGE_NOT_FOUND, $response['body']['type']);
        }, 30_000, 2_000);

        $response = $this->client->call(Client::METHOD_GET, '/avatars/image', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'url' => 'https://cloud.appwrite.io/images/github.png',
            'width' => 2001,
            'height' => 300,
            'quality' => 30,
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_GET, '/avatars/image', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'url' => 'invalid://appwrite.io/images/apple.png'
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);

        // TODO Add test for non-image file (PDF, WORD)

        return [];
    }

    public function testGetFavicon(): array
    {
        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_GET, '/avatars/favicon', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'url' => self::SCREENSHOT_URL,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('image/svg+xml', $response['headers']['content-type']);
        $this->assertNotEmpty($response['body']);

        $response = $this->client->call(Client::METHOD_GET, '/avatars/favicon', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'url' => self::SCREENSHOT_URL . '/index.html',
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('image/svg+xml', $response['headers']['content-type']);
        $this->assertNotEmpty($response['body']);

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_GET, '/avatars/favicon', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'url' => 'unknown-address',
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_GET, '/avatars/favicon', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'url' => 'http://unknown-address.test',
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_GET, '/avatars/favicon', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'url' => 'http://localhost',
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);

        return [];
    }

    /**
     * Every avatar that fetches a caller-supplied URL refuses targets that are
     * not on the public internet, before any request leaves the server.
     */
    public function testGetRemoteURLNotPublic(): void
    {
        $paths = ['/avatars/image', '/avatars/favicon', '/avatars/screenshots'];
        $urls = [
            'http://localhost/',
            'http://appwrite/v1/health/version',
            'http://metadata.google.internal/computeMetadata/v1/',
            'http://2130706433/',
            'http://169.254.169.254/latest/meta-data/',
            'http://10.0.0.5:8080/',
            'http://192.168.1.1/',
            'http://[::ffff:127.0.0.1]/',
            'http://user:password@10.0.0.5/',
            'file:///etc/passwd',
            'gopher://10.0.0.5:6379/_INFO',
        ];

        /**
         * Test for FAILURE
         */
        foreach ($paths as $path) {
            foreach ($urls as $url) {
                $response = $this->client->call(Client::METHOD_GET, $path, [
                    'x-appwrite-project' => $this->getProject()['$id'],
                ], [
                    'url' => $url,
                ]);

                $this->assertEquals(400, $response['headers']['status-code'], "{$path} should reject {$url}");
                $this->assertEquals(Exception::GENERAL_ARGUMENT_INVALID, $response['body']['type'], "{$path} should reject {$url}");
            }
        }
    }

    public function testGetQRMatrices(): void
    {
        $headers = $this->avatarReadHeaders();
        // Modules a side, quiet zone included, and the SHA-256 of the rows of modules, `1` for a dark one,
        // as chillerlan/php-qrcode 4.3.4 encodes each text.
        $cases = [
            ['0', 0, 21, '0a1eb8a43163010b8f09042ef00dce15a43b38c582060f337d1db4540b1e8d34'],
            ['0', 4, 29, '5bffb0e57fb0a3d4cf352f5af346d61d1b91972d7a5d5cce63cbd6c42de04f94'],
            ['123456789', 0, 21, 'ff86fae470d811034164fdcb93ed53a55a06892703d6ad8fc6409ebdbd03b764'],
            ['HELLO WORLD', 0, 21, '63ea35098de78403a1c0376a58e215ea2d019542261450ff315bf8860f1c5542'],
            ['München', 0, 21, 'd1c16c77150f5babdb067a973abf3fbd1dc8a153dbcfde28ea88e3f93193dbe8'],
            [\str_repeat('a', 512), 0, 77, '541ee327a2f8f63ca679fda3d6ae2c5f393f8b18cb297a52a807d2228471363c'],
        ];
        foreach ($cases as [$text, $margin, $modules, $expected]) {
            // Five pixels per module lets us sample the centre after resizing.
            $side = $modules * 5;
            $response = $this->client->call(Client::METHOD_GET, '/avatars/qr', $headers, [
                'text' => $text,
                'size' => $side,
                'margin' => $margin,
            ]);
            $this->assertSame(200, $response['headers']['status-code']);
            $image = \imagecreatefromstring($response['body']);
            $this->assertNotFalse($image);
            $this->assertSame($side, \imagesx($image));
            $this->assertSame($side, \imagesy($image));
            \imagepalettetotruecolor($image);

            $rows = [];
            for ($y = 0; $y < $modules; $y++) {
                $row = '';
                for ($x = 0; $x < $modules; $x++) {
                    $row .= (\imagecolorat($image, 5 * $x + 2, 5 * $y + 2) & 0xff) < 128 ? '1' : '0';
                }
                $rows[] = $row;
            }
            $this->assertSame($expected, \hash('sha256', \implode("\n", $rows)), "Unexpected QR modules for '$text'");
        }
    }

    public function testGetQR(): array
    {
        $headers = $this->avatarReadHeaders();
        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_GET, '/avatars/qr', $headers, [
            'text' => 'url:https://appwrite.io/',
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('image/png', $response['headers']['content-type']);
        $this->assertNotEmpty($response['body']);
        $this->assertSame('private, max-age=3888000', $response['headers']['cache-control']);
        $this->assertArrayNotHasKey('content-disposition', $response['headers']);

        $image = \getimagesizefromstring($response['body']);
        $this->assertSame(400, $image[0]);
        $this->assertSame(400, $image[1]);
        $this->assertSame('image/png', $image['mime']);
        $this->assertSamePixels(__DIR__ . '/../../../resources/qr/qr-default.png', $response['body']);

        $response = $this->client->call(Client::METHOD_GET, '/avatars/qr', $headers, [
            'text' => 'url:https://appwrite.io/',
            'size' => 200,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('image/png', $response['headers']['content-type']);
        $this->assertNotEmpty($response['body']);

        $image = \getimagesizefromstring($response['body']);
        $this->assertSame(200, $image[0]);
        $this->assertSame(200, $image[1]);
        $this->assertSame('image/png', $image['mime']);
        $this->assertSamePixels(__DIR__ . '/../../../resources/qr/qr-size-200.png', $response['body']);

        $response = $this->client->call(Client::METHOD_GET, '/avatars/qr', $headers, [
            'text' => 'url:https://appwrite.io/',
            'size' => 200,
            'margin' => 10,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('image/png', $response['headers']['content-type']);
        $this->assertNotEmpty($response['body']);

        $image = \getimagesizefromstring($response['body']);
        $this->assertSame(200, $image[0]);
        $this->assertSame(200, $image[1]);
        $this->assertSame('image/png', $image['mime']);
        $this->assertSamePixels(__DIR__ . '/../../../resources/qr/qr-size-200-margin-10.png', $response['body']);

        $response = $this->client->call(Client::METHOD_GET, '/avatars/qr', $headers, [
            'text' => 'url:https://appwrite.io/',
            'size' => 200,
            'margin' => 10,
            'download' => 1,
        ]);

        $image = \getimagesizefromstring($response['body']);
        $this->assertSame(200, $image[0]);
        $this->assertSame(200, $image[1]);
        $this->assertSame('image/png', $image['mime']);
        $this->assertSamePixels(__DIR__ . '/../../../resources/qr/qr-size-200-margin-10.png', $response['body']);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('attachment; filename="qr.png"', $response['headers']['content-disposition']);
        $this->assertEquals('image/png', $response['headers']['content-type']);
        $this->assertNotEmpty($response['body']);

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_GET, '/avatars/qr', $headers, [
            'text' => 'url:https://appwrite.io/',
            'size' => 1001,
            'margin' => 10,
            'download' => 1,
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_GET, '/avatars/qr', $headers, [
            'text' => 'url:https://appwrite.io/',
            'size' => 400,
            'margin' => 11,
            'download' => 1,
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_GET, '/avatars/qr', $headers, [
            'text' => 'url:https://appwrite.io/',
            'size' => 400,
            'margin' => 10,
            'download' => 2,
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);

        return [];
    }


    public function testGetInitials()
    {
        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_GET, '/avatars/initials', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('image/png', $response['headers']['content-type']);
        $this->assertNotEmpty($response['body']);

        $response = $this->client->call(Client::METHOD_GET, '/avatars/initials', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'width' => 200,
            'height' => 200,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('image/png', $response['headers']['content-type']);
        $this->assertNotEmpty($response['body']);

        $response = $this->client->call(Client::METHOD_GET, '/avatars/initials', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'name' => 'W W',
            'width' => 200,
            'height' => 200,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('image/png', $response['headers']['content-type']);
        $this->assertNotEmpty($response['body']);

        $response = $this->client->call(Client::METHOD_GET, '/avatars/initials', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'name' => 'W W',
            'width' => 200,
            'height' => 200,
            'background' => '000000',
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('image/png', $response['headers']['content-type']);
        $this->assertNotEmpty($response['body']);

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_GET, '/avatars/initials', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'name' => 'W W',
            'width' => 200000,
            'height' => 200,
            'background' => '000000',
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);
    }

    public function testGetInitialsHandle(): void
    {
        $signatures = [];

        foreach (['@ItzNotABug', 'ItzNotABug'] as $name) {
            $response = $this->client->call(Client::METHOD_GET, '/avatars/initials', [
                'x-appwrite-project' => $this->getProject()['$id'],
            ], [
                'name' => $name,
                'width' => 100,
                'height' => 100,
            ]);

            $signatures[] = $this->getImagePixels($response['body']);
        }

        $this->assertTrue($signatures[1] === $signatures[0], 'A handle rendered differently from its name.');
    }

    public function testInitialImage()
    {
        $response = $this->client->call(Client::METHOD_GET, '/avatars/initials', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'name' => 'W W',
            'width' => 200,
            'height' => 200,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('image/png', $response['headers']['content-type']);
        $this->assertNotEmpty($response['body']);

        $image = \getimagesizefromstring($response['body']);
        $original = \getimagesize(__DIR__ . '/../../../resources/initials.png');

        $this->assertSame($image[0], $original[0]);
        $this->assertSame($image[1], $original[1]);
        $this->assertSame('image/png', $image['mime']);
    }

    public function testSpecialCharsInitalImage()
    {
        $response = $this->client->call(Client::METHOD_GET, '/avatars/initials', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'name' => 'W (Hello) W',
            'width' => 200,
            'height' => 200,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('image/png', $response['headers']['content-type']);
        $this->assertNotEmpty($response['body']);

        $image = \getimagesizefromstring($response['body']);
        $original = \getimagesize(__DIR__ . '/../../../resources/initials.png');

        $this->assertSame($image[0], $original[0]);
        $this->assertSame($image[1], $original[1]);
        $this->assertSame('image/png', $image['mime']);
    }

    public function testGetScreenshot(): array
    {
        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_GET, '/avatars/screenshots', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'url' => self::SCREENSHOT_URL . '?x=' . time() . rand(1000, 9999),
            'width' => 800,
            'height' => 600,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('image/png', $response['headers']['content-type']);
        $this->assertNotEmpty($response['body']);

        $image = \getimagesizefromstring($response['body']);
        $this->assertSame(800, $image[0]);
        $this->assertSame(600, $image[1]);
        $this->assertSame('image/png', $image['mime']);

        $response = $this->client->call(Client::METHOD_GET, '/avatars/screenshots', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'url' => self::SCREENSHOT_URL . '?x=' . time() . rand(1000, 9999),
            'width' => 800,
            'height' => 600,
            'userAgent' => str_repeat('a', 512),
            'headers' => [
                'Accept' => 'text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8',
                'Accept-Language' => 'en-US,en;q=0.9',
            ],
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('image/png', $response['headers']['content-type']);
        $this->assertNotEmpty($response['body']);

        /**
         * Test for FAILURE - Invalid headers parameter types
         */

        // Test with string headers (should fail)
        $response = $this->client->call(Client::METHOD_GET, '/avatars/screenshots', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'url' => self::SCREENSHOT_URL . '?x=' . time() . rand(1000, 9999),
            'width' => 800,
            'height' => 600,
            'headers' => 'invalid-headers-string',
        ]);
        $this->assertEquals(400, $response['headers']['status-code']);

        // Test with numeric headers (should fail)
        $response = $this->client->call(Client::METHOD_GET, '/avatars/screenshots', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'url' => self::SCREENSHOT_URL . '?x=' . time() . rand(1000, 9999),
            'width' => 800,
            'height' => 600,
            'headers' => 123,
        ]);
        $this->assertEquals(400, $response['headers']['status-code']);

        // Test with boolean headers (should fail)
        $response = $this->client->call(Client::METHOD_GET, '/avatars/screenshots', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'url' => self::SCREENSHOT_URL . '?x=' . time() . rand(1000, 9999),
            'width' => 800,
            'height' => 600,
            'headers' => true,
        ]);
        $this->assertEquals(400, $response['headers']['status-code']);

        // Test with null headers - framework converts null to empty array, so this passes
        // Skipping this test as null is converted to [] by the framework before validation

        // Test with regular array (indexed array) - should fail
        $response = $this->client->call(Client::METHOD_GET, '/avatars/screenshots', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'url' => self::SCREENSHOT_URL . '?x=' . time() . rand(1000, 9999),
            'width' => 800,
            'height' => 600,
            'headers' => ['value1', 'value2', 'value3'], // Indexed array
        ]);
        $this->assertEquals(400, $response['headers']['status-code']);

        // Mixed arrays pass the Assoc validator, but a numeric key is not an allowed header name
        $response = $this->client->call(Client::METHOD_GET, '/avatars/screenshots', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'url' => self::SCREENSHOT_URL . '?x=' . time() . rand(1000, 9999),
            'width' => 800,
            'height' => 600,
            'headers' => ['Accept-Language' => 'en-US', 'value2', 'Accept' => 'text/html'], // Mixed array
        ]);
        $this->assertEquals(400, $response['headers']['status-code']);
        $this->assertEquals(Exception::GENERAL_ARGUMENT_INVALID, $response['body']['type']);

        // Test with empty array (should pass - empty associative array)
        $response = $this->client->call(Client::METHOD_GET, '/avatars/screenshots', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'url' => self::SCREENSHOT_URL . '?x=' . time() . rand(1000, 9999),
            'width' => 800,
            'height' => 600,
            'headers' => [], // Empty associative array should pass
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);

        // Allowed header names are matched case-insensitively
        $response = $this->client->call(Client::METHOD_GET, '/avatars/screenshots', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'url' => self::SCREENSHOT_URL . '?x=' . time() . rand(1000, 9999),
            'width' => 800,
            'height' => 600,
            'headers' => [
                'accept' => 'text/html,application/xhtml+xml',
                'ACCEPT-LANGUAGE' => 'fr-FR,fr;q=0.9',
            ],
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('image/png', $response['headers']['content-type']);

        // Test with custom viewport width and height
        $response = $this->client->call(Client::METHOD_GET, '/avatars/screenshots', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'url' => self::SCREENSHOT_URL . '?x=' . time() . rand(1000, 9999),
            'viewportWidth' => 1920,
            'viewportHeight' => 1080,
            'width' => 800,
            'height' => 600,
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('image/png', $response['headers']['content-type']);
        $this->assertNotEmpty($response['body']);

        // Test with minimum valid viewport dimensions
        $response = $this->client->call(Client::METHOD_GET, '/avatars/screenshots', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'url' => self::SCREENSHOT_URL . '?x=' . time() . rand(1000, 9999),
            'viewportWidth' => 1,
            'viewportHeight' => 1,
            'width' => 800,
            'height' => 600,
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('image/png', $response['headers']['content-type']);
        $this->assertNotEmpty($response['body']);

        // Test with maximum valid viewport dimensions
        $response = $this->client->call(Client::METHOD_GET, '/avatars/screenshots', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'url' => self::SCREENSHOT_URL . '?x=' . time() . rand(1000, 9999),
            'viewportWidth' => 1920,
            'viewportHeight' => 1080,
            'width' => 800,
            'height' => 600,
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('image/png', $response['headers']['content-type']);
        $this->assertNotEmpty($response['body']);

        /**
         * Test for FAILURE - Invalid URL parameter
         */
        $response = $this->client->call(Client::METHOD_GET, '/avatars/screenshots', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'url' => 'invalid-url',
            'width' => 800,
            'height' => 600,
        ]);
        $this->assertEquals(400, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_GET, '/avatars/screenshots', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'url' => 'ftp://example.com', // Non-HTTP/HTTPS URL
            'width' => 800,
            'height' => 600,
        ]);
        $this->assertEquals(400, $response['headers']['status-code']);

        /**
         * Test for FAILURE - Headers outside the allowlist, including those that unlock cloud metadata services
         */
        $disallowed = [
            'Metadata-Flavor' => 'Google',
            'Metadata' => 'true',
            'host' => 'metadata.google.internal',
            'X-aws-ec2-metadata-token' => 'token',
            'Authorization' => 'Bearer Oracle',
            'Cookie' => 'session=abc',
            'User-Agent' => 'MyApp/1.0',
            'X-Forwarded-For' => '127.0.0.1',
            'X-Custom-Header' => 'custom-value',
            'Content-Type' => 'application/json',
        ];
        foreach ($disallowed as $name => $value) {
            $response = $this->client->call(Client::METHOD_GET, '/avatars/screenshots', [
                'x-appwrite-project' => $this->getProject()['$id'],
            ], [
                'url' => 'https://example.com?x=' . time() . rand(1000, 9999),
                'headers' => [$name => $value],
            ]);
            $this->assertEquals(400, $response['headers']['status-code'], "Header '{$name}' should be rejected");
            $this->assertEquals(Exception::GENERAL_ARGUMENT_INVALID, $response['body']['type']);
        }

        /**
         * Test for FAILURE - Allowed header names with unsafe values
         */
        $invalidValues = [
            'crlf' => ['Accept-Language' => "en-US\r\nMetadata-Flavor: Google"],
            'newline' => ['Accept' => "text/html\nHost: metadata.google.internal"],
            'empty' => ['Accept' => ''],
            'too long' => ['Accept-Language' => \str_repeat('a', 513)],
            'array' => ['Accept' => ['text/html', 'application/json']],
        ];
        foreach ($invalidValues as $case => $headers) {
            $response = $this->client->call(Client::METHOD_GET, '/avatars/screenshots', [
                'x-appwrite-project' => $this->getProject()['$id'],
            ], [
                'url' => 'https://example.com?x=' . time() . rand(1000, 9999),
                'headers' => $headers,
            ]);
            $this->assertEquals(400, $response['headers']['status-code'], "Header value case '{$case}' should be rejected");
            $this->assertEquals(Exception::GENERAL_ARGUMENT_INVALID, $response['body']['type']);
        }

        /**
         * Test for FAILURE - Invalid viewport parameters
         */
        $response = $this->client->call(Client::METHOD_GET, '/avatars/screenshots', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'url' => self::SCREENSHOT_URL . '?x=' . time() . rand(1000, 9999),
            'viewportWidth' => 0, // Too small
            'viewportHeight' => 720,
            'width' => 800,
            'height' => 600,
        ]);
        $this->assertEquals(400, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_GET, '/avatars/screenshots', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'url' => self::SCREENSHOT_URL . '?x=' . time() . rand(1000, 9999),
            'viewportWidth' => 2000, // Too large
            'viewportHeight' => 720,
            'width' => 800,
            'height' => 600,
        ]);
        $this->assertEquals(400, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_GET, '/avatars/screenshots', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'url' => self::SCREENSHOT_URL . '?x=' . time() . rand(1000, 9999),
            'viewportWidth' => 1280,
            'viewportHeight' => 0, // Too small
            'width' => 800,
            'height' => 600,
        ]);
        $this->assertEquals(400, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_GET, '/avatars/screenshots', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'url' => self::SCREENSHOT_URL . '?x=' . time() . rand(1000, 9999),
            'viewportWidth' => 1280,
            'viewportHeight' => 2000, // Too large
            'width' => 800,
            'height' => 600,
        ]);
        $this->assertEquals(400, $response['headers']['status-code']);

        /**
         * Test for FAILURE - Invalid width/height parameters
         */
        $response = $this->client->call(Client::METHOD_GET, '/avatars/screenshots', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'url' => self::SCREENSHOT_URL . '?x=' . time() . rand(1000, 9999),
            'width' => -1, // Invalid width (negative)
            'height' => 600,
        ]);
        $this->assertEquals(400, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_GET, '/avatars/screenshots', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'url' => self::SCREENSHOT_URL . '?x=' . time() . rand(1000, 9999),
            'width' => 800,
            'height' => 3000, // Invalid height
        ]);
        $this->assertEquals(400, $response['headers']['status-code']);

        /**
         * Test for FAILURE - Invalid sleep parameter
         */
        $response = $this->client->call(Client::METHOD_GET, '/avatars/screenshots', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'url' => self::SCREENSHOT_URL . '?x=' . time() . rand(1000, 9999),
            'width' => 800,
            'height' => 600,
            'sleep' => -1, // Negative sleep
        ]);
        $this->assertEquals(400, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_GET, '/avatars/screenshots', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'url' => self::SCREENSHOT_URL . '?x=' . time() . rand(1000, 9999),
            'width' => 800,
            'height' => 600,
            'sleep' => 15, // Too large
        ]);
        $this->assertEquals(400, $response['headers']['status-code']);

        /**
         * Test for FAILURE - Invalid quality parameter
         */
        $response = $this->client->call(Client::METHOD_GET, '/avatars/screenshots', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'url' => self::SCREENSHOT_URL . '?x=' . time() . rand(1000, 9999),
            'width' => 800,
            'height' => 600,
            'quality' => -2, // Too small
        ]);
        $this->assertEquals(400, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_GET, '/avatars/screenshots', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'url' => self::SCREENSHOT_URL . '?x=' . time() . rand(1000, 9999),
            'width' => 800,
            'height' => 600,
            'quality' => 150, // Too large
        ]);
        $this->assertEquals(400, $response['headers']['status-code']);

        /**
         * Test for FAILURE - Invalid output parameter
         */
        $response = $this->client->call(Client::METHOD_GET, '/avatars/screenshots', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'url' => self::SCREENSHOT_URL . '?x=' . time() . rand(1000, 9999),
            'width' => 800,
            'height' => 600,
            'output' => 'invalid-format',
        ]);
        $this->assertEquals(400, $response['headers']['status-code']);

        /**
         * Test for SUCCESS - New screenshot parameters
         */
        // Test with theme parameter
        $response = $this->client->call(Client::METHOD_GET, '/avatars/screenshots', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'url' => self::SCREENSHOT_URL . '?x=' . time() . rand(1000, 9999),
            'width' => 800,
            'height' => 600,
            'theme' => 'dark',
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('image/png', $response['headers']['content-type']);
        $this->assertNotEmpty($response['body']);

        // Test with scale parameter
        $response = $this->client->call(Client::METHOD_GET, '/avatars/screenshots', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'url' => self::SCREENSHOT_URL . '?x=' . time() . rand(1000, 9999),
            'width' => 800,
            'height' => 600,
            'scale' => 2.0,
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('image/png', $response['headers']['content-type']);
        $this->assertNotEmpty($response['body']);

        // Test with userAgent parameter
        $response = $this->client->call(Client::METHOD_GET, '/avatars/screenshots', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'url' => self::SCREENSHOT_URL . '?x=' . time() . rand(1000, 9999),
            'width' => 800,
            'height' => 600,
            'userAgent' => 'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36',
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('image/png', $response['headers']['content-type']);
        $this->assertNotEmpty($response['body']);

        // Test with fullpage parameter
        $response = $this->client->call(Client::METHOD_GET, '/avatars/screenshots', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'url' => self::SCREENSHOT_URL . '?x=' . time() . rand(1000, 9999),
            'width' => 800,
            'height' => 600,
            'fullpage' => true,
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('image/png', $response['headers']['content-type']);
        $this->assertNotEmpty($response['body']);

        // Test with locale parameter
        $response = $this->client->call(Client::METHOD_GET, '/avatars/screenshots', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'url' => self::SCREENSHOT_URL . '?x=' . time() . rand(1000, 9999),
            'width' => 800,
            'height' => 600,
            'locale' => 'en-US',
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('image/png', $response['headers']['content-type']);
        $this->assertNotEmpty($response['body']);

        // Test with timezone parameter
        $response = $this->client->call(Client::METHOD_GET, '/avatars/screenshots', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'url' => self::SCREENSHOT_URL . '?x=' . time() . rand(1000, 9999),
            'width' => 800,
            'height' => 600,
            'timezone' => 'America/New_York',
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('image/png', $response['headers']['content-type']);
        $this->assertNotEmpty($response['body']);

        // Test with geolocation parameters
        $response = $this->client->call(Client::METHOD_GET, '/avatars/screenshots', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'url' => self::SCREENSHOT_URL . '?x=' . time() . rand(1000, 9999),
            'width' => 800,
            'height' => 600,
            'latitude' => 40.7128,
            'longitude' => -74.0060,
            'accuracy' => 100,
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('image/png', $response['headers']['content-type']);
        $this->assertNotEmpty($response['body']);

        // Test with touch parameter
        $response = $this->client->call(Client::METHOD_GET, '/avatars/screenshots', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'url' => self::SCREENSHOT_URL . '?x=' . time() . rand(1000, 9999),
            'width' => 800,
            'height' => 600,
            'touch' => true,
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('image/png', $response['headers']['content-type']);
        $this->assertNotEmpty($response['body']);

        // Test with permissions parameter
        $response = $this->client->call(Client::METHOD_GET, '/avatars/screenshots', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'url' => self::SCREENSHOT_URL . '?x=' . time() . rand(1000, 9999),
            'width' => 800,
            'height' => 600,
            'permissions' => [
                'geolocation',
                'camera',
                'microphone',
                'notifications'
            ],
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('image/png', $response['headers']['content-type']);
        $this->assertNotEmpty($response['body']);

        // Test with original dimensions (width=0, height=0)
        $response = $this->client->call(Client::METHOD_GET, '/avatars/screenshots', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'url' => self::SCREENSHOT_URL . '?x=' . time() . rand(1000, 9999),
            'width' => 0,
            'height' => 0,
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('image/png', $response['headers']['content-type']);
        $this->assertNotEmpty($response['body']);

        // Test with all new parameters combined
        $response = $this->client->call(Client::METHOD_GET, '/avatars/screenshots', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'url' => self::SCREENSHOT_URL . '?x=' . time() . rand(1000, 9999),
            'width' => 800,
            'height' => 600,
            'scale' => 1.5,
            'theme' => 'dark',
            'userAgent' => 'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36',
            'fullpage' => true,
            'locale' => 'en-GB',
            'timezone' => 'Europe/London',
            'latitude' => 51.5074,
            'longitude' => -0.1278,
            'accuracy' => 50,
            'touch' => true,
            'permissions' => [
                'geolocation',
                'camera',
                'microphone',
                'notifications',
                'clipboard-read',
                'clipboard-write'
            ],
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('image/png', $response['headers']['content-type']);
        $this->assertNotEmpty($response['body']);

        /**
         * Test for FAILURE - Invalid new parameters
         */

        // Test invalid theme parameter
        $response = $this->client->call(Client::METHOD_GET, '/avatars/screenshots', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'url' => 'https://test' . time() . '.com',
            'width' => 800,
            'height' => 600,
            'theme' => 'invalid-theme',
        ]);
        $this->assertEquals(400, $response['headers']['status-code']);

        // Test invalid scale parameter (too small)
        $response = $this->client->call(Client::METHOD_GET, '/avatars/screenshots', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'url' => 'https://test' . time() . '.com',
            'width' => 800,
            'height' => 600,
            'scale' => 0.05, // Too small (min 0.1)
        ]);
        $this->assertEquals(400, $response['headers']['status-code']);

        // Test invalid scale parameter (too large)
        $response = $this->client->call(Client::METHOD_GET, '/avatars/screenshots', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'url' => 'https://test' . time() . '.com',
            'width' => 800,
            'height' => 600,
            'scale' => 5.0, // Too large (max 3.0)
        ]);
        $this->assertEquals(400, $response['headers']['status-code']);

        // Test invalid userAgent parameter (too long)
        $response = $this->client->call(Client::METHOD_GET, '/avatars/screenshots', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'url' => self::SCREENSHOT_URL . '?x=' . time() . rand(1000, 9999),
            'width' => 800,
            'height' => 600,
            'userAgent' => str_repeat('A', 513), // Too long (max 512)
        ]);
        $this->assertEquals(400, $response['headers']['status-code']);

        // Test invalid fullpage parameter (non-boolean)
        $response = $this->client->call(Client::METHOD_GET, '/avatars/screenshots', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'url' => self::SCREENSHOT_URL . '?x=' . time() . rand(1000, 9999),
            'width' => 800,
            'height' => 600,
            'fullpage' => 'invalid-boolean',
        ]);
        $this->assertEquals(400, $response['headers']['status-code']);

        // Test invalid locale parameter (too long)
        $response = $this->client->call(Client::METHOD_GET, '/avatars/screenshots', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'url' => self::SCREENSHOT_URL . '?x=' . time() . rand(1000, 9999),
            'width' => 800,
            'height' => 600,
            'locale' => 'en-US-very-long-locale-string',
        ]);
        $this->assertEquals(400, $response['headers']['status-code']);

        // Test invalid timezone parameter
        $response = $this->client->call(Client::METHOD_GET, '/avatars/screenshots', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'url' => self::SCREENSHOT_URL . '?x=' . time() . rand(1000, 9999),
            'width' => 800,
            'height' => 600,
            'timezone' => 'Invalid/Timezone',
        ]);
        $this->assertEquals(400, $response['headers']['status-code']);

        // Test invalid latitude parameter (too high)
        $response = $this->client->call(Client::METHOD_GET, '/avatars/screenshots', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'url' => self::SCREENSHOT_URL . '?x=' . time() . rand(1000, 9999),
            'width' => 800,
            'height' => 600,
            'latitude' => 91, // Too high (max 90)
        ]);
        $this->assertEquals(400, $response['headers']['status-code']);

        // Test invalid latitude parameter (too low)
        $response = $this->client->call(Client::METHOD_GET, '/avatars/screenshots', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'url' => self::SCREENSHOT_URL . '?x=' . time() . rand(1000, 9999),
            'width' => 800,
            'height' => 600,
            'latitude' => -91, // Too low (min -90)
        ]);
        $this->assertEquals(400, $response['headers']['status-code']);

        // Test invalid longitude parameter (too high)
        $response = $this->client->call(Client::METHOD_GET, '/avatars/screenshots', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'url' => self::SCREENSHOT_URL . '?x=' . time() . rand(1000, 9999),
            'width' => 800,
            'height' => 600,
            'longitude' => 181, // Too high (max 180)
        ]);
        $this->assertEquals(400, $response['headers']['status-code']);

        // Test invalid longitude parameter (too low)
        $response = $this->client->call(Client::METHOD_GET, '/avatars/screenshots', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'url' => self::SCREENSHOT_URL . '?x=' . time() . rand(1000, 9999),
            'width' => 800,
            'height' => 600,
            'longitude' => -181, // Too low (min -180)
        ]);
        $this->assertEquals(400, $response['headers']['status-code']);

        // Test invalid accuracy parameter (too high)
        $response = $this->client->call(Client::METHOD_GET, '/avatars/screenshots', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'url' => self::SCREENSHOT_URL . '?x=' . time() . rand(1000, 9999),
            'width' => 800,
            'height' => 600,
            'accuracy' => 100001, // Too high (max 100000)
        ]);
        $this->assertEquals(400, $response['headers']['status-code']);

        // Test invalid accuracy parameter (negative)
        $response = $this->client->call(Client::METHOD_GET, '/avatars/screenshots', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'url' => self::SCREENSHOT_URL . '?x=' . time() . rand(1000, 9999),
            'width' => 800,
            'height' => 600,
            'accuracy' => -1, // Negative (min 0)
        ]);
        $this->assertEquals(400, $response['headers']['status-code']);

        // Test invalid touch parameter (non-boolean)
        $response = $this->client->call(Client::METHOD_GET, '/avatars/screenshots', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'url' => self::SCREENSHOT_URL . '?x=' . time() . rand(1000, 9999),
            'width' => 800,
            'height' => 600,
            'touch' => 'invalid-boolean',
        ]);
        $this->assertEquals(400, $response['headers']['status-code']);

        // Test invalid permissions parameter (non-array)
        $response = $this->client->call(Client::METHOD_GET, '/avatars/screenshots', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'url' => self::SCREENSHOT_URL . '?x=' . time() . rand(1000, 9999),
            'width' => 800,
            'height' => 600,
            'permissions' => 'invalid-permissions-string',
        ]);
        $this->assertEquals(400, $response['headers']['status-code']);

        // Test valid permissions parameter (should pass validation)
        // Note: Browser service may not support granting permissions in CI,
        // so 404 (AVATAR_REMOTE_URL_FAILED) is acceptable alongside 200.
        $response = $this->client->call(Client::METHOD_GET, '/avatars/screenshots', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'url' => self::SCREENSHOT_URL . '?x=' . time() . rand(1000, 9999),
            'width' => 800,
            'height' => 600,
            'permissions' => ['geolocation', 'camera', 'microphone'], // This should pass as it's a valid array
        ]);
        $this->assertContains($response['headers']['status-code'], [200, 404]);

        // Test empty permissions array (should pass)
        $response = $this->client->call(Client::METHOD_GET, '/avatars/screenshots', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'url' => self::SCREENSHOT_URL . '?x=' . time() . rand(1000, 9999),
            'width' => 800,
            'height' => 600,
            'permissions' => [], // Empty array should pass
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);

        // Test invalid permission names (should fail)
        $response = $this->client->call(Client::METHOD_GET, '/avatars/screenshots', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'url' => self::SCREENSHOT_URL . '?x=' . time() . rand(1000, 9999),
            'width' => 800,
            'height' => 600,
            'permissions' => ['invalid-permission', 'another-invalid'],
        ]);
        $this->assertEquals(400, $response['headers']['status-code']);

        // Test mixed valid and invalid permissions (should fail)
        $response = $this->client->call(Client::METHOD_GET, '/avatars/screenshots', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'url' => self::SCREENSHOT_URL . '?x=' . time() . rand(1000, 9999),
            'width' => 800,
            'height' => 600,
            'permissions' => ['geolocation', 'invalid-permission'],
        ]);
        $this->assertEquals(400, $response['headers']['status-code']);

        // Test valid permission names (should pass)
        $response = $this->client->call(Client::METHOD_GET, '/avatars/screenshots', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'url' => self::SCREENSHOT_URL . '?x=' . time() . rand(1000, 9999),
            'width' => 800,
            'height' => 600,
            'permissions' => ['geolocation', 'camera', 'microphone', 'notifications'],
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);

        // Test advanced permission names (should pass)
        $response = $this->client->call(Client::METHOD_GET, '/avatars/screenshots', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'url' => self::SCREENSHOT_URL . '?x=' . time() . rand(1000, 9999),
            'width' => 800,
            'height' => 600,
            'permissions' => ['geolocation', 'camera', 'microphone'],
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);

        return [];
    }

    public function testGetScreenshotAutoOutput(): void
    {
        $url = self::SCREENSHOT_URL . '?x=' . time() . rand(1000, 9999);
        $screenshot = fn (string $accept, string $output = 'auto') => $this->client->call(Client::METHOD_GET, '/avatars/screenshots', [
            'x-appwrite-project' => $this->getProject()['$id'],
            'accept' => $accept,
        ], [
            'url' => $url,
            'width' => 400,
            'height' => 300,
            'output' => $output,
        ]);

        /**
         * Test for SUCCESS
         */
        $avif = $screenshot('image/avif,image/webp,image/apng,image/*,*/*;q=0.8');
        $this->assertEquals(200, $avif['headers']['status-code']);
        $this->assertEquals('image/avif', $avif['headers']['content-type']);
        $this->assertEquals('Accept', $avif['headers']['vary']);
        $image = \imagecreatefromstring($avif['body']);
        $this->assertNotFalse($image);
        $this->assertSame(400, \imagesx($image));
        $this->assertSame(300, \imagesy($image));

        $webp = $screenshot('image/webp,*/*');
        $this->assertEquals(200, $webp['headers']['status-code']);
        $this->assertEquals('image/webp', $webp['headers']['content-type']);
        $this->assertEquals('Accept', $webp['headers']['vary']);

        // AVIF refused with q=0 and only wildcards otherwise: screenshots fall back to png
        $png = $screenshot('image/avif;q=0,image/*,*/*');
        $this->assertEquals(200, $png['headers']['status-code']);
        $this->assertEquals('image/png', $png['headers']['content-type']);
        $this->assertEquals('Accept', $png['headers']['vary']);

        // An explicit output ignores Accept, so the response does not vary by it
        $explicit = $screenshot('image/avif', 'webp');
        $this->assertEquals(200, $explicit['headers']['status-code']);
        $this->assertEquals('image/webp', $explicit['headers']['content-type']);
        $this->assertArrayNotHasKey('vary', $explicit['headers']);

        // Cached entries are keyed by the negotiated format, never served across Accept headers
        $this->assertEventually(function () use ($screenshot) {
            $cached = $screenshot('image/avif,image/webp');
            $this->assertSame('hit', $cached['headers']['x-appwrite-cache']);
            $this->assertEquals('image/avif', $cached['headers']['content-type']);
            $this->assertEquals('Accept', $cached['headers']['vary']);

            $cached = $screenshot('*/*');
            $this->assertSame('hit', $cached['headers']['x-appwrite-cache']);
            $this->assertEquals('image/png', $cached['headers']['content-type']);
            $this->assertEquals('Accept', $cached['headers']['vary']);

            // An explicit output served from the cache still does not vary by Accept
            $cached = $screenshot('image/avif', 'webp');
            $this->assertSame('hit', $cached['headers']['x-appwrite-cache']);
            $this->assertEquals('image/webp', $cached['headers']['content-type']);
            $this->assertArrayNotHasKey('vary', $cached['headers']);
        });

        /**
         * Test for FAILURE
         */
        $invalid = $screenshot('image/avif', 'automatic');
        $this->assertEquals(400, $invalid['headers']['status-code']);
    }

    public function testGetScreenshotComparison(): array
    {
        $response = $this->client->call(Client::METHOD_GET, '/avatars/screenshots', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'url' => self::SCREENSHOT_URL,
            'width' => 800,
            'height' => 600,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('image/png', $response['headers']['content-type']);
        $this->assertNotEmpty($response['body']);
        $this->assertSamePixels(__DIR__ . '/../../../resources/avatars/screenshot.png', $response['body']);

        return [];
    }



    public function testGetPhoto(): array
    {
        /**
         * Test for SUCCESS — authenticated user (client side)
         *
         * The endpoint always returns an image: even when no Gravatar/Libravatar
         * avatar exists it falls back to initials or the static placeholder, so
         * we always expect HTTP 200.
         */

        // Default call — uses session user; falls through priority chain and
        // returns some image (initials or static fallback at minimum).
        $response = $this->client->call(Client::METHOD_GET, '/avatars/photo', \array_merge([
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), []);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('image/png', $response['headers']['content-type']);
        $this->assertNotEmpty($response['body']);

        // Width + height
        $response = $this->client->call(Client::METHOD_GET, '/avatars/photo', \array_merge([
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'width'  => 128,
            'height' => 128,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('image/png', $response['headers']['content-type']);
        $this->assertNotEmpty($response['body']);

        // Quality param
        $response = $this->client->call(Client::METHOD_GET, '/avatars/photo', \array_merge([
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'width'   => 200,
            'height'  => 200,
            'quality' => 50,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']);

        // Output format: webp
        $response = $this->client->call(Client::METHOD_GET, '/avatars/photo', \array_merge([
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'output' => 'webp',
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('image/webp', $response['headers']['content-type']);
        $this->assertNotEmpty($response['body']);

        // Output format: jpg
        $response = $this->client->call(Client::METHOD_GET, '/avatars/photo', \array_merge([
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'output' => 'jpg',
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('image/jpeg', $response['headers']['content-type']);
        $this->assertNotEmpty($response['body']);

        // Rating param
        $response = $this->client->call(Client::METHOD_GET, '/avatars/photo', \array_merge([
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'rating' => 'pg',
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']);

        /**
         * Test for SUCCESS — Gravatar flow (Priority 2)
         *
         * Priority 1, the OAuth2 identity photo, needs an OAuth2 session and is
         * covered in AvatarsCustomClientTest::testGetPhotoOAuth2.
         *
         * When no OAuth2 identity photo is available the chain falls through to
         * Gravatar. Wrapped in assertEventually to tolerate transient network
         * hiccups.
         */
        $this->assertEventually(function () {
            $response = $this->client->call(Client::METHOD_GET, '/avatars/photo', \array_merge([
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getHeaders()), [
                'width'  => 256,
                'height' => 256,
            ]);

            $this->assertEquals(200, $response['headers']['status-code']);
            $this->assertEquals('image/png', $response['headers']['content-type']);
            $this->assertNotEmpty($response['body']);
            $this->assertEquals('private, no-store', $response['headers']['cache-control']);
        }, 30_000, 2_000);

        /**
         * Test for FAILURE — invalid params
         */

        // Width out of range
        $response = $this->client->call(Client::METHOD_GET, '/avatars/photo', \array_merge([
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'width' => 2001,
        ]);
        $this->assertEquals(400, $response['headers']['status-code']);

        // Height out of range
        $response = $this->client->call(Client::METHOD_GET, '/avatars/photo', \array_merge([
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'height' => 2001,
        ]);
        $this->assertEquals(400, $response['headers']['status-code']);

        // Quality out of range
        $response = $this->client->call(Client::METHOD_GET, '/avatars/photo', \array_merge([
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'quality' => 101,
        ]);
        $this->assertEquals(400, $response['headers']['status-code']);

        // Invalid output format
        $response = $this->client->call(Client::METHOD_GET, '/avatars/photo', \array_merge([
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'output' => 'bmp',
        ]);
        $this->assertEquals(400, $response['headers']['status-code']);

        // Invalid rating
        $response = $this->client->call(Client::METHOD_GET, '/avatars/photo', \array_merge([
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'rating' => 'xx',
        ]);
        $this->assertEquals(400, $response['headers']['status-code']);

        return [];
    }

    public function testGetPhotoByEmailHash(): void
    {
        /**
         * Test for SUCCESS
         *
         * The hashed email is registered nowhere, so Gravatar and Libravatar
         * answer 404 and the chain falls through to the static fallback —
         * never to initials, which require a name and must not derive from an
         * email.
         */
        $hash = \hash('sha256', \uniqid('photo-') . '@appwrite.io');

        $response = $this->client->call(Client::METHOD_GET, '/avatars/photo', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'emailHash' => $hash,
            'width' => 100,
            'height' => 100,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('image/png', $response['headers']['content-type']);
        $this->assertPhotoFallback($response['body']);

        // Uppercase hex is normalised rather than rejected.
        $response = $this->client->call(Client::METHOD_GET, '/avatars/photo', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'emailHash' => \strtoupper($hash),
            'width' => 100,
            'height' => 100,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertPhotoFallback($response['body']);

        // A name alongside the hash resolves to initials once Gravatar and
        // Libravatar miss — the explicit parameters replace the authenticated
        // user's own photo sources.
        $response = $this->client->call(Client::METHOD_GET, '/avatars/photo', \array_merge([
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'emailHash' => $hash,
            'name' => 'W W',
            'width' => 100,
            'height' => 100,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('image/png', $response['headers']['content-type']);
        $this->assertPhotoInitials($response['body']);

        /**
         * Test for FAILURE
         */

        // A raw email address must never be accepted — it would leak into
        // access logs, proxies and browser history.
        $response = $this->client->call(Client::METHOD_GET, '/avatars/photo', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'emailHash' => 'someone@appwrite.io',
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);

        // Too short to be a SHA256 hash.
        $response = $this->client->call(Client::METHOD_GET, '/avatars/photo', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'emailHash' => \substr($hash, 0, 63),
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);

        // Right length, but not hex.
        $response = $this->client->call(Client::METHOD_GET, '/avatars/photo', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'emailHash' => \str_repeat('z', 64),
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);

        // An MD5 hash is not a SHA256 hash.
        $response = $this->client->call(Client::METHOD_GET, '/avatars/photo', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'emailHash' => \md5('photo@appwrite.io'),
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);
    }

    public function testGetPhotoByName(): void
    {
        /**
         * Test for SUCCESS — initials render from the provided name, no
         * session required.
         */
        $response = $this->client->call(Client::METHOD_GET, '/avatars/photo', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'name' => 'W W',
            'width' => 100,
            'height' => 100,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('image/png', $response['headers']['content-type']);
        $this->assertPhotoInitials($response['body']);

        // The explicit name replaces the authenticated user's photo sources —
        // the identity-photo case is covered in AvatarsCustomClientTest.
        $response = $this->client->call(Client::METHOD_GET, '/avatars/photo', \array_merge([
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'name' => 'W W',
            'width' => 100,
            'height' => 100,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertPhotoInitials($response['body']);

        // '0' is falsy in PHP — it must still count as a provided name and
        // render as initials, never fall back to the user's photo sources.
        $response = $this->client->call(Client::METHOD_GET, '/avatars/photo', \array_merge([
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'name' => '0',
            'width' => 100,
            'height' => 100,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertPhotoInitials($response['body']);

        // An empty name is allowed and behaves as if it was not passed.
        $response = $this->client->call(Client::METHOD_GET, '/avatars/photo', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'name' => '',
            'width' => 100,
            'height' => 100,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertPhotoFallback($response['body']);

        /**
         * Test for FAILURE
         */

        // Name longer than 128 chars.
        $response = $this->client->call(Client::METHOD_GET, '/avatars/photo', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'name' => \str_repeat('w', 129),
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);
    }

    /**
     * Assert the avatar is generated initials.
     *
     * The surface alone cannot say so — the static fallback draws on the same
     * grey — so this also asserts the person mark is absent.
     */
    private function assertPhotoInitials(string $blob): void
    {
        $this->assertPhotoBackground(self::PHOTO_SURFACE_COLOR, $blob);

        $this->assertFalse(
            $this->photoHasPersonMark($blob),
            'Expected rendered initials but got the static fallback — the provider chain fell through.'
        );
    }

    /**
     * Assert the avatar is the built-in static fallback, as a drawn PNG or
     * as raw SVG source.
     */
    private function assertPhotoFallback(string $blob): void
    {
        if (\str_contains(\substr($blob, 0, 256), '<svg')) {
            $this->assertStringContainsString('#4F4F4F', $blob);

            return;
        }

        $this->assertPhotoBackground(self::PHOTO_SURFACE_COLOR, $blob);

        $this->assertTrue(
            $this->photoHasPersonMark($blob),
            'Expected the static fallback but the avatar carries no person mark.'
        );
    }

    /**
     * Whether the fallback's person mark is drawn.
     *
     * Samples down the mark's left shoulder, which is figure colour on the
     * fallback and bare surface on initials — letters are centred and never
     * reach that far down or out. Sampling a short run rather than one pixel
     * keeps the check clear of the mark's edges at small sizes.
     */
    private function photoHasPersonMark(string $blob): bool
    {
        $image = \imagecreatefromstring($blob);
        $this->assertNotFalse($image);

        $x = (int) \round(\imagesx($image) * 0.34);
        $to = (int) \round(\imagesy($image) * 0.73);

        for ($y = (int) \round(\imagesy($image) * 0.68); $y <= $to; $y++) {
            $color = \imagecolorsforindex($image, (int) \imagecolorat($image, $x, $y));

            if ($color['red'] > 200 && $color['green'] > 200 && $color['blue'] > 200) {
                return true;
            }
        }

        return false;
    }

    /**
     * Assert both top corners of an avatar match an expected background
     * colour. Corners are always background — initials are drawn in the
     * centre and the person mark never reaches the top edge.
     */
    private function assertPhotoBackground(array $rgb, string $blob): void
    {
        $this->assertNotEmpty($blob);

        // GD cannot decode SVG. Name a raw SVG fallback here rather than
        // letting the decode below fail without saying why — reaching the
        // fallback when initials were expected is the failure worth reporting.
        $this->assertStringNotContainsString(
            '<svg',
            \substr($blob, 0, 256),
            'Expected a rendered avatar but got the static SVG fallback — the provider chain fell through.'
        );

        $image = \imagecreatefromstring($blob);
        $this->assertNotFalse($image);

        foreach ([[2, 2], [\imagesx($image) - 3, 2]] as [$x, $y]) {
            $color = \imagecolorsforindex($image, (int) \imagecolorat($image, $x, $y));

            $this->assertSame(
                $rgb,
                ['r' => $color['red'], 'g' => $color['green'], 'b' => $color['blue']],
                "Pixel at {$x},{$y} does not match the expected avatar background."
            );
        }
    }

    /**
     * A user of its own, so a photo never leaks into tests that expect the default chain.
     *
     * @return array<string, string>
     */
    private function createPhotoUser(): array
    {
        $projectId = $this->getProject()['$id'];
        $email = \uniqid('photo-', true) . '@localhost.test';

        $user = $this->client->call(Client::METHOD_POST, '/account', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], [
            'userId' => Id::unique(),
            'email' => $email,
            'password' => 'password',
            'name' => 'User Name',
        ]);

        $this->assertEquals(201, $user['headers']['status-code']);

        $session = $this->client->call(Client::METHOD_POST, '/account/sessions/email', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], [
            'email' => $email,
            'password' => 'password',
        ]);

        $this->assertEquals(201, $session['headers']['status-code']);

        return [
            'origin' => 'http://localhost',
            'x-appwrite-project' => $projectId,
            'cookie' => 'a_session_' . $projectId . '=' . $session['cookies']['a_session_' . $projectId],
        ];
    }

    /**
     * @param array<string, string> $headers
     */
    private function getPhotoUserId(array $headers): string
    {
        $account = $this->client->call(Client::METHOD_GET, '/account', $headers);

        $this->assertEquals(200, $account['headers']['status-code']);

        return $account['body']['$id'];
    }

    /**
     * Random pixels don't compress, so the PNG size follows the dimensions.
     */
    private function createNoiseImage(int $width, int $height): string
    {
        $image = \imagecreatetruecolor($width, $height);
        $this->assertNotFalse($image);

        for ($y = 0; $y < $height; $y++) {
            for ($x = 0; $x < $width; $x++) {
                \imagesetpixel($image, $x, $y, \mt_rand(0, 0xFFFFFF));
            }
        }

        \ob_start();
        \imagepng($image);

        return (string) \ob_get_clean();
    }

    /**
     * @param 'png'|'jpeg'|'webp'|'gif' $format
     */
    private function createImage(string $color, string $format): string
    {
        $image = \imagecreatetruecolor(64, 64);
        $this->assertNotFalse($image);
        \imagefill($image, 0, 0, (int) \hexdec(\ltrim($color, '#')));

        \ob_start();
        match ($format) {
            'png' => \imagepng($image),
            'jpeg' => \imagejpeg($image, null, 100),
            'webp' => \imagewebp($image, null, IMG_WEBP_LOSSLESS),
            'gif' => \imagegif($image),
        };

        return (string) \ob_get_clean();
    }

    /**
     * @param array<string, string> $headers
     * @param array<string, string> $extra
     * @param array<string, string> $params
     * @return array<string, mixed>
     */
    private function uploadPhoto(array $headers, string $contents, string $filename, array $extra = [], array $params = []): array
    {
        return $this->client->call(Client::METHOD_PUT, '/avatars/photo', \array_merge($headers, [
            'content-type' => 'multipart/form-data',
        ], $extra), [
            'file' => new \CURLFile('data://application/octet-stream;base64,' . \base64_encode($contents), 'application/octet-stream', $filename),
            ...$params,
        ]);
    }

    /**
     * @param array<string, string> $headers
     */
    private function getPhoto(array $headers): string
    {
        $response = $this->client->call(Client::METHOD_GET, '/avatars/photo', $headers, [
            'width' => 0,
            'height' => 0,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);

        return $response['body'];
    }

    /**
     * Tolerance is the largest difference allowed per colour channel, for lossy formats.
     */
    private function assertSamePhoto(string $expected, string $actual, int $tolerance = 0): void
    {
        $expectedImage = \imagecreatefromstring($expected);
        $this->assertNotFalse($expectedImage);
        $actualImage = \imagecreatefromstring($actual);
        $this->assertNotFalse($actualImage);

        $width = \imagesx($expectedImage);
        $height = \imagesy($expectedImage);

        $this->assertSame([$width, $height], [\imagesx($actualImage), \imagesy($actualImage)]);

        foreach ([[0, 0], [$width - 1, $height - 1], [\intdiv($width, 2), \intdiv($height, 2)], [\intdiv($width, 3), \intdiv($height, 5)]] as [$x, $y]) {
            $expectedColor = \imagecolorsforindex($expectedImage, (int) \imagecolorat($expectedImage, $x, $y));
            $actualColor = \imagecolorsforindex($actualImage, (int) \imagecolorat($actualImage, $x, $y));

            foreach (['red', 'green', 'blue'] as $channel) {
                $this->assertLessThanOrEqual(
                    $tolerance,
                    \abs($expectedColor[$channel] - $actualColor[$channel]),
                    "Pixel at {$x},{$y} differs from the uploaded photo."
                );
            }
        }
    }

    public function testGetTeamPhoto(): void
    {
        $teamId = $this->createPhotoTeam();
        $headers = $this->getTeamPhotoHeaders();

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_GET, '/avatars/teams/' . $teamId . '/photo', $headers);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('image/png', $response['headers']['content-type']);
        $this->assertNotFalse(\imagecreatefromstring($response['body']));

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_GET, '/avatars/teams/' . Id::unique() . '/photo', $headers);

        $this->assertEquals(404, $response['headers']['status-code']);
    }

    public function testUpdateTeamPhoto(): void
    {
        $teamId = $this->createPhotoTeam();
        $headers = $this->getTeamPhotoHeaders();
        $logo = (string) \file_get_contents(__DIR__ . '/../../../resources/logo.png');

        /**
         * Test for SUCCESS
         */
        $response = $this->uploadTeamPhoto($teamId, $logo, 'logo.png');

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals($teamId, $response['body']['$id']);

        $response = $this->client->call(Client::METHOD_GET, '/avatars/teams/' . $teamId . '/photo', $headers, [
            'width' => 0,
            'height' => 0,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertSame(\getimagesizefromstring($logo)[0], \getimagesizefromstring($response['body'])[0]);

        /**
         * Test for FAILURE
         */
        $response = $this->uploadTeamPhoto($teamId, 'not an image', 'photo.txt');

        $this->assertEquals(400, $response['headers']['status-code']);

        $response = $this->uploadTeamPhoto(Id::unique(), $logo, 'logo.png');

        $this->assertEquals(404, $response['headers']['status-code']);
    }

    public function testDeleteTeamPhoto(): void
    {
        $teamId = $this->createPhotoTeam();
        $headers = $this->getTeamPhotoHeaders();
        $logo = (string) \file_get_contents(__DIR__ . '/../../../resources/logo.png');

        $initials = $this->client->call(Client::METHOD_GET, '/avatars/teams/' . $teamId . '/photo', $headers)['body'];

        $response = $this->uploadTeamPhoto($teamId, $logo, 'logo.png');

        $this->assertEquals(200, $response['headers']['status-code']);

        $uploaded = $this->client->call(Client::METHOD_GET, '/avatars/teams/' . $teamId . '/photo', $headers)['body'];

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_DELETE, '/avatars/teams/' . $teamId . '/photo', $headers);

        $this->assertEquals(204, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_GET, '/avatars/teams/' . $teamId . '/photo', $headers);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertNotSame($initials, $response['body']);
        $this->assertNotSame($uploaded, $response['body']);

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_DELETE, '/avatars/teams/' . Id::unique() . '/photo', $headers);

        $this->assertEquals(404, $response['headers']['status-code']);
    }

    /**
     * @return array<string, string>
     */
    private function getTeamPhotoHeaders(): array
    {
        return \array_merge([
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders());
    }

    /**
     * @return array<string, mixed>
     */
    private function uploadTeamPhoto(string $teamId, string $contents, string $filename): array
    {
        return $this->client->call(Client::METHOD_PUT, '/avatars/teams/' . $teamId . '/photo', \array_merge($this->getTeamPhotoHeaders(), [
            'content-type' => 'multipart/form-data',
        ]), [
            'file' => new \CURLFile('data://application/octet-stream;base64,' . \base64_encode($contents), 'application/octet-stream', $filename),
        ]);
    }

    /**
     * Create a team to hold a photo, returning its ID.
     */
    private function createPhotoTeam(): string
    {
        $response = $this->createTeamFixture(\array_merge([
            'content-type' => 'application/json',
        ], $this->getTeamPhotoHeaders()), [
            'teamId' => Id::unique(),
            'name' => 'Photo Team',
        ]);

        $this->assertContains($response['headers']['status-code'], [200, 201]);

        return $response['body']['$id'];
    }
}
