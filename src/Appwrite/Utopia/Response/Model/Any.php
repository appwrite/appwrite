<?php

namespace Appwrite\Utopia\Response\Model;

use Appwrite\Utopia\Response;
use Appwrite\Utopia\Response\Model;

class Any extends Model
{
    public function __construct(string $type = Response::MODEL_ANY)
    {
        parent::__construct($type);
    }

    /**
     * Get sample data
     *
     * @return array
     */
    public function getSampleData(): array
    {
        return [];
    }
}
