<?php

namespace Appwrite\Messaging\Adapter;

use Appwrite\Messaging\Adapter as MessagingAdapter;
use Appwrite\PubSub\Adapter\Pool as PubSubPool;
use Appwrite\Utopia\Database\RuntimeQuery;
use Utopia\Database\DateTime;
use Utopia\Database\Document;
use Utopia\Database\Exception\Query as QueryException;
use Utopia\Database\Id;
use Utopia\Database\PermissionType;
use Utopia\Database\Query;
use Utopia\Database\Role;
use Utopia\Query\Method;

class Realtime extends MessagingAdapter
{
    public const SUPPORTED_ACTIONS = ['create', 'update', 'upsert', 'delete'];

    // The database family is published under several event prefixes (legacy `databases`
    // plus the per-type projections). They share the same `databases.<db>.<collections|tables>.<id>…`
    // shape, so the tail normalizes them to `databases` for consistent metadata + filtering.
    public const DATABASE_EVENT_PREFIXES = ['databases', 'tablesdb', 'documentsdb', 'vectorsdb'];

    // Resources whose channels receive an action-suffixed sibling at publish time.
    // The suffix loop in fromPayload() treats any channel whose last OR second-to-last
    // segment matches an entry here as a candidate for `.{action}` suffixing.
    //
    // `functions` is intentionally a parent-only entry: fromPayload publishes
    // `functions.{functionId}` (suffixed to `functions.{functionId}.{action}`) but
    // never emits a bare `functions` channel — so subscribing to bare
    // `functions.{action}` is a silent no-op. Per-function filters
    // (`functions.{functionId}.{action}`) are the supported form. `qrTokens` is the same.
    private const RESOURCE_LEAF_NAMES = [
        'documents',
        'rows',
        'files',
        'executions',
        'functions',
        'account',
        'teams',
        'memberships',
        'presences',
        'videos',
        'qrTokens',
    ];

    // User events, after `users.{userId}`, that neither shape the user's roles nor
    // end a session, so fromPayload() does not re-resolve the user's open connections
    // for them. `*` stands for one ID segment. Anything not listed re-resolves, so a
    // new user event is safe by default.
    //
    // `update.password` and `recovery.*.update` stay out: with `invalidateSessions`
    // they delete sessions without emitting `sessions.*.delete`. `sessions.*.create`
    // stays out too: the session limit and ID-token sign-in delete older sessions the
    // same way, and magic URL, OTP and OAuth sign-in can set verification.
    // `sessions.*.update` stays out: extending a session moves the expiry its open
    // connections are held to.
    // `update.email` and `update.phone` stay out: they reset verification, which
    // changes roles.
    // `update.mfa` stays out: enabling MFA or verifying a factor can leave sessions short of factors.
    private const USER_EVENTS_WITHOUT_ACCESS_CHANGE = [
        'create',
        'update.name',
        'update.prefs',
        'update.avatar',
        'update.mfa.recovery-codes',
        'create.mfa.recovery-codes',
        'delete.mfa',
        'recovery.*.create',
        'verification.*.create',
        'targets.*.create',
        'targets.*.update',
        'targets.*.delete',
        'tokens.*.create',
        'challenges.*.create',
        'identities.*.delete',
        'notifications.*.create',
        'notifications.*.update',
    ];

    /**
     * Connection Tree
     *
     * [CONNECTION_ID] ->
     *      'projectId' -> [PROJECT_ID]
     *      'roles' -> [ROLE_x, ROLE_Y]
     *      'userId' -> [USER_ID]
     *      'sessionId' -> [SESSION_ID] the session the connection was opened with, if any
     *      'impersonatedUserId' -> [USER_ID] when opened on that user's behalf
     *      'impersonator' -> ['projectId' => ..., 'userId' => ..., 'sessionId' => ...] who opened it then
     *      'admin' -> ['userId' => ..., 'teamId' => ..., 'roles' => [...]] the console user an admin-mode
     *                 connection runs as, and the membership that granted it access
     *      'expire' -> [UNIX_TIMESTAMP] when that session expires, if any
     *      'jwtExpire' -> [UNIX_TIMESTAMP] when the JWT the connection was opened with expires, if any
     *      'limits' -> ['subscriptions' => int, 'channels' => int, 'queries' => int] from its project's plan
     *      'channels' -> [CHANNEL_NAME_X, CHANNEL_NAME_Y, CHANNEL_NAME_Z]
     *      'presence' -> ['projectId' => ..., 'userId' => ..., 'sequence' => ...] the row this
     *                    socket holds (by internal sequence), released on close; absent until a presence write
     */
    public array $connections = [];

    /**
     * Subscription Tree
     *
     * [PROJECT_ID] ->
     *      [ROLE_X] ->
     *          [CHANNEL_NAME_X] ->
     *              [CONNECTION_ID] ->
     *                  [SUB_ID] -> ['strings' => [...], 'compiled' => [...]]
     *
     * Each subscription ID maps to query strings (for metadata) and pre-compiled query filters.
     * Within a subscription: AND logic (all queries must match)
     * Across subscriptions: OR logic (any subscription matching = send event)
     */
    public array $subscriptions = [];

    /**
     * Open connections per owner, a project user or a guest's IP: [PROJECT_ID:OWNER] -> count
     *
     * @var array<string, int>
     */
    private array $ownerConnections = [];

    /**
     * The owner each counted connection belongs to: [CONNECTION_ID] -> PROJECT_ID:OWNER
     *
     * @var array<int|string, string>
     */
    private array $connectionOwners = [];

    private ?PubSubPool $pubSubPool = null;

    /**
     * Get the PubSubPool instance, initializing it lazily if needed.
     * This allows unit tests to work without requiring the global $register.
     */
    private function getPubSubPool(): PubSubPool
    {
        if ($this->pubSubPool === null) {
            global $register;
            $this->pubSubPool = new PubSubPool($register->get('pools')->get('pubsub'));
        }

        return $this->pubSubPool;
    }

