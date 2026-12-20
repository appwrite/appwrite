<?php

declare(strict_types=1);

namespace Utopia\Video;

use Utopia\Video\Exception\Input;

/**
 * How a package is to be encrypted: the scheme, the key, and the DRM systems
 * its manifests and init segments should name.
 *
 * One key serves every track. Systems are signalled whether or not anyone can
 * license them yet: the signalling is public and costs a few hundred bytes,
 * while adding a system to media already encrypted means packaging it again.
 * @see \Utopia\Video\Tests\ProtectionTest
 */
final readonly class Protection
{
    /** AES-CTR over whole samples. What DASH players on every platform but Apple's expect. */
    public const string CENC = 'cenc';

    /** AES-CBC over a pattern of blocks. The one scheme every system, FairPlay included, can play. */
    public const string CBCS = 'cbcs';

    public const array SCHEMES = [self::CENC, self::CBCS];

    public const string WIDEVINE = 'widevine';

    public const string PLAYREADY = 'playready';

    public const string FAIRPLAY = 'fairplay';

    /**
     * W3C Clear Key: the key is handed to the browser in the open. For
     * development and tests, where it lets a protected package be played
     * without any DRM account.
     */
    public const string CLEARKEY = 'clearkey';

    /**
     * The system ID each system is named by in a PSSH box and in a DASH
     * ContentProtection element. Clear Key reads the W3C common PSSH box.
     */
    public const array IDS = [
        self::WIDEVINE => 'edef8ba9-79d6-4ace-a3c8-27dcd51d21ed',
        self::PLAYREADY => '9a04f079-9840-4286-ab92-e65be0885f95',
        self::FAIRPLAY => '94ce86fb-07ff-4f43-adb8-93d2fa968ca2',
        self::CLEARKEY => '1077efec-c0b2-4d02-ace3-3c1e52e2fb4b',
    ];

    /**
     * Systems that can play each scheme. FairPlay only decrypts `cbcs`.
     */
    public const array PLAYS = [
        self::CENC => [self::WIDEVINE, self::PLAYREADY, self::CLEARKEY],
        self::CBCS => [self::WIDEVINE, self::PLAYREADY, self::FAIRPLAY, self::CLEARKEY],
    ];

    /** @var list<string> */
    public array $systems;

    /**
     * @param  list<string>|null  $systems  Systems to signal; null signals every
     *                                      system that can play the scheme.
     *
     * @throws Input
     */
    public function __construct(
        public string $scheme,
        public Key $key,
        ?array $systems = null,
    ) {
        if (! \in_array($scheme, self::SCHEMES, true)) {
            throw new Input('Unknown protection scheme "'.$scheme.'"; expected one of '.\implode(', ', self::SCHEMES));
        }

        if ($scheme === self::CBCS && $key->iv === null) {
            throw new Input('A cbcs key needs an IV: FairPlay delivers it with the key, so it cannot be drawn per sample');
        }

        $systems ??= self::PLAYS[$scheme];

        if ($systems === []) {
            throw new Input('At least one DRM system has to be signalled');
        }

        foreach ($systems as $system) {
            if (! \in_array($system, self::PLAYS[$scheme], true)) {
                throw new Input('"'.$system.'" cannot play '.$scheme.'; it plays with '.\implode(', ', self::PLAYS[$scheme]).' only');
            }
        }

        $this->systems = \array_values(\array_unique($systems));
    }

    /**
     * The scheme an output plays with on every system it is meant for.
     *
     * DASH alone reaches no Apple device, so it takes `cenc`, which every DASH
     * player reads. CMAF is also addressed by HLS, so it takes `cbcs`, the one
     * scheme FairPlay decrypts.
     */
    public static function scheme(string $output): string
    {
        return $output === Output::CMAF ? self::CBCS : self::CENC;
    }

    /**
     * The system a PSSH system ID names, or null for one this library does not model.
     */
    public static function system(string $id): ?string
    {
        $found = \array_search(\strtolower($id), self::IDS, true);

        return $found === false ? null : $found;
    }
}
