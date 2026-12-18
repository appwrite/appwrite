<?php

namespace Appwrite\Utopia\Response\Model;

use Appwrite\Utopia\Response;

class ConsoleVariables extends SchemaModel
{
    public function __construct()
    {
        parent::__construct(Response::MODEL_CONSOLE_VARIABLES);
    }
}
