<?php

declare(strict_types=1);

namespace Utopia\Video\Transport;

use CurlHandle;
use Utopia\Video\Exception\Input;
use Utopia\Video\Exception\Runtime;
use Utopia\Video\Exception\Unsupported;
use Utopia\Video\Transport;

/**
 * Plain curl, with the limits a licence request needs: https only, no
 * redirects, a bounded wait and a bounded answer.
 *
 * Redirects are refused because a licence request carries the content key, and
 * a server that sends it elsewhere should fail rather than be followed.
 */
final class Curl implements Transport
{
    /**
     * @param  int  $timeout  Seconds the whole request may take.
     * @param  int  $limit  Bytes of answer to accept at most.
     * @param  bool  $secure  Refuse anything but https. Only a test talking to a
     *                        server on its own machine should turn this off.
     */
    public function __construct(
        private readonly int $timeout = 15,
        private readonly int $limit = 1048576,
        private readonly bool $secure = true,
    ) {
    }

    public function post(string $url, string $body, array $headers = []): string
    {
        if (! \function_exists('curl_init')) {
            throw new Unsupported('Transport\Curl needs the curl extension');
        }

        $scheme = \strtolower((string) \parse_url($url, PHP_URL_SCHEME));

        if ($scheme !== 'https' && ($this->secure || $scheme !== 'http')) {
            throw new Input('A licence server is reached over https only');
        }

        $handle = \curl_init($url);

        if (! $handle instanceof CurlHandle) {
            throw new Runtime('Unable to start a request to the licence server');
        }

        $lines = [];

        foreach ($headers as $name => $value) {
            $lines[] = $name.': '.$value;
        }

        $received = '';
        $exceeded = false;

        \curl_setopt_array($handle, [
            CURLOPT_POST => true,
            CURLOPT_POSTFIELDS => $body,
            CURLOPT_HTTPHEADER => $lines,
            CURLOPT_FOLLOWLOCATION => false,
            CURLOPT_PROTOCOLS => $this->secure ? CURLPROTO_HTTPS : (CURLPROTO_HTTP | CURLPROTO_HTTPS),
            CURLOPT_CONNECTTIMEOUT => \min(5, $this->timeout),
            CURLOPT_TIMEOUT => $this->timeout,
            CURLOPT_WRITEFUNCTION => function (CurlHandle $handle, string $chunk) use (&$received, &$exceeded): int {
                if (\strlen($received) + \strlen($chunk) > $this->limit) {
                    $exceeded = true;

                    // Fewer bytes than offered makes curl abort the transfer.
                    return 0;
                }

                $received .= $chunk;

                return \strlen($chunk);
            },
        ]);

        $done = \curl_exec($handle);
        $status = (int) \curl_getinfo($handle, CURLINFO_RESPONSE_CODE);
        $error = \curl_error($handle);

        if ($exceeded) {
            throw new Runtime('The licence server answered with more than '.$this->limit.' bytes');
        }

        if ($done === false) {
            throw new Runtime('The licence server could not be reached: '.$error);
        }

        if ($status < 200 || $status >= 300) {
            throw new Runtime('The licence server answered with status '.$status, [], $received, $status);
        }

        return $received;
    }
}
