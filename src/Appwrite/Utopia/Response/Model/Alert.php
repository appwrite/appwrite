<?php

namespace Appwrite\Utopia\Response\Model;

use Appwrite\Utopia\Response;
use Appwrite\Utopia\Response\Model;
use Utopia\Config\Config;

class Alert extends Model
{
    public function __construct()
    {
        parent::__construct(Response::MODEL_ALERT);

        $alerts = Config::getParam('alerts', []);
        $types = \array_keys($alerts['types'] ?? []);
        $resources = \array_keys($alerts['resources'] ?? []);
        $metrics = \array_keys($alerts['metrics'] ?? []);

        $this->rules['type']['default'] = $types[0] ?? '';
        $this->rules['type']['enum'] = $types;
        $this->rules['resourceType']['default'] = $resources[0] ?? '';
        $this->rules['resourceType']['enum'] = $resources;
        $this->rules['metric']['enum'] = $metrics;
    }
}
