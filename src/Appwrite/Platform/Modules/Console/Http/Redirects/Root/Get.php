<?php

namespace Appwrite\Platform\Modules\Console\Http\Redirects\Root;

use Appwrite\Platform\Modules\Console\Http\Redirects\Base;

class Get extends Base
{
    public static function getName(): string
    {
        return 'consoleRedirectRoot';
    }

    protected function getPath(): string
    {
        return '/';
    }

    protected function getTarget(string $path, array $params): string
    {
        // The console's root is its marketing homepage where it serves one, for a signed in user too
        return '/console';
    }
}
