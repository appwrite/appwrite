<?php

declare(strict_types=1);

namespace Tests\Unit\Platform\Tasks;

use Appwrite\Auth\EncryptionKey;
use Appwrite\Platform\Tasks\Install;
use PHPUnit\Framework\TestCase;

final class InstallTest extends TestCase
{
    /**
     * @return array<string, array<string, mixed>>
     */
    private static function variables(string $signingKey): array
    {
        return [
            '_APP_SIGNING_KEY_V1' => ['name' => '_APP_SIGNING_KEY_V1', 'default' => $signingKey, 'filter' => 'token'],
        ];
    }

    public function testFreshInstallGeneratesSigningKey(): void
    {
        $input = (new Install())->prepareEnvironmentVariables([], self::variables(''), shouldGenerateSecrets: true);

        $this->assertFalse(EncryptionKey::isInsecure($input['_APP_SIGNING_KEY_V1']));
    }

    public function testUpgradeGeneratesMissingSigningKey(): void
    {
        $input = (new Install())->prepareEnvironmentVariables([], self::variables(''), shouldGenerateSecrets: false);

        $this->assertFalse(EncryptionKey::isInsecure($input['_APP_SIGNING_KEY_V1']));
    }

    public function testUpgradeKeepsExistingSigningKey(): void
    {
        $input = (new Install())->prepareEnvironmentVariables([], self::variables('installed-signing-key'), shouldGenerateSecrets: false);

        $this->assertSame('installed-signing-key', $input['_APP_SIGNING_KEY_V1']);
    }
}
