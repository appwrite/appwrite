<?php

namespace Appwrite\Utopia\Response\Model;

use Appwrite\Utopia\Response;
use Utopia\Config\Config;

class ProjectProtocol extends SchemaModel
{
    public function __construct()
    {
        parent::__construct(Response::MODEL_PROJECT_PROTOCOL);
        $this->rules['$id']['enum'] = \array_keys(Config::getParam('protocols', []));
    }
}