    /**
     * Adds a subscription with a specific subscription ID.
     *
     * @param string $projectId
     * @param mixed $identifier Connection ID
     * @param string $subscriptionId Unique subscription ID
     * @param array $roles User roles
     * @param array $channels Channels to subscribe to (array of channel names)
     * @param array $queryGroup Array of Query objects for this subscription (AND logic within subscription)
     * @return void
     */
    public function subscribe(
        string $projectId,
        mixed $identifier,
        string $subscriptionId,
        array $roles,
        array $channels,
        array $queryGroup = [],
        ?string $userId = null
    ): void {
        if (!isset($this->subscriptions[$projectId])) { // Init Project
            $this->subscriptions[$projectId] = [];
        }

        $strings = [];
        if (empty($queryGroup)) {
            $strings[] = Query::select(['*'])->toString();
        } else {
            foreach ($queryGroup as $query) {
                $strings[] = $query->toString();
            }
        }
        $data = [
            'strings' => $strings,
            'compiled' => RuntimeQuery::prepare($queryGroup),
            'count' => self::countQueries($queryGroup),
        ];

        // A subscription has one set of queries, so subscribing again with its id replaces them on its other channels too.
        foreach ($this->connections[$identifier]['roles'] ?? [] as $role) {
            foreach ($this->connections[$identifier]['channels'] ?? [] as $channel) {
                if (isset($this->subscriptions[$projectId][$role][$channel][$identifier][$subscriptionId])) {
                    $this->subscriptions[$projectId][$role][$channel][$identifier][$subscriptionId] = $data;
                }
            }
        }

        foreach ($roles as $role) {
            if (!isset($this->subscriptions[$projectId][$role])) {
                $this->subscriptions[$projectId][$role] = [];
            }

            foreach ($channels as $channel) {
                if (!isset($this->subscriptions[$projectId][$role][$channel])) {
                    $this->subscriptions[$projectId][$role][$channel] = [];
                }
                if (!isset($this->subscriptions[$projectId][$role][$channel][$identifier])) {
                    $this->subscriptions[$projectId][$role][$channel][$identifier] = [];
                }
                $this->subscriptions[$projectId][$role][$channel][$identifier][$subscriptionId] = $data;
            }
        }

        // Union channels/roles across all subscriptions on the connection; overwriting would
        // leave getSubscriptionMetadata and full unsubscribe operating on stale state.
        $existing = $this->connections[$identifier] ?? [];
        $existingChannels = $existing['channels'] ?? [];
        $existingRoles = $existing['roles'] ?? [];

        $entry = [
            'projectId' => $projectId,
            'roles' => \array_values(\array_unique(\array_merge($existingRoles, $roles))),
            'userId' => $userId ?? ($existing['userId'] ?? ''),
            'channels' => \array_values(\array_unique(\array_merge($existingChannels, $channels))),
        ];

        // Recorded once by the connection handler or a presence write; every later (re)subscribe
        // keeps it, so a `subscribe` message after a presence message never drops the hold stash.
        foreach (['authorization', 'sessionId', 'impersonatedUserId', 'impersonator', 'admin', 'expire', 'jwtExpire', 'presence', 'limits', 'closing'] as $key) {
            if (\array_key_exists($key, $existing)) {
                $entry[$key] = $existing[$key];
            }
        }

        $this->connections[$identifier] = $entry;
    }

    /**
     * Get subscription metadata for a connection.
     * Retrieves subscription data including channels and queries directly from the subscriptions tree.
     *
     * @param mixed $connection Connection ID
     * @return array Array of [subscriptionId => ['channels' => string[], 'queries' => string[], 'count' => int]]
     */
    public function getSubscriptionMetadata(mixed $connection): array
    {
        $projectId = $this->connections[$connection]['projectId'] ?? null;
        $roles = $this->connections[$connection]['roles'] ?? [];
        $channels = $this->connections[$connection]['channels'] ?? [];

        if (! $projectId || empty($roles) || empty($channels)) {
            return [];
        }

        $subscriptions = [];

        // Extract subscription data from subscriptions tree
        foreach ($roles as $role) {
            if (!isset($this->subscriptions[$projectId][$role])) {
                continue;
            }

            foreach ($channels as $channel) {
                if (!isset($this->subscriptions[$projectId][$role][$channel][$connection])) {
                    continue;
                }

                foreach ($this->subscriptions[$projectId][$role][$channel][$connection] as $subscriptionId => $data) {
                    if (!isset($subscriptions[$subscriptionId])) {
                        $subscriptions[$subscriptionId] = [
                            'channels' => [],
                            'queries' => $data['strings'] ?? [],
                            'count' => $data['count'] ?? 0,
                        ];
                    }
                    if (!\in_array($channel, $subscriptions[$subscriptionId]['channels'])) {
                        $subscriptions[$subscriptionId]['channels'][] = $channel;
                    }
                }
            }
        }

        return $subscriptions;
    }

    /**
     * Removes all subscriptions for a connection.
     *
     * @param mixed $connection
     * @return void
     */
    public function unsubscribe(mixed $connection): void
    {
        $projectId = $this->connections[$connection]['projectId'] ?? '';
        $roles = $this->connections[$connection]['roles'] ?? [];
        $channels = $this->connections[$connection]['channels'] ?? [];

        foreach ($roles as $role) {
            foreach ($channels as $channel) {
                unset($this->subscriptions[$projectId][$role][$channel][$connection]); // dropping connection will drop all subscriptions

                if (empty($this->subscriptions[$projectId][$role][$channel])) {
                    unset($this->subscriptions[$projectId][$role][$channel]);  // Remove channel when no connections
                }
            }

            if (empty($this->subscriptions[$projectId][$role])) {
                unset($this->subscriptions[$projectId][$role]); // Remove role when no channels
            }
        }

        if (empty($this->subscriptions[$projectId])) { // Remove project when no roles
            unset($this->subscriptions[$projectId]);
        }

        if (isset($this->connections[$connection])) {
            unset($this->connections[$connection]);
        }
    }

    /**
     * Removes a single subscription from a connection, keeping the connection alive so
     * the client can resubscribe. Idempotent — returns true only when something was removed.
     *
     * @param mixed $connection
     * @param string $subscriptionId
     * @return bool
     */
    public function unsubscribeSubscription(mixed $connection, string $subscriptionId): bool
    {
        $projectId = $this->connections[$connection]['projectId'] ?? '';
        if ($projectId === '' || !isset($this->subscriptions[$projectId])) {
            return false;
        }

        $removed = false;

        foreach ($this->subscriptions[$projectId] as $role => $byChannel) {
            foreach ($byChannel as $channel => $byConnection) {
                if (!isset($byConnection[$connection][$subscriptionId])) {
                    continue;
                }

                unset($this->subscriptions[$projectId][$role][$channel][$connection][$subscriptionId]);
                $removed = true;

                if (empty($this->subscriptions[$projectId][$role][$channel][$connection])) {
                    unset($this->subscriptions[$projectId][$role][$channel][$connection]);
                }
                if (empty($this->subscriptions[$projectId][$role][$channel])) {
                    unset($this->subscriptions[$projectId][$role][$channel]);
                }
            }
            if (empty($this->subscriptions[$projectId][$role])) {
                unset($this->subscriptions[$projectId][$role]);
            }
        }

        if (empty($this->subscriptions[$projectId])) {
            unset($this->subscriptions[$projectId]);
        }

        if ($removed) {
            $this->recomputeConnectionState($connection);
        }

        return $removed;
    }

