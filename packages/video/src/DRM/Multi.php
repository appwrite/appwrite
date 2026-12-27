<?php

declare(strict_types=1);

namespace Utopia\Video\DRM;

use Utopia\Video\DRM;
use Utopia\Video\Exception\Input;
use Utopia\Video\Exception\Unsupported;
use Utopia\Video\Policy;
use Utopia\Video\Protection;
use Utopia\Video\Transport;

/**
 * Several providers acting as one, each licensing its own systems.
 *
 * A system is served by one provider, so a request never has two possible
 * answers.
 */
final class Multi extends DRM
{
    /** @var array<string, DRM> */
    private array $systems = [];

    /** @var list<DRM> */
    private readonly array $providers;

    /**
     * @throws Input
     */
    public function __construct(DRM ...$providers)
    {
        if ($providers === []) {
            throw new Input('A combination needs at least one provider');
        }

        foreach ($providers as $provider) {
            foreach ($provider->systems() as $system) {
                if (isset($this->systems[$system])) {
                    throw new Input(
                        $system.' is served by both '.$this->systems[$system]->getName().' and '.$provider->getName(),
                    );
                }

                $this->systems[$system] = $provider;
            }
        }

        $this->providers = \array_values($providers);
    }

    public function getName(): string
    {
        return 'multi';
    }

    public function systems(): array
    {
        return \array_keys($this->systems);
    }

    public function license(string $system, string $challenge, Protection $protection, ?Policy $policy = null): string
    {
        return $this->provider($system)->license($system, $challenge, $protection, $policy);
    }

    public function certificate(): string
    {
        return $this->provider(Protection::FAIRPLAY)->certificate();
    }

    public function setTransport(Transport $transport): void
    {
        parent::setTransport($transport);

        foreach ($this->providers as $provider) {
            $provider->setTransport($transport);
        }
    }

    /**
     * The provider serving a system.
     *
     * @throws Unsupported
     */
    public function provider(string $system): DRM
    {
        return $this->systems[$system] ?? throw new Unsupported('No provider here licenses '.$system);
    }
}
