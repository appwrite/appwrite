<?php

declare(strict_types=1);

namespace Utopia\Queue\Broker;

use Utopia\DSN\DSN;
use Utopia\Lock\Mutex;
use Utopia\NATS\Connection as NatsConnection;
use Utopia\NATS\ConnectionOptions;
use Utopia\NATS\Exception\ConnectionException;
use Utopia\NATS\Exception\JetStreamException;
use Utopia\NATS\Exception\NoRespondersException;
use Utopia\NATS\Exception\ProtocolException;
use Utopia\NATS\Exception\TimeoutException;
use Utopia\NATS\Headers;
use Utopia\NATS\JetStream\AckPolicy;
use Utopia\NATS\JetStream\Consumer as NatsConsumer;
use Utopia\NATS\JetStream\ConsumerConfig;
use Utopia\NATS\JetStream\ConsumerInfo;
use Utopia\NATS\JetStream\DiscardPolicy;
use Utopia\NATS\JetStream\JetStream;
use Utopia\NATS\JetStream\JetStreamMessage;
use Utopia\NATS\JetStream\PubAck;
use Utopia\NATS\JetStream\RetentionPolicy;
use Utopia\NATS\JetStream\StorageType;
use Utopia\NATS\JetStream\StreamConfig;
use Utopia\NATS\JetStream\StreamMessage;
use Utopia\NATS\JetStream\StreamState;
use Utopia\Queue\Codec;
use Utopia\Queue\Codec\Json;
use Utopia\Queue\Consumer;
use Utopia\Queue\Consumer\Bounded;
use Utopia\Queue\Message;
use Utopia\Queue\Publisher\Synchronous;
use Utopia\Queue\Queue;

/**
 * NATS JetStream broker.
 *
 * Each queue is a WorkQueue-retention stream (a message is removed once acked)
 * with one work subject served by a durable pull consumer.
 * Redelivery and dead-lettering are native: a rejected message is NAK'd and
 * redelivered until MaxDeliver, after which it is TERM'd and copied to a per-queue
 * dead stream. This replaces the Redis broker's hand-rolled processing/failed/dead
 * lists (AckWait redelivery reclaims stranded jobs); reap() is left only the
 * messages the consumer has given up on without anything dead-lettering them.
 *
 * Stream/subject names carry the queue name but NOT its namespace (isolation is a
 * per-account/cluster concern), so run one queue namespace per NATS account. Two
 * queues that map to the same stream — a duplicate name across namespaces, or names
 * that sanitize alike — are rejected loudly by ensure() rather than silently shared.
 *
 * One NATS connection is one socket behind one shared read pump, and driving it from
 * two coroutines at once does not degrade — Swoole ends the worker on the first
 * overlap:
 *
 *     Swoole\Error: Socket#5 has already been bound to another coroutine#2,
 *     reading of the same socket in coroutine#3 at the same time is not allowed
 *
 * So the broker is wired the way Broker\Redis is: a connection dedicated to the
 * blocking receive, and a second, lock-guarded connection carrying the commands.
 *
 *   receive connection  — fetch, provisioning, the dead-letter advisory (consumers
 *     only), publishing.
 *     Driven by the consume loop, behind {@see self::synchronize()}. The fetch parks
 *     here for the whole receive timeout, and nothing on the hot path waits for it.
 *   commands connection — commit, reject, extend, getQueueSize. Driven by the handler
 *     and telemetry coroutines, behind {@see self::command()}. A JetStream ack is just
 *     a message published to the delivery's reply subject, so it does not have to
 *     leave on the connection that fetched it; rebinding it (see onCommands()) is what
 *     moves the per-message ack path off the receive socket entirely.
 *
 * Each connection has one lock. A live Connection serves both roles from one
 * socket and shares one lock, so receiveEach() invokes callbacks only after the
 * receive completes. Factory-backed brokers can acknowledge incremental arrivals
 * on the separate commands connection while the receive lock is held.
 *
 * Together this is what lets a NATS worker run job('…', N) above one, so the broker no
 * longer carries Consumer\Exclusive. Publishing stays on the receive connection: a
 * publisher-only broker has no consume loop to contend with, and a consumer does not
 * publish. Its commands connection is opened lazily on the first ack, so a publisher
 * never pays for a socket it will not use.
 */
class Nats implements Synchronous, Consumer\Streaming, Bounded
{
    // Wire-level identifiers (stream/subject naming, durable consumers, advisories).
    private const string STREAM_PREFIX = 'Q_';
    private const string DEAD_STREAM_SUFFIX = '_DEAD';
    private const string SUBJECT_PREFIX = 'q';
    private const string SUBJECT_NORMAL = 'normal';
    private const string SUBJECT_DEAD = 'dead';
    private const string CONSUMER_WORK = 'worker';
    private const string CONSUMER_RETRY = 'retry';
    private const string CONTENT_TYPE = 'Content-Type';

    /** On a dead letter, the work-stream sequence of the message it is a copy of. */
    private const string WORK_SEQUENCE = 'Utopia-Queue-Work-Sequence';

    /** On a dead letter, when the work stream stored that message, in nanoseconds. */
    private const string WORK_TIME = 'Utopia-Queue-Work-Time';
    private const string ADVISORY_MAX_DELIVERIES = '$JS.EVENT.ADVISORY.CONSUMER.MAX_DELIVERIES';

    // Queue group for the advisory subscription, so one worker per queue acts
    // on an exhausted message rather than every worker acting on it at once.
    private const string ADVISORY_GROUP = 'utopia_queue_dead_letter';

    // JetStream's stream-name byte limit, and the stream-metadata key that records
    // which queue identity owns a stream (the cross-instance collision guard).
    private const int MAX_STREAM_NAME = 255;
    private const string METADATA_IDENTITY = 'utopia_queue_identity';

    /**
     * Work streams this process has seen owned by the queue publishing to them, as
     * account => stream => identity. Static, not per instance: a pool builds a broker
     * per connection and a recycled worker rebuilds the pool, and the point is one
     * identity read per queue per process rather than per connection. Keyed by
     * account (see account()), because a stream name means a different stream on
     * another cluster or account, and a confirmation there says nothing here.
     *
     * @var array<string, array<string, string>>
     */
    private static array $ownedStreams = [];

    // Consumer-metadata key marking a work consumer provisioned with one delivery past
    // maxDeliver, so a broker adopting it can tell that spare from a larger budget.
    private const string METADATA_SPARE_DELIVERY = 'utopia_queue_spare_delivery';

    // Retry budget for first-time provisioning of a replicated stream. The window
    // doubles per attempt because a fixed one re-synchronises the losers: every process
    // that lost the first race waits the same interval and collides again. See ensure().
    private const int PROVISION_ATTEMPTS = 5;
    private const int PROVISION_BACKOFF_US = 500_000;

    // Waits before each republish of a publish the server could not take yet: a
    // socket it has closed, or a 503 while a stream's leader is elected. The first
    // is immediate, which is all an idle publisher's closed socket needs; the rest
    // carry the publish past an election, which takes seconds when a server restarts,
    // drains or is evicted.
    private const array PUBLISH_RETRY_DELAYS = [0.0, 0.25, 1.0, 2.0];

    // No republish starts once this many seconds have passed since the first
    // attempt, so a publish that keeps timing out cannot hold its caller for every
    // attempt in turn. An attempt already started still runs to its own request
    // timeout, so the caller waits at most this plus one request timeout.
    private const float PUBLISH_RETRY_BUDGET = 10.0;

    // Most stranded messages one maintain() moves per queue, so a backlog of them
    // is worked off over several intervals rather than holding the commands
    // connection for one long sweep.
    private const int REAP_LIMIT = 100;

    /**
     * Wait forever to get onto the connection. A command must never be dropped
     * because the socket is momentarily busy — matching Connection\Locking.
     */
    private const float ACQUIRE_TIMEOUT = -1;

    /**
     * Query parameters a `nats://` broker DSN may set, and how each is read; see
     * {@see self::fromDSN()}. Each names the constructor parameter it sets.
     *
     * `inactiveThreshold` is deliberately absent. JetStream deletes an idle durable
     * when it expires while this broker keeps serving the cached handle, so the fetch
     * reads as an empty queue rather than an error: the worker stops receiving and
     * says nothing while the jobs pile up. A DSN must not be able to switch that on.
     *
     * @var array<string, 'float'|'int'|'list'|'discard'>
     */
    public const array DSN_PARAMS = [
        'ackWait' => 'float',
        'maxDeliver' => 'int',
        'replicas' => 'int',
        'backoff' => 'list',
        'deadMaxAge' => 'float',
        'duplicateWindow' => 'float',
        'maxAge' => 'float',
        'maxMsgSize' => 'int',
        'maxMsgs' => 'int',
        'maxBytes' => 'int',
        'discard' => 'discard',
        'maxAckPending' => 'int',
        'maxWaiting' => 'int',
    ];

    /** @var array<string, bool> queues whose streams/consumers have been provisioned */
    private array $provisioned = [];

    /** @var array<string, NatsConsumer> */
    private array $consumers = [];

    /**
     * @var array<string, JetStreamMessage> in-flight messages keyed by their receipt (stream
     *      sequence and delivery), for commit/reject. Not by pid: two copies of one message can
     *      be held at once, a redelivery or a publisher that set the same id twice.
     */
    private array $inFlight = [];

    /** @var array<string, \Utopia\NATS\Subscription> max-deliveries advisory subscription per queue */
    private array $advisories = [];

    /**
     * @var array<string, int|null> per queue, the delivery that is dead-lettered on
     *      arrival -- the server's last, when it allows one past maxDeliver; null when
     *      the consumer allows none, and exhaustion falls to the advisory alone
     */
    private array $spareDelivery = [];

    /** @var array<string, Queue> queues this broker has received from, swept by maintain() */
    private array $served = [];

    /**
     * @var array<string, array{floor: int, at: float, created: string}> per queue, the
     *      work consumer's ack floor stream sequence as reap() last read it, when, and
     *      the creation time of the consumer it was read from
     */
    private array $floors = [];

    /** Publishes the stream recognised as duplicates of an id it already held. */
    private int $duplicates = 0;

    private ?NatsConnection $connection = null;
    private ?JetStream $js = null;

    // The commands connection: every per-message acknowledgment (commit/reject/extend)
    // rides this socket instead of the one the consume loop is parked in. This is the
    // shape Broker\Redis is wired in -- a blocking receive connection plus a
    // lock-guarded commands connection -- and it is what keeps an ack from waiting on
    // a fetch. See commandsConnection().
    private ?NatsConnection $commandsConnection = null;
    private ?JetStream $commandsJs = null;

    /**
     * Guards the receive connection: fetch, provisioning and publishing.
     *
     * Deliberately a Mutex and not the Lock interface. The invariant is "one coroutine
     * at a time on this process's socket", which is inherently in-process -- a
     * distributed lock would guard nothing -- and the interface's acquire timeout is
     * not honoured consistently across its implementations: Mutex reads a negative
     * timeout as "wait forever" as the interface documents, while File and Distributed
     * treat any non-positive timeout as one immediate attempt. Accepting either would
     * turn contention into a Contention exception instead of serialising the socket,
     * which is the inverse of the guarantee, so the type rules them out.
     */
    private readonly Mutex $lock;

    /**
     * Guards the commands connection.
     *
     * A broker built from a live Connection has one socket serving both roles, so it
     * shares the receive lock: two locks over one socket would let two coroutines onto
     * it, which is the crash this whole design exists to stop. Resolved once, at
     * construction, because the source's shape is known there.
     */
    private readonly Mutex $commandsLock;

    /** @var list<\Throwable> failures owed to $onError, handed over off the lock */
    private array $deferred = [];

    /** @var array<string, NatsConsumer> commands-connection consumer handles, keyed by stream */
    private array $commandsConsumers = [];

