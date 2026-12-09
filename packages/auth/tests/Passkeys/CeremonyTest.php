<?php

declare(strict_types=1);

namespace Utopia\Auth\Tests\Passkeys;

use CBOR\ByteStringObject;
use CBOR\MapObject;
use CBOR\NegativeIntegerObject;
use CBOR\UnsignedIntegerObject;
use Cose\Key\Key;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use Utopia\Auth\Passkeys\Algorithm;
use Utopia\Auth\Passkeys\Ceremony;
use Utopia\Auth\Passkeys\Credential;
use Utopia\Auth\Passkeys\Exception;
use Utopia\Auth\Passkeys\RelyingParty;

final class CeremonyTest extends TestCase
{
    private const string ORIGIN = 'http://localhost:3000';

    private const string RFC_ML_DSA_44_PUBLIC_KEY = 'unH59k4RuutY-pxvu24U5h8YZD2rSVtHU5qRZsoBmBMcRPgmu9VuNOVdteXi1zNIXjnqJg_GAAxepLqA00Vc3lO0bzRIKu39VFD8Lhuk8l0V-cFEJC-zm7UihxiQMMUEmOFxe3x1ixkKZ0jqmqP3rKryx8tSbtcXyfea64QhT6XNje2SoMP6FViBDxLHBQo2dwjRls0k5a-XSQSu2OTOiHLoaWsLe8pQ5FLNfTDqmkrawDEdZyxr3oSWJAsHQxRjcIiVzZuvwxYy1zl2STiP2vy_fTBaPemkleynQzqPg7oPCyXEE8bjnJbrfWkbNNN8438e6tHPIX4l7zTuzz98YPhLjt_d6EBdT4MldsYe-Y4KLyjaGHcAlTkk9oa5RhRwW89T0z_t1DSO3dvfKLUGXh8gd1BD6Fz5MfgpF5NjoafnQEqDjsAAhrCXY4b-Y3yYJEdX4_dp3dRGdHG_rWcPmgX4JG7lCnser4f8QGnDriqiAzJYEXeS8LzUngg_0bx0lqv_KcyU5IaLISFO0xZSU5mmEPvdSoDnyAcV8pV44qhLtAvd29n0ehG259oRihtljTWeiu9V60a1N2tbZVl5mEqSK-6_xZvNYA1TCdzNctvweH24unV7U3wer9XA9Q6kvJWDVJ4oKaQsKMrCSMlteBJMRxWbGK7ddUq6F7GdQw-3j2M-qdJvVKm9UPjY9rc1lPgol25-oJxTu7nxGlbJUH-4m5pevAN6NyZ6lfhbjWTKlxkrEKZvQXs_Yf6cpXEwpI_ZJeriq1UC1XHIpRkDwdOY9MH3an4RdDl2r9vGl_IwlKPNdh_5aF3jLgn7PCit1FNJAwC8fIncAXgAlgcXIpRXdfJk4bBiO89GGccSyDh2EgXYdpG3XvNgGWy7npuSoNTE7WIyblAk13UQuO4sdCbMIuriCdyfE73mvwj15xgb07RZRQtFGlFTmnFcIdZ90zDrWXDbANntv7KCKwNvoTuv64bY3HiGbj-NQ-U9eMylWVpvr4hrXcES8c9K3PqHWADZC0iIOvlzFv4VBoc_wVflcOrL_SIoaNFCNBAZZq-2v5lAgpJTqVOtqJ_HVraoSfcKy5g45p-qULunXj6Jwq21fobQiKubBKKOZwcJFyJD7F4ACKXOrz-HIvSHMCWW_9dVrRuCpJw0s0aVFbRqopDNhu446nqb4_EDYQM1tTHMozPd_jKxRRD0sH75X8ZoToxFSpLBDbtdWcenxj-zBf6IGWfZnmaetjKEBYJWC7QDQx1A91pJVJCEgieCkoIfTqkeQuePpIyu48g2FG3P1zjRF-kumhUTfSjo5qS0YiZQy0E1BMs6M11EvuxXRsHClLHoy5nLYI2Sj4zjVjYyxSHyPRPGGo9hwB34yWxzYNtPPGiqXS_dNCpi_zRZwRY4lCGrQ-hYTEWIK1Dm5OlttvC4_eiQ1dv63NiGkLRJ5kJA3bICN0fzCDY-MBqnd1cWn8YVBijVkgtaoascjL9EywDgJdeHnXK0eeOvUxHHhXJVkNqcibn8O4RQdpVU60TSA-uiu675ytIjcBHC6kTv8A8pmkj_4oypPd-F92YIJC741swkYQoeIHj8rE-ThcMUkF7KqC5VORbZTRp8HsZSqgiJcIPaouuxd1-8Rxrid3fXkE6p8bkrysPYoxWEJgh7ZFsRCPDWX-yTeJwFN0PKFP1j0F6YtlLfK5wv-c4F8ZQHA_-yc_gODicy7KmWDZgbTP07e7gEWzw4MFRrndjbDQ';

    private Ceremony $ceremony;

    protected function setUp(): void
    {
        $this->ceremony = new Ceremony(new RelyingParty('localhost', 'Test', [self::ORIGIN]));
    }

    #[DataProvider('vectors')]
    public function testMlDsaVector(int $id, string $publicKey, string $message, string $signature, bool $valid): void
    {
        $algorithm = Algorithm::from($id);
        if (!$algorithm->isSupported()) {
            self::markTestSkipped('ML-DSA provider unavailable');
        }

        $key = Key::create([1 => 7, 3 => $id, -1 => Authenticator::decode($publicKey)]);
        self::assertSame($valid, $algorithm->getSignature()->verify(Authenticator::decode($message), $key, Authenticator::decode($signature)));
    }

    /** @return \Generator<string, array{string, bool}> */
    public static function mlDsaCeremonies(): \Generator
    {
        yield 'valid' => ['valid', false];
        yield 'tampered signature' => ['signature', false];

        foreach ([
            'AKP declaring ES256' => 'es256',
            'AKP declaring RS256' => 'rs256',
            'EC2 declaring ML-DSA' => 'ec2',
            'ML-DSA-44 key declaring ML-DSA-65' => 'set',
            'short ML-DSA key' => 'length',
        ] as $description => $case) {
            yield $description => [$case, false];
            yield 'registration: ' . $description => [$case, true];
        }
    }

    #[DataProvider('mlDsaCeremonies')]
    public function testMlDsaCeremony(string $case, bool $registrationOnly): void
    {
        $algorithm = Algorithm::from(-48);
        if (!$algorithm->isSupported()) {
            self::markTestSkipped('ML-DSA provider unavailable');
        }

        $registration = $this->ceremony->register('user@example.com', 'User');
        $authenticator = new Authenticator();
        $publicKey = Authenticator::decode(self::RFC_ML_DSA_44_PUBLIC_KEY);
        $key = MapObject::create()
            ->add(UnsignedIntegerObject::create(1), UnsignedIntegerObject::create(7))
            ->add(UnsignedIntegerObject::create(3), NegativeIntegerObject::create(-48))
            ->add(NegativeIntegerObject::create(-1), ByteStringObject::create($publicKey));
        $attestation = $authenticator->register($registration->options, self::ORIGIN, publicKey: $key);
        $credential = $this->ceremony->verifyRegistration($registration->state, $attestation);
        self::assertSame($algorithm, $credential->algorithm);

        // Replay an independent signature with the challenge it was made for.
        // dilithium-py 1.4.0: ML_DSA_44.key_derive(bytes(32)), then
        // sign(sk, authenticatorData + sha256(clientDataJSON).digest(), deterministic=True).
        $options = $this->ceremony->authenticate()->options;
        $options['challenge'] = 'AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8';
        $signature = Authenticator::decode('qELThwSTLC6qc8MhEsNoAZ0caRkgotdT0mxM53NmXmj2Bxs1yRJ9yKmgCoq06voWIv4Fezq-XCsVBAqb0NSMBScscKMuAszsvznwjyjdfaea7WF44wrqfe2CEpfHwY-nfsplK7gF5dQ5DVSvmWSgN8e6SRfzzeFiy00Xn3om3lqRuAXW5pFool7C5SnJ24cvZi60FPz-cpIheMS0CvNJGPfnHsvGvI3qWKJez9uk1L7YpFat5s1Eqrgb8WaZ0MheXqocNC6AbUgoSiILQz8U-O7iXhGuKbW5v0lFebjBTUxnYfeSAxbuDpc4k2FQrlaUTDFqfKmDRBqVZmBCtzY0-uzRqfY74qXmxEVQLM1w2aON6c_KXLjycFrlN5wZYarZ_SHqXXSCkz1yhHKcMjXePmLNSau22dB_tiUriwZykN_N9A3kj200sSj2gLTFCqEUs-pkJiYITxVVgixiggHp9R8lXUCgzotwIICuKLEb6_uWaUn0P2PP5by_WL4wXCLLxvEdIV-SunYGjWNXtktc4R5thYzcUSLf38bYzhDUhubekkR1kvhlj0ykKRjYiaFYP9t3trVe4VTs4X0HFkzEj4713vCbKwLrZ-VGURxYxD3WrHC_51RbLratPVl0fm1kAHftJTBioAMX9pEFlPqmy3QpsF8hQHdafU5MYVUK9JgGuykJNltsXo2c9cCXrUpy1QsZJMHlsZ1msOIxk5eJodqwSlQfmyJadYWTAzY3Hmak36cQLDKZwPTD71-NPR_sn0eILo71S6fvjLlHurbqs110S2PHnPwSqh0doNCxjZ4RmYohHPDbfxLowoKZftKEvMtZwj2KCFv7RT-eZzzCODsWuCO4o6y8_7xepQJ8zRek2BTZfHcohkkVzxQm-CM518d_1nZKwJP9xxTpF0WWXrfZ1CvLYJW6556t1INTMkxNKG3X-FHuSHwBd3WnGddeQ6FkOjQWbPEsDGib-mhMYOSfKNOqV6LDoV1OxxC_3u9aKBXlgt7hpSX2QbIycQlzc40x7zH9T4ymNzB6bAxz7l_jpzlmNazniW5mPpZR98Uv2uzh38Pg5QS6EEMnQ4qbiZx4zl9q16iRZA_NjOaO7-xlCOoaVr2pq9DPdluotIerSPvCwJIeo3VYH34Rpd3ppmYhl1Yqh-yBfh81pyy0dE-IvwM-OybhKbPHFnRH_wllD8g-Yor7SN9WzoCdZAVCWvCoUaC85aTUNP8XKN1-WU2Vgipl5DflX6pYpPz0ePnrQbsNcGf0CgAARMZTRO0F72KpHWYCys2G2dBzYsKYlt4oFCR1VRexOrXUfjF8yPJh3L1aBCP1YDC4k_AOQov0T8j-Tedgis4iBFbAx-BAAcT5JtLmaaeRJ0czEuuG_WyY8wd_Aizq3ubfSVPYRHwP--PwtWJGhDVKse23LjXYj8s9dMKen7uYlUJQI8ong8ktzZRtibHn0T0SFSk9prFoWq7dlsk-XnHCdrxA5yyfToJIJxBnEozCu1Y1qh1KzkmheK1M--WExf5VrAOH6BIbh8UsaOUX3G6o5t74EU6ms7FKaLjhCLHtARxtfoXbzTWmEG794Egh-LJazh1BviK3xVtrcQDmhJddivZtGIKQFNlte5ngTwkOquwOcxiqUdY7OwNQLnA1k6IrAkcof0AHz4WFtH2iahDEcI04HpLm4ywXLaMCHjNfu2kwXjvl_O5abhuGDLIab7k0sEZjDXrpF5hkh2OESUSziVyqvBHFQ2iSD9sMnZEE7Kr0z3wk9wJkIlOEHnnRaDHIJx9eEZlEg5IU3CmIu_25cTJTbG_xGrdWPksEA78ndNtI12HoQHOa3s0zU9JMM5SroZ4fp39W-hure4Ku17IfJJtFGJ8a9SBjV_aFhHFxp-yvBmacUBqaa8vFR83WXmuTk58-6aSJoSysoLGwSQJi1lrevnd9_TPlxhtmYspNWtIWcWVr99xxoF3T3rXGBpUc42zjbVqvase64bTuoj6S1lO6nmvlW2zEezTvzt4f-GzI8Y0mjiAT1OqHklsnKZf3aGM-Kj_StH1lqyh_7sq2kUUZ07XGIwRCOiB0xY99mt3ROzSgg5CsJkUPejFyGVCtaTx-obx7yiaaCrhnUh_V41TavheRjGGrMefHEBkMW7OD4Jq5LBapk2hEr0oHuYZqwDy8VKLBYgGRBhngzOY4dtI7pg5xLtUN-pM0pIqgF155fZXIOi53dqC6ubfrj-rWqQ9DIr3OWYCaYkB_1TtnHS7-2MIRiPX84LBqRKv6V5uXX9R5Fje_om1u6FPPRU7zGaZqOTRM2GEliSLTAPrH6CS5rG7azkLC5ys6jgq3ZOdIfALuxfq2wfkkTWNLn6OyFADHUacRlIk2Gha_ntX32QPXQYPBZHx8qNLi1jmoNpdO4EtDLPn7d5VhzTpBa5hcVy-JOpakF15Cnk-GKwwRHmxKU2jl3zJ6PK5clR7ttv_tsbRglWhpABj6mhH0tTn1LKaVXOaXf_Pma1e_7S8rZTkj3-8oe5jM3fgfQcletYttdY4_c1G4QxNLsKD9u9OxRBjeXUL-oD8bMVY6IO7NSpwRVQT4cBgyonMIViAF2LFASPtoGwwTVymnn3H4zwymUiKLFJZRIz5VhYG5cMjdbi0F-yk5zsZ7AV6K642YrSGy6zKE51AzDM_N_OUpvsHsYA0xaMUqupVIlqlwhNs2axthnsdipk3QiDplLi-SR19lfh72T2SXg6sIwa1TJGPd9aJR3Y4syBY5hXoZTGtXougtLDEcjHBQR25YK1uTX6DpKV4XJsPXKRihcNx4cO2_K2561ih_2ABacrzNYeo2TdeG0IL1B2O2iMM8D0eyH4dAPhEtka4qRpNNSEkvboGZiLokmNb7sYBU1Tr7Z6pINXI8KrCoLC9vE1BS5RhQG3QqDIn7bXE9gOkQspGrfDTSMBkzXtUSn05FJ73PhbuiRU9zsbxzRCdO1OfkhvG3bL4nyTkmaA8ezo0HFGM0N1QeBiOUcFKicXGN2zv76-Rpzs6PSjta67Zxenk5AkUhm_ndINrzPUfLY07DEORsKxO0KUbeuDGDtGwxIsI4n8_Z9yXMU2ebY9oK_p22tfRiA9F9NVIud3oTFScqN01ag5-grrK6xsrl6esAAw0PERgoOURqbXR7lqOvsrTg5Ov9ABdARlJZYGWcrrnU2xwvMTk-anF-ia2ws7zNAAAAAAAAAAAAAAAAABIoNUM');
        $assertion = $authenticator->authenticate($options, self::ORIGIN, signature: $signature);
        $state = \json_encode($options, JSON_THROW_ON_ERROR);
        $record = $credential->record;
        $verified = $this->ceremony->verifyAuthentication($state, $assertion, $record);
        self::assertSame($credential->identifier, $verified->identifier);
        self::assertSame(1, $verified->record['counter']);
        if ($case === 'valid') {
            return;
        }

        if ($case === 'signature') {
            $signature[0] = $signature[0] ^ "\x01";
            $assertion['response']['signature'] = Authenticator::encode($signature);
        }

        if ($case === 'ec2') {
            $key = MapObject::create()
                ->add(UnsignedIntegerObject::create(1), UnsignedIntegerObject::create(2))
                ->add(UnsignedIntegerObject::create(3), NegativeIntegerObject::create(-48))
                ->add(NegativeIntegerObject::create(-1), UnsignedIntegerObject::create(1))
                ->add(NegativeIntegerObject::create(-2), ByteStringObject::create(\pack('H*', '6b17d1f2e12c4247f8bce6e563a440f277037d812deb33a0f4a13945d898c296')))
                ->add(NegativeIntegerObject::create(-3), ByteStringObject::create(\pack('H*', '4fe342e2fe1a7f9b8ee7eb4a7c0f9e162bce33576b315ececbb6406837bf51f5')));
        } elseif (\in_array($case, ['es256', 'rs256', 'set', 'length'], true)) {
            $id = match ($case) {
                'es256' => -7,
                'rs256' => -257,
                'set' => -49,
                default => -48,
            };
            $key = MapObject::create()
                ->add(UnsignedIntegerObject::create(1), UnsignedIntegerObject::create(7))
                ->add(UnsignedIntegerObject::create(3), NegativeIntegerObject::create($id))
                ->add(NegativeIntegerObject::create(-1), ByteStringObject::create($case === 'length' ? \substr($publicKey, 1) : $publicKey));
        }

        if ($registrationOnly) {
            $attestation = $authenticator->register($registration->options, self::ORIGIN, publicKey: $key);
            $this->expectException(Exception::class);
            $this->ceremony->verifyRegistration($registration->state, $attestation);
            return;
        }

        if ($case === 'es256') {
            // ES256 accepts a raw 64-byte signature. Reach its key check through the wire decoder.
            $assertion['response']['signature'] = Authenticator::encode(\str_repeat("\0", 64));
        }

        $record['credentialPublicKey'] = Authenticator::encode((string) $key);
        $this->expectException(Exception::class);
        $this->expectExceptionMessage('Credential verification failed:');
        $this->ceremony->verifyAuthentication($state, $assertion, $record);
    }