    /**
     * Recomputes the cached channels on the connection entry from the subscriptions tree.
     * Called after per-subscription removal so stale channel entries do not linger for later reads.
     *
     * Roles are deliberately NOT recomputed here. They represent the connection's authorization
     * context (set at onOpen, replaced on `authentication` / permission-change) and must survive
     * per-subscription removal — otherwise a client that unsubscribes every subscription and then
     * resubscribes would subscribe with an empty roles array and silently receive nothing.
     *
     * @param mixed $connection
     * @return void
     */
    private function recomputeConnectionState(mixed $connection): void
    {
        if (!isset($this->connections[$connection])) {
            return;
        }

        $projectId = $this->connections[$connection]['projectId'] ?? '';
        $channels = [];

        foreach ($this->subscriptions[$projectId] ?? [] as $byChannel) {
            foreach ($byChannel as $channel => $byConnection) {
                if (isset($byConnection[$connection])) {
                    $channels[$channel] = true;
                }
            }
        }

        $this->connections[$connection]['channels'] = \array_keys($channels);
    }

    /**
     * Checks if Channel has a subscriber.
     * @param string $projectId
     * @param string $role
     * @param string $channel
     * @return bool
     */
    public function hasSubscriber(string $projectId, string $role, string $channel = ''): bool
    {
        // TODO: look into moving it to an abstract class in the parent class
        if (empty($channel)) {
            return array_key_exists($projectId, $this->subscriptions)
                && array_key_exists($role, $this->subscriptions[$projectId]);
        }

        return array_key_exists($projectId, $this->subscriptions)
            && array_key_exists($role, $this->subscriptions[$projectId])
            && array_key_exists($channel, $this->subscriptions[$projectId][$role])
            && !empty($this->subscriptions[$projectId][$role][$channel]);
    }

    /**
     * Whether the session or JWT a connection authenticated with has expired.
     *
     * Expiry fires no event, so this is checked before every delivery. A connection
     * that receives nothing stays open, but is closed at its next delivery.
     */
    public function isExpired(mixed $connection, int $now): bool
    {
        foreach (['expire', 'jwtExpire'] as $key) {
            $expire = $this->connections[$connection][$key] ?? null;
            if ($expire !== null && $expire <= $now) {
                return true;
            }
        }

        return false;
    }

    /**
     * Connection IDs of every connection a user holds in a project, whether or not
     * it currently subscribes to anything.
     *
     * @return array<int, mixed>
     */
    public function getUserConnections(string $projectId, string $userId): array
    {
        if ($userId === '') {
            return [];
        }

        $connections = [];
        foreach ($this->connections as $connectionId => $connection) {
            if (($connection['projectId'] ?? null) === $projectId && ($connection['userId'] ?? '') === $userId) {
                $connections[] = $connectionId;
            }
        }

        return $connections;
    }

    /**
     * Counts a connection against its owner, a user id or a guest owner from getGuestOwner(),
     * moving it off any owner it was counted for before. An empty owner is not counted. Returns
     * false, leaving the count as it was, when the owner already holds $limit connections.
     */
    public function addConnection(mixed $connection, string $projectId, string $owner, int $limit): bool
    {
        if ($owner === '') {
            $this->removeConnection($connection);
            return true;
        }

        $key = $projectId . ':' . $owner;
        if (($this->connectionOwners[$connection] ?? null) === $key) {
            return true;
        }
        if (($this->ownerConnections[$key] ?? 0) >= $limit) {
            return false;
        }

        $this->removeConnection($connection);
        $this->connectionOwners[$connection] = $key;
        $this->ownerConnections[$key] = ($this->ownerConnections[$key] ?? 0) + 1;

        return true;
    }

    /**
     * The owner a guest's connections are counted under: its IPv4 address, or the /64 network
     * of its IPv6 address, as one IPv6 user holds the whole /64. Empty for an unknown address.
     */
    public static function getGuestOwner(string $ip): string
    {
        $address = @\inet_pton($ip);
        if ($address === false) {
            return '';
        }
        // An IPv4 address seen through a dual-stack socket arrives as ::ffff:a.b.c.d.
        if (\strlen($address) === 16 && \str_starts_with($address, \str_repeat("\0", 10) . "\xff\xff")) {
            $address = \substr($address, 12);
        }
        if (\strlen($address) === 16) {
            return 'ip:' . \inet_ntop(\substr($address, 0, 8) . \str_repeat("\0", 8)) . '/64';
        }

        return 'ip:' . \inet_ntop($address);
    }

    /**
     * Stops counting a connection against its owner. Idempotent.
     */
    public function removeConnection(mixed $connection): void
    {
        $key = $this->connectionOwners[$connection] ?? null;
        if ($key === null) {
            return;
        }

        unset($this->connectionOwners[$connection]);
        if (--$this->ownerConnections[$key] <= 0) {
            unset($this->ownerConnections[$key]);
        }
    }

    /**
     * Connection IDs of every connection in a project, whether or not it
     * currently subscribes to anything.
     *
     * @return array<int, mixed>
     */
    public function getProjectConnections(string $projectId): array
    {
        $connections = [];
        foreach ($this->connections as $connectionId => $connection) {
            if (($connection['projectId'] ?? null) === $projectId) {
                $connections[] = $connectionId;
            }
        }

        return $connections;
    }

    /**
     * Connection IDs of every connection a user opened, in any project, while
     * impersonating someone else.
     *
     * @return array<int, mixed>
     */
    public function getImpersonatorConnections(string $projectId, string $userId): array
    {
        if ($userId === '') {
            return [];
        }

        $connections = [];
        foreach ($this->connections as $connectionId => $connection) {
            $impersonator = $connection['impersonator'] ?? null;
            if (($impersonator['projectId'] ?? null) === $projectId && ($impersonator['userId'] ?? null) === $userId) {
                $connections[] = $connectionId;
            }
        }

        return $connections;
    }

    /**
     * Connection IDs of every admin-mode connection a console user opened, in any project.
     *
     * @return array<int, mixed>
     */
    public function getAdminConnections(string $userId): array
    {
        if ($userId === '') {
            return [];
        }

        $connections = [];
        foreach ($this->connections as $connectionId => $connection) {
            if (($connection['admin']['userId'] ?? null) === $userId) {
                $connections[] = $connectionId;
            }
        }

        return $connections;
    }

    /**
     * Connection IDs of every admin-mode connection opened through a membership of the organization.
     *
     * @return array<int, mixed>
     */
    public function getTeamAdminConnections(string $teamId): array
    {
        if ($teamId === '') {
            return [];
        }

        $connections = [];
        foreach ($this->connections as $connectionId => $connection) {
            if (($connection['admin']['teamId'] ?? null) === $teamId) {
                $connections[] = $connectionId;
            }
        }

        return $connections;
    }

