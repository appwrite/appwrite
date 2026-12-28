<?php

namespace Utopia\Analytics\Tests\E2E;

use PHPUnit\Framework\Attributes\Depends;
use PHPUnit\Framework\Attributes\Group;
use PHPUnit\Framework\TestCase;
use Utopia\Analytics\Adapter\Appwrite;
use Utopia\Analytics\Adapter\GoogleAnalytics;
use Utopia\Analytics\Adapter\HubSpot;
use Utopia\Analytics\Adapter\Mixpanel;
use Utopia\Analytics\Adapter\Orbit;
use Utopia\Analytics\Adapter\Plausible;
use Utopia\Analytics\Adapter\ReoDev;
use Utopia\Analytics\Event;
use Utopia\System\System;

class AnalyticsTest extends TestCase
{
    /** @var GoogleAnalytics */
    public $ga;

    /** @var Plausible */
    public $pa;

    /** @var Orbit */
    public $orbit;

    /** @var Mixpanel */
    public $mp;

    /** @var HubSpot */
    public $hs;

    /** @var ReoDev */
    public $reodev;

    /** @var Appwrite */
    public $appwrite;

    protected function setUp(): void
    {
        $this->ga = new GoogleAnalytics(System::getEnv('GA_TID') ?? '', System::getEnv('GA_CID') ?? '');
        $this->pa = new Plausible(System::getEnv('PA_DOMAIN') ?? '', System::getEnv('PA_APIKEY') ?? '', 'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/74.0.3729.169 Safari/537.36', '192.168.0.1');
        $this->orbit = new Orbit(System::getEnv('OR_WORKSPACEID') ?? '', System::getEnv('OR_APIKEY') ?? '', 'Utopia Testing Suite');
        $this->mp = new Mixpanel(System::getEnv('MP_PROJECT_TOKEN') ?? '');
        $this->hs = new HubSpot(System::getEnv('HS_APIKEY') ?? '');
        $this->reodev = new ReoDev(System::getEnv('REO_APIKEY') ?? '');
        $this->appwrite = new Appwrite(System::getEnv('AW_PROJECT_ID') ?? '', System::getEnv('AW_PROPERTY_ID') ?? '', System::getEnv('AW_APIKEY') ?? '', System::getEnv('AW_ENDPOINT') ?: 'https://cloud.appwrite.io/v1');
    }

    /**
     * Skips the test unless every provider credential it needs is set.
     */
    private function requireEnv(string ...$names): void
    {
        foreach ($names as $name) {
            if (empty(System::getEnv($name))) {
                $this->markTestSkipped("{$name} is not set");
            }
        }
    }

    #[Group('Plausible')]
    public function test_plausible(): void
    {
        $this->requireEnv('PA_DOMAIN', 'PA_APIKEY');

        $pageviewEvent = new Event();
        $pageviewEvent
            ->setType('pageview')
            ->setUrl('https://www.appwrite.io/docs/pageview123');

        $normalEvent = new Event();
        $normalEvent->setType('testEvent-'.chr(mt_rand(97, 122)).substr(md5(time()), 1, 5))
            ->setName('testEvent')
            ->setUrl('https://www.appwrite.io/docs/installation')
            ->setProps(['category' => 'testEvent']);

        $this->assertTrue($this->pa->send($pageviewEvent));
        $this->assertTrue($this->pa->send($normalEvent));

        sleep(5); // Sometimes it can take a few seconds for Plausible to index the new event
        $this->assertTrue($this->pa->validate($normalEvent));
    }

    #[Group('HubSpot')]
    public function test_hub_spot_create_contact(): void
    {
        $this->requireEnv('HS_APIKEY');

        $this->assertTrue($this->hs->createContact('analytics2@utopiaphp.com', 'Analytics', 'Utopia'));

        sleep(5); // Sometimes it can take a few seconds for HubSpot to index the new contact
    }

    #[Group('HubSpot')]
    #[Depends('test_hub_spot_create_contact')]
    public function test_hub_spot_get_contact(): array
    {
        $tries = 0;

        while ($tries < 5) {
            $contactID = $this->hs->contactExists('analytics2@utopiaphp.com');

            if ($contactID) {
                $this->assertIsNumeric($contactID);
                break;
            }

            var_dump('Waiting for HubSpot to index the new contact... Attempt: '.$tries.'/5');
            sleep(5);
            $tries++;

            if ($tries === 5) {
                $this->fail('HubSpot failed to index the new contact in a reasonable amount of time');
            }
        }

        return [
            'contactID' => $contactID,
        ];
    }

    #[Group('HubSpot')]
    #[Depends('test_hub_spot_get_contact')]
    public function test_hub_spot_create_account($data)
    {
        $this->assertTrue($this->hs->createAccount('Example Account 1', 'https://example.com'));

        sleep(5); // Sometimes it can take a few seconds for HubSpot to index the new account

        return $data;
    }

    #[Group('HubSpot')]
    #[Depends('test_hub_spot_create_account')]
    public function test_hub_spot_get_account($data): array
    {
        $tries = 0;

        while ($tries < 5) {
            $accountID = $this->hs->accountExists('Example Account 1');

            if ($accountID) {
                $this->assertIsNumeric($accountID);
                break;
            }

            var_dump('Waiting for HubSpot to index the new account... Attempt: '.$tries.'/5');
            sleep(5);
            $tries++;

            if ($tries === 5) {
                $this->fail('HubSpot failed to index the new account');
            }
        }

        return array_merge([
            'accountID' => $accountID,
        ], $data);
    }

