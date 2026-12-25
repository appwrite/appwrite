<?php

namespace Appwrite\Utopia\Response\Model;

use Appwrite\Utopia\Response;
use Appwrite\Utopia\Response\Model;
use Utopia\Config\Config;

class ProjectAuthMethod extends Model
{
    public function __construct()
    {
        parent::__construct(Response::MODEL_PROJECT_AUTH_METHOD);
        $this->rules['$id']['enum'] = \array_keys(Config::getParam('auth', []));
    }
}