    /**
     * Connection IDs of every connection in a project that still holds a team's role.
     * Deleting the team ends them so a reconnect rebuilds the roles without it, instead
     * of the socket keeping the team role and its access until it happens to reconnect.
     *
     * @return array<int, mixed>
     */
    public function getTeamConnections(string $projectId, string $teamId): array
    {
        if ($teamId === '') {
            return [];
        }

        $role = Role::team($teamId)->toString();
        $connections = [];
        foreach ($this->connections as $connectionId => $connection) {
            if (($connection['projectId'] ?? null) === $projectId && \in_array($role, $connection['roles'] ?? [], true)) {
                $connections[] = $connectionId;
            }
        }

        return $connections;
    }

    /**
     * Sends an event to the Realtime Server
     * @param string $projectId
     * @param array $payload
     * @param array $events
     * @param array $channels
     * @param array $roles
     * @param array $options
     * @return void
     *
     * @throws \Exception
     */
    public function send(string $projectId, array $payload, array $events, array $channels, array $roles, array $options = []): void
    {
        if (empty($channels) || empty($roles) || empty($projectId)) {
            return;
        }

        $permissionsChanged = array_key_exists('permissionsChanged', $options) && $options['permissionsChanged'];
        $userId = array_key_exists('userId', $options) ? $options['userId'] : null;

        $this->getPubSubPool()->publish('realtime', json_encode([
            'project' => $projectId,
            'roles' => $roles,
            'permissionsChanged' => $permissionsChanged,
            'userId' => $userId,
            'data' => [
                'events' => $events,
                'channels' => $channels,
                'timestamp' => DateTime::formatTz(DateTime::now()),
                'payload' => $payload,
            ],
        ]));
    }

    /**
     * Identifies the receivers of all subscriptions, based on the permissions and event.
     *
     * Example of performance with an event with user:XXX permissions and with X users spread across 10 different channels:
     *  - 0.013 ms | 10 Connections / 100 Subscriptions
     *  - 0.14 ms  | 100 Connections / 1,000 Subscriptions
     *  - 1.5 ms   | 1,000 Connections / 10,000 Subscriptions
     *  - 15 ms    | 10,000 Connections / 100,000 Subscriptions
     *
     * @return array<int|string, array> Map of connection IDs to matched query groups
     */
    /**
     * Marks a connection the server is closing. It stays subscribed until the transport reports
     * the close and unsubscribe() runs, so getSubscribers() skips it until then.
     */
    public function markClosing(mixed $connection): void
    {
        if (isset($this->connections[$connection])) {
            $this->connections[$connection]['closing'] = true;
        }
    }

    public function isClosing(mixed $connection): bool
    {
        return $this->connections[$connection]['closing'] ?? false;
    }

    public function getSubscribers(array $event): array
    {
        $receivers = [];

        if (!isset($this->subscriptions[$event['project']])) {
            return $receivers;
        }

        $payload = $event['data']['payload'] ?? [];

        foreach ($this->subscriptions[$event['project']] as $role => $subscriptionsByChannel) {
            foreach ($event['data']['channels'] as $channel) {
                if (
                    ! \array_key_exists($channel, $subscriptionsByChannel)
                    || (!\in_array($role, $event['roles']) && !\in_array(Role::any()->toString(), $event['roles']))
                ) {
                    continue;
                }

                foreach ($subscriptionsByChannel[$channel] as $id => $subscriptions) {
                    if ($this->isClosing($id)) {
                        continue;
                    }

                    $matched = [];

                    foreach ($subscriptions as $subscriptionId => $data) {
                        $compiled = $data['compiled'] ?? ['type' => 'selectAll'];
                        $strings = $data['strings'] ?? [];

                        if (RuntimeQuery::filter($compiled, $payload) !== null) {
                            $matched[$subscriptionId] = $strings;
                        }
                    }

                    if (!empty($matched)) {
                        if (!isset($receivers[$id])) {
                            $receivers[$id] = [];
                        }
                        $receivers[$id] += $matched;
                    }
                }
            }
        }

        return $receivers;
    }

    /**
     *
     * @param array<string,mixed> $event decoded event published to the `realtime` channel
     * @return array<string,mixed>
     */
    public static function toTailMetadata(array $event): array
    {
        $events = $event['data']['events'] ?? [];
        $name = \is_array($events) ? ($events[0] ?? '') : '';
        $parts = $name === '' ? [] : \explode('.', $name);
        $count = \count($parts);
        $type = $parts[0] ?? null;

        // The database family is published under several prefixes (databases/tablesdb/
        // documentsdb/vectorsdb). `type` keeps the actual prefix (more informative), but
        // scope ids are extracted for all of them so databaseId/collectionId filters work
        // across the whole family.
        $isDatabaseFamily = \in_array($type, self::DATABASE_EVENT_PREFIXES, true);

        $action = null;
        if ($count >= 1 && \in_array($parts[$count - 1], self::SUPPORTED_ACTIONS, true)) {
            $action = $parts[$count - 1];
        } elseif ($count >= 2 && \in_array($parts[$count - 2], self::SUPPORTED_ACTIONS, true)) {
            $action = $parts[$count - 2];
        }

        $payload = $event['data']['payload'] ?? [];
        if (!\is_array($payload)) {
            $payload = [];
        }

        $metadata = [
            'event'      => $name,
            'type'       => $type,
            'action'     => $action,
            'userId'     => $event['userId'] ?? null,
            'timestamp'  => $event['data']['timestamp'] ?? null,
            'resourceId' => $payload['$id'] ?? null,
        ];

        // Attach only the scope ids that belong to this resource type. Derived from the
        // (concrete) event name rather than the payload: for a top-level resource event
        // (e.g. `teams.T.create`) the payload's id lives at $id, not at a teamId field,
        // so a payload lookup would drop the scope and silently break filters. The event
        // name encodes the id at every level — parts[1] is the top-level resource id and
        // parts[3] the collection/table id.
        $scope = [];
        if ($isDatabaseFamily) {
            if (isset($parts[1])) {
                $scope['databaseId'] = $parts[1];
            }
            if (isset($parts[2], $parts[3]) && \in_array($parts[2], ['collections', 'tables'], true)) {
                $scope['collectionId'] = $parts[3];
            }
        } else {
            switch ($type) {
                case 'buckets':
                    if (isset($parts[1])) {
                        $scope['bucketId'] = $parts[1];
                    }
                    break;
                case 'functions':
                    if (isset($parts[1])) {
                        $scope['functionId'] = $parts[1];
                    }
                    break;
                case 'teams':
                    if (isset($parts[1])) {
                        $scope['teamId'] = $parts[1];
                    }
                    break;
                case 'videos':
                    if (isset($parts[1])) {
                        $scope['videoId'] = $parts[1];
                    }
                    break;
            }
        }

        foreach ($scope as $key => $value) {
            // Skip wildcard/empty segments (defensive: events[0] is concrete, but guard anyway).
            if ($value !== '' && $value !== '*') {
                $metadata[$key] = $value;
            }
        }

        return $metadata;
    }

