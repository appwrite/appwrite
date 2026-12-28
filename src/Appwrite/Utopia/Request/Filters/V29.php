<?php

namespace Appwrite\Utopia\Request\Filters;

use Appwrite\Utopia\Request\Filter;
use Utopia\Database\Query;

class V29 extends Filter
{
    // Convert 2.8.x params to 2.9.0
    public function parse(array $content, string $model): array
    {
        return match ($model) {
            'functions.listTemplates' => $this->parseTemplates($content, 'runtimes'),
            'sites.listTemplates' => $this->parseTemplates($content, 'frameworks'),
            default => $content,
        };
    }

    /**
     * `queries` replaced the use case, runtime or framework filters and `limit` and `offset`.
     * Only params that were sent are converted: clients built before the release send this
     * version too, and a default limit would cut their lists.
     */
    protected function parseTemplates(array $content, string $filter): array
    {
        $queries = [];

        foreach (['useCases', $filter] as $attribute) {
            if (!empty($content[$attribute])) {
                $queries[] = Query::containsAny($attribute, \array_values((array) $content[$attribute]))->toString();
            }
            unset($content[$attribute]);
        }

        if (isset($content['limit'])) {
            $queries[] = Query::limit((int) $content['limit'])->toString();
        }
        if (isset($content['offset'])) {
            $queries[] = Query::offset((int) $content['offset'])->toString();
        }
        unset($content['limit'], $content['offset']);

        if (!empty($queries)) {
            $content['queries'] = [...($content['queries'] ?? []), ...$queries];
        }

        return $content;
    }
}
