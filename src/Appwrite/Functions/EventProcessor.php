<?php

namespace Appwrite\Functions;

use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Query;
use Utopia\Span\Span;

class EventProcessor
{
    /**
     * @param array<mixed> $events
     * @return array<string, bool>
     */
    private function getEventMap(array $events): array
    {
        return \array_fill_keys(
            \array_map('strval', \array_unique($events)),
            true
        );
    }

    /**
     * Get function events for a project, using Redis cache
     * @param Document|null $project
     * @param Database $dbForProject
     * @return array<string, bool>
     */
    public function getFunctionsEvents(?Document $project, Database $dbForProject): array
    {
        if ($project === null ||
            $project->isEmpty() ||
            $project->getId() === 'console') {
            return [];
        }

        $cacheKey = \sprintf(
            '%s-cache-%s:%s:%s:project:%s:functions:events',
            $dbForProject->getCacheName(),
            $dbForProject->getHostname() ?? '',
            $dbForProject->getNamespace(),
            $dbForProject->getTenant(),
            $project->getId()
        );

        $ttl = 3600; // 1 hour cache TTL
        try {
            $cachedFunctionEvents = $dbForProject->getCache()->load($cacheKey, $ttl);
        } catch (\Throwable $th) {
            // Read as a miss: the functions themselves can still be scanned.
            Span::add('functions.events.cache.error', $th::class);
            $cachedFunctionEvents = false;
        }

        if ($cachedFunctionEvents !== false) {
            $decoded = \json_decode($cachedFunctionEvents, true);

            return \is_array($decoded) ? $this->getEventMap(\array_keys($decoded)) : [];
        }

        // The request already took effect, so a failed lookup must not stop realtime, webhooks or usage.
        // Nothing is cached, so the next event scans again.
        try {
            // A deletion on a previous page must not move an unchanged subscriber past the next page.
            $events = $dbForProject->getAuthorization()->skip(function () use ($dbForProject): array {
                $events = [];
                $functions = $dbForProject->cursor('functions', [
                    Query::select(['$id', 'events']),
                    Query::orderAsc('$sequence'),
                ], 100);

                foreach ($functions as $function) {
                    $functionEvents = $function->getAttribute('events', []);
                    if (!empty($functionEvents)) {
                        \array_push($events, ...$functionEvents);
                    }
                }

                return $events;
            });
        } catch (\Throwable $th) {
            Span::add('functions.events.lookup.error', $th::class);

            return [];
        }

        $uniqueEvents = $this->getEventMap($events);
        try {
            $dbForProject->getCache()->save($cacheKey, \json_encode($uniqueEvents));
        } catch (\Throwable $th) {
            Span::add('functions.events.cache.error', $th::class);
        }

        return $uniqueEvents;
    }

    /**
     * Get webhook events for a project from the project's webhooks attribute
     * @param Document|null $project
     * @return array<string, bool>
     */
    public function getWebhooksEvents(?Document $project): array
    {
        if ($project === null || $project->isEmpty() || $project->getId() === 'console') {
            return [];
        }

        $webhooks = $project->getAttribute('webhooks', []);
        if (empty($webhooks)) {
            return [];
        }

        $events = [];
        foreach ($webhooks as $webhook) {
            if ($webhook->getAttribute('enabled', false) !== true) {
                continue;
            }

            $webhookEvents = $webhook->getAttribute('events', []);
            if (!empty($webhookEvents)) {
                \array_push($events, ...$webhookEvents);
            }
        }

        return $this->getEventMap($events);
    }
}
