<?php

declare(strict_types=1);

namespace Tests\Unit\Distribution\Fakes;

use Utopia\Distribution\App;
use Utopia\Distribution\Credential;
use Utopia\Distribution\Store\Apple;
use Utopia\Distribution\Store\Apple\Specifications;
use Utopia\Distribution\Tests\Transport;

final class SpecifiedApple extends Apple
{
    /**
     * @var list<string>
     */
    public array $calls = [];

    /**
     * @var array<string, \Throwable>
     */
    public array $failures = [];

    public function __construct(#[\SensitiveParameter] string $privateKey, private readonly Specifications $specifications)
    {
        parent::__construct(new Credential\Apple('KEY1234567', 'issuer-1', $privateKey), new Transport());
    }

    #[\Override]
    public function app(string $identifier): App
    {
        $this->call('app');

        return new App('store-app', $identifier);
    }

    #[\Override]
    public function specifications(): Specifications
    {
        $this->call('specifications');

        return $this->specifications;
    }

    private function call(string $operation): void
    {
        $this->calls[] = $operation;

        if (isset($this->failures[$operation])) {
            throw $this->failures[$operation];
        }
    }
}
