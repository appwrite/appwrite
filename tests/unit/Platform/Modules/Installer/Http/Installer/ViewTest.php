<?php

declare(strict_types=1);

namespace Tests\Unit\Platform\Modules\Installer\Http\Installer;

use PHPUnit\Framework\TestCase;
use Throwable;

final class ViewTest extends TestCase
{
    public function testDatabaseOptionsFollowPreferredOrder(): void
    {
        $html = $this->render();
        $postgres = strpos($html, '>PostgreSQL</div>');
        $maria = strpos($html, '>MariaDB</div>');
        $mongo = strpos($html, '>MongoDB</div>');

        $this->assertNotFalse($postgres);
        $this->assertNotFalse($maria);
        $this->assertNotFalse($mongo);
        $this->assertLessThan($maria, $postgres);
        $this->assertLessThan($mongo, $maria);
    }

    public function testHttpsFreshInstallStartsAutomatic(): void
    {
        $html = $this->render();

        $this->assertStringContainsString('data-default-force-https="false"', $html);
        $this->assertStringContainsString('data-force-https-pending="true"', $html);
        $this->assertAutomatic($html);
    }

    public function testHttpsFreshInstallStartsAutomaticForPublicHostname(): void
    {
        $html = $this->render([
            'vars' => [
                '_APP_DOMAIN' => ['default' => 'appwrite.example.com'],
                '_APP_OPTIONS_FORCE_HTTPS' => ['default' => 'enabled'],
            ],
        ]);

        $this->assertStringContainsString('data-default-force-https="true"', $html);
        $this->assertAutomatic($html);
    }

    public function testHttpsFreshInstallStartsAutomaticOverStoredDisabled(): void
    {
        $html = $this->render([
            'vars' => [
                '_APP_DOMAIN' => ['default' => 'appwrite.example.com'],
                '_APP_OPTIONS_FORCE_HTTPS' => ['default' => 'disabled'],
            ],
        ]);

        $this->assertStringContainsString('data-default-force-https="true"', $html);
        $this->assertAutomatic($html);
    }

    public function testHttpsFreshInstallStartsAutomaticForPrivateHostname(): void
    {
        $html = $this->render([
            'vars' => [
                '_APP_DOMAIN' => ['default' => 'nas.lan'],
            ],
        ]);

        $this->assertStringContainsString('data-default-force-https="false"', $html);
        $this->assertAutomatic($html);
    }

    public function testHttpsUpgradeShowsCarriedOverEnabled(): void
    {
        $html = $this->render([
            'isUpgrade' => true,
            'vars' => [
                '_APP_OPTIONS_FORCE_HTTPS' => ['default' => 'enabled'],
            ],
        ]);

        $this->assertStringContainsString('data-default-force-https="true"', $html);
        $this->assertStringContainsString('data-force-https-pending="false"', $html);
        $this->assertCarriedOver($html, true);
    }

    public function testHttpsUpgradeShowsCarriedOverDisabled(): void
    {
        $html = $this->render([
            'isUpgrade' => true,
            'vars' => [
                '_APP_DOMAIN' => ['default' => 'appwrite.example.com'],
                '_APP_OPTIONS_FORCE_HTTPS' => ['default' => 'disabled'],
            ],
        ]);

        $this->assertStringContainsString('data-default-force-https="false"', $html);
        $this->assertStringContainsString('data-force-https-pending="false"', $html);
        $this->assertCarriedOver($html, false);
    }

    public function testHttpsUpgradeKeepsLegacyValuePending(): void
    {
        $html = $this->render([
            'isUpgrade' => true,
            'vars' => [
                '_APP_DOMAIN' => ['default' => 'appwrite.example.com'],
                '_APP_OPTIONS_FORCE_HTTPS' => ['default' => 'true'],
            ],
        ]);

        $this->assertStringContainsString('data-force-https-pending="true"', $html);
        $this->assertPending($html, true);
        $this->assertSame('Keep current value (true)', $this->hintText($html));
    }

