<?php

namespace Utopia\Migration\Resources\Database\Columns;

use Utopia\Migration\Resources\Database\Column;
use Utopia\Migration\Resources\Database\Table;

class URL extends Text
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
        int     $size = Column::FORMAT_SIZES[Column::TYPE_URL],
        string  $createdAt = '',
        string  $updatedAt = '',
        array   $filters = []
    ) {
        parent::__construct(
            $key,
            $table,
            required: $required,
            default: $default,
            array: $array,
            size: $size,
            format: 'url',
            createdAt: $createdAt,
            updatedAt: $updatedAt,
            filters: $filters
        );
    }

    public function getType(): string
    {
        return Column::TYPE_URL;
    }
}