    /**
     * Converts the channels from the Query Params into an array.
     * Also renames the account channel to account.USER_ID, rewrites action-suffixed
     * account variants (`account.create`, `account.update`, `account.upsert`,
     * `account.delete`) to `account.USER_ID.{action}` so they match the channels
     * fromPayload() publishes for top-level user events, and removes all other
     * illegal account channel variations (e.g. another user's `account.{otherId}`).
     *
     * Also renames the account channel to account.USER_ID and removes all illegal account channel variations.
     * @param array $channels
     * @param string $userId
     * @return array
     */
    public static function convertChannels(array $channels, string $userId): array
    {
        $channels = array_flip($channels);

        foreach ($channels as $key => $value) {
            switch (true) {
                case $key === 'account':
                    if (!empty($userId)) {
                        $channels['account.'.$userId] = $value;
                    }
                    break;

                case \in_array(\substr($key, \strlen('account.')), self::SUPPORTED_ACTIONS, true) && str_starts_with($key, 'account.'):
                    // Authenticated: rewrite `account.{action}` → `account.{userId}.{action}`
                    // so the subscriber only receives their own account events.
                    // Guest: keep the literal `account.{action}` so the action filter
                    // applies to the broadcast `account.{action}` channel that fromPayload
                    // emits for top-level user events. On in-band auth, rebindAccountChannels
                    // rewrites the literal to the user-scoped form.
                    if (!empty($userId)) {
                        unset($channels[$key]);
                        $action = \substr($key, \strlen('account.'));
                        $channels['account.'.$userId.'.'.$action] = $value;
                    }
                    break;

                case str_starts_with($key, 'account.'):
                    unset($channels[$key]);
                    break;
            }
        }

        return $channels;
    }

    /**
     * Rewrites stored account channels to match a new userId. Used when in-band
     * authentication changes the connection's user identity:
     *
     *   - guest → authenticated: rewrites the literal `account.{action}` form
     *     that convertChannels preserves for guests into `account.{userId}.{action}`.
     *   - reauth as a different user: rewrites `account.{oldUserId}` and
     *     `account.{oldUserId}.{action}` to the new userId.
     *
     * Returns channels unchanged when there's nothing to do — same user, or an
     * empty target (defensive: avoids producing malformed `account.` strings if
     * a caller ever passes `$newUserId = ''`, e.g. an in-band logout flow).
     */
    public static function rebindAccountChannels(array $channels, string $oldUserId, string $newUserId): array
    {
        if ($newUserId === '' || $oldUserId === $newUserId) {
            return $channels;
        }

        return \array_map(function (string $channel) use ($oldUserId, $newUserId) {
            if (!\str_starts_with($channel, 'account.')) {
                return $channel;
            }

            // Guest origin: literal `account.{action}` (preserved by convertChannels
            // for unauthenticated connections) becomes `account.{newUserId}.{action}`.
            if ($oldUserId === '') {
                $suffix = \substr($channel, \strlen('account.'));
                if (\in_array($suffix, self::SUPPORTED_ACTIONS, true)) {
                    return 'account.'.$newUserId.'.'.$suffix;
                }

                return $channel;
            }

            // Authenticated → different user.
            if ($channel === 'account.'.$oldUserId) {
                return 'account.'.$newUserId;
            }

            $oldPrefix = 'account.'.$oldUserId.'.';
            if (\str_starts_with($channel, $oldPrefix)) {
                $action = \substr($channel, \strlen($oldPrefix));
                if (\in_array($action, self::SUPPORTED_ACTIONS, true)) {
                    return 'account.'.$newUserId.'.'.$action;
                }
            }

            return $channel;
        }, $channels);
    }

    /**
     * Constructs subscriptions from query parameters.
     *
     * @param array $channelNames
     * @param callable $getQueryParam
     * @return array [index => ['channels' => string[], 'queries' => Query[]]]
     *
     * @throws QueryException
     */
    public static function constructSubscriptions(
        array $channelNames,
        callable $getQueryParam,
        int $maxSubscriptions = APP_LIMIT_REALTIME_SUBSCRIPTIONS,
        int $maxChannels = APP_LIMIT_REALTIME_CHANNELS,
        int $maxQueries = APP_LIMIT_REALTIME_QUERIES,
    ): array {
        $subscriptions = [];
        $channelCount = 0;
        $queryCount = 0;

        /**
         * Reserved channel params with expected type
         * If matched the expected type then skip the query parsing like in project
         */
        /** @var array<string, 'array'|'string'> $reservedParamExpectedTypes */
        $reservedParamExpectedTypes = [
            'project' => 'string',
        ];

        foreach ($channelNames as $channel) {
            $paramKey = \str_replace('.', '_', $channel);
            $params = $getQueryParam($paramKey);

            if (\array_key_exists($paramKey, $reservedParamExpectedTypes) && $params !== null) {
                $expectedType = $reservedParamExpectedTypes[$paramKey];
                $isExpectedType = match ($expectedType) {
                    'array' => \is_array($params),
                    'string' => \is_string($params),
                };

                // If the value matches the expected type dont use it the queries
                if ($isExpectedType) {
                    $params = null;
                }
            }

            if ($params === null) {
                if (!isset($subscriptions[0])) {
                    if (\count($subscriptions) >= $maxSubscriptions) {
                        throw new QueryException('Connection must have at most ' . $maxSubscriptions . ' subscriptions.');
                    }
                    $subscriptions[0] = ['channels' => [], 'queries' => []];
                }
                $subscriptions[0]['channels'][] = $channel;
                if (++$channelCount > $maxChannels) {
                    throw new QueryException('Connection must have at most ' . $maxChannels . ' channels across its subscriptions.');
                }
                if (empty($subscriptions[0]['queries'])) {
                    $subscriptions[0]['queries'] = [Query::select(['*'])];
                    if (++$queryCount > $maxQueries) {
                        throw new QueryException('Connection must have at most ' . $maxQueries . ' queries across its subscriptions.');
                    }
                }

                continue;
            }

            if (! \is_array($params)) {
                $params = [$params];
            }

            foreach ($params as $index => $slot) {
                if (!isset($subscriptions[$index])) {
                    // Counted before parsing, so an oversized URL is rejected without the work.
                    if (\count($subscriptions) >= $maxSubscriptions) {
                        throw new QueryException('Connection must have at most ' . $maxSubscriptions . ' subscriptions.');
                    }
                    $subscriptions[$index] = ['channels' => [], 'queries' => []];
                }

                if (!\in_array($channel, $subscriptions[$index]['channels'], true)) {
                    $subscriptions[$index]['channels'][] = $channel;
                    if (++$channelCount > $maxChannels) {
                        throw new QueryException('Connection must have at most ' . $maxChannels . ' channels across its subscriptions.');
                    }
                }

                if (empty($subscriptions[$index]['queries'])) {
                    $raw = \is_array($slot) ? $slot : [$slot];
                    if (\count($raw) > APP_LIMIT_ARRAY_PARAMS_SIZE) {
                        throw new QueryException('queries must contain at most ' . APP_LIMIT_ARRAY_PARAMS_SIZE . ' queries.');
                    }
                    $subscriptions[$index]['queries'] = self::convertQueries($raw);
                    $queryCount += self::countQueries($subscriptions[$index]['queries']);
                    if ($queryCount > $maxQueries) {
                        throw new QueryException('Connection must have at most ' . $maxQueries . ' queries across its subscriptions.');
                    }
                }
            }
        }

        return $subscriptions;
    }