    public function testHttpsUpgradeWarnsThatALegacyValueServesHttp(): void
    {
        $html = $this->render([
            'isUpgrade' => true,
            'vars' => [
                '_APP_DOMAIN' => ['default' => 'appwrite.example.com'],
                '_APP_OPTIONS_FORCE_HTTPS' => ['default' => 'true'],
            ],
        ]);

        $warning = $this->warning($html);

        $this->assertStringStartsWith('<span id="force-https-warning" class="typography-text-xs-400 text-warning" data-force-https-warning>', $warning);
        $this->assertSame(
            "Only 'enabled' turns HTTPS on, so the current value serves plain HTTP links. Turn this on, or upgrade with --force-https=enabled, to switch to HTTPS.",
            $this->text($warning),
        );
        $this->assertGreaterThan(strpos($html, '<span id="force-https-pending"'), strpos($html, '<span id="force-https-warning"'), 'The warning follows the kept value');
    }

    public function testHttpsUpgradeEscapesLegacyValue(): void
    {
        $html = $this->render([
            'isUpgrade' => true,
            'vars' => [
                '_APP_OPTIONS_FORCE_HTTPS' => ['default' => '<b>"yes"</b>'],
            ],
        ]);

        $this->assertStringNotContainsString('<b>"yes"</b>', $html);
        $this->assertSame('Keep current value (&lt;b&gt;&quot;yes&quot;&lt;/b&gt;)', $this->hintText($html));
    }

    public function testHttpsDescriptionSteersTlsProxiesToHttpsPort(): void
    {
        $html = $this->render();

        $this->assertStringContainsString('forward it to the HTTPS port or turn this off', $html);
        $this->assertStringNotContainsString('including through a reverse proxy', $html);
    }

    public function testPortsAcceptHostBinding(): void
    {
        $html = $this->render([
            'isUpgrade' => true,
            'defaultHttpPort' => '127.0.0.1:8080',
            'defaultHttpsPort' => '127.0.0.1:8443',
        ]);

        $this->assertMatchesRegularExpression('/type="text"\s+id="http-port"[^>]*value="127\.0\.0\.1:8080"/', $html);
        $this->assertMatchesRegularExpression('/type="text"\s+id="https-port"[^>]*value="127\.0\.0\.1:8443"/', $html);
        $this->assertStringContainsString('data-default-http-port="127.0.0.1:8080"', $html);
    }

    public function testUpgradeWithoutDetectedDatabaseRemainsSelectable(): void
    {
        $html = $this->render([
            'isUpgrade' => true,
            'lockedDatabase' => null,
        ]);

        $this->assertStringNotContainsString('data-locked-database=', $html);
        $this->assertStringNotContainsString('selector-group is-locked', $html);
        $this->assertDoesNotMatchRegularExpression('/<input type="radio" name="database"[^>]*disabled/', $html);
        $this->assertMatchesRegularExpression('/name="database" value="postgresql"[^>]*checked/', $html);
    }

    public function testUpgradeWithDetectedDatabaseRemainsLocked(): void
    {
        $html = $this->render([
            'isUpgrade' => true,
            'lockedDatabase' => 'mongodb',
        ]);

        $this->assertStringContainsString('data-locked-database="mongodb"', $html);
        $this->assertStringContainsString('selector-group is-locked', $html);
        $this->assertMatchesRegularExpression('/name="database" value="mongodb"[^>]*checked/', $html);
        $this->assertMatchesRegularExpression('/name="database" value="postgresql"[^>]*disabled/', $html);
    }

    public function testUpgradeWithDetectedSeparateTopologyPreselectsSeparate(): void
    {
        $html = $this->render([
            'isUpgrade' => true,
            'topology' => 'separate',
        ]);

        $this->assertStringContainsString('data-topology="separate"', $html);
        $this->assertMatchesRegularExpression('/name="topology" value="separate"[^>]*checked/', $html);
        $this->assertDoesNotMatchRegularExpression('/name="topology" value="combined"[^>]*checked/', $html);
    }

    public function testReviewShowsAutomaticHttpsForFreshInstall(): void
    {
        $html = $this->render([
            'step' => 4,
            'vars' => [
                '_APP_OPTIONS_FORCE_HTTPS' => ['default' => 'enabled'],
            ],
        ]);

        $this->assertReviewBadge($html, 'badge-neutral', 'Automatic');
    }

    public function testReviewShowsKeepCurrentForUpgradeWithLegacyValue(): void
    {
        $html = $this->render([
            'step' => 4,
            'isUpgrade' => true,
            'vars' => [
                '_APP_OPTIONS_FORCE_HTTPS' => ['default' => 'true'],
            ],
        ]);

        $this->assertReviewBadge($html, 'badge-neutral', 'Keep current');
    }

