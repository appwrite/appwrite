<?php

declare(strict_types=1);

namespace Tests\Unit\Platform\Workers;

use Appwrite\Platform\Modules\Alerts\Services\Workers as AlertsWorkers;
use Appwrite\Platform\Modules\Databases\Services\Workers as DatabasesWorkers;
use Appwrite\Platform\Modules\Distribution\Services\Workers as DistributionWorkers;
use Appwrite\Platform\Modules\Functions\Services\Workers as FunctionsWorkers;
use Appwrite\Platform\Modules\Usage\Services\Workers as UsageWorkers;
use Appwrite\Platform\Modules\Videos\Services\Workers as VideosWorkers;
use Appwrite\Platform\Services\Workers;
use Appwrite\Platform\Workers\Notifications;
use PHPUnit\Framework\TestCase;
use Utopia\Config\Config;

final class RegistrationTest extends TestCase
{
    public function testNotificationsWorkerIsRegistered(): void
    {
        $service = new Workers();

        $this->assertInstanceOf(Notifications::class, $service->getAction('notifications'));
        $this->assertArrayNotHasKey('mails', $service->getActions());
        $this->assertArrayNotHasKey('functions', $service->getActions());
        $this->assertArrayNotHasKey('screenshots', (new FunctionsWorkers())->getActions());
        $this->assertArrayNotHasKey('webhooks', $service->getActions());
    }

    public function testRegisteredWorkerNamesMatchConfigWithoutDuplicates(): void
    {
        $names = [];
        foreach ([new Workers(), new AlertsWorkers(), new DatabasesWorkers(), new DistributionWorkers(), new FunctionsWorkers(), new UsageWorkers(), new VideosWorkers()] as $service) {
            foreach ($service->getActions() as $key => $action) {
                $name = \strtolower((string) $key);
                $this->assertArrayNotHasKey($name, $names, "Duplicate worker action '{$name}'");
                $names[$name] = true;
            }
        }

        $registered = \array_keys($names);
        \sort($registered);
        $expected = \array_keys(Config::getParam('workers'));
        \sort($expected);

        $this->assertSame($expected, $registered);
        $this->assertSame(1, Config::getParam('workers')['databases']['coroutines']);
        $this->assertSame(8, Config::getParam('workers')['stats-usage']['coroutines']);
    }
}