    /**
     * Converts the queries from the Query Params into an array.
     * @param array|string $queries
     * @return array
     *
     * @throws QueryException
     */
    public static function convertQueries(mixed $queries): array
    {
        // Same as the REST API: a value count alone does not bound how long one value can be.
        foreach ((array) $queries as $query) {
            if (!\is_string($query)) {
                throw new QueryException('A query must be a string.');
            }
            if (\strlen($query) > APP_LIMIT_ARRAY_ELEMENT_SIZE) {
                throw new QueryException('A query must be at most ' . APP_LIMIT_ARRAY_ELEMENT_SIZE . ' characters long.');
            }
        }

        $queries = Query::parseQueries($queries);
        $stack = $queries;
        $allowed = implode(', ', array_map(fn (Method $m) => $m->value, RuntimeQuery::ALLOWED_QUERIES));

        while (!empty($stack)) {
            $query = array_pop($stack);
            $method = $query->getMethod();

            if (! in_array($method, RuntimeQuery::ALLOWED_QUERIES, true)) {
                throw new QueryException(
                    "Query method '{$method->value}' is not supported in Realtime queries. Allowed: {$allowed}"
                );
            }

            if ($method === Method::Select) {
                RuntimeQuery::validateSelectQuery($query);
            }

            if (in_array($method, [Method::And, Method::Or], true)) {
                \array_push($stack, ...$query->getValues());
            } elseif (\count($query->getValues()) > APP_LIMIT_ARRAY_PARAMS_SIZE) {
                throw new QueryException('A query must have at most ' . APP_LIMIT_ARRAY_PARAMS_SIZE . ' values.');
            }
        }

        if (self::countQueries($queries) > APP_LIMIT_ARRAY_PARAMS_SIZE) {
            throw new QueryException('A subscription must have at most ' . APP_LIMIT_ARRAY_PARAMS_SIZE . ' queries, counting the ones nested in and/or.');
        }

        return $queries;
    }

    /**
     * Counts queries, including the ones nested in and/or.
     *
     * @param array<Query> $queries
     */
    public static function countQueries(array $queries): int
    {
        $count = 0;
        $stack = $queries;

        while (!empty($stack)) {
            $query = \array_pop($stack);
            $count++;

            if (\in_array($query->getMethod(), [Method::And, Method::Or], true)) {
                \array_push($stack, ...$query->getValues());
            }
        }

        return $count;
    }

