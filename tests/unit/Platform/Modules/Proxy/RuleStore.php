<?php

declare(strict_types=1);

namespace Tests\Unit\Platform\Modules\Proxy;

use PHPUnit\Framework\MockObject\Stub;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Exception\Conflict;
use Utopia\Database\Exception\Duplicate;
use Utopia\Database\Query;

/**
 * Platform database kept in memory: rules with their ruleRecords, projects and
 * certificates. A write under a request timestamp conflicts once the document
 * changed after it, as the real database does. A rule is cached as read, with its
 * records, until a write to the rule itself or a purge drops it.
 */
final class RuleStore
{
    private const int EPOCH = 1767225600;

    /**
     * @var array<string, array<string, Document>> Documents by collection, then by ID
     */
    private array $documents = [];

    /**
     * @var array<string, array<string, Document>> Documents as last read, by collection, then by ID
     */
    private array $cache = [];

    /**
     * @var list<string> IDs of deleted documents, in order
     */
    public array $deleted = [];

    /**
     * @var list<array{collection: string, id: string, attributes: list<string>}> Every update, in order
     */
    public array $updates = [];

    /**
     * @var list<callable(self): void> Writes landing just before the next rule update, one each
     */
    public array $interleaved = [];

    /**
     * @var list<callable(): void> Writes landing just before the next record check is created, one each
     */
    public array $beforeRecord = [];

    private ?\DateTime $requestTimestamp = null;

    private int $clock = 0;

    private int $sequence = 0;

    public function wire(Database&Stub $database): Database
    {
        $database->method('getDocument')->willReturnCallback(fn (string $collection, string $id): Document => $this->read($collection, $id));
        $database->method('findOne')->willReturnCallback(function (string $collection, array $queries = []): Document {
            $domain = $this->valueOf($queries, 'domain');
            foreach ($this->documents[$collection] ?? [] as $document) {
                if ($document->getAttribute('domain') === $domain) {
                    return $this->get($collection, $document->getId());
                }
            }

            return new Document();
        });
        $database->method('find')->willReturnCallback(fn (string $collection, array $queries = []): array => $this->recordsOf((string) $this->valueOf($queries, 'ruleInternalId')));
        $database->method('createDocument')->willReturnCallback(fn (string $collection, Document $document): Document => $this->create($collection, $document));
        $database->method('updateDocument')->willReturnCallback(fn (string $collection, string $id, Document $document): Document => $this->update($collection, $id, $document));
        $database->method('deleteDocument')->willReturnCallback(function (string $collection, string $id): bool {
            unset($this->documents[$collection][$id], $this->cache[$collection][$id]);
            $this->deleted[] = $id;

            return true;
        });
        $database->method('deleteDocuments')->willReturnCallback(function (string $collection, array $queries = []): int {
            $records = $this->recordsOf((string) $this->valueOf($queries, 'ruleInternalId'));
            foreach ($records as $record) {
                unset($this->documents[$collection][$record->getId()]);
                $this->deleted[] = $record->getId();
            }

            return \count($records);
        });
        $database->method('withRequestTimestamp')->willReturnCallback(function (?\DateTime $requestTimestamp, callable $callback): mixed {
            $previous = $this->requestTimestamp;
            $this->requestTimestamp = $requestTimestamp;
            try {
                return $callback();
            } finally {
                $this->requestTimestamp = $previous;
            }
        });
        $database->method('purgeCachedDocument')->willReturnCallback(function (string $collection, string $id): void {
            unset($this->cache[$collection][$id]);
        });

        return $database;
    }

    /**
     * Store a document as it would be read back, with a sequence and an update time
     */
    public function put(string $collection, Document $document): Document
    {
        $stored = new Document($document->getArrayCopy());
        if (empty($stored->getSequence())) {
            $stored->setAttribute('$sequence', (string) ++$this->sequence);
        }
        $stored->setAttribute('$updatedAt', $this->tick());
        $this->documents[$collection][$stored->getId()] = $stored;

        return $this->get($collection, $stored->getId());
    }

    /**
     * Write attributes as another request would, outside any job under test
     *
     * @param array<string, mixed> $attributes
     */
    public function touch(string $collection, string $id, array $attributes): void
    {
        $stored = $this->documents[$collection][$id];
        $stored->setAttributes($attributes);
        $stored->setAttribute('$updatedAt', $this->tick());
        unset($this->cache[$collection][$id]);
    }

    public function get(string $collection, string $id): Document
    {
        $stored = $this->documents[$collection][$id] ?? null;
        if ($stored === null) {
            return new Document();
        }

        $document = new Document($stored->getArrayCopy());
        if ($collection === 'rules') {
            $document->setAttribute('records', $this->recordsOf((string) $document->getSequence()));
        }

        return $document;
    }

    /**
     * @return list<Document>
     */
    public function recordsOf(string $ruleInternalId): array
    {
        $records = [];
        foreach ($this->documents['ruleRecords'] ?? [] as $record) {
            if ($record->getAttribute('ruleInternalId') === $ruleInternalId) {
                $records[] = new Document($record->getArrayCopy());
            }
        }

        return $records;
    }

    private function create(string $collection, Document $document): Document
    {
        if ($collection === 'ruleRecords' && $this->beforeRecord !== []) {
            (\array_shift($this->beforeRecord))();
        }

        foreach ($this->documents[$collection] ?? [] as $stored) {
            $sameDomain = $collection === 'rules' && $stored->getAttribute('domain') === $document->getAttribute('domain');
            if ($stored->getId() === $document->getId() || $sameDomain) {
                throw new Duplicate('Document already exists');
            }
        }

        return $this->put($collection, $document);
    }

    private function update(string $collection, string $id, Document $document): Document
    {
        if ($collection === 'rules' && $this->interleaved !== []) {
            (\array_shift($this->interleaved))($this);
        }

        $stored = $this->documents[$collection][$id] ?? null;
        if ($stored === null) {
            return new Document();
        }

        if ($this->requestTimestamp !== null && new \DateTime((string) $stored->getUpdatedAt()) > $this->requestTimestamp) {
            throw new Conflict('Document was updated after the request timestamp');
        }

        $changed = false;
        foreach ($document->getArrayCopy() as $key => $value) {
            if ($stored->getAttribute($key) !== $value) {
                $changed = true;
                break;
            }
        }

        if (!$changed) {
            return $this->get($collection, $id);
        }

        $attributes = \array_filter($document->getArrayCopy(), fn (string $key) => $key !== '$updatedAt', ARRAY_FILTER_USE_KEY);
        $this->updates[] = ['collection' => $collection, 'id' => $id, 'attributes' => \array_keys($attributes)];
        $stored->setAttributes($attributes);
        $stored->setAttribute('$updatedAt', $this->tick());
        unset($this->cache[$collection][$id]);

        return $this->get($collection, $id);
    }

    private function read(string $collection, string $id): Document
    {
        $cached = $this->cache[$collection][$id] ?? null;
        if ($cached === null) {
            $cached = $this->get($collection, $id);
            if ($cached->isEmpty()) {
                return $cached;
            }
            $this->cache[$collection][$id] = $cached;
        }

        return new Document($cached->getArrayCopy());
    }

    /**
     * @param array<Query> $queries
     */
    private function valueOf(array $queries, string $attribute): mixed
    {
        foreach ($queries as $query) {
            if ($query->getAttribute() === $attribute) {
                return $query->getValues()[0] ?? null;
            }
        }

        return null;
    }

    private function tick(): string
    {
        return \date('Y-m-d\TH:i:s.000+00:00', self::EPOCH + ++$this->clock);
    }
}
