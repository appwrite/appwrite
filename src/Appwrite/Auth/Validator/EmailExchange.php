<?php

namespace Appwrite\Auth\Validator;

use Utopia\Cache\Cache;
use Utopia\DNS\Batch;
use Utopia\DNS\Message;
use Utopia\DNS\Message\Question;
use Utopia\DNS\Message\Record;
use Utopia\Span\Span;
use Utopia\Validator;

/**
 * Validates that no mail server of an address's domain is on a deny list.
 *
 * Temporary email services add domains daily, faster than any list of domains,
 * but receive the mail of all of them on a few servers.
 */
class EmailExchange extends Validator
{
    /**
     * How long the mail servers of a domain stay good for.
     */
    protected const int CACHE_TTL = 3600; // seconds

    /**
     * The longest a lookup can hold up a sign-up.
     */
    protected const float TIMEOUT = 0.3; // seconds

    /**
     * @var array<string>
     */
    private readonly array $denylist;

    /**
     * @var array<string>
     */
    private readonly array $servers;

    /**
     * @param array<string> $denylist hostnames of mail servers, each denied with its subdomains
     * @param array<string> $servers addresses of the DNS resolvers to ask
     */
    public function __construct(
        array $denylist,
        array $servers,
        private readonly Cache $cache,
        private readonly Batch $batch = new Batch(recursionDesired: true),
    ) {
        $this->denylist = \array_filter(\array_map($this->normalize(...), $denylist));
        $this->servers = \array_values(\array_filter(\array_map(\trim(...), $servers)));
    }

    /**
     * Get Description.
     *
     * Returns validator description
     */
    public function getDescription(): string
    {
        return 'Email address must not be from a temporary email service.';
    }

    /**
     * Is valid.
     *
     * An address whose mail servers can't be looked up in time is valid, so
     * that a DNS outage doesn't stop sign-ups.
     *
     * @param mixed $value
     */
    public function isValid($value): bool
    {
        if (!\is_string($value)) {
            return false;
        }

        $domain = $this->normalize(\substr((string) \strrchr($value, '@'), 1));

        if ($this->denylist === [] || $domain === '') {
            return true;
        }

        foreach ($this->getHosts($domain) as $host) {
            foreach ($this->denylist as $denied) {
                if ($host === $denied || \str_ends_with($host, '.' . $denied)) {
                    return false;
                }
            }
        }

        return true;
    }

    /**
     * Is array
     *
     * Function will return true if object is array.
     */
    public function isArray(): bool
    {
        return false;
    }

    /**
     * Get Type
     *
     * Returns validator type.
     */
    public function getType(): string
    {
        return self::TYPE_STRING;
    }

    /**
     * The mail servers of a domain, none when no resolver answers. The Rust API
     * shares the cached entry (crates/appwrite/core/src/platform/exchange.rs).
     *
     * @return array<string>
     */
    private function getHosts(string $domain): array
    {
        $key = 'email-exchange:' . $domain;
        $cached = $this->cache->load($key, self::CACHE_TTL);

        if (\is_array($cached) && \is_array($cached['hosts'] ?? null)) {
            return $cached['hosts'];
        }

        $question = new Question($domain, Record::TYPE_MX);
        $answers = $this->batch->query(\array_map(fn (string $server) => [$server, $question], $this->servers), self::TIMEOUT);

        foreach ($answers as $answer) {
            // Only these two mean the name was looked up; anything else says nothing about its records
            if (!$answer instanceof Message || !\in_array($answer->header->responseCode, [Message::RCODE_NOERROR, Message::RCODE_NXDOMAIN], true)) {
                continue;
            }

            $records = \array_filter($answer->answers, fn (Record $record) => $record->type === Record::TYPE_MX);
            $hosts = \array_values(\array_map(fn (Record $record) => $this->normalize($record->rdata), $records));

            // Keyed by what a caller types, so the key itself has to expire too
            $this->cache->save($key, ['hosts' => $hosts], ttl: self::CACHE_TTL);

            return $hosts;
        }

        Span::add('email.exchange.unanswered', $domain);

        return [];
    }

    private function normalize(string $host): string
    {
        return \strtolower(\rtrim(\trim($host), '.'));
    }
}
