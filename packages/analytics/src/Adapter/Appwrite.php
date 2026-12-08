<?php

namespace Utopia\Analytics\Adapter;

use Utopia\Analytics\Adapter;
use Utopia\Analytics\Event;

/**
 * Sends events to an Appwrite Analytics property.
 *
 * Without an API key, events are recorded as coming from the machine that sends
 * them. With an API key that has the `analytics.write` scope, the client IP and
 * user agent set on the adapter are recorded instead.
 */
class Appwrite extends Adapter
{
    /**
     * Appwrite API endpoint, including the version path
     */
    protected string $endpoint = 'https://cloud.appwrite.io/v1';

    /**
     * Global Headers
     *
     * @var array<string, string>
     */
    protected $headers = [];

    /**
     * Project that owns the property
     */
    protected string $projectId;

    /**
     * Property to record events in
     */
    protected string $propertyId;

    /**
     * API key, empty to send events anonymously
     */
    protected string $apiKey;

    /**
     * Gets the name of the adapter.
     */
    public function getName(): string
    {
        return 'Appwrite';
    }

    /**
     * Constructor.
     *
     * @param  string  $projectId  The project that owns the property
     * @param  string  $propertyId  The property to record events in
     * @param  string  $apiKey  An API key with the `analytics.write` scope, or empty to send anonymously
     * @param  string  $endpoint  The Appwrite API endpoint, including the version path
     */
    public function __construct(string $projectId, string $propertyId, string $apiKey = '', string $endpoint = 'https://cloud.appwrite.io/v1')
    {
        $this->projectId = $projectId;
        $this->propertyId = $propertyId;
        $this->apiKey = $apiKey;
        $this->endpoint = rtrim($endpoint, '/');
    }

    /**
     * Sends an event to Appwrite.
     *
     * The event type is the event name: `pageview` and `screen_view` count as
     * views, any other type is a custom event. The `referrer` and `screenWidth`
     * props are sent as their own fields, the remaining scalar props as custom
     * properties.
     *
     * @param  Event  $event  The event to send.
     *
     * @throws \Exception
     */
    public function send(Event $event): bool
    {
        if (! $this->validate($event)) {
            return false;
        }

        $props = $event->getProps();

        $params = [
            'name' => $event->getType(),
            'url' => $event->getUrl(),
            'props' => $this->props($props),
        ];

        if (! empty($props['referrer']) && is_scalar($props['referrer'])) {
            $params['referrer'] = (string) $props['referrer'];
        }

        if (! empty($props['screenWidth']) && is_numeric($props['screenWidth'])) {
            $params['screenWidth'] = (int) $props['screenWidth'];
        }

        $headers = [
            'Content-Type' => 'application/json',
            'User-Agent' => $this->userAgent,
            'X-Appwrite-Project' => $this->projectId,
        ];

        if ($this->apiKey !== '') {
            $headers['X-Appwrite-Key'] = $this->apiKey;
            $params['userAgent'] = $this->userAgent;

            if (! empty($this->clientIP)) {
                $params['ip'] = $this->clientIP;
            }
        }

        $this->call('POST', '/analytics/properties/'.rawurlencode($this->propertyId).'/events', $headers, $params);

        return true;
    }

    /**
     * Checks that the adapter is enabled and the event has a type and a URL.
     */
    public function validate(Event $event): bool
    {
        if (! $this->enabled) {
            return false;
        }

        return $event->getType() !== '' && $event->getUrl() !== '';
    }

    /**
     * Custom properties as the flat list Appwrite expects: key, value, key, value.
     * Values that are not scalar are left out.
     *
     * @param  array<string, mixed>  $props
     * @return array<string>
     */
    private function props(array $props): array
    {
        unset($props['referrer'], $props['screenWidth']);

        $list = [];
        foreach ($props as $key => $value) {
            if (! is_scalar($value)) {
                continue;
            }

            $list[] = (string) $key;
            $list[] = is_bool($value) ? ($value ? 'true' : 'false') : (string) $value;
        }

        return $list;
    }
}
