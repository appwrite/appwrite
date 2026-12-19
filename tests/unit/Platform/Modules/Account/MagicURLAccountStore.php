<?php

declare(strict_types=1);

namespace Tests\Unit\Platform\Modules\Account;

use PHPUnit\Framework\MockObject\Stub;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Exception\Duplicate;
use Utopia\Database\Query;

/**
 * Project database kept in memory: users and tokens, with the queries the
 * magic URL token endpoint makes. A document keeps its sequence across
 * updates, as it does in the real database.
 */
final class MagicURLAccountStore
{
    /**
     * @var array<string, array<string, Document>> Documents by collection, then by ID
     */
    private array $documents = [];

    private int $sequence = 0;

    public function wire(Database&Stub $database): Database
    {
        $database->method('findOne')->willReturnCallback(function (string $collection, array $queries = []): Document {
            if ($collection !== 'users') {
                return new Document();
            }

            foreach ($queries as $query) {
                if (!$query instanceof Query || $query->getAttribute() !== 'email') {
                    continue;
                }

                $email = \strtolower((string) ($query->getValues()[0] ?? ''));
                if ($email === '') {
                    return new Document();
                }

                foreach ($this->documents['users'] ?? [] as $user) {
                    if (\strtolower((string) $user->getAttribute('email')) === $email) {
                        return new Document($user->getArrayCopy());
                    }
                }
            }

            return new Document();
        });

        $database->method('getDocument')->willReturnCallback(fn (string $collection, string $id): Document => $this->get($collection, $id));

        $database->method('createDocument')->willReturnCallback(function (string $collection, Document $document): Document {
            $id = $document->getId();
            if (isset($this->documents[$collection][$id])) {
                throw new Duplicate('Document already exists');
            }

            $stored = new Document($document->getArrayCopy());
            if (empty($stored->getSequence())) {
                $stored->setAttribute('$sequence', (string) ++$this->sequence);
            }
            $this->documents[$collection][$id] = $stored;

            return new Document($stored->getArrayCopy());
        });

        $database->method('updateDocument')->willReturnCallback(function (string $collection, string $id, Document $document): Document {
            $stored = $this->documents[$collection][$id] ?? null;
            if ($stored === null) {
                return new Document();
            }

            foreach ($document->getArrayCopy() as $key => $value) {
                $stored->setAttribute($key, $value);
            }

            return new Document($stored->getArrayCopy());
        });

        $database->method('deleteDocument')->willReturnCallback(function (string $collection, string $id): bool {
            unset($this->documents[$collection][$id]);

            return true;
        });

        $database->method('withTransaction')->willReturnCallback(fn (callable $callback): mixed => $callback());

        $database->method('purgeCachedDocument')->willReturnCallback(fn (): null => null);

        return $database;
    }

    public function put(string $collection, Document $document): Document
    {
        $stored = new Document($document->getArrayCopy());
        if (empty($stored->getSequence())) {
            $stored->setAttribute('$sequence', (string) ++$this->sequence);
        }
        $this->documents[$collection][$stored->getId()] = $stored;

        return new Document($stored->getArrayCopy());
    }

    public function get(string $collection, string $id): Document
    {
        $stored = $this->documents[$collection][$id] ?? null;

        return $stored === null ? new Document() : new Document($stored->getArrayCopy());
    }

    /**
     * @return array<string, Document>
     */
    public function all(string $collection): array
    {
        return $this->documents[$collection] ?? [];
    }
}
