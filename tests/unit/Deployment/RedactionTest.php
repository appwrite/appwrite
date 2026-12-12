<?php

declare(strict_types=1);

namespace Tests\Unit\Deployment;

use Appwrite\Deployment\Redaction;
use PHPUnit\Framework\TestCase;
use Utopia\Database\Document;

final class RedactionTest extends TestCase
{
    public function testSecretsAreOnlySecretVariables(): void
    {
        $resource = new Document([
            '$collection' => 'sites',
            'varsProject' => [
                new Document(['key' => 'STRIPE_KEY', 'value' => 'sk_live_project', 'secret' => true]),
                new Document(['key' => 'PUBLIC_URL', 'value' => 'https://example.com', 'secret' => false]),
            ],
            'vars' => [
                new Document(['key' => 'DB_PASSWORD', 'value' => 'hunter2', 'secret' => true]),
                new Document(['key' => 'EMPTY', 'value' => '', 'secret' => true]),
                new Document(['key' => 'DUPLICATE', 'value' => 'hunter2', 'secret' => true]),
                new Document(['key' => 'LEGACY', 'value' => 'plain']),
            ],
        ]);

        $this->assertSame(['sk_live_project', 'hunter2'], Redaction::secrets($resource, new Document()));
    }

    public function testFingerprintChangesWhenASecretIsRotatedOrDeleted(): void
    {
        $resource = static fn (array $vars): Document => new Document(['$collection' => 'functions', 'vars' => $vars]);
        $secret = new Document(['$id' => 'stripe', '$updatedAt' => '2026-12-09T10:00:00.000+00:00', 'key' => 'STRIPE_KEY', 'value' => 'sk_live_old', 'secret' => true]);
        $plain = new Document(['$id' => 'url', '$updatedAt' => '2026-12-09T10:00:00.000+00:00', 'key' => 'PUBLIC_URL', 'value' => 'https://example.com', 'secret' => false]);

        $submitted = Redaction::fingerprint($resource([$secret, $plain]), new Document());

        $this->assertSame($submitted, Redaction::fingerprint($resource([$plain, $secret]), new Document()), 'Order does not matter');
        $this->assertSame($submitted, Redaction::fingerprint($resource([$secret, new Document([...$plain->getArrayCopy(), '$updatedAt' => '2026-12-09T11:00:00.000+00:00'])]), new Document()), 'A plain variable does not count');
        $this->assertNotSame($submitted, Redaction::fingerprint($resource([new Document([...$secret->getArrayCopy(), '$updatedAt' => '2026-12-09T11:00:00.000+00:00', 'value' => 'sk_live_new']), $plain]), new Document()), 'A rotated secret changes it');
        $this->assertNotSame($submitted, Redaction::fingerprint($resource([$plain]), new Document()), 'A deleted secret changes it');
        $this->assertStringNotContainsString('sk_live_old', $submitted);
    }

    public function testSecretsIncludeEveryOverrideOfTheDeployment(): void
    {
        $resource = new Document([
            '$collection' => 'functions',
            'vars' => [new Document(['key' => 'STRIPE_KEY', 'value' => 'sk_live_function', 'secret' => true])],
        ]);
        $deployment = new Document(['overrides' => [
            'DATABASE_URL' => 'postgres://preview:hunter2@branch.example/app',
            'APPWRITE_DATABASE_PASSWORD' => 'hunter2',
            'APPWRITE_DATABASE_PORT' => '5432',
            'EMPTY' => '',
        ]]);

        $this->assertSame(
            ['sk_live_function', 'postgres://preview:hunter2@branch.example/app', 'hunter2', '5432'],
            Redaction::secrets($resource, $deployment),
        );
    }

    public function testUnreadableOverridesAddNoSecrets(): void
    {
        $this->assertSame([], Redaction::secrets(new Document(['$collection' => 'functions']), new Document(['overrides' => 'ciphertext'])));
    }