    /**
     * Create channels array based on the event name and payload.
     *
     * @param string $event
     * @param Document $payload
     * @param Document|null $project
     * @param Document|null $database
     * @param Document|null $collection
     * @param Document|null $bucket
     * @return array
     * @throws \Exception
     */
    public static function fromPayload(string $event, Document $payload, ?Document $project = null, ?Document $database = null, ?Document $collection = null, ?Document $bucket = null, ?string $userId = null, ?string $teamId = null, ?string $membershipId = null): array
    {
        $channels = [];
        $roles = [];
        $permissionsChanged = false;
        $projectId = null;
        // The part of a `users.{userId}.…` event after the id; set in the users case, where a
        // dotted id spans more than one dot so part indices cannot delimit it.
        $suffix = [];
        // TODO: add method here to remove all the magic index accesses
        $parts = explode('.', $event);

        switch ($parts[0]) {
            case 'users':
                // A custom user id may contain dots, so it cannot be read from the split event
                // name without truncating at the first dot (addressing another user's account).
                // The authoritative id is the event's userId param; fall back to parts[1] only
                // when it is absent (e.g. a direct caller that does not pass it).
                $accountUserId = ($userId !== null && $userId !== '') ? $userId : ($parts[1] ?? '');
                $channels[] = 'account';
                $channels[] = 'account.' . $accountUserId;
                $roles = [Role::user(Id::custom($accountUserId))->toString()];
                // Roles come from the user document (verification, labels, status,
                // sessions), so the user's open connections re-resolve when it changes,
                // as they already do for memberships.
                $permissionsChanged = true;
                // The suffix is what follows `users.{userId}.`; slicing by dot count would
                // mis-split a dotted id, so strip the known prefix instead.
                $prefix = 'users.' . $accountUserId . '.';
                $suffix = \str_starts_with($event, $prefix)
                    ? \explode('.', \substr($event, \strlen($prefix)))
                    : \array_slice($parts, 2);
                foreach (self::USER_EVENTS_WITHOUT_ACCESS_CHANGE as $pattern) {
                    $segments = \explode('.', $pattern);
                    if (\count($segments) !== \count($suffix)) {
                        continue;
                    }
                    foreach ($segments as $i => $segment) {
                        if ($segment !== '*' && $segment !== $suffix[$i]) {
                            continue 2;
                        }
                    }
                    $permissionsChanged = false;
                    break;
                }
                break;
            case 'qrTokens':
                // The device waiting on a QR token is signed out, so anyone holding the token ID may listen. There is
                // no bare `qrTokens` channel, which would show every sign-in of the project to any guest.
                $channels[] = 'qrTokens.' . $parts[1];
                $roles = [Role::any()->toString()];
                break;
            case 'rules':
            case 'migrations':
            case 'monitors':
            case 'distributionApps':
            case 'distributionConnections':
            case 'distributionSigningIdentities':
                // Rules, migrations, alerts and distribution resources carry project data, so only those who can read the project receive them.
                $channels[] = 'console';
                $channels[] = 'projects.' . $project->getId();
                $projectId = 'console';
                $roles = $project->getPermissionsByType(PermissionType::Read);
                break;
            case 'projects':
                $channels[] = 'console';
                $channels[] = 'projects.' . $parts[1];
                $projectId = 'console';
                $roles = $project->getPermissionsByType(PermissionType::Read);
                // A project-wide sign-out: every connection of this project re-validates
                // its session against the new invalidation timestamp in the realtime worker.
                if (($parts[2] ?? '') === 'sessions' && ($parts[3] ?? '') === 'delete') {
                    $permissionsChanged = true;
                }
                // A transfer changes who may read the project, so the worker re-authorizes its tails.
                if (($parts[2] ?? '') === 'update' && ($parts[3] ?? '') === 'team') {
                    $permissionsChanged = true;
                }
                break;
            case 'teams':
                // Team and membership ids may contain dots, so they cannot be read from the
                // split event name without truncating at the first dot (authorizing on another
                // team's role). Take the id from the event params or the payload, accepting it
                // only when the event name actually starts with it; fall back to parts[1].
                $eventTeamId = self::idFromEvent($event, 'teams.', [
                    $teamId,
                    $payload->getAttribute('teamId'),
                    $payload->getId(),
                ]) ?? ($parts[1] ?? '');
                $teamSuffix = self::suffixAfter($event, 'teams.' . $eventTeamId . '.', \array_slice($parts, 2));
                $membershipSuffix = [];
                if (($teamSuffix[0] ?? '') === 'memberships') {
                    $teamRest = \implode('.', $teamSuffix);
                    $eventMembershipId = self::idFromEvent($teamRest, 'memberships.', [
                        $membershipId,
                        $payload->getId(),
                    ]) ?? ($teamSuffix[1] ?? '');
                    $membershipSuffix = self::suffixAfter($teamRest, 'memberships.' . $eventMembershipId . '.', \array_slice($teamSuffix, 2));
                    $permissionsChanged = $membershipSuffix[0] ?? false;
                    $channels[] = 'memberships';
                    $channels[] = 'memberships.' . $eventMembershipId;
                } else {
                    $permissionsChanged = ($teamSuffix[0] ?? '') === 'create';
                    $channels[] = 'teams';
                    $channels[] = 'teams.' . $eventTeamId;
                }
                $roles = [Role::team(Id::custom($eventTeamId))->toString()];
                // permissionsChanged makes the worker re-subscribe the member's connections with
                // their current roles before matching, so after a delete team:{teamId} is no
                // longer in the subscription tree for them. Address the delete to their user
                // role too so they still receive it; teammates match the team role.
                if (($teamSuffix[0] ?? '') === 'memberships' && ($membershipSuffix[0] ?? '') === 'delete') {
                    $memberUserId = $payload->getAttribute('userId', '');
                    if (\is_string($memberUserId) && $memberUserId !== '') {
                        $roles[] = Role::user(Id::custom($memberUserId))->toString();
                    }
                }
                break;
            case 'databases':
            case 'tablesdb':
            case 'documentsdb':
            case 'vectorsdb':
                $resource = $parts[4] ?? '';
                if (in_array($resource, ['columns', 'attributes', 'indexes'])) {
                    $channels[] = 'console';
                    $channels[] = 'projects.' . $project->getId();
                    $projectId = 'console';
                    $roles = $project->getPermissionsByType(PermissionType::Read);
                } elseif (in_array($resource, ['rows', 'documents'])) {
                    if ($database->isEmpty()) {
                        throw new \Exception('Database needs to be passed to Realtime for Document/Row events in the Database.');
                    }
                    if ($collection->isEmpty()) {
                        throw new \Exception('Collection or the Table needs to be passed to Realtime for Document/Row events in the Database.');
                    }

                    $tableId = $payload->getAttribute('$tableId', '');
                    $collectionId = $payload->getAttribute('$collectionId', '');
                    $resourceId = $tableId ?: $collectionId;
                    $channels = [];

                    switch ($parts[0]) {
                        case 'databases':
                        case 'tablesdb':
                            // sending legacy + tablesdb events to both legacy and tablesdb
                            $channels = array_values(array_unique(array_merge(
                                self::getDatabaseChannels('legacy', $database->getId(), $resourceId, $payload->getId(), 'databases'),
                                self::getDatabaseChannels('tablesdb', $database->getId(), $resourceId, $payload->getId(), 'databases'),
                                self::getDatabaseChannels('tablesdb', $database->getId(), $resourceId, $payload->getId())
                            )));
                            break;
                        default:
                            // only prefixed events
                            $channels = array_values(self::getDatabaseChannels($parts[0], $database->getId(), $resourceId, $payload->getId()));
                    }

                    $roles = $collection->getAttribute('documentSecurity', false)
                        ? \array_merge($collection->getPermissionsByType(PermissionType::Read), $payload->getPermissionsByType(PermissionType::Read))
                        : $collection->getPermissionsByType(PermissionType::Read);
                }
                break;
            case 'buckets':
                if ($parts[2] === 'files') {
                    if ($bucket->isEmpty()) {
                        throw new \Exception('Bucket needs to be passed to Realtime for File events in the Storage.');
                    }
                    $channels[] = 'files';
                    $channels[] = 'buckets.' . $payload->getAttribute('bucketId') . '.files';
                    $channels[] = 'buckets.' . $payload->getAttribute('bucketId') . '.files.' . $payload->getId();

                    $roles = $bucket->getAttribute('fileSecurity', false)
                        ? \array_merge($bucket->getPermissionsByType(PermissionType::Read), $payload->getPermissionsByType(PermissionType::Read))
                        : $bucket->getPermissionsByType(PermissionType::Read);
                }

                break;
            case 'functions':
                if ($parts[2] === 'executions') {
                    if (!empty($payload->getPermissionsByType(PermissionType::Read))) {
                        $channels[] = 'console';
                        $channels[] = 'projects.' . $project->getId();
                        $channels[] = 'executions';
                        $channels[] = 'executions.' . $payload->getId();
                        $channels[] = 'functions.' . $payload->getAttribute('resourceId');
                        $roles = $payload->getPermissionsByType(PermissionType::Read);
                    }
                } elseif ($parts[2] === 'deployments') {
                    // Build logs are project data; a member scoped to a sibling project must not receive them
                    $channels[] = 'console';
                    $channels[] = 'projects.' . $project->getId();
                    $projectId = 'console';
                    $roles = $project->getPermissionsByType(PermissionType::Read);
                }

                break;
            case 'sites':
                if ($parts[2] === 'deployments') {
                    $channels[] = 'console';
                    $channels[] = 'projects.' . $project->getId();
                    $projectId = 'console';
                    $roles = $project->getPermissionsByType(PermissionType::Read);
                }
                break;
            case 'reports':
                // Plain report event: `reports.{reportId}.{action}`
                $channels[] = 'reports';
                if (isset($parts[1])) {
                    $channels[] = 'reports.' . $parts[1];
                }
                // Nested insight event: `reports.{reportId}.insights.{insightId}.{action}`
                if (isset($parts[2]) && $parts[2] === 'insights') {
                    $channels[] = 'reports.' . $parts[1] . '.insights';
                    if (isset($parts[3])) {
                        $channels[] = 'reports.' . $parts[1] . '.insights.' . $parts[3];
                    }
                }
                $roles = [Role::team($project->getAttribute('teamId'))->toString()];
                break;
            case 'presences':
                $channels[] = 'presences';
                $channels[] = 'presences.' . $parts[1];
                $roles = $payload->getPermissionsByType(PermissionType::Read);
                break;
            case 'videos':
                // Plain video event: `videos.{videoId}.{action}`
                $channels[] = 'videos';
                if (isset($parts[1])) {
                    $channels[] = 'videos.' . $parts[1];
                }
                // Nested rendition/caption events:
                // `videos.{videoId}.renditions.{renditionId}.{action}`
                // `videos.{videoId}.captions.{captionId}.{action}`
                if (isset($parts[2]) && \in_array($parts[2], ['renditions', 'captions'], true)) {
                    $channels[] = 'videos.' . $parts[1] . '.' . $parts[2];
                    if (isset($parts[3])) {
                        $channels[] = 'videos.' . $parts[1] . '.' . $parts[2] . '.' . $parts[3];
                    }
                }
                // Console subscribers listen on `console` and scope by `projects.{projectId}`,
                // like deployments and executions.
                $channels[] = 'console';
                if ($project !== null && !$project->isEmpty()) {
                    $channels[] = 'projects.' . $project->getId();
                }
                // Renditions and captions inherit the video's read permissions, which the
                // publisher stamps onto the payload before it reaches Realtime.
                $roles = $payload->getPermissionsByType(PermissionType::Read);
                break;
        }

        // Action is the last segment for plain CRUD events (e.g. `documents.X.create`),
        // and the second-to-last segment for attribute-trailing events
        // (e.g. `users.U.update.email`, `teams.T.update.prefs`,
        // `teams.T.memberships.M.update.status`). Without the second-to-last fallback
        $count = \count($parts);
        $action = null;
        if (\in_array($parts[$count - 1], self::SUPPORTED_ACTIONS, true)) {
            $action = $parts[$count - 1];
        } elseif ($count >= 2 && \in_array($parts[$count - 2], self::SUPPORTED_ACTIONS, true)) {
            $action = $parts[$count - 2];
        }

        // The `users` branch emits only user-level account channels
        // (`account`, `account.{userId}`) regardless of event depth, so nested events
        // like `users.U.sessions.S.create` or `users.U.challenges.C.create` would
        // otherwise be suffixed as `account.create` — making a subscription to
        // `account.create` receive unrelated session/challenge/recovery/verification
        // events. Restrict suffixing to top-level user events where the action is the first
        // segment after the id (`users.U.create`, `users.U.update.email`, etc.). The parsed
        // suffix is used rather than parts[2] so a dotted user id does not shift its position.
        if (
            $action !== null
            && $parts[0] === 'users'
            && ($suffix[0] ?? null) !== $action
        ) {
            $action = null;
        }

        if ($action !== null && !empty($channels)) {
            $augmented = $channels;
            foreach ($channels as $channel) {
                $segments = \explode('.', $channel);
                $segCount = \count($segments);
                $leafIsResource = \in_array($segments[$segCount - 1], self::RESOURCE_LEAF_NAMES, true);
                $parentIsResource = $segCount >= 2 && \in_array($segments[$segCount - 2], self::RESOURCE_LEAF_NAMES, true);
                // An account channel's id (the userId) may span several segments when it holds
                // dots, pushing `account` out of the leaf/parent window; it is still suffixable.
                // Team and membership channels are keyed on ids that may hold dots in the same way.
                $isIdKeyedChannel = \in_array($segments[0], ['account', 'teams', 'memberships'], true);

                if ($leafIsResource || $parentIsResource || $isIdKeyedChannel) {
                    $augmented[] = $channel. '.' .$action;
                }
            }
            $channels = \array_values(\array_unique($augmented));
        }

        return [
            'channels' => $channels,
            'roles' => $roles,
            'permissionsChanged' => $permissionsChanged,
            'projectId' => $projectId,
        ];
    }

