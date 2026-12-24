<?php

declare(strict_types=1);

namespace Utopia\Auth\Passkeys;

use CBOR\Decoder;
use CBOR\Normalizable;
use CBOR\StringStream;
use Cose\Algorithm\Manager;
use Cose\Algorithm\Signature\Signature;
use Cose\Key\AkpKey;
use Cose\Key\Key;
use Symfony\Component\Serializer\Encoder\JsonEncode;
use Symfony\Component\Serializer\Normalizer\AbstractObjectNormalizer;
use Symfony\Component\Serializer\SerializerInterface;
use Webauthn\AttestationStatement\AttestationStatementSupportManager;
use Webauthn\AuthenticatorAssertionResponse;
use Webauthn\AuthenticatorAssertionResponseValidator;
use Webauthn\AuthenticatorAttestationResponse;
use Webauthn\AuthenticatorAttestationResponseValidator;
use Webauthn\AuthenticatorSelectionCriteria;
use Webauthn\CeremonyStep\CeremonyStepManagerFactory;
use Webauthn\CredentialRecord;
use Webauthn\Denormalizer\WebauthnSerializerFactory;
use Webauthn\PublicKeyCredential;
use Webauthn\PublicKeyCredentialCreationOptions;
use Webauthn\PublicKeyCredentialDescriptor;
use Webauthn\PublicKeyCredentialParameters;
use Webauthn\PublicKeyCredentialRequestOptions;
use Webauthn\PublicKeyCredentialRpEntity;
use Webauthn\PublicKeyCredentialUserEntity;
use Webauthn\U2FPublicKey;

/**
 * WebAuthn registration and sign-in for one relying party: discoverable credentials, required user
 * verification and no attestation. Everything crossing this interface is plain arrays and strings.
 */
class Ceremony
{
    /**
     * Seconds a ceremony stays valid, the WebAuthn Level 3 recommended default.
     */
    public const int TIMEOUT = 300;

    /** @var array<Algorithm> */
    public readonly array $algorithms;

    private readonly SerializerInterface $serializer;

    private readonly CeremonyStepManagerFactory $steps;

    /**
     * @param array<Algorithm>|null $algorithms offered at registration, most preferred first
     */
    public function __construct(
        public readonly RelyingParty $relyingParty,
        ?array $algorithms = null,
    ) {
        $supported = \array_filter(Algorithm::cases(), fn (Algorithm $algorithm): bool => $algorithm->isSupported());
        $algorithms ??= \array_values($supported);

        // An empty list would let the library fall back to its own defaults
        if ($algorithms === []) {
            throw new \InvalidArgumentException('At least one algorithm is required.');
        }

        foreach ($algorithms as $algorithm) {
            if (!\in_array($algorithm, $supported, true)) {
                throw new \InvalidArgumentException($algorithm->name . ' is unavailable on this platform.');
            }
        }

        $this->algorithms = $algorithms;

        $attestation = new AttestationStatementSupportManager();

        $this->serializer = new WebauthnSerializerFactory($attestation)->create();

        $this->steps = new CeremonyStepManagerFactory();
        $this->steps->setAttestationStatementSupportManager($attestation);
        $this->steps->setCounterChecker(new Counter());
        // Verify every supported algorithm so dropping one from the offered list doesn't lock out existing passkeys
        $this->steps->setAlgorithmManager(Manager::create()->add(...\array_map(
            fn (Algorithm $algorithm): Signature => $algorithm->getSignature(),
            $supported,
        )));
    }

    /**
     * Start registering a passkey. Pass the user's existing records so the authenticator skips
     * credentials it already holds and reuses the same user handle.
     *
     * @param array<array<mixed>> $records records of the user's existing passkeys
     * @throws Exception
     */
    public function register(string $name, string $displayName, array $records = []): Challenge
    {
        $existing = \array_map($this->decodeRecord(...), $records);
        $userHandle = ($existing[0] ?? null)->userHandle ?? \random_bytes(32);

        return $this->start(PublicKeyCredentialCreationOptions::create(
            rp: PublicKeyCredentialRpEntity::create($this->relyingParty->name, $this->relyingParty->id),
            user: PublicKeyCredentialUserEntity::create($name, $userHandle, $displayName),
            challenge: \random_bytes(32),
            pubKeyCredParams: \array_map(
                fn (Algorithm $algorithm): PublicKeyCredentialParameters => PublicKeyCredentialParameters::createPk($algorithm->value),
                $this->algorithms,
            ),
            authenticatorSelection: AuthenticatorSelectionCriteria::create(
                userVerification: AuthenticatorSelectionCriteria::USER_VERIFICATION_REQUIREMENT_REQUIRED,
                residentKey: AuthenticatorSelectionCriteria::RESIDENT_KEY_REQUIREMENT_REQUIRED,
            ),
            attestation: PublicKeyCredentialCreationOptions::ATTESTATION_CONVEYANCE_PREFERENCE_NONE,
            excludeCredentials: \array_map(
                fn (CredentialRecord $record): PublicKeyCredentialDescriptor => $record->getPublicKeyCredentialDescriptor(),
                $existing,
            ),
            timeout: self::TIMEOUT * 1000,
        ));
    }

