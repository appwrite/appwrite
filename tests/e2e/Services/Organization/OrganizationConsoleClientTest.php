<?php

declare(strict_types=1);

namespace Tests\E2E\Services\Organization;

use Tests\E2E\Scopes\ProjectCustom;
use Tests\E2E\Scopes\Scope;
use Tests\E2E\Scopes\SideConsole;

final class OrganizationConsoleClientTest extends Scope
{
    use OrganizationBase;
    use ProjectCustom;
    use SideConsole;
}
