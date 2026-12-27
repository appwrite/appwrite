<?php

declare(strict_types=1);

namespace Utopia\Video;

use Utopia\Video\Exception\Runtime;

/**
 * How a DRM provider reaches its licence server.
 *
 * A seam rather than a dependency: an application usually has its own HTTP
 * client, with its own rules on which addresses may be reached, and should be
 * able to hand that in. Transport\Curl is used when nothing is.
 */
interface Transport
{
    /**
     * Send a request body and return the answer's body.
     *
     * @param  array<string, string>  $headers
     *
     * @throws Runtime When the server cannot be reached, or answers with a status
     *                 outside 2xx. The status is the exception's code, and the
     *                 answer's body, which a licence server often fills with the
     *                 reason, is its output().
     */
    public function post(string $url, string $body, array $headers = []): string;
}
