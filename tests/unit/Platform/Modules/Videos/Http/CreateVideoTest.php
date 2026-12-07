<?php

declare(strict_types=1);

namespace Tests\Unit\Platform\Modules\Videos\Http;

use Appwrite\Platform\Modules\Videos\Http\Videos\Create;
use PHPUnit\Framework\TestCase;

final class CreateVideoTest extends TestCase
{
    /**
     * Any signed-in user holds videos.write. Were a client caller counted against the project, one account could
     * spend the whole project's encode budget and lock its servers and every other user out of creating videos.
     */
    public function testClientCallerIsCountedPerUser(): void
    {
        $key = Create::videoAbuseKey(false);

        $this->assertStringContainsString('projectId:{projectId}', $key);
        $this->assertStringContainsString('userId:{userId}', $key);
    }

    public function testTrustedCallerSpendsTheProjectBudget(): void
    {
        $key = Create::videoAbuseKey(true);

        $this->assertStringContainsString('projectId:{projectId}', $key);
        $this->assertStringNotContainsString('userId', $key);
    }

    public function testClientAndTrustedCountsAreSeparate(): void
    {
        $this->assertNotSame(Create::videoAbuseKey(false), Create::videoAbuseKey(true));
    }
}
