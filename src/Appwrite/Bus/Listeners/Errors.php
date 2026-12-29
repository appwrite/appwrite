<?php

namespace Appwrite\Bus\Listeners;

use Appwrite\Bus\Events\ExecutionCompleted;
use Appwrite\Event\Message\Error as ErrorMessage;
use Appwrite\Event\Publisher\Error as ErrorPublisher;
use Utopia\Bus\Listener;
use Utopia\Database\DateTime;
use Utopia\Database\Document;

class Errors extends Listener
{
    /** How much of the error output is reported, from its end: the error a runtime caught is the last thing it wrote. */
    private const int TAIL = 64 * 1024;

    public static function getName(): string
    {
        return 'errors';
    }

    public static function getEvents(): array
    {
        return [
            ExecutionCompleted::class,
        ];
    }

    public function __construct()
    {
        $this
            ->desc('Reports failed executions to Errors')
            ->inject('publisherForErrors')
            ->callback($this->handle(...));
    }

    public function handle(ExecutionCompleted $event, ErrorPublisher $publisherForErrors): void
    {
        $execution = new Document($event->execution);
        $status = $execution->getAttribute('status', '');
        $errors = (string) $execution->getAttribute('errors', '');
        if ($status !== 'failed' && $errors === '') {
            return;
        }

        $project = new Document($event->project);
        if (($project->getAttribute('services', [])['errors'] ?? true) === false) {
            return;
        }

        $resource = new Document($event->resource);
        $isSite = $execution->getAttribute('resourceType') === 'sites';
        $runtime = (string) $resource->getAttribute($isSite ? 'buildRuntime' : 'runtime', '');
        // Cut forward to the next character, so the text stays valid UTF-8 within the limit.
        $start = \max(0, \strlen($errors) - self::TAIL);
        while ($start < \strlen($errors) && (\ord($errors[$start]) & 0xC0) === 0x80) {
            $start++;
        }
        $message = $errors === ''
            ? 'The execution failed with status code ' . $execution->getAttribute('responseStatusCode', 0) . '.'
            : \substr($errors, $start);

        $report = [
            // A retried execution makes the same event, which the errors worker stores once.
            'event_id' => \md5($execution->getId()),
            'timestamp' => DateTime::now(),
            'level' => $status === 'failed' ? 'error' : 'warning',
            'platform' => \explode('-', $runtime)[0],
            'message' => $message,
            'transaction' => (string) $execution->getAttribute('requestPath', ''),
            'release' => (string) $execution->getAttribute('deploymentId', ''),
            'resource_type' => $isSite ? 'site' : 'function',
            'resource_id' => (string) $execution->getAttribute('resourceId', ''),
            'execution_id' => $execution->getId(),
        ];
        $tags = \array_filter([
            'trigger' => (string) $execution->getAttribute('trigger', ''),
            'runtime' => $runtime,
        ]);
        // An empty map would encode as a JSON list, which the worker refuses.
        if ($tags !== []) {
            $report['tags'] = $tags;
        }

        $publisherForErrors->enqueue(new ErrorMessage(
            project: $project,
            event: $report,
            receivedAt: DateTime::now(),
        ));
    }
}
