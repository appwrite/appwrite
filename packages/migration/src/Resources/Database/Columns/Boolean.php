<?php

namespace Utopia\Migration\Resources\Database\Columns;

use Utopia\Migration\Resources\Database\Column;
use Utopia\Migration\Resources\Database\Table;

class Boolean extends Column
{
    /**
     * @param array<string> $filters
     */
    public function __construct(
        string $key,
        Table $table,
        bool   $required = false,
        ?bool  $default = null,
        bool   $array = false,
        string $createdAt = '',
        string $updatedAt = '',
        array $filters = []
    ) {
        parent::__construct(
            $key,
            $table,
            required: $required,
            default: $default,
            array: $array,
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
     *     required: bool,
     *     array: bool,
     *     default: ?bool,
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
            default: $array['default'],
            array: $array['array'],
            createdAt: $array['createdAt'] ?? '',
            updatedAt: $array['updatedAt'] ?? '',
            filters: $array['filters'] ?? [],
        ))->setDescription($array['description'] ?? '');
    }

    public function getType(): string
    {
        return Column::TYPE_BOOLEAN;
    }
}