    public function testReviewShowsHttpsForUpgradeWithHttpsEnabled(): void
    {
        $html = $this->render([
            'step' => 4,
            'isUpgrade' => true,
            'vars' => [
                '_APP_OPTIONS_FORCE_HTTPS' => ['default' => 'enabled'],
            ],
        ]);

        $this->assertReviewBadge($html, 'badge-success', 'HTTPS');
    }

    public function testReviewShowsHttpForUpgradeWithHttpsDisabled(): void
    {
        $html = $this->render([
            'step' => 4,
            'isUpgrade' => true,
            'vars' => [
                '_APP_OPTIONS_FORCE_HTTPS' => ['default' => 'disabled'],
            ],
        ]);

        $this->assertReviewBadge($html, 'badge-neutral', 'HTTP');
    }

    private function assertAutomatic(string $html): void
    {
        $this->assertPending($html, false);
        $this->assertStringStartsWith('Automatic: ', $this->hintText($html));
    }

    private function assertPending(string $html, bool $warned): void
    {
        $toggle = $this->toggle($html);
        $describedBy = 'force-https-description force-https-pending' . ($warned ? ' force-https-warning' : '');

        $this->assertStringContainsString(' data-pending', $toggle);
        $this->assertStringNotContainsString(' checked', $toggle);
        $this->assertStringContainsString('aria-describedby="' . $describedBy . '"', $toggle);
        $this->assertStringNotContainsString('is-hidden', $this->hint($html));
        $this->assertSame($warned, str_contains($html, ' data-force-https-warning'));
    }

    private function assertCarriedOver(string $html, bool $enabled): void
    {
        $toggle = $this->toggle($html);

        $this->assertStringNotContainsString(' data-pending', $toggle);
        $this->assertSame($enabled, str_contains($toggle, ' checked'));
        $this->assertStringContainsString('aria-describedby="force-https-description"', $toggle);
        $this->assertStringContainsString('is-hidden', $this->hint($html));
        $this->assertStringNotContainsString(' data-force-https-warning', $html);
    }

    private function assertReviewBadge(string $html, string $variant, string $label): void
    {
        $marker = strpos($html, ' data-review-https-badge>');
        $this->assertNotFalse($marker, 'Step 4 renders the HTTPS badge');

        $start = strrpos(substr($html, 0, $marker), '<span ');
        $this->assertNotFalse($start, 'The HTTPS badge is a span');

        $badge = $this->element(substr($html, $start), '<span ', '</span>', 'The HTTPS badge is closed');

        $this->assertStringStartsWith('<span class="badge ' . $variant . ' ', $badge);
        $this->assertStringEndsWith('" data-review-https-badge>' . $label . '</span>', $badge);
    }

    private function toggle(string $html): string
    {
        return $this->element($html, '<input type="checkbox" id="force-https"', '>', 'Step 1 renders the HTTPS toggle');
    }

    private function hint(string $html): string
    {
        return $this->element($html, '<span id="force-https-pending"', '</span>', 'Step 1 renders the pending HTTPS hint');
    }

    private function hintText(string $html): string
    {
        return $this->text($this->hint($html));
    }

    private function warning(string $html): string
    {
        return $this->element($html, '<span id="force-https-warning"', '</span>', 'Step 1 renders the HTTPS warning');
    }

    private function text(string $span): string
    {
        return substr($span, strpos($span, '>') + 1, -strlen('</span>'));
    }

    private function element(string $html, string $opening, string $closing, string $message): string
    {
        $start = strpos($html, $opening);
        $this->assertNotFalse($start, $message);

        $end = strpos($html, $closing, $start + strlen($opening));
        $this->assertNotFalse($end, $message);

        return substr($html, $start, $end + strlen($closing) - $start);
    }

    private function render(array $values = []): string
    {
        $step = 1;
        $isUpgrade = false;
        $lockedDatabase = null;
        $topology = 'combined';
        $vars = [];
        $enabledDatabases = ['postgresql', 'mariadb', 'mongodb'];
        $csrfToken = 'test-token';

        extract($values, EXTR_OVERWRITE);

        ob_start();
        try {
            include dirname(__DIR__, 7) . '/app/views/install/installer.phtml';
            return (string) ob_get_clean();
        } catch (Throwable $error) {
            ob_end_clean();
            throw $error;
        }
    }
}
