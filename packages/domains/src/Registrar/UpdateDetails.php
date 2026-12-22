<?php

declare(strict_types=1);

namespace Utopia\Domains\Registrar;

final class UpdateDetails
{
    /**
     * @param bool|null $autoRenew Enable or disable automatic renewal
     * @param bool|null $privacy Hide or show the registrant's contact details in WHOIS
     */
    public function __construct(
        public ?bool $autoRenew = null,
        public ?bool $privacy = null,
    ) {
    }
}
