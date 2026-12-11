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
        $redactor = new BuildRedactor(Redaction::fingerprint($function));
        $redactor->observe($function);

        $this->assertSame('STRIPE_KEY=' . Redaction::MASK, $redactor->redact('STRIPE_KEY=sk_live_current'));
    }

    public function testWithholdsOutputWhenASecretChangedBeforeTheFirstRead(): void
    {
        // Submitted with the old value, rotated before the first log batch arrived
        $redactor = new BuildRedactor(Redaction::fingerprint($this->functionWithSecret('sk_live_old', '2026-12-09T10:00:00.000+00:00')));
        $redactor->observe($this->functionWithSecret('sk_live_new', '2026-12-09T10:00:05.000+00:00'));

        $this->assertSame(Redaction::HIDDEN, $redactor->redact('STRIPE_KEY=sk_live_old'), 'The old value cannot be masked, so the output is withheld');
        $this->assertSame('', $redactor->redact('still printing sk_live_old'), 'Later batches are withheld without repeating the notice');
    }

    public function testWithholdsOutputWhenASecretWasDeletedBeforeTheFirstRead(): void
    {
        $redactor = new BuildRedactor(Redaction::fingerprint($this->functionWithSecret('sk_live_old', '2026-12-09T10:00:00.000+00:00')));
        $redactor->observe(new Document(['$id' => 'function-1', '$collection' => 'functions', 'vars' => []]));

        $this->assertSame(Redaction::HIDDEN, $redactor->redact('STRIPE_KEY=sk_live_old'));
    }

    public function testKeepsMaskingASecretRotatedMidBuild(): void
    {
        $function = $this->functionWithSecret('sk_live_old', '2026-12-09T10:00:00.000+00:00');
        $redactor = new BuildRedactor(Redaction::fingerprint($function));
        $redactor->observe($function);
        $redactor->observe($this->functionWithSecret('sk_live_new', '2026-12-09T10:05:00.000+00:00'));

        $this->assertSame(Redaction::MASK . ' ' . Redaction::MASK, $redactor->redact('sk_live_old sk_live_new'));
    }

    public function testMasksABuildSubmittedWithoutAFingerprint(): void
    {
        $redactor = new BuildRedactor('');
        $redactor->observe($this->functionWithSecret('sk_live_current', '2026-12-09T10:00:00.000+00:00'));

        $this->assertSame('STRIPE_KEY=' . Redaction::MASK, $redactor->redact('STRIPE_KEY=sk_live_current'));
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
