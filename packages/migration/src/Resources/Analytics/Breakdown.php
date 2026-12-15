<?php

namespace Utopia\Migration\Resources\Analytics;

use Utopia\Migration\Resource;
use Utopia\Migration\Transfer;

/**
 * One day of one analytics dimension, as daily aggregates.
 *
 * @phpstan-type Row array{value: string, visitors: int, visits: int, pageviews: int, events: int, bounces: int, visit_duration: int}
 */
abstract class Breakdown extends Resource
{
    /**
     * @param string $date Day in `Y-m-d`, in the provider's site timezone
     * @param array<Row> $rows `bounces` is a count and `visit_duration` total seconds, so rows sum with live data
     */
    final public function __construct(
        private readonly string $date,
        private array $rows = [],
    ) {
        $this->id = $date;
    }

    /**
     * @param array{date: string, rows?: array<Row>} $array
     */
    public static function fromArray(array $array): static
    {
        return new static(
            $array['date'],
            $array['rows'] ?? [],
        );
    }

    /**
     * @return array<string, mixed>
     */
    public function jsonSerialize(): array
    {
        return [
            'id' => $this->id,
            'date' => $this->date,
            'rows' => $this->rows,
        ];
    }

    public function getGroup(): string
    {
        return Transfer::GROUP_ANALYTICS;
    }

    public function getDate(): string
    {
        return $this->date;
    }

    /**
     * @return array<Row>
     */
    public function getRows(): array
    {
        return $this->rows;
    }

    /**
     * @param array<Row> $rows
     */
    public function setRows(array $rows): self
    {
        $this->rows = $rows;

        return $this;
    }
}
