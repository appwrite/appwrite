<?php

namespace Utopia\Migration\Tests\Adapters;

use PDO;
use Utopia\Migration\Sources\Supabase;

final class SupabaseStorage extends Supabase
{
    public function __construct(string $endpoint, PDO $storage)
    {
        $this->endpoint = $endpoint;
        $this->pdo = $storage;
    }
}
