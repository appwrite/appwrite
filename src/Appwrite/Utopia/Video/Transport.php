<?php

namespace Appwrite\Utopia\Video;

use Psr\Http\Client\ClientExceptionInterface;
use Utopia\Client\Client;
use Utopia\Psr7\Request\Factory as RequestFactory;
use Utopia\Video\Exception\Runtime;
use Utopia\Video\Transport as Seam;

/**
 * How a video DRM provider reaches its licence server from Appwrite: through
 * the checked client, so every connection goes to a public address (or one
 * the instance allows), and no redirect is followed.
 */
final class Transport implements Seam
{
    public function __construct(private readonly Client $client)
    {
    }

    public function post(string $url, string $body, array $headers = []): string
    {
        $type = $headers['Content-Type'] ?? 'application/octet-stream';
        unset($headers['Content-Type']);

        try {
            $response = $this->client->sendRequest((new RequestFactory())->body('POST', $url, $body, $type, $headers));
        } catch (ClientExceptionInterface|\InvalidArgumentException $error) {
            throw new Runtime('The licence server could not be reached: ' . $error->getMessage());
        }

        $answer = (string) $response->getBody();
        $status = $response->getStatusCode();

        if ($status < 200 || $status >= 300) {
            throw new Runtime('The licence server answered with status ' . $status, [], $answer, $status);
        }

        return $answer;
    }
}
