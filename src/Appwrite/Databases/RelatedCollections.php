<?php

namespace Appwrite\Databases;

use Appwrite\Extend\Exception;
use Appwrite\Utopia\Database\Attribute;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Query;
use Utopia\Database\RelationshipSide;
use Utopia\Database\RelationshipType;
use Utopia\Query\Method;

/**
 * Applies the `enabled` flag of a collection to the requests that reach it through a relationship, as every request
 * that names the collection applies it. API keys and privileged users reach disabled collections, so they skip this.
 */
final class RelatedCollections
{
    /** @var array<string, Document> */
    private array $collections = [];

    /**
     * @param  string  $notFound  The not-found exception type of the API being served
     */
    public function __construct(
        private readonly Database $dbForProject,
        private readonly Document $database,
        private readonly string $notFound,
    ) {
    }

    /**
     * Refuses queries that select, filter, order or group by an attribute of a disabled related collection.
     *
     * @param  array<Query>  $queries
     *
     * @throws Exception
     */
    public function assertQueries(Document $collection, array $queries): void
    {
        $relationships = Attribute::relationships($collection);
        if ($relationships === []) {
            return;
        }

        foreach ($queries as $query) {
            $method = $query->getMethod();
            $values = $query->getValues();

            if ($method === Method::Relationship) {
                $relationship = $relationships[$query->getAttribute()] ?? null;
                if ($relationship !== null) {
                    $this->assertQueries($this->enabled($relationship), \array_filter($values, static fn (mixed $value): bool => $value instanceof Query));
                }
                continue;
            }

            $paths = [$query->getAttribute()];
            // The values of these methods are attributes. Those of any other are data, whatever they look like.
            if (\in_array($method, [Method::Select, Method::GroupBy, Method::Exists, Method::NotExists], true)) {
                $paths = [...$paths, ...\array_filter($values, \is_string(...))];
            }
            foreach ($paths as $path) {
                $this->assertPath($collection, $path);
            }

            $this->assertQueries($collection, \array_filter($values, static fn (mixed $value): bool => $value instanceof Query));
        }
    }

    /**
     * Refuses data that creates or changes a document of a disabled related collection: a nested document at any
     * depth, or a link that is stored on the related document. Clearing such a link changes the documents it is
     * stored on, except for a document being created, which has none.
     *
     * @param  array<string, mixed>  $data
     * @param  bool  $creates  Whether the data is of a new document
     *
     * @throws Exception
     */
    public function assertData(Document $collection, array $data, bool $creates = false): void
    {
        foreach (Attribute::relationships($collection) as $key => $relationship) {
            if (!\array_key_exists($key, $data)) {
                continue;
            }

            $value = $data[$key];
            if (empty($value)) {
                if (!$creates && $this->linksOnRelated($relationship)) {
                    $this->enabled($relationship);
                }
                continue;
            }

            foreach (\is_array($value) && \array_is_list($value) ? $value : [$value] as $relation) {
                if ($relation instanceof Document) {
                    $relation = $relation->getArrayCopy();
                }
                if (\is_array($relation)) {
                    $this->assertData($this->enabled($relationship), $relation);
                } elseif ($this->linksOnRelated($relationship)) {
                    $this->enabled($relationship);
                }
            }
        }
    }

    /**
     * Leaves the documents of disabled related collections out of a document that was read or written with its
     * relationships. A link the document stores itself stays, as the ID that a read without relationships returns.
     */
    public function strip(Document $collection, Document $document): Document
    {
        foreach (Attribute::relationships($collection) as $key => $relationship) {
            $value = $document->getAttribute($key);
            $related = \array_filter(\is_array($value) ? $value : [$value], static fn (mixed $item): bool => $item instanceof Document);
            if ($related === []) {
                continue;
            }

            $relatedCollection = $this->collection($relationship);
            if ($this->isEnabled($relatedCollection)) {
                foreach ($related as $item) {
                    $this->strip($relatedCollection, $item);
                }
                continue;
            }

            $document->setAttribute($key, match (true) {
                \is_array($value) => [],
                $this->linksOnRelated($relationship) => null,
                default => $value->getId(),
            });
        }

        return $document;
    }

    private function assertPath(Document $collection, string $path): void
    {
        while (\str_contains($path, '.')) {
            [$key, $path] = \explode('.', $path, 2);
            $relationship = Attribute::relationships($collection)[$key] ?? null;
            if ($relationship === null) {
                return;
            }
            $collection = $this->enabled($relationship);
        }
    }

    /**
     * The related collection, refused exactly as a request that names it is while it is disabled.
     */
    private function enabled(Document $relationship): Document
    {
        $related = $this->collection($relationship);
        if (!$this->isEnabled($related)) {
            throw new Exception($this->notFound, params: [$related->getId()]);
        }

        return $related;
    }

    /**
     * A related collection that no longer exists is left to the database.
     */
    private function isEnabled(Document $collection): bool
    {
        return $collection->isEmpty() || $collection->getAttribute('enabled', false);
    }

    private function collection(Document $relationship): Document
    {
        $id = (string) $relationship->getAttribute('relatedCollection', '');

        return $this->collections[$id] ??= $this->dbForProject->getAuthorization()->skip(
            fn (): Document => $this->dbForProject->getDocument('database_' . $this->database->getSequence(), $id)
        );
    }

    /**
     * Whether a link is stored on the related document, so that setting it changes that document.
     */
    private function linksOnRelated(Document $relationship): bool
    {
        $child = $relationship->getAttribute('side') === RelationshipSide::Child->value;

        return match ($relationship->getAttribute('relationType')) {
            RelationshipType::OneToOne->value => (bool) $relationship->getAttribute('twoWay', false),
            RelationshipType::OneToMany->value => !$child,
            RelationshipType::ManyToOne->value => $child,
            default => false,
        };
    }
}
