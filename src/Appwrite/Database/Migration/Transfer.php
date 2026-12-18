<?php

namespace Appwrite\Database\Migration;

use Utopia\Database\Database;

final readonly class Transfer
{
    /**
     * @param list<array{source: string, destination: string}> $pairs
     */
    public function __construct(
        public string $host,
        public Database $source,
        public Verbatim $destination,
        public Scope $scope,
        public array $pairs,
        public Occupancy $occupancy,
    ) {
    }
}