    /**
     * A NATS Connection is one socket behind one shared read pump, so it cannot be
     * driven by two coroutines at once. This broker serialises its own use of it
     * behind $lock, which is what makes concurrent handlers (`job('…', N)`) safe on a
     * single connection — the lock covers this broker only, so the connection still
     * must not be shared with anything outside it. Pass a Closure factory rather than
     * a live Connection when the consumer forks or reconnects per worker, so each
     * worker resolves its own.
     *
     * commit()/reject() correlate the JetStream acknowledgment to a message through an
     * in-instance map keyed by the delivery's receipt, so a message must be committed/rejected on the SAME
     * instance that received it: use one consumer instance (Broker\Pool is for the
     * publisher side).
     *
     * @param NatsConnection|(\Closure(): NatsConnection) $source
     * @param list<float>|null $backoff Redelivery delays in seconds, one per attempt (the
     *        last entry repeats). JetStream couples this to the other knobs: the first
     *        entry must equal $ackWait and $maxDeliver must exceed the entry count —
     *        both are validated here so a bad combination fails at construction, not
     *        as a server error inside ensure() on first use.
     * @param StorageType $storage Backing store for the work and dead streams. Memory
     *        trades durability for latency: messages are lost on server restart (a
     *        replicated memory stream survives single-node loss, not quorum loss).
     * @param float|null $deadMaxAge Dead-letter TTL in seconds: how long a
     *        dead-lettered message stays inspectable/retryable before JetStream
     *        discards it. Null keeps dead messages forever.
     * @param float $duplicateWindow How far back the work stream remembers
     *        message ids, in seconds. A retry is only deduplicated if it lands
     *        inside this window, so it has to cover the whole span over which a
     *        caller might retry an ambiguous publish — not merely the request
     *        timeout. Memory on the server scales with ids retained, which is
     *        why it is a window and not forever.
     * @param (\Closure(array<string, mixed>): string)|null $messageId Derives a
     *        message's deduplication id from its payload. Omitted, each publish
     *        gets a fresh random id, which collapses a republish of the same
     *        envelope but not a caller retrying publish(). Supply this to make
     *        the caller's own retries idempotent — and make it a function of
     *        what identifies the work, never of the clock.
     * @param (\Closure(\Throwable): void)|null $onError Where the broker reports
     *        a failure it cannot raise, because it happens outside any caller's
     *        call — currently the dead-lettering of a message that exhausted
     *        maxDeliver while no handler held it. Omitted, those failures go
     *        nowhere, which is how a lost dead letter becomes invisible. Called on
     *        the way out of receive(), after the broker has released its locks, so a
     *        reporter is free to use this broker.
     * @param float|null $maxAge Message TTL on the work stream, in seconds. Null
     *        derives it from the queue's own jobTtl, which is the historical
     *        behaviour — but a queue object is built separately on each side, so
     *        producer and consumer only agree by convention. Set this to state the
     *        TTL where both sides read the same value, and the derivation is bypassed.
     * @param int|null $maxMsgSize Largest accepted message, in bytes. Applied to the
     *        work AND dead streams: a message the work stream accepts must be storable
     *        as a dead letter too, or dead-lettering fails on exactly the messages an
     *        operator is trying to read. The server's own max_payload (1MB by default)
     *        is a separate, lower ceiling that is cluster configuration.
     * @param int $maxMsgs Most messages the work stream holds; -1 is unlimited.
     * @param int $maxBytes Most bytes the work stream holds; -1 is unlimited. This is
     *        how one queue is stopped from consuming a shared account's whole file store.
     * @param DiscardPolicy $discard What a full work stream does: Old drops the oldest
     *        stored message, New refuses the publish. New is backpressure — the producer
     *        finds out — and it requires one of $maxMsgs/$maxBytes to mean anything.
     * @param int|null $maxAckPending In-flight ceiling per worker consumer: how many
     *        messages JetStream will hand out before it waits for an ack. The server
     *        default (1000) lets messages sit with the ack clock running while nothing
     *        is working them, which surfaces as redelivery of jobs that never started.
     *        Set it above the worker's concurrency, with room to spare: the count
     *        includes messages parked in $backoff, which are asleep rather than being
     *        worked and still hold a slot each, so a ceiling sized at the handler count
     *        is filled by exactly as many failures as there are handlers and the queue
     *        stops being delivered into. The ceiling is per consumer, so replicas share
     *        it — {@see \Utopia\Queue\Server::start()} refuses a coroutine cap at or above it.
     * @param int|null $maxWaiting Pull requests a consumer may have parked at once.
     * @param float|null $inactiveThreshold Idle time after which JetStream deletes a
     *        durable consumer, in seconds. Null keeps it forever, which is what a
     *        scale-to-zero fleet wants: a threshold shorter than a quiet period returns
     *        the queue to cold provisioning on the next message.
     * @param Provisioning $provisioning Whether this broker may create and rewrite the
     *        queue's streams and worker consumers, or must use what is already there
     *        and refuse otherwise. See {@see Provisioning}.
     * @param float $releaseDelay How long a message waits before JetStream redelivers
     *        it, in seconds, when release() cannot requeue it and falls back to a NAK.
     *        That NAK counts toward $maxDeliver, so an immediate one lets several workers
     *        stopping at once pass a message between them until it runs out of
     *        deliveries without running: a fleet scaled down 8 -> 1 lost messages that
     *        way. The delay has to outlast the stopping workers' last fetch. 0
     *        redelivers at once.
     * @param float $strandedAfter How long a message must have been behind the work
     *        consumer's ack floor before reap() moves it to the dead stream, in
     *        seconds. The floor passes a message the moment it is acknowledged, and
     *        the stream deletes it just after, so a message seen behind the floor once
     *        may simply be on its way out; one still there this much later is not.
     */
    public function __construct(
        private readonly NatsConnection|\Closure $source,
        private readonly float $ackWait = 30.0,
        private readonly int $maxDeliver = 5,
        private readonly int $replicas = 1,
        private readonly ?array $backoff = null,
        private readonly StorageType $storage = StorageType::File,
        private readonly ?float $deadMaxAge = null,
        private readonly float $duplicateWindow = 120.0,
        private readonly ?\Closure $messageId = null,
        private readonly ?\Closure $onError = null,
        private readonly ?float $maxAge = null,
        private readonly ?int $maxMsgSize = null,
        private readonly int $maxMsgs = -1,
        private readonly int $maxBytes = -1,
        private readonly DiscardPolicy $discard = DiscardPolicy::Old,
        private readonly ?int $maxAckPending = null,
        private readonly ?int $maxWaiting = null,
        private readonly ?float $inactiveThreshold = null,
        private readonly Provisioning $provisioning = Provisioning::Ensure,
        // How an envelope is written and read; see Codec\Compat before changing
        // it on a stream that already holds messages.
        private readonly Codec $codec = new Json(),
        private readonly float $releaseDelay = 5.0,
        private readonly float $strandedAfter = 60.0,
    ) {
        $this->lock = new Mutex();

        // One socket serving both roles means one lock; see $commandsLock.
        $this->commandsLock = $this->source instanceof \Closure ? new Mutex() : $this->lock;

        if ($this->backoff !== null) {
            if ($this->backoff === [] || min($this->backoff) <= 0) {
                throw new \InvalidArgumentException('backoff must be a non-empty list of positive delays (seconds)');
            }
            if ($this->backoff[0] !== $this->ackWait) {
                throw new \InvalidArgumentException(\sprintf('JetStream requires the first backoff entry to equal ackWait: got backoff[0]=%s, ackWait=%s', $this->backoff[0], $this->ackWait));
            }
            if ($this->maxDeliver <= \count($this->backoff)) {
                throw new \InvalidArgumentException(\sprintf('JetStream requires maxDeliver (%d) to exceed the number of backoff entries (%d)', $this->maxDeliver, \count($this->backoff)));
            }
        }
        if ($this->deadMaxAge !== null && $this->deadMaxAge <= 0) {
            throw new \InvalidArgumentException('deadMaxAge must be a positive number of seconds, or null to keep dead messages forever');
        }
        if ($this->duplicateWindow <= 0) {
            throw new \InvalidArgumentException('duplicateWindow must be a positive number of seconds');
        }
        if ($this->releaseDelay < 0) {
            throw new \InvalidArgumentException('releaseDelay must be zero or a positive number of seconds');
        }
        if ($this->strandedAfter < 0) {
            throw new \InvalidArgumentException('strandedAfter must be zero or a positive number of seconds');
        }
        if ($this->maxAge !== null && $this->maxAge <= 0) {
            throw new \InvalidArgumentException('maxAge must be a positive number of seconds, or null to derive it from the queue\'s jobTtl');
        }
        if ($this->maxMsgSize !== null && $this->maxMsgSize <= 0) {
            throw new \InvalidArgumentException('maxMsgSize must be a positive number of bytes, or null for no limit');
        }
        foreach (['maxMsgs' => $this->maxMsgs, 'maxBytes' => $this->maxBytes] as $name => $limit) {
            // JetStream reads -1 as unlimited and rejects 0 outright; anything below
            // -1 is a typo that would otherwise reach the server as one of those two.
            if ($limit !== -1 && $limit <= 0) {
                throw new \InvalidArgumentException(\sprintf('%s must be a positive limit, or -1 for unlimited', $name));
            }
        }
        if ($this->discard === DiscardPolicy::New && $this->maxMsgs === -1 && $this->maxBytes === -1) {
            // Discard policy only takes effect on a stream that can be full, so this
            // combination reads as backpressure and delivers none.
            throw new \InvalidArgumentException('discard: New requires a maxMsgs or maxBytes limit — on an unlimited stream it never applies');
        }
        if ($this->maxAckPending !== null && $this->maxAckPending < 1) {
            throw new \InvalidArgumentException('maxAckPending must be at least 1, or null for the server default');
        }
        if ($this->maxWaiting !== null && $this->maxWaiting < 1) {
            throw new \InvalidArgumentException('maxWaiting must be at least 1, or null for the server default');
        }
        if ($this->inactiveThreshold !== null && $this->inactiveThreshold <= 0) {
            throw new \InvalidArgumentException('inactiveThreshold must be a positive number of seconds, or null to keep durable consumers forever');
        }
    }

    /**
     * Build a broker from `nats://[user[:password]@]host[:port]?param=value&...`.
     *
     * The query string carries the queue's stream and consumer config, so a queue is
     * tuned in configuration rather than a release, and a producer and a consumer that
     * read the same DSN provision the same queue. Anything the DSN leaves out keeps
     * the constructor's default. {@see self::dsnArguments()} reads the query.
     *
     * Everything that is code rather than configuration -- $onError, $codec,
     * $messageId, $provisioning -- is passed by name in $arguments. A parameter the
     * DSN owns is refused there, so a queue's config has one source.
     *
     * The connection is opened lazily, on first use, so this is safe to call before a
     * fork and costs nothing on a broker that is never used.
     *
     * @param string $name Client name the server shows in `/connz`, so an operator
     *        can tell which process holds a connection.
     * @param mixed ...$arguments Other constructor parameters, by name.
     */
    public static function fromDSN(DSN $dsn, string $name = '', mixed ...$arguments): self
    {
        foreach (\array_keys($arguments) as $argument) {
            if (!\is_string($argument)) {
                throw new \InvalidArgumentException('fromDSN() takes the broker\'s other parameters by name');
            }
            if (\array_key_exists($argument, self::DSN_PARAMS) || $argument === 'source') {
                throw new \InvalidArgumentException("{$argument} is read from the DSN; set it there");
            }
        }

        $options = self::connectionOptions($dsn, $name);

        // Spread by name: PHPStan cannot match an array's keys to parameters, but each
        // value was cast to its parameter's type by dsnArguments() or passed by the
        // caller, and the constructor still checks every range.
        return new self(
            static fn (): NatsConnection => NatsConnection::connect($options),
            ...self::dsnArguments($dsn), // @phpstan-ignore argument.type
            ...$arguments, // @phpstan-ignore argument.type
        );
    }

