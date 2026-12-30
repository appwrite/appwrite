<?php

namespace Utopia\Migration\Resources\Database\Columns;

use Utopia\Migration\Resources\Database\Column;
use Utopia\Migration\Resources\Database\Table;

class Vector extends Column
{
    /**
     * @param array<string> $filters
     */
    public function __construct(
        string $key,
        Table $table,
        bool $required = false,
        int  $size = 0,
        ?array $default = null,
        string $createdAt = '',
        string $updatedAt = '',
        array $filters = []
    ) {
        parent::__construct(
            $key,
            $table,
            size: $size,
            required: $required,
            default: $default,
            filters: $filters,
            createdAt: $createdAt,
            updatedAt: $updatedAt
        );
    }

    /**
     * @param array{
     *     key: string,
     *     collection?: array{
     *         database: array{
     *             id: string,
     *             name: string,
     *         },
     *         name: string,
     *         id: string,
     *         documentSecurity: bool,
     *         permissions: ?array<string>
     *     },
     *     table?: array{
     *         database: array{
     *             id: string,
     *             name: string,
     *         },
     *         name: string,
     *         id: string,
     *         rowSecurity: bool,
     *         permissions: ?array<string>
     *     },
     *     size: int,
     *     required: bool,
     *     default: ?array<mixed>,
     *     createdAt: string,
     *     updatedAt: string,
     *     filters?: array<string>,
     *     description?: string,
     * } $array
     * @return self
     */
    public static function fromArray(array $array): self
    {
        return (new self(
            $array['key'],
            Table::fromArray($array['table'] ?? $array['collection']),
            required: $array['required'],
            size:$array['size'],
            default: $array['default'],
            createdAt: $array['createdAt'] ?? '',
            updatedAt: $array['updatedAt'] ?? '',
            filters: $array['filters'] ?? [],
        ))->setDescription($array['description'] ?? '');
    }

    public function getType(): string
    {
        return Column::TYPE_VECTOR;
    }
}