    public function testRegistrationOptions(): void
    {
        $options = $this->ceremony->register('user@example.com', 'User')->options;

        $this->assertSame('localhost', Authenticator::string($options, 'rp', 'id'));
        $this->assertSame('user@example.com', Authenticator::string($options, 'user', 'name'));
        $this->assertSame('required', Authenticator::string($options, 'authenticatorSelection', 'residentKey'));
        $this->assertSame('required', Authenticator::string($options, 'authenticatorSelection', 'userVerification'));
        $this->assertSame('none', Authenticator::string($options, 'attestation'));
        $expected = Algorithm::MLDSA44->isSupported() ? [-50, -49, -48, -7, -257] : [-7, -257];
        $this->assertSame(\array_map(fn (int $id): array => ['type' => 'public-key', 'alg' => $id], $expected), $options['pubKeyCredParams']);

        $ceremony = new Ceremony(new RelyingParty('localhost', 'Test', [self::ORIGIN]), [Algorithm::RS256]);
        $this->assertSame([['type' => 'public-key', 'alg' => -257]], $ceremony->register('user@example.com', 'User')->options['pubKeyCredParams']);
    }

    public function testExistingPasskeysAreExcludedAndShareTheUserHandle(): void
    {
        $authenticator = new Authenticator();
        $first = $this->register($authenticator);

        $options = $this->ceremony->register('user@example.com', 'User', [$first->record])->options;

        $this->assertSame([['type' => 'public-key', 'id' => Authenticator::encode($authenticator->credentialId), 'transports' => ['internal']]], $options['excludeCredentials']);
        $this->assertSame(Authenticator::encode($authenticator->userHandle), Authenticator::string($options, 'user', 'id'));
    }

    public function testExcludedPasskeyWithoutTransportsSendsEmptyTransports(): void
    {
        $authenticator = new Authenticator();
        $record = $this->register($authenticator)->record;
        $record['transports'] = [];

        $options = $this->ceremony->register('user@example.com', 'User', [$record])->options;

        $this->assertSame([['type' => 'public-key', 'id' => Authenticator::encode($authenticator->credentialId), 'transports' => []]], $options['excludeCredentials']);
    }

    public function testRegisterAndSignIn(): void
    {
        $authenticator = new Authenticator();
        $registered = $this->register($authenticator);

        $signedIn = $this->signIn($authenticator, $registered);
        $this->assertSame($registered->identifier, $signedIn->identifier);
        $this->assertSame(Algorithm::ES256, $registered->algorithm);
        $this->assertSame(Algorithm::ES256, $signedIn->algorithm);


        $rsa = new Authenticator(algorithm: Algorithm::RS256);
        $registered = $this->register($rsa);
        $this->assertSame(Algorithm::RS256, $registered->algorithm);

        // Passkeys keep signing in after their algorithm stops being offered
        $narrowed = new Ceremony(new RelyingParty('localhost', 'Test', [self::ORIGIN]), [Algorithm::ES256]);
        $challenge = $narrowed->authenticate();
        $signedIn = $narrowed->verifyAuthentication($challenge->state, $rsa->authenticate($challenge->options, self::ORIGIN), $registered->record);
        $this->assertSame($registered->identifier, $signedIn->identifier);
        $this->assertSame(Algorithm::RS256, $signedIn->algorithm);

        // but new passkeys must use an offered one
        $offered = $narrowed->register('user@example.com', 'User');
        $this->expectException(Exception::class);
        $narrowed->verifyRegistration($offered->state, new Authenticator(algorithm: Algorithm::RS256)->register($offered->options, self::ORIGIN));
    }

    public function testIdentifyMatchesTheRegisteredPasskey(): void
    {
        $authenticator = new Authenticator();
        $registered = $this->register($authenticator);

        $challenge = $this->ceremony->authenticate();
        $this->assertSame($registered->identifier, $this->ceremony->identify($authenticator->authenticate($challenge->options, self::ORIGIN)));
    }

    public function testRecordSurvivesStorage(): void
    {
        $authenticator = new Authenticator();
        $registered = $this->register($authenticator);
        $stored = \json_decode(\json_encode($registered->record, JSON_THROW_ON_ERROR), true, flags: JSON_THROW_ON_ERROR);
        $this->assertIsArray($stored);

        $this->assertSame($registered->identifier, $this->signIn($authenticator, new Credential($registered->identifier, $stored))->identifier);
    }

    public function testSyncedPasskeyAllowsNonIncreasingCounter(): void
    {
        $authenticator = new Authenticator(backupEligible: true);
        $credential = $this->signIn($authenticator, $this->register($authenticator));

        $authenticator->counter = 0;
        $this->assertSame($credential->identifier, $this->signIn($authenticator, $credential)->identifier);
    }

    public function testDeviceBoundPasskeyRejectsNonIncreasingCounter(): void
    {
        $authenticator = new Authenticator(backupEligible: false);
        $credential = $this->signIn($authenticator, $this->register($authenticator));

        $authenticator->counter = 0;
        $this->expectException(Exception::class);
        $this->signIn($authenticator, $credential);
    }

    public function testDeviceBoundPasskeyWithoutCounterSignsIn(): void
    {
        // Some authenticators never implement a counter and always report zero
        $authenticator = new Authenticator(backupEligible: false);
        $credential = $this->register($authenticator);

        for ($i = 0; $i < 2; $i++) {
            $authenticator->counter = -1;
            $credential = $this->signIn($authenticator, $credential);
            $this->assertNotEmpty($credential->identifier);
        }
    }

    public function testBackupEligibilityCannotChange(): void
    {
        $authenticator = new Authenticator(backupEligible: false);
        $credential = $this->register($authenticator);

        $authenticator->backupEligible = true;
        $this->expectException(Exception::class);
        $this->signIn($authenticator, $credential);
    }

    /**
     * @return array<string, array{callable(Authenticator, array<mixed>): array<string, mixed>}>
     */
    public static function invalidRegistrations(): array
    {
        return [
            'wrong origin' => [fn (Authenticator $a, array $o): array => $a->register($o, 'http://localhost:4000')],
            'subdomain origin' => [fn (Authenticator $a, array $o): array => $a->register($o, 'http://evil.localhost:3000')],
            'wrong rp id' => [fn (Authenticator $a, array $o): array => $a->register($o, self::ORIGIN, 'example.com')],
            'other challenge' => [fn (Authenticator $a, array $o): array => $a->register(['challenge' => Authenticator::encode(\random_bytes(32))] + $o, self::ORIGIN)],
            'no user verification' => [function (Authenticator $a, array $o): array {
                $a->userVerified = false;
                return $a->register($o, self::ORIGIN);
            }],
            'malformed' => [fn (): array => ['id' => 'abc', 'type' => 'public-key', 'response' => ['clientDataJSON' => 'e30']]],
            'missing response' => [fn (): array => ['id' => 'abc', 'rawId' => 'abc', 'type' => 'public-key']],
        ];
    }

    /**
     * @param callable(Authenticator, array<mixed>): array<string, mixed> $credential
     */
    #[DataProvider('invalidRegistrations')]
    public function testRejectsInvalidRegistration(callable $credential): void
    {
        $challenge = $this->ceremony->register('user@example.com', 'User');

        $this->expectException(Exception::class);
        $this->ceremony->verifyRegistration($challenge->state, $credential(new Authenticator(), $challenge->options));
    }

    public function testRejectsSignInCredentialForRegistration(): void
    {
        $authenticator = new Authenticator();
        $this->register($authenticator);
        $challenge = $this->ceremony->register('user@example.com', 'User');

        $this->expectException(Exception::class);
        $this->ceremony->verifyRegistration($challenge->state, $authenticator->authenticate(['rpId' => 'localhost'] + $challenge->options, self::ORIGIN));
    }

    /**
     * @return array<string, array{string, ?string, bool}>
     */
    public static function invalidSignIns(): array
    {
        return [
            'wrong origin' => ['http://localhost:4000', null, false],
            'wrong rp id' => [self::ORIGIN, 'example.com', false],
            'cross-origin iframe' => [self::ORIGIN, null, true],
        ];
    }

    #[DataProvider('invalidSignIns')]
    public function testRejectsInvalidSignIn(string $origin, ?string $rpId, bool $crossOrigin): void
    {
        $authenticator = new Authenticator();
        $registered = $this->register($authenticator);
        $challenge = $this->ceremony->authenticate();

        $this->expectException(Exception::class);
        $this->ceremony->verifyAuthentication($challenge->state, $authenticator->authenticate($challenge->options, $origin, $rpId, $crossOrigin), $registered->record);
    }

    public function testRejectsSignatureFromAnotherKey(): void
    {
        $authenticator = new Authenticator();
        $registered = $this->register($authenticator);

        $impostor = new Authenticator();
        $impostor->credentialId = $authenticator->credentialId;
        $impostor->userHandle = $authenticator->userHandle;
        $impostor->counter = 10;

        $this->expectException(Exception::class);
        $this->signIn($impostor, $registered);
    }

    public function testRejectsMalformedState(): void
    {
        $this->expectException(Exception::class);
        $this->ceremony->verifyAuthentication('not json', [], []);
    }

    public function testRejectsMalformedCredentialWhenIdentifying(): void
    {
        $this->expectException(Exception::class);
        $this->ceremony->identify(['id' => 'abc']);
    }

    public function testPortlessLocalhostOriginAllowsAnyPort(): void
    {
        $ceremony = new Ceremony(new RelyingParty('localhost', 'Test', ['http://localhost']));
        $authenticator = new Authenticator();

        $challenge = $ceremony->register('user@example.com', 'User');
        $registered = $ceremony->verifyRegistration($challenge->state, $authenticator->register($challenge->options, 'http://localhost:5173'));

        $challenge = $ceremony->authenticate();
        $signedIn = $ceremony->verifyAuthentication($challenge->state, $authenticator->authenticate($challenge->options, 'http://localhost:3000'), $registered->record);
        $this->assertSame($registered->identifier, $signedIn->identifier);

        $challenge = $ceremony->authenticate();
        $this->expectException(Exception::class);
        $ceremony->verifyAuthentication($challenge->state, $authenticator->authenticate($challenge->options, 'https://localhost:3000'), $registered->record);
    }

    public function testPortlessLocalhostOriginRejectsAPath(): void
    {
        $ceremony = new Ceremony(new RelyingParty('localhost', 'Test', ['http://localhost']));
        $challenge = $ceremony->register('user@example.com', 'User');

        $this->expectException(Exception::class);
        $ceremony->verifyRegistration($challenge->state, new Authenticator()->register($challenge->options, 'http://localhost:5173/login'));
    }