    /**
     * The constructor arguments a broker DSN's query string sets, validated and cast.
     *
     * Strict, because a DSN is typed by hand: an unknown parameter is a typo that
     * would otherwise run the queue on defaults nobody chose, and every number is
     * checked before it is cast because PHP reads `30s` as 30.0 and `4.9` as 4.
     * Ranges are left to the constructor, which refuses what it cannot honour.
     *
     * The JetStream coupling between the redelivery knobs is resolved here rather
     * than refused, because a DSN states intent: an explicit ackWait rewrites the
     * schedule's first step, otherwise the first step is the ack wait, and a
     * maxDeliver lowered into the schedule trims it to fit. Delays below a second
     * are raised to one, and `deadMaxAge=0` keeps dead letters forever.
     *
     * @return array<string, float|int|list<float>|DiscardPolicy|null>
     * @throws \InvalidArgumentException
     */
    public static function dsnArguments(DSN $dsn): array
    {
        if ($dsn->getScheme() !== 'nats') {
            throw new \InvalidArgumentException("A NATS broker DSN must use the nats:// scheme, got {$dsn->getScheme()}://");
        }

        // Read by hand rather than with parse_str(), which keeps the last of a repeated
        // key and rewrites `.` and spaces in names, so a duplicate or a mangled name
        // would pass as a valid parameter.
        $query = [];
        foreach (\explode('&', $dsn->getQuery() ?? '') as $pair) {
            if ($pair === '') {
                continue;
            }
            [$name, $value] = \array_pad(\explode('=', $pair, 2), 2, '');
            $name = \urldecode($name);
            if (\array_key_exists($name, $query)) {
                throw new \InvalidArgumentException("Parameter '{$name}' is given more than once in the NATS broker DSN");
            }
            $query[$name] = \urldecode($value);
        }

        /** @var array<string, int> $counts */
        $counts = [];
        /** @var array<string, float> $seconds */
        $seconds = [];
        /** @var list<float>|null $backoff */
        $backoff = null;
        $discard = null;

        foreach ($query as $param => $value) {
            $kind = self::DSN_PARAMS[$param] ?? null;
            if ($kind === null) {
                throw new \InvalidArgumentException(\sprintf("Unknown parameter '%s' in the NATS broker DSN; allowed: %s", $param, \implode(', ', \array_keys(self::DSN_PARAMS))));
            }

            switch ($kind) {
                case 'int':
                    // Only the stream limits have a negative value, -1 for unlimited.
                    $signed = \in_array($param, ['maxMsgs', 'maxBytes'], true) && \str_starts_with($value, '-');
                    // Round-tripped so a value past PHP_INT_MAX is refused rather than
                    // clamped to it, along with leading zeros and a sign.
                    if (!\ctype_digit($signed ? \substr($value, 1) : $value) || (string) (int) $value !== $value) {
                        throw new \InvalidArgumentException("{$param} must be a whole number, got \"{$value}\"");
                    }
                    $counts[$param] = (int) $value;
                    break;
                case 'float':
                    $seconds[$param] = self::seconds($value) ?? throw new \InvalidArgumentException("{$param} must be a number of seconds, got \"{$value}\" -- units and suffixes are not read");
                    break;
                case 'list':
                    $backoff = [];
                    foreach (\explode(',', $value) as $step) {
                        $delay = self::seconds($step) ?? throw new \InvalidArgumentException("{$param} must be a comma-separated list of seconds, got \"{$value}\"");
                        $backoff[] = \max(1.0, $delay);
                    }
                    break;
                case 'discard':
                    $discard = match (\strtolower($value)) {
                        'old' => DiscardPolicy::Old,
                        'new' => DiscardPolicy::New,
                        default => throw new \InvalidArgumentException("discard must be 'old' or 'new', got \"{$value}\""),
                    };
                    break;
            }
        }

        foreach (['maxDeliver', 'replicas'] as $param) {
            if (isset($counts[$param])) {
                $counts[$param] = \max(1, $counts[$param]);
            }
        }
        if (isset($seconds['ackWait'])) {
            $seconds['ackWait'] = \max(1.0, $seconds['ackWait']);
        }

        /** @var array<string, float|int|list<float>|DiscardPolicy|null> $arguments */
        $arguments = [...$counts, ...$seconds];

        // Exactly zero, so a negative typo still reaches the constructor's range check.
        if (($seconds['deadMaxAge'] ?? null) === 0.0) {
            $arguments['deadMaxAge'] = null;
        }
        if ($discard !== null) {
            $arguments['discard'] = $discard;
        }

        if ($backoff !== null) {
            if (isset($seconds['ackWait'])) {
                $backoff[0] = $seconds['ackWait'];
            } else {
                $arguments['ackWait'] = $backoff[0];
            }

            // The constructor's own default, when the DSN leaves maxDeliver out.
            $maxDeliver = $counts['maxDeliver'] ?? 5;
            if ($maxDeliver <= \count($backoff)) {
                $backoff = $maxDeliver > 1 ? \array_slice($backoff, 0, $maxDeliver - 1) : null;
            }
            $arguments['backoff'] = $backoff;
        }

        \ksort($arguments);

        return $arguments;
    }

    /**
     * A number of seconds as a DSN writes one, or null when it is anything else.
     *
     * is_numeric() alone admits surrounding whitespace, a leading `+`, `1e999`, which
     * casts to INF, and `1e-999`, which casts to 0.0 and would then read as the
     * keep-forever zero; each is a value the operator did not write as a plain number.
     */
    private static function seconds(string $value): ?float
    {
        if (!\is_numeric($value) || \trim($value) !== $value || \str_starts_with($value, '+')) {
            return null;
        }

        $seconds = (float) $value;
        if (!\is_finite($seconds)) {
            return null;
        }

        // Zero only when it is written as one. The mantissa decides, so `0e5` is a zero
        // and `1e-999` is a non-zero value that underflowed.
        $mantissa = \explode('e', \strtolower($value), 2)[0];
        if ($seconds === 0.0 && \trim($mantissa, '0.') !== '') {
            return null;
        }

        return $seconds;
    }

    /**
     * Connection options for a `nats://` DSN, for a caller that needs a raw
     * connection to the same server. The credentials are URL-decoded, and a user
     * with no password is a token, as in a NATS URL.
     */
    public static function connectionOptions(DSN $dsn, string $name = ''): ConnectionOptions
    {
        $user = (string) $dsn->getUser();
        $password = (string) $dsn->getPassword();

        return new ConnectionOptions(
            // An IPv6 literal keeps its brackets in getHost(), so it joins the port as is.
            servers: 'nats://' . $dsn->getHost() . ':' . ($dsn->getPort() ?? '4222'),
            name: $name,
            user: $user !== '' && $password !== '' ? $user : null,
            pass: $user !== '' && $password !== '' ? $password : null,
            token: $user !== '' && $password === '' ? $user : null,
        );
    }

    /** How many times a message is delivered before it is dead-lettered. */
    public function getMaxDeliver(): int
    {
        return $this->maxDeliver;
    }

    /**
     * Run one operation while holding the connection lock, so only ever one
     * coroutine is on the socket.
     *
     * This is the receive connection's lock — fetch, provisioning and publishing.
     * Acknowledgments take {@see self::command()} instead, on their own connection.
     *
     * Not reentrant: the lock is a channel of one, so a synchronised method that
     * called another would park forever waiting for itself. Every public entry point
     * acquires one of the two locks, and the private helpers they reach never do.
     *
     * @template T
     * @param callable(): T $command
     * @return T
     */
    private function synchronize(callable $command): mixed
    {
        return $this->lock->withLock($command, self::ACQUIRE_TIMEOUT);
    }

    /**
     * Run one operation on the commands connection, holding its own lock.
     *
     * Separate from {@see self::synchronize()} on purpose: the receive lock is held
     * across a fetch that can park for the whole receive timeout, and an ack must not
     * wait for it. The two locks are never nested -- no method holding one acquires the
     * other -- so they cannot deadlock.
     *
     * @template T
     * @param callable(): T $command
     * @return T
     */
    private function command(callable $command): mixed
    {
        return $this->commandsLock->withLock(function () use ($command): mixed {
            try {
                return $command();
            } finally {
                // Rebuild on the next operation, never replay an uncertain command.
                if ($this->source instanceof \Closure && $this->commandsConnection instanceof NatsConnection
                    && !$this->commandsConnection->isConnected()) {
                    $this->commandsConnection = null;
                    $this->commandsJs = null;
                    $this->commandsConsumers = [];
                }
            }
        }, self::ACQUIRE_TIMEOUT);
    }

    private function connection(): NatsConnection
    {
        return $this->connection ??= $this->source instanceof \Closure ? ($this->source)() : $this->source;
    }

    private function js(): JetStream
    {
        return $this->js ??= $this->connection()->jetStream();
    }

    /**
     * The connection every acknowledgment goes out on.
     *
     * A NATS ack is a message published to the delivery's reply subject, so nothing
     * ties it to the connection that fetched the message -- which is what lets the
     * whole per-message ack path move off the receive socket. Requires the Closure
     * factory to open a second connection; a broker built from a live Connection
     * (publisher-only use, where no consume loop competes) falls back to the single
     * connection, and shares its lock accordingly.
     */
    private function commandsConnection(): NatsConnection
    {
        if ($this->commandsConnection instanceof NatsConnection) {
            return $this->commandsConnection;
        }

        return $this->commandsConnection = $this->source instanceof \Closure
            ? ($this->source)()
            : $this->connection();
    }

    private function commandsJs(): JetStream
    {
        return $this->commandsJs ??= $this->commandsConnection()->jetStream();
    }

    /**
     * The same delivery, bound to the commands connection so its ack leaves on that
     * socket. Cheap -- the envelope is reused, only the connection differs.
     */
    private function onCommands(JetStreamMessage $jsMessage): JetStreamMessage
    {
        return new JetStreamMessage($this->commandsConnection(), $jsMessage->message);
    }

    private function commandsConsumer(string $stream): NatsConsumer
    {
        return $this->commandsConsumers[$stream] ??= $this->commandsJs()->getConsumer($stream, self::CONSUMER_WORK);
    }

    public function publish(Queue $queue, array $payload): bool
    {
        // Enveloped before the lock is taken. envelope() runs the caller's $messageId
        // closure, and the lock is a channel of one acquired with no timeout, so a
        // closure that reached back into the broker would wait for a lock its own call
        // is holding and hang the worker for good. Nothing here needs the socket.
        $subject = $this->workSubject($queue);
        $envelope = $this->envelope($queue, $payload);

        return $this->synchronize(function () use ($queue, $subject, $envelope): bool {
            $this->publishEnvelope($queue, $subject, $envelope);

            return true;
        });
    }

    public function publishMany(Queue $queue, array $payloads): bool
    {
        if ($payloads === []) {
            return true;
        }

        // Enveloped before the lock, for the reason publish() gives.
        $subject = $this->workSubject($queue);

        $messages = [];
        foreach ($payloads as $payload) {
            $envelope = $this->envelope($queue, $payload);
            /** @var string $id */
            $id = $envelope['pid'];

            $messages[] = [
                'subject' => $subject,
                'data' => $this->codec->encode($envelope),
                'headers' => $this->contentTypeHeader(),
                'msgId' => $id,
            ];
        }

        return $this->synchronize(function () use ($queue, $messages): bool {
            // One round trip per window rather than one per payload: the whole batch is
            // written before any acknowledgment is read. Each payload still carries its
            // own message id, so deduplication works exactly as it does on the single
            // publish, and a payload the server rejects still throws.
            // Republished whole, for the reason republishing() gives: every payload
            // keeps its id, so the ones that did land collapse. Provisioned only when the
            // stream is missing, for the reasons publishEnvelope() gives.
            $acks = $this->republishing(fn (): array => $this->provisioningIfAbsent(
                $queue,
                fn (): array => $this->js()->publishMany($messages),
            ));

            foreach ($acks as $ack) {
                // Not discarded, for the same reason publishEnvelope() counts it: a
                // duplicate acknowledgment is the only signal that deduplication did
                // anything, and a quiet success reads the same as nothing collapsing.
                if ($ack->duplicate) {
                    ++$this->duplicates;
                }
            }

            return true;
        });
    }

    /**
     * Publish one envelope under its own id, so the stream can recognise it.
     *
     * The id goes out as Nats-Msg-Id, which is what makes a republish inside
     * the stream's duplicate window store one message instead of two. Without
     * it a publish that timed out ambiguously — the default request timeout is
     * 5s, and the server may well have stored the message before the client
     * gave up on the ack — can only be retried by creating a second copy that
     * nothing downstream can tell from a genuine second message.
     *
     * The queue is provisioned only when the stream is missing (see
     * provisioningIfAbsent()), and inside the republish rather than before it: a
     * provisioning request in a rolling restart meets the next server going away,
     * and outside the republish that threw to the caller -- a lost execution log, a
     * failed API call, a dead-lettered function run.
     *
     * @param array<string, mixed> $envelope
     */
    private function publishEnvelope(Queue $queue, string $subject, array $envelope): void
    {
        /** @var string $id */
        $id = $envelope['pid'];
        $data = $this->codec->encode($envelope);

        $ack = $this->republishing(fn (): PubAck => $this->provisioningIfAbsent(
            $queue,
            fn (): PubAck => $this->publishOnce($subject, $data, $id),
        ));

        // Not discarded: a duplicate ack means the stream already held this id,
        // so the retry collapsed instead of double-delivering. That is the
        // deduplication working, and the only signal that it is — worth
        // counting rather than throwing away, because the alternative reading
        // of a quiet success is that nothing was deduplicated at all.
        if ($ack->duplicate) {
            ++$this->duplicates;
        }
    }

