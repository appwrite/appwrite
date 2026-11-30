<?php

declare(strict_types=1);

namespace Tests\Unit\Distribution\Fakes;

use Appwrite\Distribution\Schedules;
use Utopia\Database\Document;

/**
 * Records every schedule write and stop, and keeps the rows they leave, so a caller that reads the
 * schedule before writing sees what earlier calls wrote.
 */
final readonly class RecordingSchedules extends Schedules
{
    /**
     * @param \ArrayObject<int, array{string, string, int}> $calls each [operation, resource id, minutes]
     * @param \ArrayObject<string, true> $crashes operations whose next call stops the worker before it writes
     */
    public function __construct(
        public \ArrayObject $calls = new \ArrayObject(),
        private \ArrayObject $crashes = new \ArrayObject(),
    ) {
        parent::__construct(new MemoryDatabase());
    }

    public function crash(): void
    {
        $this->crashes['write'] = true;
    }

    #[\Override]
    public function write(Document $project, string $type, Document $resource, int $minutes): void
    {
        if (isset($this->crashes['write'])) {
            unset($this->crashes['write']);

            throw new \RuntimeException('The worker stopped before the schedule write.');
        }

        $this->calls->append(['write', $resource->getId(), $minutes]);
        parent::write($project, $type, $resource, $minutes);
    }

    #[\Override]
    public function stop(Document $project, string $type, string $resourceId): void
    {
        $this->calls->append(['stop', $resourceId, 0]);
        parent::stop($project, $type, $resourceId);
    }
}
