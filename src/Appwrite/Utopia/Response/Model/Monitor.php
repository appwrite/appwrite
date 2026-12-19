<?php

namespace Appwrite\Utopia\Response\Model;

use Appwrite\Utopia\Response;
use Appwrite\Utopia\Response\Model;
use Utopia\Config\Config;
use Utopia\Database\Document;

class Monitor extends Model
{
    public function __construct()
    {
        parent::__construct(Response::MODEL_MONITOR);

        $alerts = Config::getParam('alerts', []);
        $types = \array_keys($alerts['types'] ?? []);
        $resources = \array_keys($alerts['resources'] ?? []);

        $this->rules['type']['default'] = $types[0] ?? '';
        $this->rules['type']['enum'] = $types;
        $this->rules['resourceType']['default'] = $resources[0] ?? '';
        $this->rules['resourceType']['enum'] = $resources;
    }

    /**
     * The ID the monitor was created with, not the project-scoped one it is stored under.
     */
    public function filter(Document $document): Document
    {
        $monitorId = (string) $document->getAttribute('monitorId', '');
        if ($monitorId !== '') {
            $document->setAttribute('$id', $monitorId);
        }

        return $document;
    }
}