    /**
     * @return array<string, array{string, bool}>
     */
    public static function wildcardOrigins(): array
    {
        return [
            'subdomain' => ['https://app.example.com', true],
            'nested subdomain' => ['https://eu.app.example.com', true],
            'apex' => ['https://example.com', false],
            'lookalike' => ['https://evilexample.com', false],
            'http' => ['http://app.example.com', false],
            'port' => ['https://app.example.com:8443', false],
            'path' => ['https://app.example.com/login', false],
        ];
    }

    #[DataProvider('wildcardOrigins')]
    public function testWildcardOriginAllowsSubdomains(string $origin, bool $allowed): void
    {
        $ceremony = new Ceremony(new RelyingParty('example.com', 'Test', ['https://*.example.com']));
        $challenge = $ceremony->register('user@example.com', 'User');
        $credential = new Authenticator()->register($challenge->options, $origin, 'example.com');

        if (!$allowed) {
            $this->expectException(Exception::class);
        }

        $this->assertNotEmpty($ceremony->verifyRegistration($challenge->state, $credential)->identifier);
    }

    public function testPortlessOriginAllowsOnlyDefaultPortOutsideLocalhost(): void
    {
        $ceremony = new Ceremony(new RelyingParty('example.com', 'Test', ['https://example.com']));
        $challenge = $ceremony->register('user@example.com', 'User');

        $this->expectException(Exception::class);
        $ceremony->verifyRegistration($challenge->state, new Authenticator()->register($challenge->options, 'https://example.com:8443', 'example.com'));
    }

    public function testAndroidAppOriginMatchesExactly(): void
    {
        $app = 'android:apk-key-hash:FG3pg8VzBlDY7rmVLzT8ZBagg0LmHb6oigSWsj_PROU';
        $ceremony = new Ceremony(new RelyingParty('example.com', 'Test', ['https://example.com', $app]));
        $authenticator = new Authenticator();

        $challenge = $ceremony->register('user@example.com', 'User');
        $registered = $ceremony->verifyRegistration($challenge->state, $authenticator->register($challenge->options, $app));

        $challenge = $ceremony->authenticate();
        $signedIn = $ceremony->verifyAuthentication($challenge->state, $authenticator->authenticate($challenge->options, 'https://example.com'), $registered->record);
        $this->assertSame($registered->identifier, $signedIn->identifier);

        $challenge = $ceremony->authenticate();
        $this->expectException(Exception::class);
        $ceremony->verifyAuthentication($challenge->state, $authenticator->authenticate($challenge->options, 'android:apk-key-hash:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA'), $registered->record);
    }

    public function testFingerprintIgnoresOriginOrder(): void
    {
        $a = new RelyingParty('example.com', 'A', ['https://a.example.com', 'https://example.com']);
        $b = new RelyingParty('example.com', 'B', ['https://example.com', 'https://a.example.com']);
        $c = new RelyingParty('example.com', 'A', ['https://example.com']);

        $this->assertSame($a->getFingerprint(), $b->getFingerprint());
        $this->assertNotSame($a->getFingerprint(), $c->getFingerprint());
    }

    private function register(Authenticator $authenticator): Credential
    {
        $challenge = $this->ceremony->register('user@example.com', 'User');

        return $this->ceremony->verifyRegistration($challenge->state, $authenticator->register($challenge->options, self::ORIGIN));
    }

    private function signIn(Authenticator $authenticator, Credential $credential): Credential
    {
        $challenge = $this->ceremony->authenticate();

        return $this->ceremony->verifyAuthentication($challenge->state, $authenticator->authenticate($challenge->options, self::ORIGIN), $credential->record);
    }