    /**
     * Publish without provisioning first, and provision only if no stream took it.
     *
     * A publisher needs the stream to exist and nothing else: the durable consumer,
     * the spare delivery and the dead-letter advisory are the consumer's, and the
     * consumer provisions them itself on its first receive. Provisioning on every
     * publisher's first publish cost four JetStream API requests per queue per
     * connection (the identity read, both stream writes, the consumer write), all
     * answered by the meta leader. A pool holds a broker per connection, and an HTTP
     * worker that recycles rebuilds its whole pool, so in production that was most
     * of the meta leader's API load for queues that had existed for weeks.
     *
     * A 503 No Responders says nothing listens on the work subject, which is either
     * a missing stream or an existing one electing a leader. Only the first may be
     * provisioned: provisioning during an election writes this publisher's settings
     * over the stream and its consumer, which is what skipping provisioning set out
     * to stop, and adds writes to RAFT groups that are mid-election. So the 503 is
     * followed by one read of the stream (streamIsAbsent()), and only a 404 provisions
     * and publishes again. Anything else is an election, or cannot tell, and the 503
     * is left to republishing() to wait out.
     *
     * A publisher no longer writes its settings over a stream that exists; the
     * consumer's own provisioning still does. The stream-name collision guard still
     * runs before the first publish, as one read per queue per process (guardOnce()).
     *
     * @template T
     * @param \Closure(): T $publish
     * @return T
     */
    private function provisioningIfAbsent(Queue $queue, \Closure $publish): mixed
    {
        $this->guardOnce($queue);

        try {
            return $publish();
        } catch (NoRespondersException $error) {
            if (isset($this->provisioned[$this->identity($queue)]) || !$this->streamIsAbsent($queue)) {
                throw $error;
            }
        }

        $this->ensure($queue);

        return $publish();
    }

    /**
     * Whether the work stream is known not to exist, as opposed to existing without a
     * leader. Only JetStream's 404 says absent. A stream electing a leader still has
     * its assignment, so it is not a 404. A read that times out, as it does while the
     * meta leader is being elected, is not a 404 either, and it is not rethrown:
     * republishing() would take its timeout for a lost connection and reconnect.
     */
    private function streamIsAbsent(Queue $queue): bool
    {
        try {
            $this->js()->getStreamInfo($this->workStream($queue));

            return false;
        } catch (JetStreamException $e) {
            return $e->apiError?->code === 404;
        } catch (TimeoutException) {
            return false;
        }
    }

    /**
     * Refuse to publish into a stream another queue owns, at the cost of one read.
     *
     * Publishing straight to the work subject would otherwise skip guardStreamName():
     * a queue whose name collides with an existing queue's stream would land its
     * messages there, and that queue's consumer would run them. So the guard still
     * runs before the first publish -- once per process, as a read with no write --
     * and only a stream confirmed to be this queue's is remembered. An absent stream
     * is not: the publish then gets No Responders, and ensure() guards and creates it.
     */
    private function guardOnce(Queue $queue): void
    {
        $account = $this->account();
        $stream = $this->workStream($queue);
        $identity = $this->identity($queue);
        if ((self::$ownedStreams[$account][$stream] ?? null) === $identity) {
            return;
        }

        if ($this->guardStreamName($queue, $identity) === $identity) {
            self::$ownedStreams[$account][$stream] = $identity;
        }
    }

    /**
     * Which JetStream a stream name refers to, as far as the connection can say: the
     * servers it was opened against and the credentials it authenticates with. The
     * server does not name the account a connection lands in, and asking JetStream
     * costs the very request the ownership cache exists to save. Over-splitting is
     * cheap (two spellings of one cluster read the owner twice); merging two accounts
     * is the bug, so every option that can select the user is in the key: the user
     * and its password, a token, an nkey and its seed, a credentials file, and the
     * TLS client certificate and key, which a server can map to a user. A token or
     * JWT provider, being a closure, is told apart by object. Hashed so no
     * credential sits in the map as a key; the serialized form is never kept.
     */
    private function account(): string
    {
        $options = $this->connection()->getOptions();

        return hash('xxh128', serialize([
            $options->servers,
            $options->user,
            $options->pass,
            $options->token,
            $options->nkey,
            $options->nkeySeed,
            $options->credentialsFile,
            $options->tlsCertFile,
            $options->tlsKeyFile,
            $options->tokenProvider instanceof \Closure ? spl_object_id($options->tokenProvider) : null,
            $options->jwtProvider instanceof \Closure ? spl_object_id($options->jwtProvider) : null,
        ]));
    }

    /**
     * Run a publish, repeating it while the failure says the server could not take
     * the message yet, rather than that it refused it.
     *
     * Two failures say "yet". A socket the server has already closed -- an idle
     * publisher whose pings went unanswered, or a server going away -- is found out
     * by the next publish in one of three shapes: the write fails, the write lands
     * and the PubAck never comes (a timeout), or the server's last word is a stale
     * -ERR. And a 503 No Responders, which is what JetStream answers while no peer
     * leads the stream: a server restarting, draining or being evicted. A single
     * immediate retry used to be all either got; it met the same server still going
     * away, and the message was dropped -- in production, an execution log lost
     * behind an API 204.
     *
     * Retrying is safe because every envelope carries its own pid as msgId and the
     * work stream keeps a duplicate window (refused at construction if not positive),
     * so a first publish that did land collapses the next rather than delivering it
     * twice. A refusal -- permissions, payload size, a full stream -- is thrown at
     * once: it would be refused identically again.
     *
     * Acks target the reply subject, so they can be resent on a rebuilt connection.
     *
     * @template T
     * @param \Closure(): T $publish
     * @param (\Closure(): bool)|null $reconnect
     * @return T
     */
    private function republishing(\Closure $publish, ?\Closure $reconnect = null, ?float $deadline = null): mixed
    {
        $reconnect ??= $this->reconnect(...);
        $deadline ??= microtime(true) + self::PUBLISH_RETRY_BUDGET;
        $republishes = 0;

        while (true) {
            try {
                return $publish();
            } catch (NoRespondersException $error) {
                // The server answered; no stream did. Nothing to rebuild, only to wait.
            } catch (ConnectionException|ProtocolException $error) {
                if (!$this->lostConnection($error) || !$reconnect()) {
                    throw $error;
                }
            }

            // The only way to another attempt: a republish is left, and it would start
            // inside the budget once its wait is over.
            $delay = self::PUBLISH_RETRY_DELAYS[$republishes++] ?? null;
            if ($delay === null || microtime(true) + $delay >= $deadline) {
                throw $error;
            }
            if ($delay > 0) {
                usleep((int) ($delay * 1_000_000));
            }
        }
    }

    /**
     * Whether a publish failed because its connection is gone, rather than because
     * the server refused the message. Only the first is worth republishing: a
     * permissions or payload-size error would be refused identically again.
     */
    private function lostConnection(ConnectionException|ProtocolException $error): bool
    {
        return $error instanceof ConnectionException
            || str_contains(strtolower($error->getMessage()), 'stale connection');
    }

    /** One attempt at the stream, waiting for its PubAck. */
    private function publishOnce(string $subject, string $data, string $id): PubAck
    {
        return $this->js()->publish(
            $subject,
            $data,
            headers: $this->contentTypeHeader(),
            msgId: $id,
        );
    }

    /**
     * Advertise which codec wrote the payload.
     *
     * A header rather than something in the envelope, so a consumer can read it
     * without first decoding the bytes it describes -- including one in another
     * language, and one reading the stream through a tool rather than this
     * library. {@see Codec\Compat} still sniffs on the way in: messages
     * published before this release carry no header at all, and the dead stream
     * keeps them indefinitely.
     *
     * A fresh instance per message: JetStream::publish() writes Nats-Msg-Id into
     * whatever Headers it is handed, so a shared one would carry another
     * message's id.
     */
    private function contentTypeHeader(): Headers
    {
        return new Headers()->set(self::CONTENT_TYPE, $this->codec->contentType());
    }

    /**
     * Owe a failure to the caller's reporter, if it gave one.
     *
     * Buffered rather than called here. The only caller is drainDeadLetters(), which
     * runs under the receive lock, and the reporter is the caller's code: one that
     * publishes a notification -- onto this very broker, plausibly -- would wait on a
     * lock its own call stack is holding. {@see self::flushReports()} hands these over
     * once receive() has let go.
     */
    private function report(\Throwable $error): void
    {
        if (!$this->onError instanceof \Closure) {
            return;
        }

        $this->deferred[] = $error;
    }

    /**
     * Hand over everything report() owes, off the lock.
     *
     * Never throws: a reporting hook that fails must not escalate into the failure it
     * was called to describe.
     */
    private function flushReports(): void
    {
        if ($this->deferred === [] || !$this->onError instanceof \Closure) {
            $this->deferred = [];

            return;
        }

        // Taken and cleared first, so a reporter that re-enters receive() cannot see
        // the same failure twice.
        $owed = $this->deferred;
        $this->deferred = [];

        foreach ($owed as $error) {
            try {
                ($this->onError)($error);
            } catch (\Throwable) {
            }
        }
    }

    /**
     * Publishes the stream collapsed as duplicates of an id it already held.
     *
     * Zero on a queue whose callers never retry. A number that climbs tracks
     * retries being absorbed; it climbing on a caller that does not retry means
     * ids are colliding, which is the failure mode of a messageId function that
     * is not as unique as its author believed.
     */
    public function duplicates(): int
    {
        return $this->duplicates;
    }

    /**
     * Match the Redis broker's message shape so Message round-trips identically.
     *
     * @param array<string, mixed> $payload
     * @return array<string, mixed>
     */
    private function envelope(Queue $queue, array $payload): array
    {
        return [
            'pid' => $this->messageId($payload),
            'queue' => $queue->name,
            'timestamp' => time(),
            'payload' => $payload,
        ];
    }

    /**
     * The message's identity: its pid, and its deduplication key on the wire.
     *
     * A random id per call dedupes a republish of the same envelope but not a
     * caller that retries publish() itself, because that mints a fresh one. A
     * caller who can name its work — an event id, a billing period, a document
     * id — supplies $messageId and gets its own retries deduplicated too.
     *
     * @param array<string, mixed> $payload
     */
    private function messageId(array $payload): string
    {
        if (!$this->messageId instanceof \Closure) {
            return uniqid('', true);
        }

        $id = ($this->messageId)($payload);

        // This value becomes a header, and Headers does not police what it is
        // given: a CRLF in it would end the header block early and inject
        // whatever follows into the frame. Rejecting it here keeps a
        // caller-supplied key from being able to forge protocol.
        if ($id === '' || preg_match('/[\r\n\x00]/', $id) === 1) {
            throw new \InvalidArgumentException('messageId must return a non-empty string free of CR, LF and NUL');
        }

        return $id;
    }

    public function receive(Queue $queue, int $timeout, int $n = 1): array
    {
        $messages = [];
        $this->receiveInto($queue, $timeout, $n, static function (Message $message) use (&$messages): void {
            $messages[] = $message;
        });
        return $messages;
    }

    public function receiveEach(Queue $queue, int $timeout, int $n, callable $onMessage): void
    {
        if (!$this->source instanceof \Closure) {
            // A shared socket cannot run commands until the receive lock is released.
            foreach ($this->receive($queue, $timeout, $n) as $message) {
                $onMessage($message);
            }
            return;
        }
        $this->receiveInto($queue, $timeout, $n, $onMessage);
    }

    /** @param callable(Message): void $onMessage */
    private function receiveInto(Queue $queue, int $timeout, int $n, callable $onMessage): void
    {
        try {
            $this->synchronize(function () use ($queue, $timeout, $n, $onMessage): void {
                $received = 0;
                $callbackFailed = false;
                $deliver = static function (Message $message) use ($onMessage, &$callbackFailed): void {
                    try {
                        $onMessage($message);
                    } catch (\Throwable $error) {
                        $callbackFailed = true;
                        throw $error;
                    }
                };
                try {
                    $this->pull($queue, $timeout, max(1, $n), $deliver, $received);
                } catch (ConnectionException|ProtocolException $error) {
                    /** @var bool $callbackFailed Updated by the receive callback. */
                    if ($callbackFailed) {
                        throw $error;
                    }
                    if ($received > 0) {
                        // Keep partial deliveries; a retry could exceed the reserved buffer.
                        $this->report($error);
                        return;
                    }
                    if (!$this->lostConnection($error) || !$this->reconnectReceive()) {
                        throw $error;
                    }
                    $this->pull($queue, $timeout, max(1, $n), $deliver, $received);
                }
            });
        } finally {
            $this->flushReports();
        }
    }

