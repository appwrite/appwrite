<?php

namespace Utopia\Migration\Resources\Database\Columns;

use Utopia\Database\Database;
use Utopia\Migration\Resources\Database\Column;
use Utopia\Migration\Resources\Database\Table;

class MediumText extends Column
{
    /**
     * @param array<string> $filters
     */
    public function __construct(
        string  $key,
        Table   $table,
        bool    $required = false,
        ?string $default = null,
        bool    $array = false,
        int     $size = Column::SIZES[Column::TYPE_MEDIUMTEXT],
        string  $format = '',
        string  $createdAt = '',
        string  $updatedAt = '',
        array   $filters = [],
    ) {
        parent::__construct(
            $key,
            $table,
            size: $size,
            required: $required,
            default: $default,
            array: $array,
            format: $format,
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
     *     default: ?string,
     *     array: bool,
     *     size: int,
     *     format: string,
     *     createdAt: string,
     *     updatedAt: string,
     *     description?: string,
     *     filters?: array<string>,
     * } $array
     * @return self
     */
    public static function fromArray(array $array): self
    {
        return (new self(
            $array['key'],
            Table::fromArray($array['table'] ?? $array['collection']),
            required: $array['required'],
            default: $array['default'] ?? null,
            array: $array['array'],
            size: $array['size'],
            format: $array['format'],
            filters: $array['filters'] ?? [],
            createdAt: $array['createdAt'] ?? '',
            updatedAt: $array['updatedAt'] ?? '',
        ))->setDescription($array['description'] ?? '');
    }

    public function getType(): string
    {
        return Column::TYPE_MEDIUMTEXT;
    }

    public function getSize(): int
    {
        return $this->size;
    }

    public function getFormat(): string
    {
        return $this->format;
    }
}