    /**
     * @param string $state from the challenge returned by register()
     * @param array<mixed> $credential result of PublicKeyCredential.toJSON() in the browser
     * @throws Exception
     */
    public function verifyRegistration(string $state, array $credential): Credential
    {
        $options = $this->decode($state, PublicKeyCredentialCreationOptions::class);
        $response = $this->decodeCredential($credential)->response;
        if (!$response instanceof AuthenticatorAttestationResponse) {
            throw new Exception('Expected an attestation response.');
        }

        $this->assertSameOrigin($response);
        $this->steps->setAllowedOrigins($this->getAllowedOrigins($response->clientDataJSON->origin));

        return $this->toCredential($this->guard(fn (): CredentialRecord => AuthenticatorAttestationResponseValidator::create($this->steps->creationCeremony())
            ->check($response, $options, $this->relyingParty->id)));
    }

    /**
     * Start a usernameless sign-in: the user picks any of their passkeys for this relying party.
     */
    public function authenticate(): Challenge
    {
        return $this->start(PublicKeyCredentialRequestOptions::create(
            challenge: \random_bytes(32),
            rpId: $this->relyingParty->id,
            userVerification: PublicKeyCredentialRequestOptions::USER_VERIFICATION_REQUIREMENT_REQUIRED,
            timeout: self::TIMEOUT * 1000,
        ));
    }

    /**
     * The identifier of the passkey a sign-in credential claims to be, to look up its stored record.
     *
     * @param array<mixed> $credential
     * @throws Exception
     */
    public function identify(array $credential): string
    {
        return $this->getIdentifier($this->decodeCredential($credential)->rawId);
    }

    /**
     * @param string $state from the challenge returned by authenticate()
     * @param array<mixed> $credential result of PublicKeyCredential.toJSON() in the browser
     * @param array<mixed> $record stored record of the passkey identify() pointed to
     * @return Credential with the record updated (counter, backup state) to store back
     * @throws Exception
     */
    public function verifyAuthentication(string $state, array $credential, array $record): Credential
    {
        $options = $this->decode($state, PublicKeyCredentialRequestOptions::class);
        $response = $this->decodeCredential($credential)->response;
        if (!$response instanceof AuthenticatorAssertionResponse) {
            throw new Exception('Expected an assertion response.');
        }

        $this->assertSameOrigin($response);
        $this->steps->setAllowedOrigins($this->getAllowedOrigins($response->clientDataJSON->origin));

        $stored = $this->decodeRecord($record);
        $backupEligible = $stored->backupEligible;

        $verified = $this->guard(fn (): CredentialRecord => AuthenticatorAssertionResponseValidator::create($this->steps->requestCeremony())
            ->check($stored, $response, $options, $this->relyingParty->id, $stored->userHandle));

        // Eligibility is fixed at creation; a change means a different authenticator is answering
        if ($backupEligible !== null && $verified->backupEligible !== $backupEligible) {
            throw new Exception('Backup eligibility changed.');
        }

        return $this->toCredential($verified);
    }

    private function start(PublicKeyCredentialCreationOptions|PublicKeyCredentialRequestOptions $options): Challenge
    {
        $state = $this->serializer->serialize($options, 'json', [
            AbstractObjectNormalizer::SKIP_NULL_VALUES => true,
            JsonEncode::OPTIONS => JSON_THROW_ON_ERROR,
        ]);

        $options = $this->toArray($state);

        // The library drops empty transports, but some clients (Flutter passkeys) require the key
        foreach (['excludeCredentials', 'allowCredentials'] as $key) {
            if (\is_array($options[$key] ?? null)) {
                $options[$key] = \array_map(
                    fn (mixed $descriptor): mixed => \is_array($descriptor) ? $descriptor + ['transports' => []] : $descriptor,
                    $options[$key],
                );
            }
        }

        return new Challenge($options, $state);
    }

    /**
     * @template T of object
     * @param class-string<T> $type
     * @return T
     * @throws Exception
     */
    private function decode(string $json, string $type): object
    {
        try {
            return $this->serializer->deserialize($json, $type, 'json');
        } catch (\Throwable $throwable) {
            throw new Exception('Invalid ceremony state.', $throwable->getCode(), previous: $throwable);
        }
    }

    /**
     * @param array<mixed> $credential
     * @throws Exception
     */
    private function decodeCredential(array $credential): PublicKeyCredential
    {
        foreach (['id', 'rawId', 'type'] as $key) {
            if (!\is_string($credential[$key] ?? null)) {
                throw new Exception('Invalid credential: missing "' . $key . '".');
            }
        }

        if (!\is_array($credential['response'] ?? null)) {
            throw new Exception('Invalid credential: missing "response".');
        }

        try {
            return $this->serializer->deserialize(\json_encode($credential, JSON_THROW_ON_ERROR), PublicKeyCredential::class, 'json');
        } catch (\Throwable $throwable) {
            throw new Exception('Invalid credential: ' . $throwable->getMessage(), $throwable->getCode(), previous: $throwable);
        }
    }