    /**
     * The body of receive(), on the connection lock.
     *
     * A separate command connection lets handlers acknowledge while a pull is pending.
     *
     * @param callable(Message): void $onMessage
     */
    private function pull(Queue $queue, int $timeout, int $max, callable $onMessage, int &$received): void
    {
        $this->ensure($queue);
        $key = $this->identity($queue);
        $this->served[$key] = $queue;

        // The fallback for the spare delivery dying too: JetStream then stops delivering
        // and emits this advisory, which drainDeadLetters() reads to move the message to
        // the dead stream. Only a fallback, because core advisories are ephemeral: one
        // emitted while no broker is subscribed is lost, and the message stays on the
        // work stream reading as neither pending nor in flight until reap() finds it.
        //
        // The queue group is what keeps this to one dead-letter copy: without it every
        // worker publishes its own copy of the exhausted message. But the server hands
        // each advisory to one member at random, so only a broker that drains it may
        // join. Subscribed here, on the first receive, rather than in provisioning,
        // which a publisher also runs and would join the group without ever reading it.
        //
        // Subscribed before this broker's first fetch, on the same connection. The
        // server processes a connection's protocol in order, so the subscription is in
        // place before any delivery this broker takes can exhaust. A reconnect clears
        // it with the socket, and the next receive takes it again.
        $this->advisories[$key] ??= $this->connection()->subscribe(
            self::ADVISORY_MAX_DELIVERIES . ".{$this->workStream($queue)}.*",
            queue: self::ADVISORY_GROUP,
        );
        $this->drainDeadLetters($queue, $key);

        $spare = $this->spareDelivery[$key] ?? null;
        $deliver = function (JetStreamMessage $jsMessage) use ($queue, $key, $onMessage, &$received, &$spare): void {
            $received++;
            // The server allows one delivery past maxDeliver (see provisionOnce()), and it
            // only reaches here when no attempt before it ended in reject() -- a worker
            // died holding each one. Dead-lettered on this delivery rather than by the
            // advisory, which nobody receives while no broker is subscribed.
            if ($spare !== null && $jsMessage->metadata()->numDelivered >= $spare) {
                // The consumer is shared: a broker with a larger maxDeliver may have
                // reprovisioned it since this one cached its spare. Parking on a stale
                // threshold would take attempts the server still allows, so re-read it.
                // If the read fails, the cached one stands: this may be the server's last
                // delivery, and a throw here would leave it, and every message behind it
                // in the batch, unacknowledged -- stranded, if no advisory is caught.
                try {
                    $spare = $this->spareDelivery[$key] = $this->spareOf($this->consumers[$key]->info(true)->config);
                } catch (\Throwable $error) {
                    $this->report($error);
                }
                if ($spare !== null && $jsMessage->metadata()->numDelivered >= $spare) {
                    $this->park($queue, $jsMessage, 'max deliveries exceeded');

                    return;
                }
            }

            Message::warnIfLarge($queue->name, \strlen($jsMessage->getData()));
            try {
                $data = $this->codec->decode($jsMessage->getData());
            } catch (\Throwable) {
                $data = null;
            }

            if (!\is_array($data) || !isset($data['pid'], $data['queue'], $data['timestamp'])) {
                // Parked rather than thrown: in a batch a throw here would leave
                // every message behind it unregistered and unacknowledged, each
                // burning an attempt and a maxAckPending slot for a full ackWait.
                $this->park($queue, $jsMessage, 'payload could not be decoded');

                return;
            }

            /** @var array{pid: string, queue: string, timestamp: int, payload: array<mixed>} $data */
            $receipt = $jsMessage->metadata()->streamSequence . '.' . $jsMessage->metadata()->numDelivered;
            $this->inFlight[$receipt] = $jsMessage;

            $onMessage(new Message($data)
                ->setReceipt($receipt)
                // JetStream counts deliveries from 1; expose it as the Redis-style attempt count.
                ->setAttempts(max(0, $jsMessage->metadata()->numDelivered - 1))
                ->setMaxAttempts($this->maxDeliver)
                ->setSequence($jsMessage->metadata()->streamSequence)
                ->setSize(\strlen($jsMessage->getData())));
        };

        // Hand the first message over immediately, then top up the same buffer.
        $this->consumers[$key]->fetchEach(1, $deliver, (float) $timeout);
        if ($received > 0 && $received < $max) {
            $this->consumers[$key]->fetchEach($max - $received, $deliver, 0.25, true);
        }
    }

    /**
     * Set aside a message no handler should see: one no codec on this worker can
     * read, or one past its last attempt.
     *
     * Straight to the dead stream and terminated, rather than NAK'd: every
     * redelivery would fail the same way, and unacknowledged it would hold a
     * maxAckPending slot for a full ackWait each time round. The bytes are
     * republished as they arrived, so whatever can read them still can.
     *
     * On the receive connection, because pull() is already holding its lock and
     * the two locks are never nested. Terminated only after the republish
     * returns: a failure there leaves the message unacknowledged, which costs a
     * redelivery and ends on the dead stream anyway, where dropping the ack
     * first would lose it outright.
     */
    private function park(Queue $queue, JetStreamMessage $jsMessage, string $reason): void
    {
        try {
            // The message's own Content-Type, not this codec's: the bytes go over
            // as they arrived, and what could not be read here is precisely what
            // this worker's codec does not write.
            $headers = new Headers();
            $contentType = $jsMessage->getHeaders()?->get(self::CONTENT_TYPE);
            if ($contentType !== null) {
                $headers->set(self::CONTENT_TYPE, $contentType);
            }

            $this->js()->publish($this->deadSubject($queue), $jsMessage->getData(), headers: $headers);
            $jsMessage->term($reason);
        } catch (\Throwable $error) {
            $this->report($error);
        }
    }

    /**
     * Return prefetched work without treating shutdown as a handler failure.
     *
     * Requeued as a new message rather than NAK'd. JetStream counts every NAK as a
     * delivery, so a NAK spends an attempt on work no handler ever saw: on a queue
     * with maxDeliver=1 the redelivery is the spare one and is dead-lettered on
     * arrival, which turned every rolling restart into dead letters for jobs that
     * never ran. A new message starts its count at zero.
     *
     * The bytes go back as they arrived, under an id of their own: the original's id
     * is its pid, which the work stream remembers for the duplicate window and would
     * collapse the requeue into. The id is derived from the stream sequence, so a
     * requeue retried after an ambiguous publish still stores one copy.
     *
     * Acknowledged only once the requeue is stored, so a failure between the two
     * leaves a duplicate, never a loss. Otherwise the message falls back to a NAK
     * after releaseDelay, which costs the attempt but keeps the work: when the
     * requeue is refused, and on a bounded stream that discards old messages, where
     * a requeue is accepted by evicting the oldest stored job -- another worker's,
     * silently.
     *
     * The requeue joins the back of the queue and is deliverable at once, so a worker
     * that is also stopping may fetch it and hand it back again. Each round costs a
     * publish, not an attempt. The stream's maxAge counts from the requeue.
     *
     * Never throws: a stopping worker has nowhere to handle it, and one message that
     * cannot be handed back must not keep the rest of the batch from it. Whatever is
     * neither requeued nor NAK'd is redelivered by the server after ackWait.
     */
    public function release(Queue $queue, Message ...$messages): void
    {
        // One budget for the whole batch, so a stopping worker is not held per message.
        $deadline = microtime(true) + self::PUBLISH_RETRY_BUDGET;

        try {
            $requeue = null;
            foreach ($messages as $message) {
                $pid = $message->getPid();
                $receipt = $message->getReceipt() ?? '';
                $jsMessage = $this->inFlight[$receipt] ?? null;
                if (!$jsMessage instanceof JetStreamMessage) {
                    continue;
                }
                unset($this->inFlight[$receipt]);

                // Budget spent: NAK the rest, which waits for no reply.
                $stored = false;
                if (microtime(true) < $deadline) {
                    try {
                        // Read from the server, not from this broker's arguments: a broker
                        // that adopted the stream did not choose its limits.
                        $requeue ??= $this->retryingCommand(function () use ($queue): bool {
                            $config = $this->commandsJs()->getStreamInfo($this->workStream($queue))->config;

                            return $config->discard === DiscardPolicy::New
                                || ($config->maxMsgs === -1 && $config->maxBytes === -1 && $config->maxMsgsPerSubject === -1);
                        }, $deadline);

                        if ($requeue) {
                            // The message's own Content-Type, as in park(): the bytes go back unread.
                            $headers = new Headers();
                            $contentType = $jsMessage->getHeaders()?->get(self::CONTENT_TYPE);
                            if ($contentType !== null) {
                                $headers->set(self::CONTENT_TYPE, $contentType);
                            }
                            $this->retryingCommand(fn (): PubAck => $this->commandsJs()->publish(
                                $this->workSubject($queue),
                                $jsMessage->getData(),
                                headers: $headers,
                                msgId: $pid . '.released.' . $jsMessage->metadata()->streamSequence,
                            ), $deadline);
                            $stored = true;
                            $this->retryingCommand(fn () => $this->onCommands($jsMessage)->ack(), $deadline);

                            continue;
                        }
                    } catch (\Throwable $error) {
                        $this->report($error);
                        if ($stored) {
                            // The copy is safe; a NAK now would queue the job twice.
                            continue;
                        }
                    }
                }

                try {
                    $this->retryingCommand(fn () => $this->onCommands($jsMessage)->nak($this->releaseDelay > 0 ? $this->releaseDelay : null), $deadline);
                } catch (\Throwable $error) {
                    $this->report($error);
                }
            }
        } catch (\Throwable $error) {
            $this->report($error);
        } finally {
            // A stopping worker may never receive() again, so what went wrong is handed
            // over here rather than left for the next receive to flush.
            $this->flushReports();
        }
    }

    /**
     * Tell the server the handler is still working on this message.
     *
     * ackWait is a deadline, not a hint: when it passes with no ack the server
     * assumes the worker died and redelivers, so without this it is a hard
     * ceiling on how long a job may take. A job that runs past it is not merely
     * retried later — the redelivery is concurrent with the first attempt still
     * running, which for anything with a side effect means doing it twice at
     * once. Every extension buys another ackWait.
     *
     * Silent for a message that is no longer in flight: a handler racing its own
     * completion must not turn into an error on a job that already finished.
     */
    public function extend(Queue $queue, Message ...$messages): void
    {
        $deadline = microtime(true) + self::PUBLISH_RETRY_BUDGET;
        foreach ($messages as $message) {
            $jsMessage = $this->inFlight[$message->getReceipt() ?? ''] ?? null;
            if ($jsMessage instanceof JetStreamMessage) {
                $this->retryingCommand(fn () => $this->onCommands($jsMessage)->inProgress(), $deadline);
            }
        }
    }

    /**
     * How often {@see self::extend()} should be called while a handler runs.
     *
     * A third of ackWait, so two consecutive extensions can be lost — to a
     * scheduling delay, or a hiccup on the socket — before the server gives up
     * on the message and redelivers it.
     */
    public function extendInterval(): float
    {
        return max(0.1, $this->ackWait / 3);
    }

    /**
     * Rebuild this broker's connections in place.
     *
     * Pool::recover() probes a failed resource for reset()/reconnect() and
     * destroys it when it finds neither, which meant a single failed lease
     * threw away the whole broker — its provisioning cache, its consumer
     * handles and its advisory subscriptions — and rebuilt them on next use.
     * Recovering in place keeps the slot.
     *
     * Everything derived from the old sockets is dropped rather than reused:
     * consumer handles and subscriptions belong to the connection that created
     * them. In-flight deliveries are kept: every ack goes out on the current
     * commands connection, so a handler still running can still acknowledge.
     */
    public function reconnect(): bool
    {
        try {
            $this->close();
        } catch (\Throwable) {
            // Already gone. The point is to stop using it, not to close it well.
        }

        // A broker handed a live Connection has nothing to rebuild from: that
        // socket is the only one it will ever have, and clearing the caches
        // would just make the next call reach for it again, now closed. Saying
        // so lets Pool::recover() destroy the resource and construct a fresh
        // one, which is the only way back for this shape.
        if (!$this->source instanceof \Closure) {
            return false;
        }

        $this->connection = null;
        $this->js = null;
        $this->commandsConnection = null;
        $this->commandsJs = null;
        $this->commandsConsumers = [];
        $this->consumers = [];
        $this->advisories = [];
        $this->spareDelivery = [];
        $this->provisioned = [];

        return true;
    }

    /**
     * Rebuild only the receive connection. The commands connection may be mid-ack
     * under a lock this path does not hold; command() rebuilds it if it fails.
     */
    private function reconnectReceive(): bool
    {
        // One socket serves both roles here; rebuilding it is reconnect()'s job.
        if (!$this->source instanceof \Closure) {
            return false;
        }

        try {
            $this->connection?->close();
        } catch (\Throwable) {
            // Already gone.
        }

        $this->connection = null;
        $this->js = null;
        $this->consumers = [];
        $this->advisories = [];
        $this->spareDelivery = [];
        $this->provisioned = [];

        return true;
    }

    /**
     * Run a command with republishing()'s retries, locking per attempt so a backoff blocks nothing else.
     *
     * @template T
     * @param \Closure(): T $command
     * @return T
     */
    private function retryingCommand(\Closure $command, ?float $deadline = null): mixed
    {
        return $this->republishing(
            fn (): mixed => $this->command($command),
            fn (): bool => $this->command($this->reconnectCommands(...)),
            $deadline,
        );
    }