    #[Group('HubSpot')]
    #[Depends('test_hub_spot_get_account')]
    public function test_hub_spot_sync_asociation(array $data): array
    {
        $this->assertTrue($this->hs->syncAssociation($data['accountID'], $data['contactID'], 'Owner'));
        $this->assertTrue($this->hs->syncAssociation($data['accountID'], $data['contactID'], 'Software Developer'));

        return $data;
    }

    #[Group('HubSpot')]
    #[Depends('test_hub_spot_sync_asociation')]
    public function test_hub_spot_update_contact(array $data): array
    {
        $this->assertTrue($this->hs->updateContact($data['contactID'], 'analytics2@utopiaphp.com', '', '', '7223224241'));

        return $data;
    }

    #[Group('HubSpot')]
    #[Depends('test_hub_spot_update_contact')]
    public function test_hub_spot_delete_contact($data)
    {
        $this->assertTrue($this->hs->deleteContact('analytics2@utopiaphp.com'));

        return $data;
    }

    #[Group('HubSpot')]
    #[Depends('test_hub_spot_delete_contact')]
    public function test_hub_spot_update_account(array $data): array
    {
        $this->assertTrue($this->hs->updateAccount(
            $data['accountID'],
            'Utopia',
            'utopia.com',
            1
        ));

        return $data;
    }

    #[Group('HubSpot')]
    #[Depends('test_hub_spot_update_account')]
    public function test_hub_spot_delete_account(array $data): void
    {
        $this->assertTrue($this->hs->deleteAccount($data['accountID']));
    }

    #[Group('Orbit')]
    public function test_orbit(): void
    {
        $this->requireEnv('OR_WORKSPACEID', 'OR_APIKEY');

        $event = new Event();
        $event->setType('testEvent')
            ->setName('testEvent')
            ->setUrl('https://www.appwrite.io/docs/installation')
            ->setProps(['category' => 'testEvent', 'email' => 'analytics@utopiaphp.com', 'tags' => ['test', 'test2'], 'non_string' => false]);

        $this->assertTrue($this->orbit->send($event));
        $this->assertTrue($this->orbit->validate($event));
    }

    #[Group('HubSpot')]
    public function test_cleanup(): void
    {
        $this->requireEnv('HS_APIKEY');

        if ($this->hs->contactExists('analytics@utopiaphp.com')) {
            $this->assertTrue($this->hs->deleteContact('analytics@utopiaphp.com'));
        }

        if ($this->hs->contactExists('analytics2@utopiaphp.com')) {
            $this->assertTrue($this->hs->deleteContact('analytics2@utopiaphp.com'));
        }

        if ($this->hs->accountExists('Example Account 1')) {
            $this->assertTrue($this->hs->deleteAccount($this->hs->accountExists('Example Account 1')));
        }

        $this->assertTrue(true);
    }

    #[Group('Mixpanel')]
    public function test_mixpanel(): void
    {
        $this->requireEnv('MP_PROJECT_TOKEN');

        /** Create a simple track event */
        $event = new Event();
        $event
            ->setName('testEvent')
            ->setType('click')
            ->setUrl('https://utopia-php.com/docs/installation')
            ->setProps([
                'time' => time(),
                'email' => 'analytics@utopiaphp.com',
                'custom_prop1' => 'custom_value1',
                'custom_prop2' => 'custom_value2',
                'custom_prop3' => 'custom_value3',
                'custom_prop4' => '',
                'custom_prop5' => null,
                'custom_prop6' => [],
            ]);

        $this->assertTrue($this->mp->send($event));

        /** Create a user profile */
        $res = $this->mp->createProfile('analytics@utopiaphp.com', '132.154.23.14', [
            'email' => 'analytics@utopiaphp.com',
            'name' => 'Utopia Analytics',
            'tags' => ['tag1', 'tag2'],
            'union_field' => ['value1'],
        ]);
        $this->assertTrue($res);

        /** Append properties to the user profile */
        $res = $this->mp->appendProperties('analytics@utopiaphp.com', ['union_field' => ['value2', 'value3']]);
        $this->assertTrue($res);
    }

    #[Group('ReoDev')]
    public function test_reo_dev(): void
    {
        $this->requireEnv('REO_APIKEY');

        $this->reodev
            ->setClientIP('127.0.0.1')
            ->setUserAgent('Utopia Test Suite');

        // Test successful event with all required fields and no filter
        $event = new Event();
        $event
            ->setName('appwrite_docs')
            ->setType('button_click')
            ->setUrl('appwrite.io/docs')
            ->setProps([
                'email' => 'developer@utopiaphp.com',
                'name' => 'Test Developer',
                'account' => 'cloud',
                'environment' => 'DEVELOPMENT',
                'custom_prop1' => 'value1',
                'custom_prop2' => 'value2',
            ]);

        $this->assertTrue($this->reodev->validate($event));
        $this->assertTrue($this->reodev->send($event));
    }

    #[Group('Appwrite')]
    public function test_appwrite(): void
    {
        $this->requireEnv('AW_PROJECT_ID', 'AW_PROPERTY_ID');

        $pageviewEvent = new Event();
        $pageviewEvent
            ->setType('pageview')
            ->setUrl('https://utopia-php.com/docs/installation')
            ->setProps(['referrer' => 'https://utopia-php.com', 'screenWidth' => 1280]);

        $customEvent = new Event();
        $customEvent
            ->setType('testEvent')
            ->setUrl('https://utopia-php.com/docs/installation')
            ->setProps(['category' => 'testEvent', 'count' => 3, 'enabled' => true, 'skipped' => null, 'tags' => ['test']]);

        $this->appwrite
            ->setClientIP('203.0.113.10')
            ->setUserAgent('Utopia Testing Suite');

        $this->assertTrue($this->appwrite->send($pageviewEvent));
        $this->assertTrue($this->appwrite->send($customEvent));
    }
}
