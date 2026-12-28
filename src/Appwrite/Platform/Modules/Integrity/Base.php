<?php

namespace Appwrite\Platform\Modules\Integrity;

use Appwrite\Integrity\Provider;
use Appwrite\Network\Platform;
use Appwrite\Utopia\Request;
use Utopia\Database\Document;
use Utopia\Platform\Action;

class Base extends Action
{
    /**
     * The Android platform the request's origin names, once Play Integrity is set up on it.
     */
    protected function getPlatform(Document $project, Request $request): ?Document
    {
        $origin = $request->getOrigin();
        if (\strtolower((string) \parse_url($origin, PHP_URL_SCHEME)) !== Platform::SCHEME_ANDROID) {
            return null;
        }

        $package = \strtolower((string) \parse_url($origin, PHP_URL_HOST));

        foreach ($project->getAttribute('platforms', []) as $platform) {
            if (
                $platform->getAttribute('type') === Platform::TYPE_ANDROID
                && $package === \strtolower($platform->getAttribute('key', ''))
                && !empty($platform->getAttribute('integrity'))
            ) {
                return $platform;
            }
        }

        return null;
    }

    /**
     * The platform's provider, or null when none is set up. No platform gets
     * one by default, so adding a platform never adds a way to get a token.
     */
    protected function getProvider(Document $platform): ?Provider
    {
        return Provider::tryFrom(($platform->getAttribute('integrity') ?? [])['provider'] ?? '');
    }
}
