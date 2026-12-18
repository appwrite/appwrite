<?php

namespace Appwrite\Utopia\Response\Model;

use Appwrite\Utopia\Response;

class Any extends SchemaModel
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
