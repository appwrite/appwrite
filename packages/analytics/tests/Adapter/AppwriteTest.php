<?php

namespace Utopia\Analytics\Tests\Adapter;

use PHPUnit\Framework\TestCase;
use Utopia\Analytics\Adapter\Appwrite;
use Utopia\Analytics\Event;

class AppwriteTest extends TestCase
{
    public function testEventWithoutUrlIsRejected(): void
    {
        $appwrite = new Appwrite('project', 'property');

        $event = new Event();
        $event->setType('testEvent');

        $this->assertFalse($appwrite->validate($event));
        $this->assertFalse($appwrite->send($event));
    }

    public function testDisabledAdapterRejectsEvents(): void
    {
        $appwrite = new Appwrite('project', 'property');

        $event = new Event();
        $event
            ->setType('testEvent')
            ->setUrl('https://utopia-php.com/docs/installation');

        $this->assertTrue($appwrite->validate($event));

        $appwrite->disable();

        $this->assertFalse($appwrite->validate($event));
        $this->assertFalse($appwrite->send($event));
    }
}
