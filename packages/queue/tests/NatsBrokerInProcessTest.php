<?php

declare(strict_types=1);

namespace Utopia\Queue\Tests;

use PHPUnit\Framework\Attributes\RequiresMethod;
use PHPUnit\Framework\TestCase;
use Utopia\NATS\Connection;
use Utopia\NATS\Exception\JetStreamException;
use Utopia\Queue\Broker\Nats;
use Utopia\Queue\Queue;

/**
 * A stream refuses a message while it is still storing an earlier one of the same id. Publishing
 * it again, under that id, learns whether the first was stored.
 */
#[RequiresMethod(Connection::class, 'connect')]
final class NatsBrokerInProcessTest extends TestCase
{
    private const string STORED = '{"stream":"Q_Q","seq":1}';
    private const string DUPLICATE = '{"stream":"Q_Q","seq":1,"duplicate":true}';
    private const string IN_PROCESS = '{"error":{"code":409,"err_code":10158,"description":"duplicate message id is in process"}}';
    private const string FULL = '{"error":{"code":503,"err_code":10077,"description":"maximum messages exceeded"}}';

    /** @var resource|null */
    private $process;

    /** @var array<int, resource> */
    private array $pipes = [];

    protected function tearDown(): void
    {
        if (\is_resource($this->process)) {
            proc_terminate($this->process, 9);
            proc_close($this->process);
        }
    }

    public function testRepeatsAMessageThatIsStillInProcess(): void
    {
        $broker = $this->broker(self::IN_PROCESS, self::IN_PROCESS, self::DUPLICATE);
        $this->assertTrue($broker->publish(new Queue('q'), ['a' => 1]));

        $ids = $this->ids();
        $this->assertCount(3, $ids);
        $this->assertCount(1, array_unique($ids));
    }

    public function testRepeatsABatchWithAMessageInProcessUnderTheSameIds(): void
    {
        $broker = $this->broker(self::STORED, self::IN_PROCESS, self::DUPLICATE, self::STORED);
        $this->assertTrue($broker->publishMany(new Queue('q'), [['a' => 1], ['a' => 2]]));

        $ids = $this->ids();
        $this->assertCount(4, $ids);
        $this->assertSame(\array_slice($ids, 0, 2), \array_slice($ids, 2));
        $this->assertNotSame($ids[0], $ids[1]);
    }

    public function testGivesUpOnAMessageThatStaysInProcess(): void
    {
        $broker = $this->broker(self::IN_PROCESS);
        $error = null;
        try {
            $broker->publish(new Queue('q'), ['a' => 1]);
        } catch (JetStreamException $error) {
        }

        $this->assertSame(10158, $error?->apiError?->errCode);
        $this->assertCount(5, $this->ids());
    }

    public function testDoesNotRepeatARefusedMessage(): void
    {
        $broker = $this->broker(self::FULL);
        $error = null;
        try {
            $broker->publish(new Queue('q'), ['a' => 1]);
        } catch (JetStreamException $error) {
        }

        $this->assertSame(10077, $error?->apiError?->errCode);
        $this->assertCount(1, $this->ids());
    }

    private function broker(string ...$answers): Nats
    {
        $process = proc_open([PHP_BINARY, __DIR__ . '/fixtures/nats.php', ...array_values($answers)], [1 => ['pipe', 'w']], $this->pipes);
        $this->assertIsResource($process);
        $this->process = $process;

        return new Nats(Connection::connect('nats://127.0.0.1:' . trim((string) fgets($this->pipes[1]))));
    }

    /**
     * The message ids the server was sent, in order.
     *
     * @return list<string>
     */
    private function ids(): array
    {
        stream_set_blocking($this->pipes[1], false);
        $ids = [];
        while (($id = fgets($this->pipes[1])) !== false) {
            $ids[] = trim($id);
        }

        return $ids;
    }
}
