<?php

declare(strict_types=1);

namespace Tests\Unit\Vcs;

use Appwrite\Extend\Exception;
use Appwrite\Vcs\Locks;
use PHPUnit\Framework\TestCase;
use Utopia\Cache\Adapter\Memory as MemoryCache;
use Utopia\Cache\Cache;
use Utopia\Database\Adapter\Memory;
use Utopia\Database\Collection;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Validator\Authorization;

final class LocksTest extends TestCase
{
    private Database $dbForPlatform;

    private Locks $locks;

    protected function setUp(): void
    {
        $this->dbForPlatform = (new Database(new Memory(), new Cache(new MemoryCache())))
            ->setDatabase('appwrite')
            ->setNamespace('locks')
            ->setAuthorization(new Authorization());
        $this->dbForPlatform->create();
        $this->dbForPlatform->createCollection(Collection::create(id: 'vcsCommentLocks'));

        $this->locks = new Locks($this->dbForPlatform);
    }

    public function testReleasedLockCanBeTakenAgain(): void
    {
        $first = $this->locks->acquire('5');
        $this->assertNotNull($first);
        $this->assertTrue($this->locks->isHeld('5', $first));

        $this->locks->release('5', $first);
        $this->assertFalse($this->locks->isHeld('5', $first));

        $second = $this->locks->acquire('5');
        $this->assertNotNull($second);
        $this->assertNotSame($first, $second);
    }

    public function testAbandonedLockIsTakenOver(): void
    {
        $abandoned = $this->leave('5', Locks::ABANDONED_AFTER + 5);

        $holder = $this->locks->acquire('5');

        $this->assertNotNull($holder);
        $this->assertTrue($this->locks->isHeld('5', $holder));
        $this->assertFalse($this->locks->isHeld('5', $abandoned));

        // The holder that was taken over cannot release the lock of the one after it.
        $this->locks->release('5', $abandoned);
        $this->assertTrue($this->locks->isHeld('5', $holder));

        $this->locks->assertHeld('5', $holder);
        $this->locks->release('5', $holder);
        $this->expectException(Exception::class);
        $this->locks->assertHeld('5', $abandoned);
    }

    public function testLockInUseIsNotTakenOver(): void
    {
        $holder = $this->leave('5', Locks::ABANDONED_AFTER - 60);

        $this->assertNull($this->locks->acquire('5'));
        $this->assertTrue($this->locks->isHeld('5', $holder));
    }

    /**
     * Stores a lock taken some seconds ago and returns its holder.
     */
    private function leave(string $id, int $seconds): string
    {
        $lock = $this->dbForPlatform->getAuthorization()->skip(fn (): Document => $this->dbForPlatform->withPreserveDates(
            true,
            fn (): Document => $this->dbForPlatform->createDocument('vcsCommentLocks', new Document([
                '$id' => $id,
                '$createdAt' => (new \DateTime('-' . $seconds . ' seconds'))->format('Y-m-d\TH:i:s.vP'),
            ]))
        ));

        return (string) $lock->getSequence();
    }
}