    /** Rebuild only the commands connection, under its lock. */
    private function reconnectCommands(): bool
    {
        // One socket serves both roles here; rebuilding it is reconnect()'s job.
        if (!$this->source instanceof \Closure) {
            return false;
        }

        try {
            $this->commandsConnection?->close();
        } catch (\Throwable) {
            // Already gone.
        }

        $this->commandsConnection = null;
        $this->commandsJs = null;
        $this->commandsConsumers = [];

        return true;
    }

    private ?\Utopia\Queue\Internal\Buffer $acknowledgements = null;

    public function commit(Queue $queue, Message $message): void
    {
        $receipt = $message->getReceipt() ?? '';
        $jsMessage = $this->inFlight[$receipt] ?? null;
        if (!$jsMessage instanceof JetStreamMessage) {
            return;
        }

        // Dropped however the ack ends. The map records that this instance owes
        // an ack for the message, not that one succeeded, and ackSync() is a
        // request-reply that throws on a transient failure. Nothing else would
        // clear the entry: reject() is the only other place that unsets, and
        // Adapter::runPhases() deliberately does not reject after a commit
        // failure -- the work is done, so a NAK there is a guaranteed duplicate.
        // Left behind, the entry has no owner and pins a JetStreamMessage for
        // the life of the worker, one per failed ack.
        try {
            $this->acknowledgements ??= new \Utopia\Queue\Internal\Buffer(function (array $messages, callable $resolved): void {
                $this->retryingCommand(function () use (&$messages, $resolved): void {
                    $indexes = array_keys($messages);
                    /** @var list<JetStreamMessage> $pending */
                    $pending = array_values($messages);
                    $failed = [];
                    $this->commandsJs()->ackBatch($pending, static function (int $index, ?\Throwable $error) use ($indexes, $resolved, &$failed): void {
                        if ($error instanceof \Throwable) {
                            $failed[$indexes[$index]] = $error;
                        } else {
                            $resolved($indexes[$index], true);
                        }
                    });
                    // Only the unconfirmed acks are sent again.
                    $messages = array_intersect_key($messages, $failed);
                    if ($failed !== []) {
                        throw array_first($failed);
                    }
                });
            });
            $this->acknowledgements->request($jsMessage);
        } finally {
            unset($this->inFlight[$receipt]);
        }
    }

    public function reject(Queue $queue, Message $message): void
    {
        $pid = $message->getPid();
        $receipt = $message->getReceipt() ?? '';
        $jsMessage = $this->inFlight[$receipt] ?? null;
        if (!$jsMessage instanceof JetStreamMessage) {
            return;
        }
        unset($this->inFlight[$receipt]);

        $numDelivered = $jsMessage->metadata()->numDelivered;

        // Read up front: the verdict belongs to this delivery.
        $terminal = $message->isTerminal();

        // One budget for the dead-letter copy and the term together.
        $deadline = microtime(true) + self::PUBLISH_RETRY_BUDGET;

        if ($terminal || $numDelivered >= $this->maxDeliver) {
            // Exhausted or terminal: park on the dead stream and term it. A NAK would
            // hold a maxAckPending slot for its whole backoff.
            $metadata = $jsMessage->metadata();
            $this->retryingCommand(fn () => $this->deadLetter(
                $this->commandsJs(),
                $queue,
                $pid . '.dead.' . $metadata->streamSequence,
                $metadata->streamSequence,
                $metadata->timestamp,
                $jsMessage->getData(),
            ), $deadline);
            $this->retryingCommand(fn () => $this->onCommands($jsMessage)->term($terminal ? 'permanent failure' : 'max deliveries exceeded'), $deadline);

            return;
        }

        // Redeliver later (AckWait/NAK); a crashed worker is reclaimed the same way.
        $this->retryingCommand(fn () => $this->onCommands($jsMessage)->nak($this->backoffFor($numDelivered)), $deadline);
    }

    /**
     * The delay this attempt's NAK should carry, from the tier backoff.
     *
     * A bare nak() redelivers immediately, so the backoff array governed only
     * the per-attempt ack timer and never the rescheduling — a permanently
     * failing job burned its whole maxDeliver budget in a tight loop instead of
     * spreading over the window the backoff describes, and reached the dead
     * letter in seconds rather than minutes.
     *
     * Attempts are 1-based and the last entry repeats, matching how JetStream
     * reads the same array for its own timer, so the two agree on every attempt.
     */
    private function backoffFor(int $numDelivered): ?float
    {
        if ($this->backoff === null) {
            return null;
        }

        return $this->backoff[min(max($numDelivered, 1), \count($this->backoff)) - 1];
    }

    /**
     * Re-drive dead-lettered messages back onto the work queue, up to $limit.
     *
     * A null $limit means every message on the dead stream when the sweep starts, as
     * Broker\Redis::retry() reads it. The bound is taken from the retry consumer's
     * pending count up front rather than looping until the stream is empty: a message
     * re-driven by this sweep can fail again and land back on the dead stream before
     * the sweep ends, and must not be picked up a second time by the same run.
     *
     * $maxAttempts and $newerThan exist only for signature compatibility with
     * Broker\Redis::retry() (cloud calls it with them); they are not applied here.
     * In the JetStream model attempts are capped server-side by maxDeliver before a
     * message reaches the dead stream, so there is nothing left to gate on re-drive.
     *
     * Takes the connection lock for the whole sweep rather than per message: this is a
     * maintenance call, made against a publisher or maintenance broker, not one whose
     * consume loop is running — so there is no ack on the other side of it to starve.
     *
     * This is the call that motivates {@see Provisioning::Require}. ensure() below is
     * the broker's own configuration reaching a queue it does not own: a maintenance
     * task built with different knobs rewrites the work stream's replica count, the dead
     * stream's TTL and the worker consumers' ack settings just by re-driving. Construct
     * the broker with Provisioning::Require and ensure() adopts instead, so the sweep
     * moves messages and changes nothing else.
     */
    public function retry(Queue $queue, ?int $limit = null, ?int $maxAttempts = null, ?int $newerThan = null): void
    {
        $this->synchronize(function () use ($queue, $limit): void {
            $this->ensure($queue);

            // Created in both modes on purpose: this durable reads the dead stream and
            // carries none of the settings a running fleet depends on, so requiring it
            // to pre-exist would only mean refusing the first re-drive of every queue.
            // Unfiltered: the stream holds only dead letters, under the shared subject
            // older releases wrote and the per-message ones deadLetter() writes.
            $consumer = $this->js()->createConsumer($this->deadStream($queue), new ConsumerConfig(
                durableName: self::CONSUMER_RETRY,
                ackPolicy: AckPolicy::Explicit,
                ackWait: $this->ackWait,
            ));

            $remaining = $limit ?? $consumer->info(true)->numPending;
            $failure = null;
            while ($remaining > 0) {
                $jsMessage = $consumer->next(1.0);
                if (!$jsMessage instanceof JetStreamMessage) {
                    break;
                }
                $remaining--;

                try {
                    $this->deleteOriginal($queue, $jsMessage);
                } catch (JetStreamException $e) {
                    // Left unacknowledged on the dead stream, for a later retry once
                    // the work stream lets go of the original.
                    $failure ??= $e;

                    continue;
                }

                // Re-drive onto the work queue, then remove it from the dead stream.
                $this->js()->publish($this->workSubject($queue), $jsMessage->getData());
                $jsMessage->ackSync();
            }

            if ($failure !== null) {
                throw $failure;
            }
        });
    }

    /**
     * Delete the work-stream message a dead letter was copied from, if it is still there.
     *
     * Only a copy whose delete from the work stream failed leaves the original behind.
     * Re-driving it then, and removing the dead copy, would free its dead-letter subject
     * for the next reap to copy the original again, and the job would run twice. So the
     * original goes first, and a dead letter whose original cannot be deleted stays.
     * Matched on when it was stored as well as its sequence, because a recreated work
     * stream reuses sequences, and a message stored there since is not the original.
     */
    private function deleteOriginal(Queue $queue, JetStreamMessage $dead): void
    {
        $sequence = $dead->getHeaders()?->get(self::WORK_SEQUENCE);
        $time = $dead->getHeaders()?->get(self::WORK_TIME);
        if ($sequence === null || $time === null) {
            return; // stored by a release before the headers, or parked: no original kept
        }

        try {
            $stored = $this->js()->getMessage($this->workStream($queue), (int) $sequence);
            if ($stored->time !== null && $this->nanoseconds($stored->time) === $time) {
                $this->js()->deleteMessage($this->workStream($queue), $stored->sequence);
            }
        } catch (JetStreamException $e) {
            if ($e->apiError?->code !== 404) {
                throw $e;
            }
        }
    }

    /**
     * Move messages the work consumer has given up on, but nothing dead-lettered, to the
     * dead stream. Returns how many it moved.
     *
     * AckWait redelivery reclaims a message whose worker died, so in-flight work needs
     * no reaping. What it misses is a message past its last delivery: the server stops
     * delivering it, the next acknowledgement moves the consumer's ack floor past it,
     * and only the max-deliveries advisory says so. Core NATS keeps no advisory nobody is subscribed
     * to -- a fleet scaled to zero, or a consumer adopted without a spare delivery -- so
     * the message stays on the work stream, behind the floor, for good.
     *
     * The floor is what this reads instead. On a work-queue stream an acknowledged
     * message is deleted, so anything still stored at or below the consumer's ack floor
     * was neither acknowledged nor is it pending: the server will never deliver it
     * again. A message above the floor -- in flight, waiting on a NAK backoff, or not yet
     * delivered -- is never touched.
     *
     * The floor passes a message as it is acknowledged and the stream deletes it a
     * moment later, so one read cannot tell an exhausted message from one on its way
     * out. Only a floor read at least $strandedAfter ago is swept, and a broker's first
     * call only takes that reading: it moves nothing. A consumer recreated in between has
     * a floor of its own, so its first reading is taken afresh, the same way.
     *
     * Safe to run from every replica at once: each copy goes to the subject reject() gives
     * a dead letter, which the dead stream fills only once, and a delete that finds the
     * message gone means another broker finished it first. Runs on the commands connection, one
     * request per lock, so the consume loop and its acknowledgements are not held up.
     *
     * $olderThan, $maxAttempts and $newerThan exist only for signature compatibility
     * with Broker\Redis::reap(); the floor already says a message is out of attempts.
     */
    public function reap(Queue $queue, int $olderThan = 90000, ?int $limit = null, ?int $maxAttempts = null, ?int $newerThan = null): int
    {
        $key = $this->identity($queue);
        $stream = $this->workStream($queue);
        $now = microtime(true);

        $previous = $this->floors[$key] ?? null;
        if ($previous !== null && $now - $previous['at'] < $this->strandedAfter) {
            return 0;
        }

        try {
            $info = $this->command(fn (): ConsumerInfo => $this->commandsConsumer($stream)->info(true));
        } catch (JetStreamException $e) {
            if ($e->apiError?->code === 404) {
                unset($this->floors[$key]);

                return 0; // not provisioned yet, or the consumer was removed: nothing it gave up on
            }
            throw $e;
        }

        $this->floors[$key] = ['floor' => $info->ackFloor->streamSeq, 'at' => $now, 'created' => $info->created];
        if ($previous === null || $previous['created'] !== $info->created) {
            return 0;
        }

        $settled = $previous['floor'];
        $moved = 0;
        $last = 0;
        while ($limit === null || $moved < $limit) {
            $state = $this->command(fn (): StreamState => $this->commandsJs()->getStreamInfo($stream)->state);
            // A sequence already handled means the delete has not landed in the stream's
            // state yet; the next sweep picks up from there.
            if ($state->messages === 0 || $state->firstSeq > $settled || $state->firstSeq <= $last) {
                break;
            }
            $last = $state->firstSeq;

            try {
                $stored = $this->command(fn (): StreamMessage => $this->commandsJs()->getMessage($stream, $state->firstSeq));
            } catch (JetStreamException $e) {
                if ($e->apiError?->code === 404) {
                    continue; // removed since the state was read
                }
                throw $e;
            }

            $this->command(fn () => $this->bury($this->commandsJs(), $queue, $stored));
            $moved++;
        }

        return $moved;
    }

    /**
     * Queue depth, read on the commands connection under its lock, so it is safe to
     * call from a telemetry or health coroutine while another coroutine is in receive()
     * on this same broker.
     *
     * This used to need a third connection of its own, because nothing serialised the
     * socket and a depth read from the telemetry coroutine could land on top of the
     * consume loop's fetch. The commands connection already carries traffic from
     * arbitrary coroutines behind a lock, which is the same guarantee for one fewer
     * socket -- and the guarantee is now enforced rather than documented.
     *
     * Still a passive observer: it does NOT provision (ensure()) or drain dead letters
     * -- the consume loop owns those -- and reports 0 for a queue whose streams do not
     * exist yet, matching Broker\Redis's empty-list semantics.
     */
    public function getQueueSize(Queue $queue, bool $failedJobs = false): int
    {
        if ($failedJobs) {
            return $this->getFailedCount($queue);
        }

        $stream = $this->workStream($queue);

        return $this->count(fn (): int => $this->commandsConsumer($stream)->info(true)->numPending);
    }

