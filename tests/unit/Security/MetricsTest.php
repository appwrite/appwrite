<?php

declare(strict_types=1);

namespace Tests\Unit\Security;

use Appwrite\Security\Metrics;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use Utopia\Telemetry\Adapter\Test;
use Utopia\Telemetry\Counter;

/**
 * A telemetry adapter that keeps every counter's additions with their attributes.
 */
final class RecordingTelemetry extends Test
{
    /** @var array<string, list<array<string, mixed>>> */
    public array $added = [];

    public function createCounter(string $name, ?string $unit = null, ?string $description = null, array $advisory = []): Counter
    {
        $added = &$this->added;

        return new class ($name, $added) extends Counter {
            /** @param array<string, list<array<string, mixed>>> $added */
            public function __construct(private readonly string $name, private array &$added)
            {
            }

            public function add(float|int $amount, iterable $attributes = []): void
            {
                $this->added[$this->name][] = \is_array($attributes) ? $attributes : \iterator_to_array($attributes);
            }
        };
    }
}

final class MetricsTest extends TestCase
{
    /**
     * @return array<string, array{0: list<string>, 1: string}>
     */
    public static function schemes(): array
    {
        return [
            'none' => [[], 'none'],
            'key' => [['x-appwrite-key'], 'key'],
            'cookie is a session' => [['cookie'], 'session'],
            'fallback cookies are a session' => [['x-fallback-cookies'], 'session'],
            'two session headers are one kind' => [['cookie', 'x-appwrite-session'], 'session'],
            'kinds in a fixed order' => [['authorization', 'x-appwrite-jwt', 'x-appwrite-key'], 'key+jwt+bearer'],
            'unrelated headers' => [['x-appwrite-project', 'user-agent'], 'none'],
        ];
    }

    /**
     * @param list<string> $headers
     */
    #[DataProvider('schemes')]
    public function testAuthSchemeNamesTheKindsOfCredentialPresent(array $headers, string $expected): void
    {
        $this->assertSame($expected, Metrics::authScheme(fn (string $header): bool => \in_array($header, $headers, true)));
    }

    public function testAuthSchemeHasAtMostSixteenValues(): void
    {
        $headers = \array_merge(...\array_values(Metrics::CREDENTIALS));
        $seen = [];
        for ($mask = 0; $mask < 2 ** \count($headers); $mask++) {
            $present = \array_filter($headers, fn (string $header, int $index): bool => ($mask >> $index & 1) === 1, ARRAY_FILTER_USE_BOTH);
            $seen[Metrics::authScheme(fn (string $header): bool => \in_array($header, $present, true))] = true;
        }

        $this->assertCount(16, $seen);
    }

    /**
     * @return array<string, array{0: ?string, 1: string}>
     */
    public static function reasons(): array
    {
        return [
            'wrong password' => ['user_invalid_credentials', 'credentials'],
            'expired key' => ['project_key_expired', 'key'],
            'missing scope' => ['general_unauthorized_scope', 'scope'],
            'document permission' => ['user_unauthorized', 'permission'],
            'mfa' => ['user_more_factors_required', 'mfa'],
            'blocked user' => ['user_blocked', 'blocked'],
            'disabled service' => ['general_service_disabled', 'disabled'],
            'unknown origin' => ['general_unknown_origin', 'mismatch'],
            'forbidden' => ['general_access_forbidden', 'forbidden'],
            'abuse limit' => ['general_rate_limit_exceeded', 'rate_limit'],
            'firewall deny' => ['access_denied', 'waf'],
            'firewall challenge' => ['waf_request_challenged', 'waf'],
            'not listed' => ['document_delete_restricted', 'other'],
            'no error' => [null, 'other'],
        ];
    }

    #[DataProvider('reasons')]
    public function testReasonGroupsErrorTypes(?string $type, string $expected): void
    {
        $this->assertSame($expected, Metrics::reason($type));
    }

    public function testAttemptsAreOnlyTheListedRoutes(): void
    {
        $this->assertSame(['session', 'email_password'], Metrics::attempt('post', '/v1/account/sessions/email'));
        $this->assertSame(['signup', 'email_password'], Metrics::attempt('POST', '/v1/account'));
        $this->assertSame(['recovery_confirm', 'otp'], Metrics::attempt('PUT', '/v1/account/recovery/otp'));
        $this->assertNull(Metrics::attempt('GET', '/v1/account'));
        $this->assertNull(Metrics::attempt('GET', '/v1/account/sessions/oauth2/:provider/redirect'));
        $this->assertNull(Metrics::attempt('POST', null));
    }

    public function testOutcomeFollowsTheStatus(): void
    {
        $this->assertSame('success', Metrics::outcome(201));
        $this->assertSame('success', Metrics::outcome(301));
        $this->assertSame('failure', Metrics::outcome(400));
        $this->assertSame('failure', Metrics::outcome(401));
        $this->assertSame('limited', Metrics::outcome(429));
        $this->assertSame('error', Metrics::outcome(503));
    }

    public function testAFailedSignInIsAnAttemptAndADenial(): void
    {
        $telemetry = new RecordingTelemetry();

        (new Metrics($telemetry))->answered('POST', '/v1/account/sessions/email', 401, 'none', 'user_invalid_credentials');

        $this->assertSame([['auth.scheme' => 'none']], $telemetry->added['http.server.request.credentials']);
        $this->assertSame(
            [['reason' => 'credentials', 'error.type' => 'user_invalid_credentials', 'auth.scheme' => 'none']],
            $telemetry->added['http.server.denied'],
        );
        $this->assertSame(
            [['auth.operation' => 'session', 'auth.method' => 'email_password', 'outcome' => 'failure']],
            $telemetry->added['auth.attempts'],
        );
        $this->assertArrayNotHasKey('abuse.limited', $telemetry->added);
    }

    public function testAnAbuseLimitIsCountedByRoute(): void
    {
        $telemetry = new RecordingTelemetry();

        (new Metrics($telemetry))->answered('post', '/v1/account/recovery', 429, 'none', 'general_rate_limit_exceeded');

        $this->assertSame([['http.request.method' => 'POST', 'http.route' => '/v1/account/recovery']], $telemetry->added['abuse.limited']);
        $this->assertSame('rate_limit', $telemetry->added['http.server.denied'][0]['reason']);
        $this->assertSame('limited', $telemetry->added['auth.attempts'][0]['outcome']);
    }

    public function testASuccessfulReadIsOnlyCountedByItsCredentials(): void
    {
        $telemetry = new RecordingTelemetry();

        (new Metrics($telemetry))->answered('GET', '/v1/databases', 200, 'key', null);

        $this->assertSame(['http.server.request.credentials' => [['auth.scheme' => 'key']]], $telemetry->added);
    }

    public function testARefusalOutsideTheApiIsADenialWithoutCredentialsCount(): void
    {
        $telemetry = new RecordingTelemetry();

        (new Metrics($telemetry))->answered('GET', null, 403, 'none', 'access_denied');

        $this->assertArrayNotHasKey('http.server.request.credentials', $telemetry->added);
        $this->assertSame([['reason' => 'waf', 'error.type' => 'access_denied', 'auth.scheme' => 'none']], $telemetry->added['http.server.denied']);
    }
}
