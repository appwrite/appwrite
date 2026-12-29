<?php

namespace Appwrite\Event\Context;

use Utopia\Database\Document;

class Audit
{
    public function __construct(
        public ?Document $project = null,
        public ?Document $user = null,
        public ?Document $impersonatorUser = null,
        public string $mode = '',
        public string $userAgent = '',
        public string $ip = '',
        public string $hostname = '',
        public string $sdk = '',
        public string $sdkVersion = '',
        public string $reason = '',
        public string $event = '',
        public string $resource = '',
        public array $payload = [],
        public string $keyId = '',
        public string $keyType = '',
    ) {
    }

    public function isEmpty(): bool
    {
        return $this->project === null
            && $this->user === null
            && $this->impersonatorUser === null
            && $this->mode === ''
            && $this->userAgent === ''
            && $this->ip === ''
            && $this->hostname === ''
            && $this->sdk === ''
            && $this->sdkVersion === ''
            && $this->reason === ''
            && $this->event === ''
            && $this->resource === ''
            && $this->payload === []
            && $this->keyId === ''
            && $this->keyType === '';
    }
}