    /**
     * @param array<mixed> $record
     * @throws Exception
     */
    private function decodeRecord(array $record): CredentialRecord
    {
        try {
            return $this->serializer->deserialize(\json_encode($record, JSON_THROW_ON_ERROR), CredentialRecord::class, 'json');
        } catch (\Throwable $throwable) {
            throw new Exception('Invalid credential record.', $throwable->getCode(), previous: $throwable);
        }
    }

    private function toCredential(CredentialRecord $record): Credential
    {
        return new Credential(
            $this->getIdentifier($record->publicKeyCredentialId),
            $this->toArray($this->serializer->serialize($record, 'json')),
            $this->getAlgorithm($record->credentialPublicKey),
        );
    }

    /**
     * The algorithm a COSE public key declares.
     */
    private function getAlgorithm(string $publicKey): Algorithm
    {
        if (U2FPublicKey::isU2FKey($publicKey)) {
            $publicKey = U2FPublicKey::convertToCoseKey($publicKey);
        }

        $decoded = Decoder::create()->decode(new StringStream($publicKey));
        $data = $decoded instanceof Normalizable ? $decoded->normalize() : null;
        if (!\is_array($data)) {
            throw new Exception('Invalid credential public key.');
        }

        /** @var array<int|string, mixed> $data */
        $key = Key::create($data);
        $algorithm = Algorithm::from($key->alg());

        // TODO: Remove this check once our minimum webauthn-lib version includes web-auth/webauthn-framework#1058.
        if (\in_array($algorithm, [Algorithm::MLDSA44, Algorithm::MLDSA65, Algorithm::MLDSA87], true)) {
            try {
                AkpKey::create($data);
            } catch (\InvalidArgumentException $exception) {
                throw new Exception('Invalid ML-DSA public key.', $exception->getCode(), previous: $exception);
            }
        } elseif (\in_array($key->type(), [7, '7', 'AKP'], true)) {
            throw new Exception('Invalid algorithm for an AKP public key.');
        }

        return $algorithm;
    }

    /**
     * @return array<mixed>
     */
    private function toArray(string $json): array
    {
        $value = \json_decode($json, true, flags: JSON_THROW_ON_ERROR);
        if (!\is_array($value)) {
            throw new \UnexpectedValueException('Expected a JSON object.');
        }

        return $value;
    }

    /**
     * Malformed input can surface as CBOR, COSE or assertion errors; report every failure the same way.
     *
     * @param callable(): CredentialRecord $check
     * @throws Exception
     */
    private function guard(callable $check): CredentialRecord
    {
        try {
            return $check();
        } catch (\Throwable $throwable) {
            throw new Exception('Credential verification failed: ' . $throwable->getMessage(), $throwable->getCode(), previous: $throwable);
        }
    }

    /**
     * Embedded (iframe) ceremonies would let another site phish for assertions.
     *
     * @throws Exception
     */
    private function assertSameOrigin(AuthenticatorAttestationResponse|AuthenticatorAssertionResponse $response): void
    {
        if ($response->clientDataJSON->crossOrigin || $response->clientDataJSON->topOrigin !== null) {
            throw new Exception('Cross-origin ceremonies are not allowed.');
        }
    }

    /**
     * The exact origins to check a response against. A portless localhost origin allows any port, since
     * development servers pick their own, and a wildcard origin such as `https://*.example.com` allows any
     * subdomain on the default port.
     *
     * @return array<string>
     * @throws Exception when no origin can match
     */
    private function getAllowedOrigins(string $origin): array
    {
        $parts = \parse_url($origin);
        $plain = \is_array($parts)
            && isset($parts['scheme'], $parts['host'])
            && !isset($parts['path'])
            && !isset($parts['query'])
            && !isset($parts['fragment'])
            && !isset($parts['user']);

        $origins = [];
        foreach ($this->relyingParty->origins as $allowed) {
            $wildcard = ($parts['scheme'] ?? '') . '://*';
            if (!\str_contains($allowed, '*')) {
                $origins[] = $allowed;
            } elseif ($plain && !isset($parts['port']) && \str_starts_with($allowed, $wildcard . '.') && \str_ends_with($parts['host'], \substr($allowed, \strlen($wildcard)))) {
                $origins[] = $origin;
            }
        }

        if (
            $plain
            && isset($parts['port'])
            && $this->relyingParty->id === Origin::LOCALHOST
            && $parts['host'] === Origin::LOCALHOST
            && \in_array($parts['scheme'] . '://' . Origin::LOCALHOST, $origins, true)
        ) {
            $origins[] = $origin;
        }

        // An empty list would let the library fall back to matching the RP ID alone
        if ($origins === []) {
            throw new Exception('Origin "' . $origin . '" is not allowed.');
        }

        return \array_values(\array_unique($origins));
    }

    private function getIdentifier(string $credentialId): string
    {
        return \hash('sha256', $credentialId);
    }
}