    public function testFingerprintChangesWhenOverridesAreRotatedClearedOrUnreadable(): void
    {
        $resource = new Document(['$collection' => 'functions']);
        $submitted = Redaction::fingerprint($resource, new Document(['overrides' => ['DATABASE_URL' => 'postgres://preview']]));

        $this->assertSame($submitted, Redaction::fingerprint($resource, new Document(['overrides' => ['DATABASE_URL' => 'postgres://preview']])));
        $this->assertNotSame($submitted, Redaction::fingerprint($resource, new Document(['overrides' => ['DATABASE_URL' => 'postgres://rotated']])), 'A rotated override value changes it');
        $this->assertNotSame($submitted, Redaction::fingerprint($resource, new Document(['overrides' => []])), 'Cleared overrides change it');
        $this->assertNotSame($submitted, Redaction::fingerprint($resource, new Document(['overrides' => 'ciphertext'])), 'Unreadable overrides change it');
        $this->assertSame(Redaction::fingerprint($resource, new Document()), Redaction::fingerprint($resource, new Document(['overrides' => []])), 'A deployment without overrides keeps the fingerprint it had before overrides');
        $this->assertStringNotContainsString('postgres://preview', $submitted);
        $this->assertNotSame(
            Redaction::fingerprint($resource, new Document(['overrides' => ['DATABASE_URL' => 'postgres://preview']]), 'key-one'),
            Redaction::fingerprint($resource, new Document(['overrides' => ['DATABASE_URL' => 'postgres://preview']]), 'key-two'),
            'Override values are hashed under the server secret',
        );
    }

    public function testSecretsOfResourceWithoutVariables(): void
    {
        $this->assertSame([], Redaction::secrets(new Document(['$collection' => 'functions']), new Document()));
    }

    public function testRedactsEverySecretOccurrence(): void
    {
        $logs = "DB_PASSWORD=hunter2\nconnecting with hunter2 to db\nSTRIPE=sk_live_project\nbuild ok";

        $this->assertSame(
            "DB_PASSWORD=***\nconnecting with *** to db\nSTRIPE=***\nbuild ok",
            Redaction::redact($logs, ['hunter2', 'sk_live_project']),
        );
    }

    public function testLongestSecretIsMaskedWhole(): void
    {
        // Replacing "abc" first would leave "***def" and leak the rest of the longer value
        $this->assertSame('A=*** B=***', Redaction::redact('A=abcdef B=abc', ['abc', 'abcdef']));
    }

    public function testRedactsBuildKeyByShape(): void
    {
        $key = API_KEY_EPHEMERAL . '_eyJhbGciOiJIUzI1NiJ9.eyJwcm9qZWN0SWQiOiJwMSJ9.c2lnbmF0dXJlLXBhcnQ_-';

        $this->assertSame(
            "APPWRITE_SITE_API_KEY=***\nnext line",
            Redaction::redact("APPWRITE_SITE_API_KEY={$key}\nnext line", []),
        );
    }

    public function testRedactsEveryBuildKeyAndKeepsTrailingText(): void
    {
        $key = API_KEY_EPHEMERAL . '_aaa.bbb.ccc';

        $this->assertSame('first *** second ***. done', Redaction::redact("first {$key} second {$key}. done", []));
    }

    public function testRedactsBuildKeyFollowedByDottedText(): void
    {
        $key = API_KEY_EPHEMERAL . '_aaa.bbb.ccc';

        $this->assertSame('wrote ***.json', Redaction::redact("wrote {$key}.json", []));
    }

    public function testLeavesKeyLookalikesIntact(): void
    {
        $logs = API_KEY_EPHEMERAL . '_storage ' . API_KEY_EPHEMERAL . '_a.b ' . API_KEY_EPHEMERAL . '_a..c';

        $this->assertSame($logs, Redaction::redact($logs, []));
    }

    public function testLeavesLogsWithoutSecretsIntact(): void
    {
        $logs = "\033[32mBuild succeeded\033[0m\nephemeral storage: 1GB\n";

        $this->assertSame($logs, Redaction::redact($logs, ['', 'not-present']));
    }
}