    /**
     * RFC 9964 Appendix A.2, COSE Sig_structure, public key and signature.
     * NIST ACVP-Server 203f667c, ML-DSA-sigVer-FIPS204, tgId 1 / tcId 8.
     * ACVP c719d09b, same directory, tgId 3 / tcId 40 (expected false).
     *
     * @return \Generator<string, array{int, string, string, string, bool}>
     */
    public static function vectors(): \Generator
    {
        yield 'RFC 9964 A.2.1' => [
            -48,
            self::RFC_ML_DSA_44_PUBLIC_KEY,
            'hGpTaWduYXR1cmUxWCeiATgvBFgguJaatLN9qfBoTkJkfrigvotbZh6_XXbwWDv1uNOoBZpAWB1oZWxsbyBwb3N0IHF1YW50dW0gc2lnbmF0dXJlcw',
            'Jlcje3Ug_Uy4gD9ppuSrYT9IFkIM045kdOVIo3DG8KGIUc6Le7G0PGWLeVMD0PItI6rZr8cHeHerd9fMkpR7z4AOCWJtfOuAn3TS3ENSALJy7MkqmTkBCHpC6uqmuQCd8A8mBV5gMszKKZW_nEVek8la253alwugfXeKm0lQFpsomobsJyu4EPlQa5YJQfpKyATeScuA-b1U9Rre92ZwwG-Uv5SK12dasoqjJUlEdTqsDNvYWUdSpDhVLoRvtHa-PjHfDJEiLbXl1wvdsFtiSngQNlTU6exRT2vpHP6Po7hSmyZZqJ5wIn810AWTYu1Rx1I79KjKfOsNpiFr6ndXZUjNmPWtb4cyb6zIswjevORGHx8sSxkL1JUO7FLLZtpwyZE-ikdoJqDqBe3Y8tPKU-SF_868TnrjOu6x2Nw-5rjQnOoTg3fO6u1P71fYaMFjEeGMZLnfUBeRphQghQg4ULOtLnSQEpjAm3_E2HpmADHpVbOc-eb7vjyuWzY2D2th-QR3HVXVQvvGi-VGhzj1uMROtiTaU1oRLAJm95ua56yZb-qyxYdMZfWacr9nG1aNBuV7ifb6Fo9IBQ-Gnp_guVSQSHWX4XRtf1TvBOyjJxC9RlWiJp_Zr9-gx2MMCa1ZJz1ddva8AmtiPl_uT-OXjvtP3F-QXYo0YlnK2c2K2CbN6oGPzKaAS9eN3dtw1G1yPsY5gP57suuNq4RpLLb2pWDrgDgdwNXe040d6JZ3JwL5ljf2uamyB76G4qQBGHuyUPaCMPeEDs-Xh7tgc-LinxKHzXO98droMC_PI_lCMFxMmAeroDevZviyeAA8mKMAhPmtPy5MSzHrGz8gFwxw8DEPcZMqTgBlor157txw5Z-cwmGu2W_X6-yGviSQeJrQ3_x29MzMKO1nWnae35-Nbp_XjVk5Nof7GbZBYm9wu-18ZJajoTk75nUfUz56-PIPnvMse1iyMf60IxqkB-z14L55IcRJpTerWIcbTO8vixISsYndyeIHsOvoE1vlNLMPJc4KozNxqUlx2ktreLsstwgDW1OfNwY0jR9u8OKrnHQfH_zlvTTCDC3tYnLFgxiNL0hATL0Q9qp1n-yx5bh8dVVz2w2G7xf-zXIxF59HoZsLza-trZqLIN_h0nkswteNE8dnInOdbDFWO8k4-wegvF2W06ToUhQYFbUmrHT6IQxIzh4v-j-qaCGRrqVaR2ps1-CrQpAhgLFESi4IMCwXYItYMdqkxACNu1TwtM5WbAae1I1KnFtUKBbzFWzeDXMjuwcczMmO41ZyJI6HO1kH0CoVOlfld3xnZ_116DPfRoE8Kr5E3GSS6N5Eh_T6HRN31K4nPSiGnGYwukhl5lZ22dycoJmKAILpXHgxTVQwaPb9OKJ728mPi1_voh5wTkvIrH7UbqXAPrcAzw5Um4ocULXQUb18JYiTj3yfVJnnuVQwseVnouNrSlUlKCnX-zGcftq04ZEI-ip4TJbsECfxn1cUSBMrbIxEQaenSI3dpTC4S6AiESDJUxHqs3ZgsTKacDZRF-67t-AkDMUFLscj4BIcKhdQU8diuIlDrHuWXRAjnEuPjTmhpXrOCXoWMcfpPDaryKCFohoYoUtiHP9JNpcHiR4G5QjkGXCyZJDI9cA4vLLmKnLSRZH1Y8Qv7T36NTn3Xay8eRiRlkIiCgHaSDosBBM2DkJMbMMN_FAoWKV__cINMLtXwWWafUvrZ5TEZ1Uk6BOifjgHVH0LwW6RJC15JbAfCozwP1xuhncQNzrQLlOBb4KiGyyfNZ59WG7AWQwKF4CmdV4XI5gevYZtJR4goKWy3AjgW-syV5eqfCdGWWxTSWTMdR_zQdSeOci2-KkDVJd5GJxXMrhBq941Lt3_n_tn8gucJ9MAeJlKyWyCULNCjGWnFMBckciXoY7lj5CFVwYr1zNESp1z7YmmN8YhQ-RuHLNyPGqP0t8NkNA7bN-05sAz9nxRqAO26up54Oz-SjsixdyVHVFoPqcWFJlYxZq0PxCF2OWJaqPI2XLVSZjT3isnwtZ-AFm3jf9vgEzUkd-uAwi0yJg-ocV0tEFN-Mp3L7tg3Ekkn426ucQzVwFok_eksusowKjeY1FXtxfiCtYNWlLTfi6_W4fc3Mzd0fQIJdVrlI5gAVEY6JiPYADdFXzpKg8OwdVFmJAxfuhhoNKfcwUzEEeIbhkYuEONHfU05oXJPy8RMXsACwvX2nZuXx1KCBanr4eL5Mjcj90gir1cf5iqDogncjh-9QMvYOcafBxjCo6s3eKnxehid7IOExfNi5iS6FCWR9VRQ9zMoH_91njVhW6quT9V33L_TJCRRt5UOTru0JXL2fwaJLf3lQy4DrQj7RFM3CHllZOypfy73xYTgQ_WPI3UXjm8W9AtcTKM_qh9Lerdp1CJyn1FKeC1tk-4h_w4y5UxAzOGJVxqFVr5VEeyFUNU5tFjt1K--R8ki1Bo8-YgNlyMSXz8vmGTDQzwg4cwgxD0hb-iPDG_LQGQDoATUqOIyXIS71i2qB9QgvCIMUM6fKjA35EMxGKzbWH1MjJe7uVAVHtsB8c4sBDa9zhPjPAZdXYRAeVW6GOYSN_QSe5TYLubYrs4rvD8hJcNrT54wPNBNXMEKr5SgFta7FRby0MUL11EqcHSts3z3tIJB_AuvHjnj1mL6t0PwfqmdlYO3_vXqDtheVvCm2--THxukJcTnbuFtUqLRGo38v1qfbUo8cXaX-Nngj-Po5ra4L0jGW9okFni3jz8uq1r7HEEZBVs1yvnDVlQB1lTKG_rYF9omHRlhnUOOu92ew6AE2RTwas4j_VGK_wDFu14k36iNd2IPp_tvWb5BgtUInKsl0f-MQmieolAP8HCOAzLHj8ZkHdYKqVl-6RiEJLFZl8veAP17P2vhoeOwEWngOo3Ub0yMzzQL--LTrk4b1H6el87uBxV-w3jjJBbpAAtrfzFEjv1Yb7y0yxAV33Eh3NhYsaURCedkXq9DSMg-3FSmcEEPe-1gqIP7DGQpsDkhDYJEDiIicEixKE63HMDGglp48GpAI2EZ8TE1ZyEjZyiRB7FewIDT9WHK0z3UYXV-xTmrxrq0OFyfbQts5h38B1nRVj3tZsODxA2Pj9QXYKnwMfK3RYYIzVBQk9XWWR2d32Aprjf5u78_QUVGWyOmcPP0uvyAgsMFiArMzdITlJWV6S1vsPK0tTV1t0AAAAAAAAAAAAAAA4jLkU',
            true,
        ];
        yield 'RFC 9964 A.2.2' => [
            -49,
            'QksvJn5Y1bO0TXGs_Gpla7JpUNV8YdsciAvPof6rRD8JQquL2619cIq7w1YHj22ZolInH-YsdAkeuUr7m5JkxQqIjg3-2AzV-yy9NmfmDVOevkSTAhnNT67RXbs0VaJkgCufSbzkLudVD-_91GQqVa3mk4aKRgy-wD9PyZpOMLzP-opHXlOVOWZ067galJN1h4gPbb0nvxxPWp7kPN2LDlOzt_tJxzrfvC1PjFQwNSDCm_l-Ju5X2zQtlXyJOTZSLQlCtB2C7jdyoAVwrftUXBFDkisElvgmoKlwBks23fU0tfjhwc0LVWXqhGtFQx8GGBQ-zol3e7P2EXmtIClf4KbgYq5u7Lwu848qwaItyTt7EmM2IjxVth64wHlVQruy3GXnIurcaGb_qWg764qZmteoPl5uAWwuTDX292Sa071S7GfsHFxue5lydxIYvpVUu6dyfwuExEubCovYMfz_LJd5zNTKMMatdbBJg-Qd6JPuXznqc1UYC3CccEXCLTOgg_auB6EUdG0b_cy-5bkEOHm7Wi4SDipGNig_ShzUkkot5qSqPZnd2I9IqqToi_0ep2nYLBB3ny3teW21Qpccoom3aGPt5Zl7fpzhg7Q8zsJ4sQ2SuHRCzgQ1uxYlFx21VUtHAjnFDSoMOkGyo4gH2wcLR7-z59EPPNl51pljyNefgCnMSkjrBPyz1wiET-uqi23f8Bq2TVk1jmUFxOwdfLsU7SIS30WOzvwD_gMDexUFpMlEQyL1-Y36kaTLjEWGCi2tx1FTULttQx5JpryPW6lW5oKw5RMyGpfRliYCiRyQePYqipZGoxOHpvCWhCZIN4meDY7H0RxWWQEpiyCzRQgWkOtMViwao6Jb7wZWbLNMebwLJeQJXWunk-gTEeQaMykVJobwDUiX-E_E7fSybVRTZXherY1jrvZKh8C5Gi5VADg5Vs319uN8-dVILRyOOlvjjxclmsRcn6HEvTvxd9MS7lKm2gI8BXIqhzgnTdqNGwTpmDHPV8hygqJWxWXCltBSSgY6OkGkioMAmXjZjYq_Ya9o6AE7WU_hUdm-wZmQLExwtJWEIBdDxrUxA9L9JL3weNyQtaGItPjXcheZiNBBbJTUxXwIYLnXtT1M0mHzMqGFFWXVKsN_AIdHyv4yDzY9m-tuQRfbQ_2K7r5eDOL1Tj8DZ-s8yXG74MMBqOUvlglJNgNcbuPKLRPbSDoN0E3BYkfeDgiUrXy34a5-vU-PkAWCsgAh539wJUUBxqw90V1Du7eTHFKDJEMSFYwusbPhEX4ZTwoeTHg--8Ysn4HCFWLQ00pfBCteqvMvMflcWwVfTnogcPsJb1bEFVSc3nTzhk6Ln8J-MplyS0Y5mGBEtVko_WlyeFsoDCWj4hqrgU7L-ww8vsCRSQfskH8lodiLzj0xmugiKjWUXbYq98x1zSnB9dmPy5P3UNwwMQdpebtR38N9I-jup4Bzok0-JsaOe7EORZ8ld7kAgDWa4K7BAxjc2eD540Apwxs-VLGFVkXbQgYYeDNG2tW1Xt20-XezJqZVUl6-IZXsqc7DijwNInO3fT5o8ZAcLKUUlzSlEXe8sIlHaxjLoJ-oubRtlKKUbzWOHeyxmYZSxYqQhSQj4sheedGXJEYWJ-Y5DRqB-xpy-cftxL10fdXIUhe1hWFBAoQU3b5xRY8KCytYnfLhsFF4O49xhnax3vuumLpJbCqTXpLureoKg5PvWfnpFPB0P-ZWQN35mBzqbb3ZV6U0rU55DvyXTuiZOK2Z1TxbaAd1OZMmg0cpuzewgueV-Nh_UubIqNto5RXCd7vqgqdXDUKAiWyYegYIkD4wbGMqIjxV8Oo2ggOcSj9UQPS1rD5u0rLckAzsxyty9Q5JsmKa0w8Eh7Jwe4Yob4xPVWWbJfm916avRgzDxXo5gmY7txdGFYHhlolJKdhBU9h6f0gtKEtbiUzhp4IWsqAR8riHQs7lLVEz6P537a4kL1r5FjfDf_yjJDBQmy_kdWMDqaNln-MlKK8eENjUO-qZGy0Ql4bMZtNbHXjfJUuSzapA-RqYfkqSLKgQUOW8NTDKhUk73yqCU3TQqDEKaGAoTsPscyMm7u_8QrvUK8kbc-XnxrWZ0BZJBjdinzh2w-QvjbWQ5mqFp4OMgY94__tIU8vvCUNJiYA1RdyodlfPfH5-avpxOCvBD6C7ZIDyQ-6huGEQEAb6DP8ydWIZQ8xY603DoEKKXkJWcP6CJo3nHFEdj_vcEbDQ-WESDpcQFa1fRIiGuALj-sEWcjGdSHyE8QATOcuWl4TLVzRPKAf4tCXx1zyvhJbXQu0jf0yfzVpOhPun4n-xqK4SxPBCeuJOkQ2VG9jDXWH4pnjbAcrqjveJqVti7huMXTLGuqU2uoihBw6mGqu_WSlOP2-XTEyRyvxbv2t-z9V6GPt1V9ceBukA0oGwtJqgD-q7NXFK8zhw7desI5PZMXf3nuVgbJ3xdvAlzkmm5f9RoqQS6_hqwPQEcclq1MEZ3yML5hc99TDtZWy9gGkhR0Hs3QJxxgP7bEqGFP-HjTPnJsrGaT6TjKP7qCxJlcFKLUr5AU_kxMULeUysWWtSGJ9mpxBvsyW1Juo',
            'hGpTaWduYXR1cmUxWCeiATgwBFggt4is8kLx8dZTKSbYFuduFjaHQmfypIyExOZXiauAzAJAWB1oZWxsbyBwb3N0IHF1YW50dW0gc2lnbmF0dXJlcw',
            '1b0kSJA-T4H7lJFY7v3rk-L0DljT_-VwPSOVSutUey9JAia35LxhepAVas1q-mYsCl_oO-H54tRYQ2-bkRnIU8cfp8dZG2Rx2daDZtW_EoM8GCrJJ_fw7dgW5S7OpxXGbnHjUCkIP9JtDxYEDh2nSzeJUEKfroIprwSVEEVJ4t6QnW-L4J_PyYLghCXaZjwYHoYlELZH8vZ57Ba3Im-uapuQ2BMceAqYSyMcRYERVkcMFDpammESSFMrV01AwO-XKCZIkq2X1SPKkUao-WWZbdoTvH6s3pBAp3RaknkMLsZnLYpmV2FJXIc93Uudw0fbeGzP6r-09YS66QhvQ2Oa3gH2yBqPFdPAHsmq8LBGmcOBY95llnzJIazGaTXNvqQ_OT2fZTA6RkDAgaYHP3Yv14xTKRHsxgQAaI4ynXvKctJP7HyM0wcTDw37N84zNHBQHZ4v8WgQ7eH8gRhz_os4zxxlbRknwZDSQMACBRS55x9q0U_uO6rDREERxqGhZ23JIDbkgcNbnbKaYoL6YZqLARAmW4cPV8m0LUiyI8NIsGIfVWVP7XNbrpNEuuEX3rWDq1TmaibzYEaMR-PkD1UxJxZLs-uAPRfLdtGNV22ULbfBi1hw-yZpmxPpHxXHWzXVXrKxD2_61hfuLHe2v68vwbKkyycDpSiVn4DQLpMlyIr_lc1RNRy2mS5OBP8SSWjXkAVu75ZmTtAVxFY-xxgHAi9rkthUKg_toLgZCsLbXqnJZ4Ns2jiDnOO9X0Y2m9t1L-yLBH9PtGCNayGvwpRWSsnZQ1ZiN_em3M68GAXO9gMD9gWNQ7e2EszhIjLlqJX55SN9pUYbjuF5B7fK6wjSVIj4DHhshJED1MRMLGvKG1fpo7VfMHycKZ4yKp7IGr_MXzj-A2-xf6NDdI73RvDjE1DQWkfQ83ACtVYk35WDHHLdzi39kTgoebFnP1_LFgDGXVYANO4WPutcERZO-I7-2H9ONk_Nbp1s6jhKYq-7rzSmtL29GycKczqATS9YcDzJmpHozojZkvaFsI1-3m02_IIeUJTMaQhYlvYLKp2crLDE13vUTquU8RY4tHmMPkYrjgIOTyLw4UeCBR8W8tfLMU3CTUggVJ_yetRYQI0aZj9fX8IqTpIf8myX-oTF8S01rZyJMQ0MnAdbo3MCSh3CCPXxfFkrW1w730EpvzBLK3MdODuET_xIojTA0H_4_1UGGfa27_PK05nBorYb1Kpop_2Gz2Yfc6MJw7r6UStvyB93AoV9NQdElYvnBQqsbR8EC_2GbfOHJ987_R_ziW9oVQ38tSDDCP6k0XFnkLG21R75yBXgXVN8ZEYIk7652Cw1A5OtFZkuHBuhb_Wah8XW-hm06I4sQz4Olv_GqKfUn4R2n_kFe--NrzU-hRaoUiR-Lxf_E8gb4mb_98kWybcmqDBYxmrANmM17m57B5CVzzZ795o8w42mLVPoSjsaTKl_QN0Ufg1skN7FqpPBeAlohPx3GKZ17ueQDkyzzMNgGgi_AAPDoCnKYqGSTMW7g7KYF_iSxaXnJTq-tTbVjYhQCJFKlLsnR_iiJHjzVJDW-Wk9D_UAcyia3aditigjqeSxNEeGQtnxxE4gVZvFUG32uvdgVsnPvxW7cTTNlfKVJ_AGoKSevEu46Mz-N1eh9hyDol70TShW8V0TJy3nO_5ybfandbGBV8hdQZ0gp2FNwY63Tfsmr4n7KZbrzv4329_zfT0kCEEfmq119tLK4SK_kOUa1sT2u_hcUKUOeK-vhvpeNn0AxP2t4nFIlJ-420het5UNY8kAEzE9tBDs-bMUqUwQLci_fp4n_9vt1kuUQbxoelNIdHOcUnWdGvITv469kW5FZWGXP4IuJqrmgnsG7E_NRcFGrFxmNxaOAkwYj5MxXdV-f7ihKHnRqD-9JCE2ih2_VImLSHlRwkrSU1oDRNf3OAgI1EsgesFrSQxRFV0nXaO4Y_d1oTyEg_BcdqprZOj6-W-y_3hnI2HRORg6vjlXxvQxs0J3ni-pawfeelMEadcJbAFWfAwex9NVbQrGNqlIKoSu8gh60sK7tfxJc5wW13EgNSmxE02g0Dc6TiMFdBcRohAWoTLNIT_ihns3RloQO2jhbOatoMvh2ioFkPKm0a-o4G4ptNw8muIe9spn48NKDo9D36oIgtJOf8x3D_KEUO-hm4jeg-gyfkmbFVUpdFRzzp4dqB6c4PoagWEAyNCHQb_IJg-wpmJMNztYI7WHs00W0b3bagNQH26MysWbh37nUcyEHyKQ64w3-_EZuT2-awpwDj7o56aXuA0aMEpx48Hr5zSkEqhAPIDZyjCWw6dkv49lJEJ-_SZIIQo4f9z70F5Lu2w1NDd1AySzIEWKr_VV_kF2W7gnw8Q9gL7h70XdOZPQarEkXpyVqnl29UuheqAxyGlOmxZ6mGzCieU08TWfFK4zX3xBaD3IXMr07itMHN0hFlUvOWrI1lZ-D0WMjMA0IIbDHA-L_6OsDTFnexBJTEXmjmZDKz8nCiXNOJwSaUOx2HesY5bYii3zLHTv95udvxUEs81VvLv6irKhaXnfpTYxpdfZSL3CbDfu2dLihVM40Ck2W2O2siq8IR7SrB05dFUNLXg75Miyhv2IaKfCIboVpSexzNFMUPyFkHAWkwaR9E9ZOpxO06HOwk8CZzW3GSdf4nrwNtI0uuuBLF1gurri8rcDLwrTSgnPmFN6i2I_Jm7uKBUayqc1rzAK1s4-M8mCtG2zdHnV462AiyKxRTRR3uXbrCagOuZJkJF7cGDuSCgeG4xIYhiowg03H2If3URmJUxdPKsI_AfclrQcg9dVN3_gNj0RlpgCQxzU8v9cuS6zYlkfEs9vafzSVycwkjWqdazdkVxaCUAxlKJ7LzsRz1EkD_6wpFfTg91JUD0wIe4Z6D7xtdfwqiQ8ektpl44e8zkR7MMgNRoeRZ7h9nK-iNsvD1dVdYRopFCdBn9e2vtFM0F50TF6QTDkUyABnNwxEyIseTPw0S86cbI0YcuevwcsP3ABeXyRJLt_OXeMezk-6t7uL2_Z7XbznRYpFyK_m_aHYeMHQ4ZJ7n4AQueAHoxG10H7IWsTq40kPGCNfVzGzHWNQpyQuawdwSdTFL1Qb71OQXZ8jo7AIoI3W0-eLXe3jBwA39UnwHUG0IA90rmWNTUoHLlHPwPDf8NLIqyj_qZjDcH1PnzpOMnb41UAdv1yRnUQfyy98YY4nxiUkvY4jaQ7r2-epymC9mXcseyfhhAh7pdKu40ONtqBh9u12-DHEA8MB_tsBwLoTpWR7jxs2cokggeVVlWe1pHb2X3Aux8FLWSpOOJgeVGSqHb5e_NAl-tDgMsW50FfWAIf333snfjlIVdbYtYYv8Mxt-_D6pI5T3OggI3xXoeUgYZJ2Wde3z2q7TxRcKhD1Ei9HsXS6OXf1CVOM09K0n1zthT-D4VCoKZE9vgkQi6OHhDNEluTY9pvAVNUuqJEkh-JYOvET5etGikzCsatvOMmmSLpoZkP655MiafjQ2igS3n122LNqEryugKFlN6WZnT6Ee0hY0ki-OW028C5yciZiB3Kuo1nJNEUsjGx3DCIM3pFBw9YRsdC9hhLDwoeVf6HvzeCLPw92zVsOX74XZwcDGXbGRqdA0aQlsLOQrkZFFcI4-6LNejXLbHHONOkOJrplvlgTqaQPmGsC75WyLoQjNoA0b3MaQRkRwXJqFityM3Aj0RJ7xH00OKFUFhkeKxsioyK7TknypDjsx_I9XIqporQKGQsFHBrirDkEyATBfnxqJny3dX7bv-ZhdDlcAmVa8JPHSx7Qg6zcWooTfZAjjjO3Ex-wcEcIFyFZ82osS1NjZdpEBW-UyFgpaFzHYr1vRejXw2VjKQjq_0cY0b5Ryun16pwuEX_NDrN-RU6qTm80QHwV4-v6E1Mx3xbZ-_zvbxb6ie3A9TKPLXE9JQ4Vf9RJReyxXU1vMp3JufCzHOdxlz4BbAYFnzhMk6lV4-a8DeOsoHCo7KP2rV3WkJJu-WHwGB36yDB3atnLUIGy8sNSLRhuSve5CSUCPEy46NuY-jr2NztY-8VDaIcgmS9xlN5o58DMYlebViURNnb1W92JiUtcUWQXat-1Eqw0UcH-xwZGYGW2o_HOIBWp6WfsOGcwF2IzmpggCxz-deFtImSMYrpkzlwRPQ8OHCcMZ71qOaKRSvFt5vYauUJgeWPfLxYx-F5RoBKsBnBilcMSZ6LQlpgAgHvY6QPfZGLYOye66ZoIBzatGJMNf3AFM368ud0ngVvGV8e78GUlCDlVpxGG8JviIsaygQYVSrS3BxbYubJcrYLpkM0TVLL2t4yhkl1laWtwcQNDxA2bMnb-fsOIkRdXnuhTHWfv9HUAAAAAAAAAAAAAAAAAAAAAAAABggPGB8l',
            true,
        ];
        yield 'RFC 9964 A.2.3' => [
            -50,
            '5F_8jMc9uIXcZi5ioYzY44AylxF_pWWIFKmFtf8dt7Roz8gruSnx2Gt37RT1rhamU2h3LOUZEkEBBeBFaXWukf22Q7US8STV5gvWi4x-Mf4Bx7DcZa5HBQHMVlpuHfz8_RJWVDPEr-3VEYIeLpYQxFJ14oNt7jXO1p1--mcv0eQxi-9etuiX6LRRqiAt7QQrKq73envj9pkUbaIpqL2z_6SWRFln51IXv7yQSPmVZEPYcx-DPrMN4Q2slv_-fPZeoERcPjHoYB4TO-ahAHZP4xluJncmRB8xdR-_mm9YgGRPTnJ15X3isPEF5NsFXVDdHJyTT931NbjeKLDHTARJ8iLNLtC7j7x3XM7oyUBmW0D3EvT34AdQ6eHkzZz_JdGUXD6bylPM1PEu7nWBhW69aPJoRZVuPnvrdh8P51vdMb_i-gGBEzl7OHvVnWKmi4r3-iRauTLmn3eOLO79ITBPu4CZ6hPY6lfBgTGXovda4lEHW1Ha04-FNmnp1fmKNlUJiUGZOhWUhg-6cf5TDuXCn1jyl4r2iMy3Wlg4o1nBEumOJahYOsjawfhh_Vjir7pd5aUuAgkE9bQrwIdONb788-YRloR2jzbgCPBHEhd86-YnYHOB5W6q7hYcFym43lHb3kdNSMxoJJ6icWK4eZPmDITtbMZCPLNnbZ61CyyrWjoEnvExOB1iP6b7y8nbHnzAJeoEGLna0sxszU6V-izsJP7spwMYp1Fxa3IT9j7b9lpjM4NX-Dj5TsBxgiwkhRJIiFEHs9HE6SRnjHYU6hrwOBBGGfKuNylAvs-mninLtf9sPiCke-Sk90usNMEzwApqcGrMxv_T2OT71pqZcE4Sg8hQ2MWNHldTzZWHuDxMNGy5pYE3IT7BCDTGat_iu1xQGo7y7K3Rtnej3xpt64br8HIsT1Aw4g-QGN1bb8U-6iT9kre1tAJf6umW0-SP1MZQ2C261-r5NmOWmFEvJiU9LvaEfIUY6FZcyaVJXG__V83nMjiCxUp9tHCrLa-P_Sv3lPp8aS2ef71TLuzB14gOLKCzIWEovii0qfHRUfrJeAiwvZi3tDphKprIZYEr_qxvR0YCd4QLUqOwh_kWynztwPdo6ivRnqIRVfhLSgTEAArSrgWHFU1WC8Ckd6T5MpqJhN0x6x8qBePZGHAdYwz8qa9h7wiNLFWBrLRj5DmQLl1CVxnpVrjW33MFso4P8n060N4ghdKSSZsZozkNQ5b7O6yajYy-rSp6QpD8msb8oEX5imFKRaOcviQ2D4TRT45HJxKs63Tb9FtT1JoORzfkdv_E1bL3zSR6oYbTt2Stnpz-7kVqc8KR2N45EkFKxDkRw3IXOte0cq81xoU87S_ntf4KiVZaszuqb2XN2SgxnXBl4EDnpehPmqkD92SAlLrQcTaxaSe47G28K-8MwoVt4eeVkj4UEsSfJN7rbCH2yKl2XJx5huDaS0xn2ODQyNRmgk-5I9hXMUiZDNLvEzx4zuyrcu2d0oXFo3ZoUtVFNCB__TQCf2x27ej9GjLXLDAEi7qnl9Xfb94n0IfeVyGte3-j6NP3DWv8OrLiUjNTaLv6Fay1yzfUaU6LI86-Jd6ckloiGhg7kE0_hd-ZKakZxU1vh0Vzc6DW7MFAPky75iCZlDXoBpZjTNGo5HR-mCW_ozblu60U9zZA8bn-voANuu_hYwxh-uY1sHTFZOqp2xicnnMChz_GTm1Je8XCkICYegeiHUryEHA6T6B_L9gW8S_R4ptMD0Sv6b1KHqqKeubwKltCWPUsr2En9iYypnz06DEL5Wp8KMhrLid2AMPpLI0j1CWGJExXHpBWjfIC8vbYH4YKVl-euRo8eDcuKosb5hxUGM9Jvy1siVXUpIKpkZt2YLP5pEBP_EVOoHPh5LJomrLMpORr1wBKbEkfom7npX1g817bK4IeYmZELI8zXUUtUkx3LgNTckwjx90Vt6oVXpFEICIUDF_LAVMUftzz6JUvbwOZo8iAZqcnVslAmRXeY_ZPp5eEHFfHlsb8VQ73Rd_p8XlFf5R1WuWiUGp2TzJ-VQvj3BTdQfOwSxR9RUk4xjqNabLqTFcQ7As246bHJXH6XVnd4DbEIDPfNa8FaWb_DNEgQAiXGqa6n7l7aFq5_6Kp0XeBBM0sOzJt4fy8JC6U0DEcMnWxKFDtMM7q06LubQYFCEEdQ5b1Qh2LbQZ898tegmeF--EZ4F4hvYebZPV8sM0ZcsKBXyCr585qs00PRxr0S6rReekGRBIvXzMojmid3dxc6DPpdV3x5zxlxaIBxO3i_6axknSSdxnS04_bemWqQ3CLf6mpSqfTIQJT1407GB4QINAAC9Ch3AXUR_n1jr64TGWzbIr8uDcnoVCJlOgmlXpmOwubigAzJattbWRi7k4QYBnA3_4QMjt73n2Co4-F_Qh4boYLpmwWG2SwcIw2PeXGr2LY2zwkPR4bcSyx1Z6UK5trQpWlpQCxgsvV_RvGzpN22RtHoihPH74K0cBIzCz7tK-jqeuWl1A7af7KmQ66fpRBr5ykTLOsa17WblkcIB_jDvqKfEcdxhPWJUwmOo4TIQS-xH8arLOy_NQFG2m14_yxwUemXC-QxLUYi6_FIcqwPBKjCdpQtadRdyftQSKO0SP-GxUvamMZzWI780rXuOBkq5kyYLy9QF9bf_-bL6QLpe1WMCQlOeXZaCPoncgYoT0WZ17jB52Xb2lPWsyXYK54npszkbKJ4OIqfvF8xqRXcVe22VwJuqT9Uy4-4KKQgQ7TXla7Gdm2H7mKl8YXQlsGCT2Ypc8O4t0Sfw7qYAuaDGf752Hbm3fl1bupcB2huIPlIaDP6IRR9XvTYIW2flbwYfhKLmoVKnG85uUi2qtqCjPOIuU3-peT0othfmwKQXaoOqO-V4r6wPL1VHxVFtIYmEdVt0RccUOvpOVR_OAHG9uHOzTmueK5557Qxp0ojtZCHyN-hgoMZJLrvdKkTCxPNo2-mZQbHoVh2FnThZ9JbO49dB8lKXP4_MU5xAnjXMgKXtbfI8w6ZWATE_XWgf2VQMUpGp4wpy44yWQTxHxh_4T9540BGwG0FU0bkgrwA_erseGZnepqdmz5_ScCs84O5Xr5MbYhJLCGGxY6O5GqS-ooB2w0Mt87KbbE4bpYje9CAHH8FX3pDrJyLsyasA3zxmk4OmGpG7Z70ofONJtHRe56R5287vFmuazEEutXn81kNzB-3aJT1ga3vnWZw4CSvFKoWYSA7auLgrHSHFZdITfOrgtmQmGbFhM9kSBdY1UCnpzf65oos3PZWRa2twfUxxLAnPNtrxpRGyvtsapw7ljUagZmuyh3hLCjhAxYmnoE1dbyIWvpCqSlEtVjL1yb_nuLEzgvmZuV02fHxGuWgHTOMVGXpf81Rce3eoBK3lapW1wkzezlk3tcA2bZOtA9qbxdsbVR37kemzQ9K1e3Y0OWhtSj',
            'hGpTaWduYXR1cmUxWCeiATgxBFgg2bxDn5e9bUCT5o8PP88Jyal634iO1zCN1WUkehZstPpAWB1oZWxsbyBwb3N0IHF1YW50dW0gc2lnbmF0dXJlcw',
            '4TK0kvwCLV_R0iBfUtvxrRqu8-zkYitOOHVpbWTWbczHTfdDwbhVUqDzwb2qqPeJoV_bPOYykCH1gVMWzaHaWwEvHM6kpH736T7_MZBIrJ47btRs1YxlV68bNA2jvXlm8ViPi9iOBTg67hKnJI2zrslrpdmv0dedYoZe7gTKycwhdq5YWukU1hSAXZFsFCtJab562VpEv5wVTRm9QdijiCrW8LCALR4DfHV5RToGBru7MdsWT8YHZGR3Vyxjtxcg-NR7u3YV3SZPWCn3JuInQMs6HhteOBxPaS9-yqCXmuF66jE51zNJH-IT7t3NX2jgbucbgPFO1pP0B85uGZyz7bBI0-KQXOdbMb1oN6HUte76NUMdDKQHIA5gdostxbA3DpGmwDw9DlxHIlYWA09V-wowpm_SB0hHvjwSMLk2UNEZSS78IDOK8MTLahdhkdfFu8dCf28Mm7SaDXPn8CbPOFVUf8fKk2lzMxOWP_5GR-FVqTz6VAPt6_x4QuddrZrirMunIEh-R2_-O8CmDPMicUKSQgI9DQqPbk53qHSv0gdKEf8guuKNAP1dmQ-DnKmcbbKKVdqUp4UpCmtTaJOiNyJGOXF7pc-DPVfbLMoKeu7th0WXxu5x4Nw14GhR6dK9Aiw3tfvNKk1eja6pikTLnJffQ6CqUSAFNYyNXV24j7phDkfVqGP1P57HqPPLCw7C8Csd_phnoUN-hOlBOSsUknXoaLlZxYuegU-2GMYSCMtoOIEke7Dcq5boSnfgGVtOk_aTwemNy5nklWMvbNWDnTvMzfor9rJpIXWdCik1lalubd1CyD2NmnsQoAGzT0fCD9RtHgkQDlMuWxkAuJ8UQAu83V7gz2GhyjUzmKSY2kiLDxF-_8-Zn1qv5KWH3qo_94zEMWN63LtOQOw4X6wj6BdrdODnUEYPfSACv3RllEyqJwiDXThJGZcyCQt8UUV1MR75mZyb_Pc3pNkGr5FNBQf1p8LmH_EjWZmdFz-I2574Wm1xrC46gHS-2UcuAK7awmxIq5wtGtlu7_5uIAaG76FwhjF6VB_61ci1cHJ5rssSykj359dV6M3CvJkMY5Gr-TUcL1MFvaLFe_VOQZ3OR3lHpk3gfrBDLl8cyHI07Wc_qBDVYgldDQ7tJgvvX8Pa7YUGdWrLkFklewJUcdjfLU5pej58dMRwgbVpUZ4d5japcWaKN2tNhNlcMKVUiUR1vo8BvafG14mJVyrqTE6XakCLSgS0BueeF2Fj3MH_p6fpvW72-FQSgJeqdg7T1q0nn36krWAD9Dz7dd55wL-BE6b3iONekvMBhWlfSrsY6SSymr8hjnCJd8sndqer9GpB5Gr-JIY-7U_okJFvldWx--bOoJbOtK1Hj8mUIU9ZxeaMi5aVwn-PraMskO0ySSVUCRLadQRR8DM1kXdXnk5KBOXVub-nJhbfY98g8XA459S75hViWDBGw146caD1lvEZ7xg3hu124dptO-mCd9sVg8jyyHhMCPXAmKv9Mbqp_Gq9wMxEG2-TlhtmMMRbnn3aYNiL58lXe2-8Xt9l3k7QtT9Dd86DseVcTWIBVWm5bqCUZE4PnL6Jz_TFOfd8YppRAcJZxWy50x4gFg3-KDhrN-YQwtuez2oAC_sqhXVuWFrmuXkV5RE5cJRt8Gjm2n8K8KSIArngRkv6x-DGt97pU2ZQYax0htnu478hE3OD6X6zk6cI6RqU9QEvodBywE9cXKK7-JTnsnWAX-XYE0HXW59_y4mz_32itiPDXXF9DacYDiWDhP85qRTC8w-JOvThUg1koVuwmXuFLz7GyjmNJFNh_CKXyDhn84jIqjXnBNP3CBqWHFKHUfqmT9fvvMA77WnpmuFRfUmRFyJ8sIJU17iqB5Uwrzn7GbJG1FpNQamVUJVjbHhtzDwwyBfuPI5gaJ_ZpJTJ53RGPfe4hKeN_oDx4kez8SJAGwg05U_etX14NfBAkSaYPkDYkiu9VJgeK2Ucw_3ukZNGjAQSAcLEcnSTACUGKCJQUvk103q53Y5Ga2o6y2PukwIwE0Q93rkTR7hOtuzzdCOZbWgpZ6Wqt8yqpzppCpy9RbFe448q5piqw8shF-zJFghwmTo-UOp2R7DAPLX22qKQSS3Wk6C4qal1nQ2Xe2YtRcSvXc6VCEBi96DznQvDvauqMdj4FQRyRDA-am5dl37HV6Vnl_BjDvHU8C96DnaAwIZcRATJe79wFL-mTQ-JsCormB9hbA4WCQxLf-mZigIyRpsMBZ09r_WK9hSM7lZ-UvGkFzCyjWr3k1itNnnPTD3sDfeA7MyR0ASk7ApNIMxncduz9C2mncIUCZTCKKYK3A6XQ4ojMttlfpHlt_UClUHRPOhFbZO7STNSLJThbuR2avKLV1S1p0xx77b_RF3BrtXz4hz-USz5hiSJWCklx2MlE3Ynn2nmM6Q6qtz0wQR0TPynR_R3wa-MGPZRCbBmgM05LRTj4O0LoRdkPIeUvI0DboUiLVQwY6AfkcubzrgNiEsTBdAGXvNVXW9kvkiTgW4Om-ERxlycsYQHdN3U7VkGripzx8phA-zTu1BnR2geGS3Wwlm2bcY8OdvcM9rB1WS1TbTY3pNTcKvKZC4Fxule6Cf7cdYIZpG8bRvioMfkkc4iFj0-jUhUHNesp27syT9OAqwBec9wc9UACz_zONCWvIfq2j9AGf3xpdEkcKM_ZcKZDCF2gHEAad514DONHibBebHPnvhT7aqrLAUZAms9n1dLgrW9MWaGsmyenoeHAEH9-hpcU4y5jLOSAIVrTJvayqHHcXoiuIPAbKD3ginNWTYmFDYcxex22DbS2vwe1RBmr6cpfbhpUIzIBUOx783cYut8T_q-P6-8AvSAK0mS_wvhlK4SOIDO7mGH4Ix9uWsiQ4rEvaut2Kunr2i44qwMYMD5qtXk4b-IbbGCEunLRti8IB5KGm-yMdkaMJ28owtrEmnsMb2hu2ttj_QdhLr323rDDeWtXZJZOYu_tf-7iczoihXw90E8nHFIe1buojVzaXpYP6V9NTdYi6VVg2PYq9Z58paNvKP_ALFB1o1brtU_pmSAAp9G9rGV49yZoOCfmQhBxic1245La4Z-5BbNlGtl-uSKzSxYDF7kYf3HjC1nGrtlf5KW-XbLdMAklnahEedgh4Xt4qzeb4ryl_iM6a0Oa0z9rBxYZRkEKscApBePXCOt1mNMJliPR7-37J4kSujHE4IELCRgZBDvWYzPyqRZkj50jWCMrzyC3RQcjrMqUAoDu3-9XWKLYl_s09k5klTXxWmrFBjGrw22QAnwnUV-KHsOi4O_QNUpN5Rk35mddRmkVLs_qWhPOYyWXE-YAGHTP9iIPFrSlkgG8n_fsJRYsbstqs7Q-8DGjUbWIiT2NyWTK1iuCmlOx_oNTl_Nx1hAtGfhJRTxzQBr7880EM96XIGt89Kc2T71aAwalT2qBkUnPQ9f3I5uD4xjK2emdPtPOQw5JyDsbY4_EjToT4QguRIXrXH0BrGkx_LEOP_3hEoJfN-wCi8alO5r3Vl3VqdUaBER1mBAwTpmG5eEQLBbqMFuKkJV6_9W5a2tpvuSKS1QHTDjUfT7W5B9nxUQ6YAUidoKPPSZfu1t9PsGuG-Brzc1eBUTxmVOAwoD41iXD6Ep_bjLSTZahvHN0am1-WZ5TIvKFjw68UhAbCTw4UnaM45qH7XzZbGmvw_kJuxCSCNYjc4R3-feOzqnQNJ_rJttnGCQm0r-L4jd6FgGnjMOb5p-zHeQItOSXqC9c-ZwQZReBGkRUmg0U_MSbLNpm2B91ZivBf1EHBV7s7jWkkNwXNHnFEK1ArfqmHyIN6O9iW5b8nlgUqI9MCxwsjpiODJ44fPIeMK9y2hSTAePxzFI8ieVFWbBkkgkDZctVUc1CQnGPW9QWtiJiE_pcQFU0uwFqhWk9zTluISAkW7HPhUY-9JgWVRYDsKwqPnEvU0HVGG2swFcNE6DOCw2sWHlemw5M-mCCc4wgZBTH4X11f2UUdN_QPbzavgws3btLUirILK1i3xuWVa31BQrGcyxmojbcOWCkEd1GVDil1u00OmZH8O7xPpa3y2dHiXk3tU5ZzG9KAi4InowIzzHoat3WWIzV1R-RgYKTGxUqNJBFmgBhsqXKRr9K-T_3JvqHEuBrYCj574X-1WF7rct_AMGVQQJk_4S9Y0h0-pJnB7Kxwcl8uEzRQ6cHnXOZXMA-Frg9E5HAzbb1d8y-8Co_748ZgWORaxfsOo4iTEyFLay7JipHmQUs92gTZxBhXcHu9z0dj7jhGx_TfA04dyP78iipdzan5GUDNzR97mLk8CLyfHBmOgPzeil7_5OpDY6VsrlfeSnJI_YveV2fxrmmbW9mY2fYTMGNGRy6WlU3DK6zNMcP0Sw8RuOaBC7PyevfealdVAoj1YBWxt28cHkktW5mEk7cqOLpPJhm4ka7M_ZbCf-gLlY4IcoWByk1ufaXydgtIc0oEno-ymqb_NzkR1xIJHva77SBNo7EjfBGVZUx_ZqpndulQ56J67WyaT_6-dmcf8d6nse5dBDTJdtLSO7SBttgNJCoslCMp2-BROW0Kmt0IBoY09sf4qt_VXkEJzeYPaTIp9gXXH4lvXhydO5T7mkl6m5VZYDB4ESlvLtJjrVd4DG8vlrQutx6Be77QZUAAxrwg0wh_eXG41RfADN-XMilChcb6oktAXjsx5vuFa1equugecqiHbwbMD72lykR5pc7N7ntb0P_4-MeI4tgD2tKMoRD2ATZyMjVAuU61p2OBFs_seQ8tiZ1_a8B1y7eK2SWEW8dbgIYHg1awxtxyIoPndMt6XuJKa5dsptzED-8-oQ53zFCgUjq03zKXGhnJxuiJ7bmeqdhj5_mSLQIwO4CimJk5f0q6zF7PbamFdOLuKvzRgHcGPXQZ5O42GJEIUhfJBfbO-yBB7m9J3wUVERUvRWCaDQbZUbA1FDFlG95bVDTAaxRlCXJ81bdvGCwTU-6U5u-YkBzbpLbPwd2gFij_hrIeK-U9pKjCyfwbULKK2ig2lZ7ROYxwAYtfPDXZ88h2ivCWag6O5rFt0XRVrOzTd_0lk3nn4i8YeHbbdAw8CaAweJFIT5sS2maRbZ1AGKw0udcKCUplXs4CgoOanmC4zqBBMWgDsmKkko03WIkBfz2li5chrJ16Tmmwb7JtRqkEsGJygobuLkTBg1S-OSUkguUTX7_R6k-F38lrY-D8iBWjoPG-dHbmBxKlZpEWYxWedIOPJ6AGiyExrshlO19pft5N2MdpI0ul0Bjt4yCurOSeJjhEuT08JBCvnF34PA5-theTDuqKJy4WptWObOHOmjtCrZRDar5z4BuVg5A41UMGdu9qejx3zVQf6GDUC9lBQTOomDKA4TkWHYXcDDlerB_8b-UtY3_V8yfREvjtFRcpJbCiEzTYtdvq6hvb_Pm8uMm9crWKpnRfB_rlA0MZH5CYPk0TiiePRkM6jEBFZcTRWlXE1h85ZES2Ob9xkVFcVYFVvyoJV257M3YjaiO66y94JuG16V4QC659C5Imhkg50E8hRc8KDA27AZTyIkqmPLFEoAOM1jrGtCvZx059Hv-cwUGQQ6i77GAuVmXUXd-gnBgxwMBPoRb_itf9k6DQBd7bMpQHyEuAnUVSxuMRdMoB9_4zbdF1mz1Lr9z132P1vKUSyvKaTmReUxXAd3R48WQK-i0w8uj1KTVx07lPZb4MyY8kJhYzrpsKROYEjDXOROynXWNizmtWmIBq3ezybRkooqwUk5kjymPVSvoQPnocjyP6mIDjgdF-6JtOZZIuvoHViz3-Y39VTw27SZBzy0ypwu4wpr0MX8VmdeAhWotFd91sFJAIe_SyA5tbUq1JwIISqBcdDLb7T4SFXPQm02FH9eRv0_dyJIHOJrBRHWYDCH-7nROCppAR3nrtrdDSm3wP_q5WQMgHms-IGN4iJmRyjfeZZ-VJYlN_oGveMj3mML9jrpLlfjPyQv1QjnZ9o_LfoUwHJrErzgnEMQUCgH7wC4ivvnb_AalBzlElBMJdVS6IY6-jyJvbU9dX0JFhpeZbTB1vT-AIedHiR9ipPzCyUtXW1zCGdqdsTZ7hETGywvf4CSsNLkFyJfbXyCpO_w9yBHZaS80tr9AAAAAAAAAAAAAAAAAAAKDRMZICs1PQ',
            true,
        ];
        yield 'ACVP tcId 8' => [
            -48,
            'k8oCcNHOanZNBowckzZM2PW2gAZSoNX4l5wnJv5_5G4sH2pWVow4wyFR355jyy5CZORUJBSM3DXLslzGCT32s8fr-O0muxQqaofhKZv51L0ZNg53VOBzQHpiQKdHXVuqKvyMjlxU27YpUazwGjUYbO9IQ4mHg2nDb7bWqGsxDhsS_AJkK8GSDTf8uKbIyGpRGOMgUow3Lckdox27RF5zsqXuTDcsYU9ajvqMiyG6pR9DnQ8niomAwlEVGIj7ZERAhihYdoVWldZ2odHc7pzbouj9jO78YzzM25k39TLAf3DZc0kG-xI-lQX-hbEHOfLyiI8ota9QLZbWYsCqXgWw8Mf9ZueQoVZMnrWB0ohMX5RPHhWWYEXingYsJmWzqcDAnd4DXSGUpAF_OiZw1F-FL1jiOIEljCgmCV3sI7aqEH2K5iFz6UMDu4Anw85FvtJkDYk4OwZoz9XWbICVktKl1WOUHAKasStR1rH14DGL6JiKZolERiHUzVzqm_4kWmeCHEtE-Cz3UPd69O8pVFjymY4JqAn7Siyeg9NR4EqcOhgWwmze5_eY-LSJtF90-gwfYkK4tuYPjQsdE4W_o5ew0HqWNkdOZmcSFB_W_S7mO9Rf3ixsVPtZWWcgTDTFy3pEPrFW21QOHvqt5TI05GL8-LShwMBzMdS3fAfHV3W41QTofrmNKeZnt2Cel9ZAg2lTc7ymF2SpcCbZgMldRi9DeShXccb7CH1IfETTZdbcQg_gADJErqsafUq3KaLLgqLW3i4Nrmjc3jHg9FNhnKBovgvHjSNHonYjMavaYK77tAPvAPG3maRYZFZHwaCoZ7BR6ogrwBJ2pWEQKEl1O2RbHzfSNLpJ-LzDmukODmtUaYMzxyEGwItuHrICZSUwBirgiKvGuaWDnQ-PgYKeXTJqrug76G7JmeGneu4xBWqjTa--k2F9L0NsEjnjS7yw5h_nTsdFynKwVjBF3ZNnupzeseF4RFH-IhAh7Fou3EhxGJFobozWsmzBpJbvCZawysL30YVJvol3-x1qdkJ60nngIIcwp-AhEMlE6VTjA9TkwfDdCKU0QWriiqvBpsspD9B8kvWnTks8OuTuUKuWTsiJTP_8h22ZoPb2UfEwrYpBgMhQcUUgkeXkXgBekHTYZd1yWMYGfdfGge6THOvuQ1VQ1eJvyB8AiBQug2pbOzQNfRUHDT-6GzYReW21hgeue1T6BixtVEaZRSrRO63F_YtTiL8-TDCLKKRJkR189rQjpSKwMz47lvY502gCidMfCw568PKwfrUAXUEXoUw8iKAJm3mDAjAn8yayocmvDFDeYSt_uebsQ5djeLdByQdbTYYXG3mzkTx1GhVXtauOcwlG7IlAkqrfYZfzuvvx91oX46OAYEcN3llRB1HEVlE2g7PN9XLDXi562vaN5QZL_qkwQuQg9m_zzyupwwuNw9E9u-9E9_xOS1HImLRhMEwOnSlm99VpcklGgHiGNCM7RhgesBA0DSWzRuIBQstabIBPtFeqZYT63Y0pKOsoiygNhqarumrBMEGzZ3r7RKaykxcKnf8zDjHBg1z6l3b4ynzEzsqdeijTfsshAhCdbboFZGcEJLEhhxm7zqAlnnCiUPc21ejvVHeLHqT-ppGO726ummNFWmkhBbAFBYUqzA5NawwcrVS5dlKvPRNcDs4lP_wg5memCAPowmr8WERw_Htz8ub-_t0ouDSXJtByOEcAF5aFUrbqRwhXj8Bzpj8J7nq4-Q',
            'RzMEBq5586-VCwBRTgoeGtQkwyr1nsq1rRUYRPixPPOjKKOSN3VCP2cvNzfAF3_RBOTjW_Y0CurFO3vxuFvezEPAaM3bIv64f7lfAImQ8SkG0Z_WfX-0C_V_tDYtwvnHMMDHsUCFoqO7YduqQABqenGos7IiDo0LcqhTfsa5GVpknwHzCmPSuoPB5QuKJrRJ_nvvRh1eZzG00hUSQCZloGxl0fRKafVh79EQiUBB3Yi7k6UsWobANpRLXADFwouUSyVMaK9v3aOnSs3elPx9EdPb1Mu6sca5zoBkJwydrL2vpYW9UrFjkF9f3SFAj7f5cmmecX87OdHjnxoS_zwDhWsNbUv18HpxTVQG9IKqWeiSZGMPIhjLHfF7rc0isORlVGDLmXhJXtZ4wIpKWCpMkWw8wuSiV-U3p-aVU8bzMteeXh_PO8YlVUgFZwhPcwOGz3TAVYeDxHQwBmCdn6bc4MnZvluxHAUtkUpnZ8sVPgiDNfqi0_uxXbrR7EHzt5-wbTMejXuHvMkXk1A44H9FHEhTVT9WSRPnZznibeYcwOKCR-YRMoZb2HRR7ObjGJadP9JdtJki91REUBTXXzAbA3ozUXYdhO6lB-5iTp1XOHsQQp4BIDsW1L4ElSAsY8fXoIo9G5Sn4N3Tfe-w97ZY2XFAOicHu424T-Ud_WLBI_aeWQT1Mam7S2qmvK3zZbncAffiT1pmMKV_b8VP8kuEkCviFbCSWtFTj5SOOGANJxQ1EEjmUU7ZtAqXTwL9S9_43h26Gnrv7EreNJ4zGzo8z3HCm9FDY63m_I-ffqSvhy7IqXKd3ZjX0OGMSf811USpFvSyhXmnolG6mLNRv87XJzPTCV_kU8QjRxR55bRofq_hX01817sB0QhW8KG8H-Rbcv1ns4UlCGNwiUB7eKqoqzlvcaQpSSWah46F7bc1rYiP8pBcFLgfUgN3xfxWiV-OQ6fXaad0TgNae2uleAzaNoaWBNg47FMR2RkYd02AFvM0_vmSbDMelMvJSWfJ-Wsb7hJ9bHyUjD05Q53GCBnNpOM0n-QoyUkDAoBtxSmNVHffIZEaJPko0-IhW7U2IRU4jnL1HXBLPIAtoWakZ25elfnT6B1SXBbYUg8vZEp2pGkl1DOII01Kxz7kdjvSeuMShqYs2oo6DcL7GGu7Entko9w4H0qB5TwmrnNXXx4S8L7LQuCvGoGhRB61bV9z-TqWQ5VNwjiuVWZVRlwsfix4aXfftU0RqDgq-1f41kuRbAqf1ouWfGidgI_yV1KsnZsXi7nw4ATabM8sySvWLuRYrJkIyRpDAyNowLknfnhk9CYtJ7ukPgYTafHPmp_RXTm3cc-3oMPJP0deL-cXRF2fxmn8M2icyXxRqY3kg0qCl6fRa9wXK14jYZBX',
            'd7M4ymY641123zkA9-Pg9jAqsGxbcq-4VmFjv0YSwxBqt9RrwRoT-SHlSMWmATJLm6ZThkQG0PLOr2IC-VCVuKSNVe98EZdqnv0BsOdOXLawdeG5kDmjrD7Q0o5JS3vEVhKgYwA-SE2mseRWxs7JBnKW_jQNF6S4TGd8s1VE11KQg_Lm2LNEl1CwnWOWRrRQvDYquntH3P9JMSvWNXociS01RUj7FQtk_miNuc4qFRp_b_tSyTHcH32aDFqRfcAdY4kKxsEOHhLLEyhz2IQBkf7YiIHz6aa9zzIaoiefURta8NOATPjLI4PgzJsW3scUZowE8j85FhGxnOLIWS6Pq-mcx-L2PcBro83eS635Y2pSitUG7YoUBLsXGp-Oue13WkFRwXTu2FGuQuqbSghLN696fv_0U2fyVn7N94yvhZHLXntnd2mWm_tumcm83jwH1ZM7Ioz6kUR-KjEdcyWnOXOfA3JPYZ3GcD1JhlcrcfmG9tb5_YOxQfq3ukJ1OohO-ZS4c-LtJ6ewWY-pAlZVwe8-O2VyMamgxnvaS1GEYw7w0fu_PJtDe4gD9azaWYJVa7KvkyuiTh5NK_Rj_hyrKzoLnoXgXVos0QW5fJFCJubtBcb1wLyP3RtKpN-k8cbWFsaWZb4_Xh89B68OsPgJwb0k6eWED1mJHQI6UyedYr0cZRb6wfH3RFTZkLc19XOcrsGElz2oQIEflr3lgacNENb3ZcR3TJLLqjLmLzP6vWHAZV7w3pN7MWMcHHJAMoItuCvsWMmMvbfgeFhUtPR3RFWHh-pRF7OBZabqbhNtg48gv0EPkrNiHK_RXmx5aracnPJfC2hw5Y7pW0iHOlvuv8rNt1zsErwNzwXR4ctcXR6al8hkVjj0bE00lZMBGBF5xm3j1v1qv7wdrjxvpW2Ta7j91mgwm-hNMsztnaF54ieZFNtWd4lbD9Bu_oWL39Gmu27cPlyEs389LfD8p2QHHrkPRrPg3xQElZRlKAfrjGREyrB2k_IGO_gFFdUX75LXn0eTy4PCa3dAlejN4AeayzxhSPxUkurdYE2-pVOYKi6zFQkHV4rbh9rhjI1yLRSk2d9jfKTRpb_e6oyLcrE6B1dlnLBcH0A1SCOdvGZOQOA7eew_5tuE-2XsfPMJFApnHAtI6lX93TtMbCpNUHaVfLY5XryY7nH94WyKApIqReni0gD3JQ8aphacjLSHpqevDteqrBg0wdyR-fMcGoGRTBx0YVHAUcCpXTZwuaMJza4GTrOcxZ6j_2wbC5FNCND0L4ogy-eS8Yg3Ppfm7fDyd3IrV8JPwZpHr_8dxqEGuY6iDMttGvCY_Mj58qFJ5wmduGamp9304fv4lxjUChDt7PqKNmvUmc_a5JIUAjHqKTG_2DuVVFywTDLnqZxn6K7F9q1IifQ5ZxvLUExG9DdmSXqwvBf2kXbMWSZ2ZJIYCgqbo6L5T3ZHdELKXQlvUolFjjoSU7WwV6xz2V5m7rGLWCGlud92AhgFf5FV6yVQZ8ERPxd7X6ChEhjna76aTQpAMtxSkG_5Ppk-zcD8OXkbQ5yp5iD183g-wHYCRDVYypXvqFoiikZ1-r8pMbYsjKL0qTuYCCyZYg3__apMZNbamM37o0OYkEyoXlE24zvFEUiwyXheszcdJYrqE_3zDOOe_kMXCR0cQhMgqPuXmda59ccMaiqdKhw3oBN3HMJq1pke0q7T_vkbi848ny0Ky_crtEhAThO_Vo5E0E-StSqahFqkCcZjYkq3gdW_MIKbnm1CmaHJ1mbzLXdYdvp-Xn1xmFNul0opxSst21PJ6TR9kctwIwAWbeZ2tL9fIzZg_KjZaK45BZ2XejKdrJilbFO9C81CJgfY6zsALCak_IsbKGUSEn-DUUpHQKfrmCVZ1SNNWPoebZkjzoPPXE4znAJR7Pv8g1IKEInTmGB7THmhcSboQwQZMErRNNXM26yznK9CaquYGwpQpnkXbk7WYWNCnXLpk2bAw2un6zWxLgex-HzrfdzpHg-7vjF9y7jFtOIGSUPHRXgU-2V81ClZi18VP9dc12AEzfyO3J1Dx5O1HPZngNb5ZXmu1SE6fdukl0fpyXd6q_PdnnjGxewDGSwE4mh8Ln0yLOMCgvubIfK9GN8F43dwRRpz0aOhcvwMt4FfSSvVzZgWvdEIz3gK1B4rxg_LN_LWqTGsfvIwxe9iCa_KcOpzrnMiZMKgn2YtvlIy0v5c49VJ0d194zlz4WaFoBplqWzgRrws9e2-p2drAiIwn36h3guAp5YxuUvya7Z_vqu3gWiI9U6wE5TxpwH1UgD51QXmbHZE70SQBVFgZJcM5s8EEFfm_aFLm3tmuXEdba9HYW_HKyCcscjaV3QufDBxdorKtPYLT0bpG4lX6DadnC0j0_ce45uIJCSbUe39DGQS0ytrin-lksakY12ssJ55yzJnsmgfTJTFUoFygbye4Q9kDXUr-H3QiEv2Dcj_9kAnCyptr_7FG8KzoVQfP1-0rrg7a-I64ozPJ5pkTpWEVBmrM5n2agoFp-gAzRaDdAFfGB9mSXo2p_fdBTZYU-Se1E1FDHsCppgxB4nvQIkISg_RqD8zAfVVrINP4sn7NZArUYQlfHUzvGYcZVXpq7BFR6Ll6mfkDRXi7IXHvOhSCHbwLZdIvEEEsFqtnM2TmvOSNpnabbr_ThJRNEb7mllXf6q1fWROQKl4hwlMUDKXSSZzZ6MusilnYJDUPl8UV32hU-8hWxykh-GQS64Bsv_JYHPwMK-_DLrOnHMf6IeaY1Lne0YyVOzwNrKKa0W5Uscxu8vPsz_pv950LgVFLFpMdk-Fw8J4wZ15etgooDanvBrebS613retOgJLpF7eJYWkM_sEx2kyAYqamJ8vza7XNYTI96oLbQzWyaQFNH3B-do4gAJzY0zPVIRV5vbH1pV5SLuX6F_hXqa6SkuD5uBlxgrtSc4HNOtX5bvh0kEIqk4iIMuzo-23P6s85ildejR-AKGuu_A9QTTBGENPcaWEeqjhA-yoBN19L9epmfUTsCckblZ9JyhM_wAlyRERRuCWBKBBlwoNfpFP9z1ivKKvYTgM1MbVT2WsFSK_8GQn-8bz956yHyJRnvnD5_oBO1ljjaCirq_v8wIFDRUXHyBOXoWqvsfe4OPkBgodKzM9f4eLo6-zv9Xg6e71ATA-UVJpn6e0ucHe5ensAAAAAAAAAAAAAAAAAAAAAAAAAAscLj0',
            true,
        ];
        yield 'ACVP tcId 40' => [
            -49,
            'FPWz1yyXv8NCUqr_RLEDuosefwu4_Kvjo0OHxn2cUIJilvpjG--RO-On8b-loy3fpenPt4Ms1uXuWB26rXndiww0Ciw1AxYaVNBJYDGhojGYO2V1P2SqTzSFrHwN_EesylGgva1kp7pdLMc8KyRVHgJm5W7jYSLDCjjopTbor2N0wC1X9jIIeqHVZhuvQlGGRoI30U5Nkbzoc1QyM1M9le4U2cD2dWKO-i0HPeqXoXno6V_LWbGNgDsE-uIdAcXJYb45Ptrllnht8tBM12J27z3mUCr8EJwsTdJlrq1uOi_35qqiOl8ORFGY29rl6aJb7nKaeT1dHKDflqECv0wN_u5Xuk-6QJ2KNxLRdMFUkAe7NNVSlsg5TJ-VQlvQmDOuQdSg37NUV7oy263aZSBViHXPvHRPTuvK504ESSL8m_daT-0jdvVR2ceShAKu1vAzqioxQnEYKgwOHFOJVno5hhef2AEZMTPOXYPPGVoDcvrUWSa-FHHX8_bymOo3LiiA8jTRWsxaBTMdXW0vjx8CRzN31Kz-F69HLAu0JsSD_YOO6yhK0NThjys3us9d_8vevcoAB05kJHGezFWlyq5b-bwcinHD2x45gzMvDM5Dq_Xagsu_sOFzLJDVddFFgWQlnurBVLfdUHG7qATvUJHCn0KinrtqU_CTQNQgY86mlE7jYripjuPwkNTbmiGp4n-wjslmBcKdS9hNtXiQXwnJU1KB5SpMc9WN3hGt4zXpxMjojQMFFUOy739wgiA12iS4K3AcTa6OL8BcrBtmnnYIRxeQq-JmyTgb7EFiawzxGh5Lzoq2WCOVSh25Go-HiSKnJq4RvdJwg8iUxK2qneyh9QXHLzWVNz2S82ws0s6bkl037aqdaFG7T74c8iS-9P8UgTBRZn2cnTHufkceJw0fNTwlmtycgLqWexSdAx9-3nmBxhWA1bbJaEldTu1pjUpI0FbgOzZEuzqoU5VHgGkxbjpKBGBTxo_MsBZ0Xnjtsc4qmiBbHGEg77R7HNG3fgj2OWx5hn4ctNkub_c7lCHOX1Rzgsh9VkYSfnGthlMH4yZ3HseGqnUrbsSEZ4Cmi45th-shHeYA5UTVc2QOUC4KtsjRT5w3tHu8EhPUIunnF3yUOnXIhDML1MrKzUgcRwFgK6gkcn6e5UMdE0mDYrOFR27nRYsqDUz34W2ChP2FZrv2lPXWsheOeGE0YCQHT4InnMdOW9ZkiCSAuJXNPp9Mx8uKir1VC5vzysMBwIn0157lYsyW4VzvsAroeU5qmH77QVEV6cSdqbSRn_Du7qIlI7jsr-Ujt3QlA4an96QBcnPkcPAaywlBXlelNS9rIVKw9odLubXuxDaKRO4aWKviBVNbwm1c0uPt6EiLS51Xr_zQCgRFLbDdgnB2rZmH_IrBeTg4j4b7QBGALML1jxb4MGO164Zd_a9ceDGBO5AGTVvG1Wd2xxrKtI55-78nR9rUn8v51_C2S442jQmaUdFDou586K_jGZnpzthlwAsKTvNDwCluy4CluxIv_U1FkOLjmZYDqFiJLr_myeF0kYzY1ao8z4zgu7hWcQg2HiL-2XL0ZnYVMJj3QIMgspTwOJcScP6WK7zohNKtsHYAlyDf9zfBXgUkazGSb_Jz3r0IWCWQTz4ANj5X4cFLer9W1WEPv9VjjzdMiALTeAwSRnyLgpsktqZDkD38bx-DOKMjoPfLedQD_gsuY8U92_J6u4VhWRxrYBmj4Qf2bSbEtTwjcM6hjKPfUqaNohvzX7kj4pffHK0cT7_e1NQFpls4DTDShY_Ofrxttuol1SK28_UYWyh_BH0DQ7whRlWirOveYGox5UzbTXpdOMvpRtUcRIGWEQzm6-AS2JtFW3AjeC9cyd4q2gDXF2FwMkaf2e15wDSWEZDQM9IaJwAl3BhdQeGmLw9zbJD0eBBJa3lIdqOqCTTSCU3sjyVJ0fEXcaGHtevs5vWpvPCVivq5bFdWB4Z4Wbf3-BldbTGE3QnNuUfOQ3wAyS-g2pda52Cj785aw4V5ORmNZ9rk3Ah66toZfNw8d1gTt85gBjT8SDEfBQbxMJoFT6vUM0jnXmNl2CrTCnAoHgJ-dAitVhKVMPaNQFl5tghy6E3Qwyk1zCRAfYoerzAP1zGijAUuJZCeVAPbQjNYBFvdBgFmQXV7ld4vGtBAeuvU_ZLKOvzodS8Fir9LoeT9y_btbC5Psia4Q43p58ShEwV8rcIrQwLTfx0ScKUep2TeMKnqHC7kxHLuqs3j2aEw6VdS-PyZKeEfEo9DI7Lwo4jkVYnh7ocP9JLTE0C0QwLeQ3ysL0MgxN9w43Hcgw1Ep_IgxX10eKL6c5lN-NyAkstbmRMw3wskjbVB_a5BZVTBf7p81CRGDEm4CTWBktWz3AeDpiCW_0RMoMmoz-3SHDlL8QsB99z2Qn9OCIHiAmMX2FvsCNl_xdjIAPMslGPj0pGSJs6-v1cVJFA-TBjwv7LMi5Z1NTguAeiCgTTQJ2kd93aGmRK-vIttLAmUDsWgztpvA7uCpgZ2R8iYgfVQ5VQxotMNqP_wqSVm4P1zM0V586jvIgUhP83uaJg8tzSJWFi6TC6yiPCEXMBZXxE',
            '-WDPm6LR_cBzHRF2Mx-fgMc9ybf4548mlerQFQwZjrs6sbKgeh6HmeHgAc5VOAQMOmAx7litPKsBSrkqa96gdOtnrjgs2eD4LCFlNZOQcU4VO_Otjnkj6ereeVsWs7tHFZRexoYZSC4Nv2d7liaKeqXQ3iYmtglKLjVSdAfuuJOc_FsdCxcf82EaY5fDUR48U4FJz0dXQ3Gyat2mDapIcVcrzLVi3vzvnyV9aSe8tAzbXx9QXw--abK-_AcGvxnfg4tUeF36m3LRqd4GwPUvrnLkZSaKzPyroyqv_lHOmX4sPl9WayfwQIWpHFy6YpNivU3WoD1FHuPiv59OOyEc7gaZaFRX7PtIhaJsqK_eakJ46x9tvKAXlZO3Q2dwdePxUss6JKQLTdy6kkBV27GaJSYPxB4SbrlBvQ1gpMm22sX4R1pJBJBSPAoy23Xh1aLzXA0dSjvbOKwVP7X3SFcPlQchKn2k9jNDWv_6SxrOgHIFqPvZS-LnIsX_QDfTrDsEfvZEYUiom1jnaC0i_v6rVXeIpIRcjotMg3ImP04arIci-UnGJPf7qSxYZ9cua5XrP45SgDRe_si9aFlDUcewTkBbjpPp6-TJCdjiWldJtN22dwf-aezjsI0zsgjBBIEOsr4g40hLYkaNu20XD4z7b3EbSNPWYg1hP9bfSzFxhXbw8eZSuCX4_0rdYXdOIodtf-N5RnpyAJkR2QlBSq0k7jK7Opb5e1PqYsNF1vwfOkkYKvlWX7gxKojgzQsQW8KPtF2WiWugl3g62P6snIl53-QanA092UvJRKY3kfONw2Fw4mB1_x9jtTg2L6qBdtHAccGZ07wycRXTlqjPVc-uaoOAI21J66F-7VhAr-4eYO11jWGi90bik0-qYaCdUA545R7J4mRGTdNjkRqexsG_NDdGH2RIlIhNY4e0lr4EDwf3B3GtU5c0lfGpNoCTRRsEQB-lrFgFf1bMHHmY2z58mRGu4-LGAFTc83hqyOpVadwgkNU7niC22uk3rqdzJw1bciHV_SE8lRZbQ80O4GmOesTtwOma7rvnrAUeWxavIMCHSjF4zy7J4HlwKlkIYt8Hk8VXlOiUpaOapSzrHQ-GhZ3VccBxIT8bgah-QJJVjNjwO2qdNL6W-AqimQ9JSon4sLyvlDrQQ_1ji1J-jLBGM7V2NqYHN0FMaqyQtB6ip9MnC_DYiUFOJuJx1XYL',
            'qIWdTT9zaD5dKB7XDVW5IYjHlI6IXncihyRnTWG_z_bajs87mlY4Q_gEmx-mBg8QcRj36pD9--YD3a-fkow8OfqRc4vkqgyJLi0SXg6tCx3v7tOovYZgu8SLX35bRsi92FWw9znP6_xdmt9fi83d0q8gBfhuUUXPYxHy_pffcPZ2kUwG-IVH52DpAXolEfXy1bcrAIxCy_aJzMyujpibvgJvlgqgMCmJAhLXUNcnQmrMREOxNA7c8-0MWL5yIabDk0YrjMEXwEfePldsMNqVI_mkaw63GCPjKQzjwWnVToe8-T0cfKZSgmpFOX10lqz-AmjdIzMatbGMXam8InM6zoCqrSPWGqpnVFRHXY2fyYB2PM9bp1NcxBwfMdixfstXEzy3DnWDWXTfE-9z19DVgC6KmiogDLwJcwVX3Waoc7kHedaPhAmBxqG4GrmHsmLF5FDf0-gj74vcDFm79AFgRbphpAVMTAHh1bTdVz0W1MYTlZ9TIDQkKXq3oAFYUUyDw2wLq1Qo4Xet8LFfr7FLviL9hJx5e8N4eESP8NTRYmYag8ZetED-EzbzrlGX8hBAx8BnF3cAD709XuuJ8X6_CnAR2DxJX1ylOObxR4LCyMBOjMEgD0KcxzXXi5jKvGQUp90v5XvvkfJ5sL9lFMJxeid3NmgJSiTnC0pfhx4ozITZut-Xvs8yePxQRKIKuxYTFVk8J4mB-_cQuz5QgpFW6DUJwAATo6du9ovNV1WUAjE9F1vGjF8bUVPiYFHjPlUIElgVvHmFNg9gJj72PwyDJAoiUR2TzDSZXdHJ7lvwXRytPOLCDgTW4ueN7thXZm53nWfoQA0nJDNcWjzLDsA2Z4cg1kj6fd_F7VSYynPgKOb7tJhB11IRVDZVAySTKfJQb9FnL_lJQI44P1stjHXmVBWhvD7CZlYQAbsDAU09CdyLm3K7YsrBGW-qSMoPlnbLchUELGlMVQLsapbN1F4oyODQ5pivhHQeCNjsNrG6ys5CZ1_tX0wueB2oNkqKyK41FIkxap1CnNblKtWyJbqSZ0FWq00V7iyRBeLuwYdn7JEvM2LLbJh23vVUfC2vAC2dUVtYlVpPEoPWNPqztXFz3k-DVUsDwnBpU9wd5guP_4_ZC-A3xk9dwUCSVIS713HwSHvpULTVI0Jchvtp3xH7H6m8wIr9bhu9z5SqIvoY8vwgAwEL1aFdTY2IA_dsyOvM1SpF5dj82_6SlyEQG6zizfbhF-2r-LrsDILJX1yGUsl6IhPUGW_w_BHemv6meQ1z9GV7oNzmtnQ9NYZd7JAJOrVq8KQ2It4PILbUD_Msmaumtpr6a8salLhoWlzi751gb2pw2KFs2jkNYndjh7O1rm2ClUxdmqkhP3ryhgjKmoUe3gjZv6tYb53TJa_XSFVx47MFiX9c2XAAMUaQhkdxWEioLy4LZuR8BVJzBrDNh5UJ5BLUJ7oUbTd4JT8gKc-_n8T9PXOlRSMm4UmH_i00iJbwLmdr347XBgxR5s1WLHq9iwNxkwJP_HXgz1niwdwSrwvQy3mmBQlPnEttxRIBAVlw8vEea6CsTjBgS7K689M8LSPS8RH6UOBwb_ijrJUpdp5WEnhGjbYdpC9HGkwAbiRNOT5OvxMxBY47tUI542pvzj9v_0ZF70LJkMDtu-CdM0ejVdblaoEn19_TrL6bEccwOD6a3r6bi9xrmfMB-eb2RtTxk3vXnxmONePBEOy_zhX6KOEI7aDi0DilfP1aErwcIvy9f3LC4MDBdFvoVhcP4v6htPk6VGQgD1dnFa9y_LkzililblmN2XLzue7ZIMey0uXBy9B4N7oDJFTkUvW59GN7gXOh4OBqMdnAgs-SEZSnOu3BCKOcffNhOt6w7q9en-0NPW5cVn4OFUUCmQ4968g7xjWVQh60PTiCijLzBF6_xy6fAbMkStJXLCOQCFFnhCOxE7rvUD5RsGvceL9V75zNO2gYCWKVKgok8XPjgaWUOKLhczMRVCCoXi2c9AYQs_M4Xgp8vgr8bU1uZ_jpm_1_FMxC7Vu0apMfn5i3T4X9nim0Ij1qIAlOMdaNoDkXZozWC8kquBPZs0hAN-tFpuyAwMBsOGnq-LL4bA9N7tUBxJ6by9D3u1LFia2oNPT_0Lc6JjMhwC9I0X8p1y22crmqUErAydbqTw2Gp_UdHVwKbZRr6-oG4XS18K1WcPAzlqwjnuc06pZkARvK9N69YeFpGRFPxJ2WtEDcwn_sqoGNzuIqcENWo3HmnM2RgUYdmjzEyo0bHwEnSS2tK0Meg_p2bFXIVuw7EyWjn0_d_5THUnE9QwAxreiEJpegNaRp6K5kuKP95dUgBbJLjBQ446HCiLcK_BD1rX4mrHJko27Dt-z7Ozd4_9KwWfttQ_vKfVQLvlxW5FqNrMWm3pnAifFCsmRUY9IfeHaL2f7TNc_wFVMXybnxGScf68O0DgHC7qqyRmJmu0FAZXHVumdpc5dDAUUG5Ul4jryV5OxgojwDZPs3lVJXtVqNyrBmIo8r1edpws6sIkyRIlqSEdQUfxiX5WRtz2QG7w5GLmmp4YG5cZYdCahLfmyxM36kpaGVxn9q8KA_tw65QYuywKsFeLWGOPISDQq_3GB22cunAxEkLL9kkeWlbZKgsZq3tF8xZxqxWB7qzoaWPrcr4L7S5PNa2Lwg5VuBi34vDl9HyDC3zWCE79Oy8QZMN9DVfeSCHFjjKqYnaYiOfFGiKzjxh-aX3uv0StqCt9O0GBVlMYPrRD90tsHgZzeLV8HG1tpSAUFqP9GIk8CWxZT5mYzJNmYwizxHgmxiQQBTtWkh5nLaBWzh2GQp6Yjfxb6CaiabzZ-u2zb9y65KQ31514RXCaBcoMASFlQz1KcsgtkOpCxbRfmmqcCXQFJK8L3GtRgi6peNXNhIm05MZ6XINS2GfoVk5lPamRbQkFJ1_LbKHNtdQwtNZIdEqKPLrzW21rluwuap9t2aK81gQw4KlbOePbVQePArcTapZa-1Xzmp0DIJ5SK9q-6Wc1uJeKHRAVfx9kLjTJWcb-lfhThdgYn5MyxbmMkW6-YmKmNXYXGbEGvoGPSHh8TcP9j4XeTIUCaXwzQkQYIHaN8k3s7fXKwkRMnLTvyCUPMdUJCZjFl3GfOgfMsOFbGuv7-8afr84yn1AeDap_NSnTZBbso2VlnPKg3c7ohGv8SZEEvQKacIvt5sXSVaSI1X8Wotau4olGtnGtYqlhLGPRBkq6E50pItcFtW75l3YRlr5G6zmTq7LUFadHmb1ezK92UImHl0Ba5ojX7ruYzmiHgFcJaCYCbutRdnTQnP_ETn37HKwYvMMSpO_NOBexnPdq0ewfMxGekHCznFbfFgXmoKLODcIJLbaYcUQTcmu2T87_2oNvy0Ywd9FNZIq_BCP2ju6KNyb0NovkXHPbjcWc1si1HlMAGpkjeduIUKI3mVmUZ3uDOksOTdg5XIV4XIfloyderw4_7mLcCC-nauyCdgzPPtCCnc5kUc_l8YdEMKWr2VFUQpLtol71r4d6z0Wyvumkh76FCjnfH9AYgCnLDUvovu3wePzFnrnD9zKRB1zYF0GWJNVy2ps_humQcPztybh8YInBHPPDh3HaOs0aVeMEbvdGdla_lrODuMqFzGkXSNA3nRKcNY0e_Px_VAa33d4-SC4Y1Wrh1lFJexhgfOI6NaZHYDTUM9RxJKf5sdglZelITj4u8X9GrSWa1UxP3pGHKCxwEmSChtvMRq6erbuo7kB38A9SAyW_oSxqhN_tvx4lORlWGHqSnzQF2tPOJkaGoummi07WUR8dk_kllDjF5IDKniFt3ZOyYpg3VWSpbgxn8IgJrduQR33d2XpMj_lHlv1-AVOlGhSBDDcTOW6uqW7YH76mIExJ0htuY79Vxkd_TtnJV4pUuvBE5RcU0cghnL73E1v0YTQPPTb_2DgoOEISVxTtWnRWx7kd0CRSoyb38X-WYhJp03lho5fEJSRTUOysQZQo6Yh56Dr1aMBo1PXlPbAt01DGP4fy8Iz83hN7xQR2SdK9_9QODFEtfurjSAAETeFVO6HXk0YfybKc1-VlhvNTsPD_ODpO9uTFDoDRIUg7kYfSUGnd13Je0JqCOsGzx6ZekiQV75aQ8DlatOGBgKYGBoO-Shya1zAMro6tc4VzaIDlXAF2WaWhhMUmtJiBM4wOLFPDp8NyvvxO2vJHZNKorGX6Zglw9Ix_slWrZyXz0ge7mjOCP4ikdtQYQei0KN_R16mLzuvXgbqEORs1531yDTVgJpUS7WcYvM_lGqIvrpB8iG9z1_KfkhXNVrWntR7E4MuuoydzupKvBQlFcCHiZnqLrpChNUi6ojbXugwvL2FzQ7cneRvvH1VGCNvb4HcJPW4gAAAAAAAAAAAAAAAAAAAAAABwwTHCEn',
            false,
        ];
    }
}
