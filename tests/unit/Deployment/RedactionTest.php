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

        $this->assertSame(['sk_live_project', 'hunter2'], Redaction::secrets($resource));
    }

    public function testSecretsOfResourceWithoutVariables(): void
    {
        $this->assertSame([], Redaction::secrets(new Document(['$collection' => 'functions'])));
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
