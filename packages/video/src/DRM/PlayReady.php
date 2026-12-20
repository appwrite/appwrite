<?php

declare(strict_types=1);

namespace Utopia\Video\DRM;

use Utopia\Video\DRM;
use Utopia\Video\Exception\Input;
use Utopia\Video\Policy;
use Utopia\Video\Protection;

/**
 * A PlayReady licence server, handed the device's request as it is.
 *
 * PlayReady devices speak SOAP to their licence server, so there is nothing
 * to wrap: the request is forwarded, and the answer returned. What differs
 * between servers is how they learn the key, which is why the endpoint is a
 * template. Its placeholders are filled in, URL-encoded, for each request:
 *
 * - `{kid}`: the key ID as a GUID string
 * - `{kid:base64}`: the key ID as PlayReady stores it (a little-endian GUID), base64
 * - `{key:base64}` and `{key:hex}`: the content key
 * - `{type}`: `aesctr` for cenc, `aescbc` for cbcs
 *
 * A server that takes the key in its URL, such as Microsoft's test server,
 * uses the key placeholders. One that already holds the key, registered by
 * the application under its ID, needs only the key ID.
 */
final class PlayReady extends DRM
{
    /** The SOAP action of a licence request. */
    public const string ACQUIRE = 'http://schemas.microsoft.com/DRM/2007/03/protocols/AcquireLicense';

    /**
     * Every placeholder an endpoint template may carry. Public, so an
     * application can validate a template as the URL it becomes.
     */
    public const array PLACEHOLDERS = ['{kid}', '{kid:base64}', '{key:base64}', '{key:hex}', '{type}'];

    /**
     * @param  string  $endpoint  The licence server URL, as a template.
     *
     * @throws Input
     */
    public function __construct(private readonly string $endpoint)
    {
        $scheme = \strtolower((string) \parse_url(\strtr($endpoint, \array_fill_keys(self::PLACEHOLDERS, 'x')), PHP_URL_SCHEME));

        if ($scheme !== 'https' && $scheme !== 'http') {
            throw new Input('A PlayReady licence server is an http(s) URL');
        }

        $rest = \str_replace(self::PLACEHOLDERS, '', $endpoint);

        if (\str_contains($rest, '{') || \str_contains($rest, '}')) {
            throw new Input('A PlayReady endpoint may only use '.\implode(', ', self::PLACEHOLDERS));
        }
    }

    public function getName(): string
    {
        return Protection::PLAYREADY;
    }

    public function systems(): array
    {
        return [Protection::PLAYREADY];
    }

    public function license(string $system, string $challenge, Protection $protection, ?Policy $policy = null): string
    {
        $this->serves($system);

        $key = $protection->key;

        $url = \strtr($this->endpoint, [
            '{kid}' => \rawurlencode($key->uuid()),
            '{kid:base64}' => \rawurlencode(\base64_encode(self::guid(self::bytes($key->id)))),
            '{key:base64}' => \rawurlencode(\base64_encode(self::bytes($key->value()))),
            '{key:hex}' => $key->value(),
            '{type}' => $protection->scheme === Protection::CBCS ? 'aescbc' : 'aesctr',
        ]);

        return $this->transport()->post($url, $challenge, [
            'Content-Type' => 'text/xml; charset=utf-8',
            'SOAPAction' => '"'.self::ACQUIRE.'"',
        ]);
    }

    /**
     * A key ID in PlayReady's byte order: a GUID whose first three fields are
     * little-endian, where Common Encryption writes all sixteen bytes in order.
     */
    public static function guid(string $bytes): string
    {
        return \strrev(\substr($bytes, 0, 4)).\strrev(\substr($bytes, 4, 2)).\strrev(\substr($bytes, 6, 2)).\substr($bytes, 8);
    }
}
