<?php

namespace Appwrite\Platform\Modules\Integrity;

use Appwrite\Integrity\Provider;
use Appwrite\Network\Platform;
use Appwrite\Utopia\Request;
use Utopia\Database\Document;
use Utopia\Platform\Action;
use Utopia\Validator\Hostname;

class Base extends Action
{
    /**
     * The platform the request's origin belongs to. Every web platform has a
     * provider; Android platforms only once Play Integrity is set up.
     */
    protected function getPlatform(Document $project, Request $request): ?Document
    {
        $origin = $request->getOrigin();
        $scheme = \strtolower((string) \parse_url($origin, PHP_URL_SCHEME));
        $host = \strtolower((string) \parse_url($origin, PHP_URL_HOST));

        foreach ($project->getAttribute('platforms', []) as $platform) {
            $matches = match ($platform->getAttribute('type')) {
                Platform::TYPE_WEB => \in_array($scheme, [Platform::SCHEME_HTTP, Platform::SCHEME_HTTPS], true)
                    && new Hostname([$platform->getAttribute('hostname', '')])->isValid($host),
                Platform::TYPE_ANDROID => $scheme === Platform::SCHEME_ANDROID
                    && $host === \strtolower($platform->getAttribute('key', ''))
                    && !empty($platform->getAttribute('integrity')),
                default => false,
            };

            if ($matches) {
                return $platform;
            }
        }

        return null;
    }

    /**
     * The platform's provider. A web platform without one uses Appwrite's
     * proof-of-work challenge.
     */
    protected function getProvider(Document $platform): ?Provider
    {
        $provider = ($platform->getAttribute('integrity') ?? [])['provider'] ?? null;

        return $provider === null ? Provider::ProofOfWork : Provider::tryFrom($provider);
    }
}
