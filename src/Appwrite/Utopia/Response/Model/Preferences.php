<?php

namespace Appwrite\Utopia\Response\Model;

use Appwrite\Utopia\Response;

class Preferences extends Any
{
    public function __construct()
    {
        parent::__construct(Response::MODEL_PREFERENCES);
    }

    public function getSampleData(): array
    {
        return [
            'language' => 'en',
            'timezone' => 'UTC',
            'darkTheme' => true,
        ];
    }
}