    /**
     * Returns the first candidate id that the event name continues with after $prefix
     * (followed by a dot or the end of the name), or null when none matches.
     *
     * @param array<mixed> $candidates
     */
    private static function idFromEvent(string $event, string $prefix, array $candidates): ?string
    {
        foreach ($candidates as $candidate) {
            if (!\is_string($candidate) || $candidate === '') {
                continue;
            }
            $head = $prefix . $candidate;
            if ($event === $head || \str_starts_with($event, $head . '.')) {
                return $candidate;
            }
        }

        return null;
    }

    /**
     * The segments of $event after $prefix, or $fallback when $event does not start with it.
     *
     * @param array<string> $fallback
     * @return array<string>
     */
    private static function suffixAfter(string $event, string $prefix, array $fallback): array
    {
        return \str_starts_with($event, $prefix)
            ? \explode('.', \substr($event, \strlen($prefix)))
            : $fallback;
    }

    /**
     * Generate realtime channels for database events
     *
     * @param string $type The database API type
     * @param string $databaseId The database ID
     * @param string $resourceId The collection/table ID
     * @param string $payloadId The document/row ID
     * @param string $prefixOverride Override the channel prefix when different API types share the same terminology but need different prefixes
     * (e.g., 'databases' and 'documentsdb' use same terminology but need different prefixes)
     * @return array Array of channel names
     */
    private static function getDatabaseChannels(
        string $type = 'databases',
        string $databaseId = '',
        string $resourceId = '',
        string $payloadId = '',
        string $prefixOverride = '',
    ): array {
        $basePrefix = $prefixOverride ?: $type;

        if (!$databaseId || !$resourceId || !$payloadId) {
            return [];
        }

        $channels = [];

        switch ($type) {
            case 'legacy':
                if (empty($prefixOverride)) {
                    $basePrefix = 'databases';
                }
                $channels[] = 'documents';
                $channels[] = "{$basePrefix}.{$databaseId}.collections.{$resourceId}.documents";
                $channels[] = "{$basePrefix}.{$databaseId}.collections.{$resourceId}.documents.{$payloadId}";
                break;

            case 'tablesdb':
                $channels[] = 'rows';
                $channels[] = "{$basePrefix}.{$databaseId}.tables.{$resourceId}.rows";
                $channels[] = "{$basePrefix}.{$databaseId}.tables.{$resourceId}.rows.{$payloadId}";
                break;

            case 'documentsdb':
            case 'vectorsdb':
                $channels[] = 'documents';
                $channels[] = "{$basePrefix}.{$databaseId}.collections.{$resourceId}.documents";
                $channels[] = "{$basePrefix}.{$databaseId}.collections.{$resourceId}.documents.{$payloadId}";
                break;

            default:
                $basePrefix = 'databases';
                $channels[] = 'documents';
                $channels[] = "{$basePrefix}.{$databaseId}.collections.{$resourceId}.documents";
                $channels[] = "{$basePrefix}.{$databaseId}.collections.{$resourceId}.documents.{$payloadId}";
                break;

        }

        return $channels;
    }
}