    /**
     * The first message past what the consumer has delivered is the oldest still waiting. One that cannot be read,
     * or that was removed since the consumer was read, reads as 0.
     */
    public function getQueueAge(Queue $queue): int
    {
        $stream = $this->workStream($queue);

        return $this->count(function () use ($stream): int {
            $info = $this->commandsConsumer($stream)->info(true);
            if ($info->numPending === 0) {
                return 0;
            }

            $stored = $this->commandsJs()->getMessage($stream, $info->delivered->streamSeq + 1);

            try {
                $envelope = $this->codec->decode($stored->data);
            } catch (\Throwable) {
                return 0;
            }

            return \is_array($envelope) && \is_numeric($envelope['timestamp'] ?? null) ? \max(0, \time() - (int) $envelope['timestamp']) : 0;
        });
    }

    /**
     * The dead stream, which is where every failure this broker keeps ends up: a
     * terminal reject and an exhausted one are copied to the same place.
     */
    public function getFailedCount(Queue $queue): int
    {
        return $this->count(fn (): int => $this->commandsJs()->getStreamInfo($this->deadStream($queue))->state->messages);
    }

    /**
     * A read of JetStream state, answering 0 for what is not provisioned yet.
     *
     * @param callable(): int $read
     */
    private function count(callable $read): int
    {
        return $this->command(function () use ($read): int {
            try {
                return $read();
            } catch (JetStreamException $e) {
                if ($e->apiError?->code === 404) {
                    return 0; // stream/consumer not provisioned yet — nothing enqueued
                }
                throw $e;
            }
        });
    }

    /**
     * The consumer's in-flight ceiling, so a worker can be refused a coroutine cap
     * this queue cannot deliver into. See {@see Bounded}.
     */
    public function inFlightCeiling(): ?int
    {
        return $this->maxAckPending;
    }

    /**
     * Upkeep for a consuming broker, called by the adapter's maintenance clock.
     *
     * Only the acknowledgement connection. The consume loop reads the receive
     * connection on every fetch, but acks are the only traffic on the other one,
     * so on a quiet queue it goes unread past the server's ping deadline and the
     * next commit() fails after the work is done -- a guaranteed redelivery.
     * Without this method the adapter skipped the broker entirely: it sweeps
     * consumers through maintain(), and this broker only had tick().
     *
     * Then {@see self::reap()} for every queue this broker has received from, which is
     * what moves a message the consumer gave up on while no advisory was caught.
     */
    public function maintain(): void
    {
        // Neither a failed tick nor one queue failing may leave the other queues'
        // stranded messages where they are; the first failure is raised once they are
        // swept, for the adapter's error callback. A tick that could not reconnect
        // leaves the connection disconnected, and command() drops it, so the reaps
        // below run on a freshly built one rather than failing on the same corpse.
        // Not every client's tick notices a socket the server closed, though, so a
        // reap can still be the first to find out; see reapOnLiveConnection().
        $failure = null;

        if ($this->commandsConnection instanceof NatsConnection && $this->commandsConnection !== $this->connection) {
            $commands = $this->commandsConnection;
            try {
                $this->command(fn () => $commands->tick());
            } catch (\Throwable $error) {
                $failure = $error;
            }
        }

        foreach ($this->served as $queue) {
            try {
                $this->reapOnLiveConnection($queue, $failure);
            } catch (\Throwable $error) {
                $failure ??= $error;
            }
        }

        if ($failure !== null) {
            throw $failure;
        }
    }

    /**
     * Reap, and reap once more on a rebuilt commands connection if the first pass found
     * that connection gone.
     *
     * utopia-php/nats up to 1.6.0 ticks a quiet connection without reading it, so it
     * still reads as connected after the server has closed the socket under it: the
     * tick passes, and the reap's first request is what meets the closed socket. Left
     * at that, every queue's stranded messages wait for the next maintenance tick.
     *
     * Retrying is safe: every read in reap() is idempotent, a reading is only recorded
     * once the consumer info has come back, and bury() is safe to repeat (see reap()).
     * The lost connection is still reported, through $failure, so the adapter hears of it.
     */
    private function reapOnLiveConnection(Queue $queue, ?\Throwable &$failure): void
    {
        try {
            $this->reap($queue, limit: self::REAP_LIMIT);

            return;
        } catch (ConnectionException|ProtocolException $error) {
            if (!$this->lostConnection($error) || !$this->command($this->reconnectCommands(...))) {
                throw $error;
            }
            $failure ??= $error;
        }

        $this->reap($queue, limit: self::REAP_LIMIT);
    }

    /**
     * Keep this broker's connections alive while nothing is using them.
     *
     * NATS pings every 120s and closes after two go unanswered, and the client
     * keepalive only runs while a caller is inside a call — so a broker parked
     * in a publisher pool between publishes is reaped on a timer nobody is
     * watching, and the next publish writes into a dead socket.
     *
     * Named tick() rather than maintain() on purpose: this reads the socket, where
     * {@see Pool::maintain()} sweeps only idle resources. Each connection is ticked
     * under its own lock, so unlike the pre-split version this is safe to call while a
     * consume loop is running -- the receive tick simply waits for the fetch in front
     * of it.
     */
    public function tick(): void
    {
        if ($this->connection instanceof NatsConnection) {
            // Bound to a local: the closure must tick the connection this check passed
            // on, not whatever the property holds by the time the lock is granted.
            $receive = $this->connection;
            $this->synchronize(fn () => $receive->tick());
        }

        // Only when it is a distinct socket; a publisher-only broker reuses one, and
        // ticking it twice under two locks would be the one call that deadlocks.
        if ($this->commandsConnection instanceof NatsConnection && $this->commandsConnection !== $this->connection) {
            $commands = $this->commandsConnection;
            $this->command(fn () => $commands->tick());
        }
    }

    /**
     * Provision this queue's streams and work consumer now, without publishing or
     * receiving anything.
     *
     * Otherwise the first publish() or receive() does it, and until one happens the
     * queue does not exist for anything watching it from outside. That is the normal
     * state of a worker that scales from zero: no pod runs to receive, so the work
     * consumer is created only by the first enqueue, and a KEDA nats-jetstream trigger
     * pointed at it reports "consumer not found" until then. Called from a deploy step,
     * this creates the queue with the configuration its own producer and consumer
     * would write, before the trigger first looks.
     *
     * Under {@see Provisioning::Require} it writes nothing and refuses a queue that is
     * not provisioned, so the same call checks a queue instead of creating it.
     */
    public function provision(Queue $queue): void
    {
        $this->synchronize(fn () => $this->ensure($queue));
    }

    public function close(): void
    {
        $this->connection?->close();

        // Only when it is a distinct socket; a publisher-only broker reuses one.
        // Deliberately off both locks: shutdown must not depend on acquiring a lock a
        // hung caller might still be holding.
        if ($this->commandsConnection instanceof NatsConnection && $this->commandsConnection !== $this->connection) {
            $this->commandsConnection->close();
        }
    }

    /**
     * Idempotently provision the work + dead streams and the durable consumers.
     *
     * Retried, because concurrent *first* provisioning of a replicated stream does not
     * degrade gracefully. Measured against a 3-node JetStream cluster, creating a fresh
     * R3 stream and its two durable consumers takes ~290ms from a single process and
     * succeeds every time; two processes doing it at once both exceed the client's 5s
     * request timeout and neither completes. It is a cliff rather than a slope -- eight
     * concurrent cold starts landed 0-1 successes. The server logs show why: the
     * competing CREATEs drive the stream and consumer RAFT groups into repeated leader
     * elections, which continue for minutes after the callers have given up.
     *
     * The retry works because the state that makes an attempt expensive does not survive
     * it. Once any one process wins, the stream and consumers exist, and JetStream
     * answers a repeat CREATE for an identical config without another election -- eight
     * concurrent processes against an existing stream provision in 19-34ms with no
     * election at all. So a later attempt is not a rerun of the same race.
     *
     * This path is the first pod that ever touches a queue, not a scale-up: a KEDA 0->N
     * expansion runs against a stream that already exists and is the cheap case above --
     * provided something created it first, which for a queue that scales from zero is
     * {@see self::provision()}.
     *
     * Reading the current config first, to skip a no-op write, was tried and made this
     * worse: the extra round trips spend the same 5s budget, taking 8 concurrent cold
     * starts from 8/8 down to 7/8.
     */
    private function ensure(Queue $queue): void
    {
        $key = $this->identity($queue);
        if (isset($this->provisioned[$key])) {
            return;
        }

        if ($this->provisioning === Provisioning::Require) {
            $this->adopt($queue, $key);

            return;
        }

        $attempt = 0;
        while (true) {
            try {
                $this->provisionOnce($queue, $key);

                return;
            } catch (TimeoutException $e) {
                if (++$attempt >= self::PROVISION_ATTEMPTS) {
                    throw $e;
                }

                // Full jitter over an exponentially growing window, so processes that
                // collided once are not released together to collide again.
                usleep(random_int(0, self::PROVISION_BACKOFF_US << ($attempt - 1)));
            }
        }
    }

    /** One provisioning attempt. See ensure() for why this is retried. */
    private function provisionOnce(Queue $queue, string $key): void
    {
        $this->guardStreamName($queue, $key);

        // An explicit maxAge states the TTL where producer and consumer read the same
        // value; the jobTtl derivation is per-queue-object, so the two sides agree only
        // as long as both construct the Queue the same way.
        $maxAge = $this->maxAge ?? ($queue->jobTtl > 0 ? (float) $queue->jobTtl : null);

        // JetStream refuses a stream whose duplicate window outlives its max
        // age, and it is right to: an id cannot be recognised as a duplicate of
        // a message the stream has already discarded. So a queue with a jobTtl
        // shorter than the configured window gets the shorter of the two, and
        // its deduplication reaches exactly as far back as its messages do.
        $duplicateWindow = $maxAge === null
            ? $this->duplicateWindow
            : min($this->duplicateWindow, $maxAge);

        $this->js()->createOrUpdateStream(new StreamConfig(
            name: $this->workStream($queue),
            subjects: [$this->workSubject($queue)],
            description: $key,
            retention: RetentionPolicy::WorkQueue,
            maxMsgs: $this->maxMsgs,
            maxBytes: $this->maxBytes,
            maxMsgSize: $this->maxMsgSize,
            maxAge: $maxAge,
            storage: $this->storage,
            replicas: $this->replicas,
            discard: $this->discard,
            // Without this the stream keeps no memory of message ids, so
            // Nats-Msg-Id is carried on the wire and then ignored, and a
            // retried publish is stored as a second message.
            duplicateWindow: $duplicateWindow,
            metadata: [self::METADATA_IDENTITY => $key],
        ));

        $this->js()->createOrUpdateStream(new StreamConfig(
            name: $this->deadStream($queue),
            // The shared subject still holds dead letters from releases before
            // deadLetter() gave each its own, and park() writes there.
            subjects: [$this->deadSubject($queue), $this->deadSubject($queue) . '.>'],
            description: $key,
            retention: RetentionPolicy::WorkQueue,
            // Size limits are the work stream's backpressure and do not belong on a
            // stream nobody publishes work to -- but maxMsgSize is mirrored: a message
            // the work stream accepted has to be storable as a dead letter, or it is
            // lost at exactly the point an operator would go looking for it.
            maxMsgSize: $this->maxMsgSize,
            maxAge: $this->deadMaxAge,
            storage: $this->storage,
            replicas: $this->replicas,
            metadata: [self::METADATA_IDENTITY => $key],
        ));

        $this->consumers[$key] = $this->js()->createConsumer($this->workStream($queue), new ConsumerConfig(
            durableName: self::CONSUMER_WORK,
            ackPolicy: AckPolicy::Explicit,
            ackWait: $this->ackWait,
            // One more than the broker's own budget. reject() dead-letters on the
            // maxDeliver-th failure itself; the spare delivery is for the message whose
            // every attempt died unacknowledged, which pull() dead-letters on arrival.
            // At exactly maxDeliver the server would retire it silently instead, left
            // on the work stream where nothing delivers or counts it.
            maxDeliver: $this->maxDeliver + 1,
            filterSubject: $this->workSubject($queue),
            maxWaiting: $this->maxWaiting,
            maxAckPending: $this->maxAckPending,
            inactiveThreshold: $this->inactiveThreshold,
            metadata: [self::METADATA_SPARE_DELIVERY => '1'],
            backoff: $this->backoff,
        ));

        // The max-deliveries advisory is subscribed by pull(), not here: provisioning
        // also runs on a publisher's first publish, and a publisher never drains it.

        $this->spareDelivery[$key] = $this->maxDeliver + 1;
        $this->provisioned[$key] = true;
    }

