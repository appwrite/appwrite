<?php

declare(strict_types=1);

namespace Utopia\DNS\Tests\E2E;

use PHPUnit\Framework\Attributes\RunInSeparateProcess;
use PHPUnit\Framework\TestCase;
use Swoole\Coroutine;
use Swoole\Runtime;
use Utopia\DNS\Batch;
use Utopia\DNS\Message;
use Utopia\DNS\Message\Question;
use Utopia\DNS\Message\Record;

final class BatchTest extends TestCase
{
    #[RunInSeparateProcess]
    public function testAnswersInsideACoroutine(): void
    {
        Runtime::enableCoroutine(SWOOLE_HOOK_ALL);
        Coroutine\run(fn () => $this->testEachAnswerIsUnderTheKeyOfItsQuestion());
    }

    public function testEachAnswerIsUnderTheKeyOfItsQuestion(): void
    {
        $results = new Batch(concurrency: 2, port: ClientTest::PORT)->query([
            3 => ['127.0.0.1', new Question('dev.appwrite.io', Record::TYPE_A)],
            5 => ['127.0.0.1', new Question('alias.appwrite.io', Record::TYPE_A)],
            8 => ['127.0.0.1', new Question('dev.appwrite.io', Record::TYPE_TXT)],
        ]);
        ksort($results);

        $this->assertSame([3 => '180.12.3.24', 5 => 'cloud.appwrite.io', 8 => 'awesome-secret-key'], array_map(
            fn (Message|\Throwable $message): string => $message instanceof Message ? $message->answers[0]->rdata : $message->getMessage(),
            $results,
        ));
    }
}
