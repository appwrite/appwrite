<?php

declare(strict_types=1);

namespace Utopia\Video;

use SensitiveParameter;
use Utopia\Video\Exception\Input;

/**
 * One content key: the secret that encrypts a package, and the public ID that
 * names it in manifests and licence requests.
 *
 * Everything is hex. The ID is public, and so is the IV: a packager writes the
 * IV into the init segment of every `cbcs` track, so anyone holding the media
 * has it. Only the value is secret, which is why it is kept behind a method
 * and left out of every dump of this object.
 * @see \Utopia\Video\Tests\KeyTest
 */
final readonly class Key
{
    /** 16 bytes, as 32 hex characters: the size of an AES-128 key and of a key ID. */
    private const int SIZE = 32;

    public string $id;

    public ?string $iv;

    private string $value;

    /**
     * @param  string  $id  32 hex characters.
     * @param  string  $value  32 hex characters.
     * @param  string|null  $iv  16 or 32 hex characters. Only `cbcs` uses it: there
     *                           one IV serves every sample, and FairPlay delivers it
     *                           with the key. `cenc` draws a fresh IV per sample and
     *                           ignores this one, because a single IV shared by
     *                           several tracks under one key would repeat the
     *                           keystream.
     *
     * @throws Input
     */
    public function __construct(
        string $id,
        #[SensitiveParameter] string $value,
        ?string $iv = null,
    ) {
        $this->id = self::hex($id, [self::SIZE], 'Key ID');
        $this->value = self::hex($value, [self::SIZE], 'Key');
        $this->iv = $iv === null ? null : self::hex($iv, [16, self::SIZE], 'Key IV');
    }

    /**
     * A new random key, with an IV when the scheme needs one.
     */
    public static function random(bool $iv = false): self
    {
        return new self(
            \bin2hex(\random_bytes(16)),
            \bin2hex(\random_bytes(16)),
            $iv ? \bin2hex(\random_bytes(16)) : null,
        );
    }

    /**
     * The key itself, as 32 hex characters.
     */
    public function value(): string
    {
        return $this->value;
    }

    /**
     * The key ID in the textual UUID form DASH manifests use for it.
     */
    public function uuid(): string
    {
        return \substr($this->id, 0, 8).'-'.\substr($this->id, 8, 4).'-'.\substr($this->id, 12, 4)
            .'-'.\substr($this->id, 16, 4).'-'.\substr($this->id, 20);
    }

    /**
     * @return array<string, mixed>
     */
    public function __debugInfo(): array
    {
        return ['id' => $this->id, 'value' => '***', 'iv' => $this->iv];
    }

    /**
     * @param  list<int>  $lengths
     *
     * @throws Input
     */
    private static function hex(string $value, array $lengths, string $what): string
    {
        $value = \strtolower($value);

        if (! \in_array(\strlen($value), $lengths, true) || ! \ctype_xdigit($value)) {
            throw new Input($what.' must be '.\implode(' or ', $lengths).' hex characters');
        }

        return $value;
    }
}
