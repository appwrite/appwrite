<?php

declare(strict_types=1);

namespace Tests\Unit\Deployment;

use Appwrite\Deployment\BuildRedactor;
use Appwrite\Deployment\Redaction;
use PHPUnit\Framework\TestCase;
use Utopia\Database\Document;

final class BuildRedactorTest extends TestCase
{
    public function testMasksTheSecretsTheBuildWasSubmittedWith(): void
    {
        $function = $this->functionWithSecret('sk_live_current', '2026-12-09T10:00:00.000+00:00');
        $redactor = new BuildRedactor(Redaction::fingerprint($function, new Document()));
        $redactor->observe($function, new Document());

        $this->assertSame('STRIPE_KEY=' . Redaction::MASK, $redactor->redact('STRIPE_KEY=sk_live_current'));
    }

    public function testWithholdsOutputWhenASecretChangedBeforeTheFirstRead(): void
    {
        // Submitted with the old value, rotated before the first log batch arrived
        $redactor = new BuildRedactor(Redaction::fingerprint($this->functionWithSecret('sk_live_old', '2026-12-09T10:00:00.000+00:00'), new Document()));
        $redactor->observe($this->functionWithSecret('sk_live_new', '2026-12-09T10:00:05.000+00:00'), new Document());

        $this->assertSame(Redaction::HIDDEN, $redactor->redact('STRIPE_KEY=sk_live_old'), 'The old value cannot be masked, so the output is withheld');
        $this->assertSame('', $redactor->redact('still printing sk_live_old'), 'Later batches are withheld without repeating the notice');
    }

    public function testWithholdsOutputWhenASecretWasDeletedBeforeTheFirstRead(): void
    {
        $redactor = new BuildRedactor(Redaction::fingerprint($this->functionWithSecret('sk_live_old', '2026-12-09T10:00:00.000+00:00'), new Document()));
        $redactor->observe(new Document(['$id' => 'function-1', '$collection' => 'functions', 'vars' => []]), new Document());

        $this->assertSame(Redaction::HIDDEN, $redactor->redact('STRIPE_KEY=sk_live_old'));
    }

    public function testKeepsMaskingASecretRotatedMidBuild(): void
    {
        $function = $this->functionWithSecret('sk_live_old', '2026-12-09T10:00:00.000+00:00');
        $redactor = new BuildRedactor(Redaction::fingerprint($function, new Document()));
        $redactor->observe($function, new Document());
        $redactor->observe($this->functionWithSecret('sk_live_new', '2026-12-09T10:05:00.000+00:00'), new Document());

        $this->assertSame(Redaction::MASK . ' ' . Redaction::MASK, $redactor->redact('sk_live_old sk_live_new'));
    }

    public function testMasksABuildSubmittedWithoutAFingerprint(): void
    {
        $redactor = new BuildRedactor('');
        $redactor->observe($this->functionWithSecret('sk_live_current', '2026-12-09T10:00:00.000+00:00'), new Document());

        $this->assertSame('STRIPE_KEY=' . Redaction::MASK, $redactor->redact('STRIPE_KEY=sk_live_current'));
    }

    public function testMasksTheDeploymentOverrides(): void
    {
        $function = new Document(['$id' => 'function-1', '$collection' => 'functions', 'vars' => []]);
        $deployment = new Document(['overrides' => ['DATABASE_URL' => 'postgres://preview:hunter2@branch.example/app']]);
        $redactor = new BuildRedactor(Redaction::fingerprint($function, $deployment));
        $redactor->observe($function, $deployment);

        $this->assertSame('DATABASE_URL=' . Redaction::MASK, $redactor->redact('DATABASE_URL=postgres://preview:hunter2@branch.example/app'));
    }

    public function testWithholdsOutputWhenOverridesWereClearedBeforeTheFirstRead(): void
    {
        $function = new Document(['$id' => 'function-1', '$collection' => 'functions', 'vars' => []]);
        $redactor = new BuildRedactor(Redaction::fingerprint($function, new Document(['overrides' => ['DATABASE_URL' => 'postgres://preview']])));
        $redactor->observe($function, new Document(['overrides' => []]));

        $this->assertSame(Redaction::HIDDEN, $redactor->redact('DATABASE_URL=postgres://preview'));
    }

    public function testWithholdsOutputWhenAnOverrideWasRotatedBeforeTheFirstRead(): void
    {
        $function = new Document(['$id' => 'function-1', '$collection' => 'functions', 'vars' => []]);
        $redactor = new BuildRedactor(Redaction::fingerprint($function, new Document(['overrides' => ['DATABASE_URL' => 'postgres://old-secret']])));
        $redactor->observe($function, new Document(['overrides' => ['DATABASE_URL' => 'postgres://new-secret']]));

        $this->assertSame(Redaction::HIDDEN, $redactor->redact('DATABASE_URL=postgres://old-secret'), 'The old value cannot be masked, so the output is withheld');
    }

    public function testRotatingTheServerSecretAloneDoesNotWithholdOutput(): void
    {
        $previous = ['_APP_OPENSSL_KEY_CURRENT' => \getenv('_APP_OPENSSL_KEY_CURRENT'), '_APP_OPENSSL_KEY_V1' => \getenv('_APP_OPENSSL_KEY_V1'), '_APP_OPENSSL_KEY_V2' => \getenv('_APP_OPENSSL_KEY_V2')];
        $function = new Document(['$id' => 'function-1', '$collection' => 'functions', 'vars' => []]);
        $deployment = new Document(['overrides' => ['DATABASE_URL' => 'postgres://preview']]);

        try {
            \putenv('_APP_OPENSSL_KEY_V1=key-one');
            \putenv('_APP_OPENSSL_KEY_V2=key-two');
            \putenv('_APP_OPENSSL_KEY_CURRENT=1');
            $redactor = new BuildRedactor(Redaction::fingerprint($function, $deployment));

            \putenv('_APP_OPENSSL_KEY_CURRENT=2');
            $redactor->observe($function, $deployment);

            $this->assertSame('DATABASE_URL=' . Redaction::MASK, $redactor->redact('DATABASE_URL=postgres://preview'));
        } finally {
            foreach ($previous as $name => $value) {
                \putenv($value === false ? $name : $name . '=' . $value);
            }
        }
    }

    public function testKeepsMaskingOverridesClearedMidBuild(): void
    {
        $function = new Document(['$id' => 'function-1', '$collection' => 'functions', 'vars' => []]);
        $deployment = new Document(['overrides' => ['DATABASE_URL' => 'postgres://preview']]);
        $redactor = new BuildRedactor(Redaction::fingerprint($function, $deployment));
        $redactor->observe($function, $deployment);
        $redactor->observe($function, new Document(['overrides' => []]));

        $this->assertSame('DATABASE_URL=' . Redaction::MASK, $redactor->redact('DATABASE_URL=postgres://preview'));
    }

    private function functionWithSecret(string $value, string $updatedAt): Document
    {
        return new Document([
            '$id' => 'function-1',
            '$collection' => 'functions',
            'vars' => [new Document(['$id' => 'stripe', '$updatedAt' => $updatedAt, 'key' => 'STRIPE_KEY', 'value' => $value, 'secret' => true])],
        ]);
    }
}
