<?php

declare(strict_types=1);

namespace Utopia\Messaging\Tests\E2E\Adapter\SMS;

use Utopia\Messaging\Adapter\SMS\Wayvz;
use Utopia\Messaging\Messages\SMS;
use Utopia\Messaging\Tests\Adapter\Base;

/**
 * Runs against the WAYVZ sandbox. A key starting with sk_test_ goes through
 * the real API, but nothing is delivered or charged, so only sandbox keys are
 * used here. Requires WAYVZ_API_KEY, WAYVZ_SENDER and WAYVZ_TO.
 */
final class WayvzTest extends Base
{
    private string $apiKey;

    private string $sender;

    private string $to;

    protected function setUp(): void
    {
        $this->apiKey = getenv('WAYVZ_API_KEY') ?: '';
        $this->sender = getenv('WAYVZ_SENDER') ?: '';
        $this->to = getenv('WAYVZ_TO') ?: '';

        if ($this->apiKey === '' || $this->sender === '' || $this->to === '') {
            $this->markTestSkipped('Set WAYVZ_API_KEY, WAYVZ_SENDER and WAYVZ_TO to run against WAYVZ.');
        }

        if (!str_starts_with($this->apiKey, 'sk_test_')) {
            $this->markTestSkipped('WAYVZ_API_KEY must be a sandbox key starting with sk_test_, so nothing is delivered or charged.');
        }
    }

    public function testSendSMS(): void
    {
        $sender = new Wayvz($this->apiKey, $this->sender);

        $response = $sender->send(new SMS(
            to: [$this->to],
            content: 'Test Content',
        ));

        $this->assertResponse($response);
    }

    public function testSandboxRejectionIsReportedPerRecipient(): void
    {
        $sender = new Wayvz($this->apiKey, $this->sender);

        // In the sandbox a number ending in 9901 is rejected with REJECTED_ROUTE_NOT_AVAILABLE.
        $rejected = substr($this->to, 0, -4) . '9901';

        $response = $sender->send(new SMS(
            to: [$this->to, $rejected],
            content: 'Test Content',
        ));

        $this->assertSame(1, $response['deliveredTo'], var_export($response, true));
        $this->assertSame('success', $response['results'][0]['status']);
        $this->assertSame('failure', $response['results'][1]['status']);
        $this->assertNotSame('', $response['results'][1]['error']);
    }
}