    /**
     * Take up a queue that is already provisioned, without sending any configuration.
     *
     * The counterpart to provisionOnce() under {@see Provisioning::Require}: the streams and
     * the two worker consumers must exist, and this broker's own settings are never
     * written to them. That is the whole guarantee — a maintenance process built with a
     * different ackWait, replica count or dead-letter TTL can use the queue without
     * restyling it underneath the fleet that owns it.
     *
     * Refusing is the point of the absent case. A queue that has never been provisioned
     * has no configuration to inherit, and creating one here from a process that does not
     * own the queue is exactly the side effect this mode exists to remove.
     */
    private function adopt(Queue $queue, string $key): void
    {
        // Read-only: the length limit and the cross-queue ownership check both hold
        // here, and neither sends configuration.
        $this->guardStreamName($queue, $key);

        foreach ([$this->workStream($queue), $this->deadStream($queue)] as $stream) {
            try {
                $this->js()->getStreamInfo($stream);
            } catch (JetStreamException $e) {
                if ($e->apiError?->code === 404) {
                    throw new \RuntimeException("NATS stream \"{$stream}\" is not provisioned; queue \"{$queue->name}\" must be created by its own producer or consumer before this broker can use it.", $e->getCode(), $e);
                }
                throw $e;
            }
        }

        $this->consumers[$key] = $this->adoptConsumer($queue, self::CONSUMER_WORK);

        // The owner's spare delivery, not this broker's: it exists only if the owner
        // provisioned one, which it marks in the consumer's metadata. A consumer from
        // before the spare was introduced allows none, and nothing here may change that,
        // so it is reported instead -- a message it exhausts while no broker is
        // subscribed stays on the work stream until its owner reprovisions.
        $config = $this->consumers[$key]->info()->config;
        $this->spareDelivery[$key] = $this->spareOf($config);
        $allowed = $config->maxDeliver ?? -1;
        if ($this->spareDelivery[$key] === null && $allowed >= 1) {
            $this->report(new \RuntimeException('NATS consumer "' . self::CONSUMER_WORK . "\" on stream \"{$this->workStream($queue)}\" allows no delivery past max_deliver {$allowed}, so a message exhausted while no broker is subscribed is left on the work stream; reprovision it from the queue's owner."));
        }

        $this->provisioned[$key] = true;
    }

    /**
     * The delivery a work consumer's configuration spares for dead-lettering: its last,
     * when the metadata marks one past maxDeliver; null when it spares none. A limit
     * below 1 is unlimited, so nothing ever exhausts it.
     */
    private function spareOf(ConsumerConfig $config): ?int
    {
        $allowed = $config->maxDeliver ?? -1;

        return isset($config->metadata[self::METADATA_SPARE_DELIVERY]) && $allowed >= 1 ? $allowed : null;
    }

    /** Resolve an existing durable consumer, refusing rather than creating it. */
    private function adoptConsumer(Queue $queue, string $durable): NatsConsumer
    {
        $stream = $this->workStream($queue);

        try {
            return $this->js()->getConsumer($stream, $durable);
        } catch (JetStreamException $e) {
            if ($e->apiError?->code === 404) {
                throw new \RuntimeException("NATS consumer \"{$durable}\" on stream \"{$stream}\" is not provisioned; queue \"{$queue->name}\" must be created by its own producer or consumer before this broker can use it.", $e->getCode(), $e);
            }
            throw $e;
        }
    }

    /**
     * Reject a stream name that would overflow JetStream's limit, or that a different
     * queue identity already owns. The owner is recorded in the stream's metadata and
     * checked against server state, so a collision between separate broker instances or
     * processes is caught, not just within one instance's memory. This is a loud
     * backstop for the run-one-namespace-per-account contract, not a concurrency lock:
     * two colliding names provisioned at the very same instant can still both create
     * the (identical) stream before either sees the other.
     *
     * @return string|null The identity that owns the stream, or null when it is absent
     */
    private function guardStreamName(Queue $queue, string $identity): ?string
    {
        // The dead stream (work name + suffix) is the longest, so if it fits, both do.
        // Fixed-width names never overflow, but a long queue name can -- fail clearly
        // rather than letting JetStream reject the create with an opaque error.
        $longest = $this->deadStream($queue);
        if (\strlen($longest) > self::MAX_STREAM_NAME) {
            throw new \RuntimeException("NATS stream name \"{$longest}\" exceeds JetStream's " . self::MAX_STREAM_NAME . '-byte limit; shorten queue "' . $queue->name . '".');
        }

        $stream = $this->workStream($queue);
        try {
            $owner = ($this->js()->getStreamInfo($stream)->config->metadata ?? [])[self::METADATA_IDENTITY] ?? null;
        } catch (JetStreamException $e) {
            if ($e->apiError?->code !== 404) {
                throw $e; // a real JetStream error, not "stream absent" -- don't mask it
            }
            $owner = null; // stream not provisioned yet
        }
        if ($owner !== null && $owner !== $identity) {
            throw new \RuntimeException("NATS stream \"{$stream}\" already belongs to queue \"{$owner}\", not \"{$identity}\"; rename one queue.");
        }

        return $owner;
    }

    /** Move messages that exhausted maxDeliver (per the advisory) onto the dead stream. */
    private function drainDeadLetters(Queue $queue, string $key): void
    {
        $advisory = $this->advisories[$key] ?? null;
        if (!$advisory instanceof \Utopia\NATS\Subscription) {
            return;
        }

        while (($event = $advisory->nextMessage(0.0)) instanceof \Utopia\NATS\Message) {
            $decoded = json_decode($event->data, true);
            $seq = \is_array($decoded) ? ($decoded['stream_seq'] ?? null) : null;
            if (!\is_int($seq)) {
                continue;
            }

            try {
                $this->bury($this->js(), $queue, $this->js()->getMessage($this->workStream($queue), $seq));
            } catch (\Throwable $error) {
                // Usually benign — the message was acked, deleted or claimed by
                // another worker between the advisory and this read. But a real
                // failure here loses the dead letter outright: the message is
                // past maxDeliver, so nothing will deliver it again, and if it
                // never reaches the dead stream there is no record of it
                // anywhere. Reported rather than discarded, because the two
                // cases are indistinguishable from the outside and only one of
                // them is fine.
                $this->report($error);
            }
        }
    }

    /**
     * Copy a message stored on the work stream to the dead stream, then delete it there.
     *
     * Under the id reject() gives a dead letter, so the advisory and reap(), or two
     * replicas reaping, store one copy between them. Copied first, so a failure leaves
     * the message where it was rather than losing it; a delete that finds it gone means
     * another broker finished it first. A delete that keeps failing is retried by
     * copying again, which the dead stream refuses: see deadLetter().
     */
    private function bury(JetStream $js, Queue $queue, StreamMessage $stored): void
    {
        // The message's own Content-Type, as in park(): the bytes go over unread.
        $headers = new Headers();
        $contentType = $stored->headers?->get(self::CONTENT_TYPE);
        if ($contentType !== null) {
            $headers->set(self::CONTENT_TYPE, $contentType);
        }

        try {
            $data = $this->codec->decode($stored->data);
        } catch (\Throwable) {
            $data = null;
        }
        $pid = \is_array($data) && \is_string($data['pid'] ?? null) ? $data['pid'] : $this->workStream($queue);

        $this->deadLetter(
            $js,
            $queue,
            $pid . '.dead.' . $stored->sequence,
            $stored->sequence,
            $stored->time === null ? null : $this->nanoseconds($stored->time),
            $stored->data,
            $headers,
        );

        try {
            $js->deleteMessage($this->workStream($queue), $stored->sequence);
        } catch (JetStreamException $e) {
            if ($e->apiError?->code !== 404) {
                throw $e;
            }
        }
    }

    /**
     * Store one dead copy of a message, however often and from wherever it is asked.
     *
     * A message id is recognised only for the dead stream's duplicate window, and a
     * delete from the work stream can keep failing for longer, after which a restarted
     * broker or another replica copies the message again. So each dead letter gets a
     * subject of its own and is published only onto an empty one: the stream refuses a
     * second message there for as long as the first is stored, and that refusal means
     * the copy is already made. The data is in the subject as well as the id, so a work
     * stream recreated under a reused id and sequence is not taken for the old one.
     *
     * Each copy names the message it was copied from, by sequence and stored time, for
     * deleteOriginal().
     */
    private function deadLetter(JetStream $js, Queue $queue, string $id, int $sequence, ?string $time, string $data, ?Headers $headers = null): void
    {
        $headers ??= new Headers();
        $headers->set(self::WORK_SEQUENCE, (string) $sequence);
        if ($time !== null) {
            $headers->set(self::WORK_TIME, $time);
        }

        try {
            $js->publish(
                $this->deadSubject($queue) . '.' . hash('xxh128', $id . "\n" . $data),
                $data,
                headers: $headers,
                msgId: $id,
                expectedLastSubjectSeq: 0,
            );
        } catch (JetStreamException $e) {
            if ($e->apiError?->errCode !== JetStream::ERR_WRONG_LAST_SEQUENCE) {
                throw $e;
            }
        }
    }

    /**
     * A stored message's time, which the server reports in RFC 3339 with up to nine
     * fraction digits, as the nanoseconds since the epoch a delivery's metadata carries.
     */
    private function nanoseconds(string $time): string
    {
        // DateTime keeps six fraction digits, so the fraction is read apart from the rest.
        $digits = '';
        $dot = strpos($time, '.');
        if ($dot !== false) {
            $digits = substr($time, $dot + 1, strspn($time, '0123456789', $dot + 1));
            $time = substr($time, 0, $dot) . substr($time, $dot + 1 + \strlen($digits));
        }
        if (\strlen($digits) > 9) {
            throw new \UnexpectedValueException("Unreadable stream message time \"{$time}\"");
        }
        $seconds = new \DateTimeImmutable($time)->getTimestamp();

        return (string) ($seconds * 1_000_000_000 + (int) str_pad($digits, 9, '0'));
    }

    /** Logical queue identity (namespace + name); used for cache keys and stream naming. */
    private function identity(Queue $queue): string
    {
        // Length-prefix the namespace so a delimiter in either field can't create an
        // ambiguous join (ns "a.b"+name "c" vs "a"+"b.c"). Byte-safe: unlike json_encode
        // it never fails on invalid UTF-8 (which would collapse to an empty identity).
        return \strlen($queue->namespace) . ':' . $queue->namespace . ':' . $queue->name;
    }

    private function workStream(Queue $queue): string
    {
        // NATS-idiomatic: a short uppercase category prefix (mirrors JetStream's own
        // KV_/OBJ_ streams) plus the queue name, e.g. Q_AUDITS. The namespace is not
        // folded in -- isolation is per-account/cluster -- and ensure() guards the rare
        // case of two names sanitizing to the same stream.
        return self::STREAM_PREFIX . $this->streamToken($queue->name);
    }

    private function deadStream(Queue $queue): string
    {
        return $this->workStream($queue) . self::DEAD_STREAM_SUFFIX;
    }

    /**
     * Subject namespace for a queue: a fixed root token plus the queue name as a single
     * dot-free token, e.g. q.audits — the class tail (.normal/.dead) is appended
     * by the callers below. subjectToken() collapses any dot in the name to '_' so the name
     * can never split into extra subject tokens, and ensure() rejects two names that
     * collapse to the same subject. Subscribe q.> to observe all queue traffic.
     */
    private function subjectBase(Queue $queue): string
    {
        return self::SUBJECT_PREFIX . '.' . $this->subjectToken($queue->name);
    }

    private function workSubject(Queue $queue): string
    {
        return $this->subjectBase($queue) . '.' . self::SUBJECT_NORMAL;
    }

    private function deadSubject(Queue $queue): string
    {
        return $this->subjectBase($queue) . '.' . self::SUBJECT_DEAD;
    }

    /** Stream names are uppercase and forbid dots; anything outside A-Z 0-9 _ - maps to '_'. */
    private function streamToken(string $name): string
    {
        return strtoupper((string) preg_replace('/[^A-Za-z0-9_-]/', '_', $name));
    }

    /** A single lowercase subject token; dots (token separators) and any other
     *  character outside a-z 0-9 _ - collapse to '_'. */
    private function subjectToken(string $name): string
    {
        return strtolower((string) preg_replace('/[^A-Za-z0-9_-]/', '_', $name));
    }
}
