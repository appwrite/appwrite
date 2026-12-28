<?php

namespace Utopia\Analytics\Tests\Adapter;

use PHPUnit\Framework\TestCase;
use Utopia\Analytics\Adapter\ReoDev;
use Utopia\Analytics\Event;

class ReoDevTest extends TestCase
{
    public function testEventWithoutEmailIsRejected(): void
    {
        $reodev = new ReoDev('');

        $event = new Event();
        $event
            ->setName('appwrite_docs')
            ->setType('page_view')
            ->setUrl('appwrite.io/docs')
            ->setProps([
                'name' => 'Test Developer',
                'account' => 'cloud',
                'environment' => 'DEVELOPMENT',
            ]);

        $this->assertFalse($reodev->validate($event));
        $this->assertFalse($reodev->send($event));
    }

    public function testDisallowedEventTypeIsRejected(): void
    {
        $reodev = new ReoDev('');
        $reodev->setAllowedEventTypes(['submit_account_login']);

        $event = new Event();
        $event
            ->setName('signup')
            ->setType('submit_signup')
            ->setUrl('appwrite.io/signup')
            ->setProps([
                'email' => 'dev3@utopiaphp.com',
                'account' => 'cloud',
                'environment' => 'DEVELOPMENT',
            ]);

        $this->assertFalse($reodev->validate($event));
        $this->assertFalse($reodev->send($event));
    }
}
