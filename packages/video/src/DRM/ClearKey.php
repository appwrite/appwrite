<?php

declare(strict_types=1);

namespace Utopia\Video\DRM;

use Utopia\Video\DRM;
use Utopia\Video\Exception\Input;
use Utopia\Video\Policy;
use Utopia\Video\Protection;

/**
 * W3C Clear Key: the browser's built-in key system, which takes the key in the
 * open as a JSON Web Key.
 *
 * It protects nothing from anyone allowed to ask, so it is for development and
 * tests: it plays a protected package in any browser, and proves the whole
 * encrypt, signal, license and decrypt loop, without a DRM account or a
 * network call.
 *
 * @see https://www.w3.org/TR/encrypted-media/#clear-key
 */
final class ClearKey extends DRM
{
    public function getName(): string
    {
        return Protection::CLEARKEY;
    }

    public function systems(): array
    {
        return [Protection::CLEARKEY];
    }

    /**
     * Answers a request such as {"kids":["…"],"type":"temporary"} with the key
     * for the one ID it names that the content is encrypted with.
     */
    public function license(string $system, string $challenge, Protection $protection, ?Policy $policy = null): string
    {
        $this->serves($system);

        $request = \json_decode($challenge, true);

        if (! \is_array($request) || ! \is_array($request['kids'] ?? null)) {
            throw new Input('A Clear Key request is JSON naming the key IDs it wants');
        }

        $kid = self::encode(self::bytes($protection->key->id));
        $named = false;

        foreach ($request['kids'] as $requested) {
            if (\is_string($requested) && \rtrim($requested, '=') === $kid) {
                $named = true;

                break;
            }
        }

        if (! $named) {
            throw new Input('The request names no key this content is encrypted with');
        }

        $persistent = ($request['type'] ?? '') === 'persistent-license' && $policy !== null && $policy->persistent;

        return (string) \json_encode([
            'keys' => [[
                'kty' => 'oct',
                'kid' => $kid,
                'k' => self::encode(self::bytes($protection->key->value())),
            ]],
            'type' => $persistent ? 'persistent-license' : 'temporary',
        ], JSON_UNESCAPED_SLASHES);
    }

    /**
     * Base64url without padding, which is how a JSON Web Key spells bytes.
     */
    private static function encode(string $bytes): string
    {
        return \rtrim(\strtr(\base64_encode($bytes), '+/', '-_'), '=');
    }
}
