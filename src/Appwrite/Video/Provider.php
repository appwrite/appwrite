<?php

namespace Appwrite\Video;

use Utopia\Database\Document;
use Utopia\Http\Http;
use Utopia\Video\DRM;
use Utopia\Video\DRM\ClearKey;
use Utopia\Video\DRM\FairPlay;
use Utopia\Video\DRM\PlayReady;
use Utopia\Video\DRM\Widevine;
use Utopia\Video\Exception\Input;
use Utopia\Video\Policy;
use Utopia\Video\Protection;
use Utopia\Video\Transport;

/**
 * One of a project's video DRM providers: a row of `videosDrmProviders`.
 *
 * The row keeps its secrets apart from its settings. `credentials`, encrypted
 * at rest, holds what is never read back: signing keys, seeds, shared secrets,
 * and the FairPlay certificate, which devices fetch from a route of their own.
 * `options` holds what is safe to show: the Widevine signer, a licence or key
 * server's endpoint, a licence duration.
 */
final readonly class Provider
{
    public const string WIDEVINE = 'widevine';

    public const string PLAYREADY = 'playready';

    public const string FAIRPLAY = 'fairplay';

    /**
     * W3C Clear Key: the browser takes the key in the open. Development mode
     * only, where it plays a protected video without any DRM account.
     */
    public const string CLEARKEY = 'clearkey';

    /**
     * What each type needs before it can be enabled, by name.
     *
     * @var array<string, array{credentials: list<string>, options: list<string>}>
     */
    public const array NEEDS = [
        self::WIDEVINE => ['credentials' => ['secret', 'iv'], 'options' => ['signer']],
        self::PLAYREADY => ['credentials' => [], 'options' => ['endpoint']],
        self::FAIRPLAY => ['credentials' => ['certificate', 'secret'], 'options' => ['endpoint']],
        self::CLEARKEY => ['credentials' => [], 'options' => []],
    ];

    /**
     * The DRM systems each type licenses.
     *
     * @var array<string, list<string>>
     */
    public const array SYSTEMS = [
        self::WIDEVINE => [Protection::WIDEVINE],
        self::PLAYREADY => [Protection::PLAYREADY],
        self::FAIRPLAY => [Protection::FAIRPLAY],
        self::CLEARKEY => [Protection::CLEARKEY],
    ];

    public function __construct(private Document $document)
    {
    }

    /**
     * Whether a type can be connected on this instance.
     *
     * Clear Key hands keys out to anyone allowed to ask, so it is offered in
     * development mode only. An allowlist, so a stage instance refuses it too.
     */
    public static function allowed(string $type): bool
    {
        if (!isset(self::NEEDS[$type])) {
            return false;
        }

        return $type !== self::CLEARKEY || Http::isDevelopment();
    }

    public function id(): string
    {
        return $this->document->getId();
    }

    public function type(): string
    {
        return (string) $this->document->getAttribute('provider', '');
    }

    public function enabled(): bool
    {
        return (bool) $this->document->getAttribute('enabled', false);
    }

    /**
     * @return list<string>
     */
    public function systems(): array
    {
        return self::SYSTEMS[$this->type()] ?? [];
    }

    /**
     * Names of the credentials and options this provider still lacks to be enabled.
     *
     * @return list<string>
     */
    public function missing(): array
    {
        $needs = self::NEEDS[$this->type()] ?? ['credentials' => [], 'options' => []];
        $missing = [];

        foreach (['credentials', 'options'] as $part) {
            $values = $this->values($part);

            foreach ($needs[$part] as $name) {
                if (($values[$name] ?? '') === '') {
                    $missing[] = $name;
                }
            }
        }

        return $missing;
    }

    /**
     * Whether this provider makes the content keys itself. A PlayReady account
     * given a key seed does: its licence server derives every key from its ID,
     * so a key made anywhere else could not be licensed.
     */
    public function issues(): bool
    {
        return $this->type() === self::PLAYREADY && ($this->values('credentials')['seed'] ?? '') !== '';
    }

    /**
     * Why this provider cannot be enabled beside the ones already enabled, or
     * null when it can. One provider licenses each system, so a request never
     * has two answers, and one at most issues keys, because every system has
     * to license the same key.
     *
     * @param list<Provider> $enabled
     */
    public function conflict(array $enabled): ?string
    {
        foreach ($enabled as $other) {
            if ($other->id() === $this->id()) {
                continue;
            }

            $shared = \array_values(\array_intersect($this->systems(), $other->systems()));

            if ($shared !== []) {
                return 'Provider "' . $other->id() . '" already licenses ' . \implode(', ', $shared) . '.';
            }

            if ($this->issues() && $other->issues()) {
                return 'Provider "' . $other->id() . '" already issues the keys.';
            }
        }

        return null;
    }

    /**
     * The licence policy the provider's options describe, or null to leave it
     * to the provider's own defaults.
     */
    public function policy(): ?Policy
    {
        $duration = (int) ($this->values('options')['duration'] ?? 0);

        return $duration > 0 ? new Policy(duration: $duration) : null;
    }

    /**
     * The library provider this row licenses through.
     *
     * @throws Input When the stored credentials cannot be used.
     */
    public function adapter(Transport $transport): DRM
    {
        $credentials = $this->values('credentials');
        $options = $this->values('options');

        $drm = match ($this->type()) {
            self::WIDEVINE => new Widevine(
                (string) ($options['signer'] ?? ''),
                (string) ($credentials['secret'] ?? ''),
                (string) ($credentials['iv'] ?? ''),
                (string) ($options['endpoint'] ?? Widevine::ENDPOINT),
            ),
            self::PLAYREADY => new PlayReady(
                (string) ($options['endpoint'] ?? ''),
                ($credentials['seed'] ?? '') !== '' ? (string) $credentials['seed'] : null,
            ),
            self::FAIRPLAY => new FairPlay(
                (string) \base64_decode((string) ($credentials['certificate'] ?? ''), true),
                (string) ($options['endpoint'] ?? ''),
                (string) ($credentials['secret'] ?? ''),
            ),
            self::CLEARKEY => new ClearKey(),
            default => throw new Input('Unknown video provider type "' . $this->type() . '"'),
        };

        $drm->setTransport($transport);

        return $drm;
    }

    /**
     * @return array<string, mixed>
     */
    private function values(string $part): array
    {
        $values = $this->document->getAttribute($part, []);

        return \is_array($values) ? $values : [];
    }
}
