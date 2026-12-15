<?php

namespace Appwrite\Utopia\Database;

use Appwrite\Extend\Exception;
use Utopia\Cache\Adapter\None;
use Utopia\Cache\Cache;
use Utopia\Database\Adapter\Memory;
use Utopia\Database\Attribute;
use Utopia\Database\Collection;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Exception\Order as OrderException;
use Utopia\Database\Exception\Query as QueryException;
use Utopia\Database\Permission;
use Utopia\Database\Query;
use Utopia\Database\Role;
use Utopia\Database\Validator\Authorization;

/**
 * A list built from config, not rows. Holding it in an in-memory database lets
 * queries filter, order and page it like any other list.
 */
class StaticList
{
    private Database $database;

    private int $size;

    /**
     * @param string $collection Collection ID, also used in error messages.
     * @param list<Attribute> $attributes
     * @param list<Document> $documents
     */
    public function __construct(private readonly string $collection, array $attributes, array $documents)
    {
        $this->database = new Database(new Memory(), new Cache(new None()));
        $this->database
            ->setAuthorization(new Authorization())
            ->setDatabase($collection)
            ->setNamespace($collection);
        $this->database->create();
        // Nobody but this request reaches the database, so anyone may read it.
        $this->database->createCollection(Collection::create(
            id: $collection,
            attributes: $attributes,
            permissions: [Permission::read(Role::any())],
            documentSecurity: false,
        ));
        $this->database->getAuthorization()->skip(fn () => $this->database->createDocuments($collection, $documents));
        $this->size = \count($documents);
    }

    /**
     * @param array<string> $queries Query strings, validated by the endpoint's queries validator.
     * @return array{documents: array<Document>, total: int}
     */
    public function find(array $queries, bool $includeTotal): array
    {
        try {
            $queries = Query::parseQueries($queries);
        } catch (QueryException $error) {
            throw new Exception(Exception::GENERAL_QUERY_INVALID, $error->getMessage());
        }

        $cursor = Query::getCursorQueries($queries, false);
        $cursor = \reset($cursor);

        if ($cursor !== false) {
            $documentId = $cursor->getValue();
            $cursorDocument = $this->database->getDocument($this->collection, $documentId);

            if ($cursorDocument->isEmpty()) {
                throw new Exception(Exception::GENERAL_CURSOR_NOT_FOUND, "Document '{$documentId}' in '{$this->collection}' for the 'cursor' value not found.");
            }

            $cursor->setValue($cursorDocument);
        }

        // Static lists used to return every item, so without a limit they still do.
        if (Query::groupByType($queries)->limit === null) {
            $queries[] = Query::limit(\max(1, $this->size));
        }

        try {
            $documents = $this->database->find($this->collection, $queries);
            $total = $includeTotal ? $this->database->count($this->collection, Query::groupByType($queries)->filters, APP_LIMIT_COUNT) : 0;
        } catch (OrderException $error) {
            throw new Exception(Exception::DATABASE_QUERY_ORDER_NULL, "The order attribute '{$error->getAttribute()}' had a null value. Cursor pagination requires all documents order attribute values are non-null.");
        }

        return ['documents' => $documents, 'total' => $total];
    }
}
