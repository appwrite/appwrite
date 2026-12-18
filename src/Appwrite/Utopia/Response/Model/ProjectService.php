<?php

namespace Appwrite\Utopia\Response\Model;

use Appwrite\Utopia\Response;
use Utopia\Config\Config;

class ProjectService extends SchemaModel
{
    public function __construct()
    {
        parent::__construct(Response::MODEL_PROJECT_SERVICE);
        $this->rules['$id']['enum'] = \array_keys(\array_filter(
            Config::getParam('services', []),
            fn ($element) => $element['optional']
        ));
    }
}
