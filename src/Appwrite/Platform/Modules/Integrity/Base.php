<?php

namespace Appwrite\Platform\Modules\Integrity;

use Appwrite\Extend\Exception;
use Appwrite\Integrity\Token;
use Appwrite\Network\Platform;
use Appwrite\Utopia\Request;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Validator\Authorization;
use Utopia\Platform\Action;
use Utopia\System\System;

class Base extends Action
{
    /**
     * The Android platform the request's origin names, once Play Integrity is set up on it.
     */
    protected function getPlatform(Document $project, Request $request): Document
    {
        $origin = $request->getOrigin();

        if (\strtolower((string) \parse_url($origin, PHP_URL_SCHEME)) === Platform::SCHEME_ANDROID) {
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
        }

        throw new Exception(Exception::INTEGRITY_PLATFORM_UNSUPPORTED, 'The request\'s platform does not use Play Integrity.');
    }

    /**
     * Signs the project's integrity tokens. A project has no key until something needs one, so
     * its first token creates the pair.
     */
    protected function getIssuer(Document $project, Database $dbForPlatform, Authorization $authorization): Token
    {
        if (empty($project->getAttribute('privateKey')) || empty($project->getAttribute('publicKey'))) {
            // Made before the row is locked, as it takes a while
            [$privateKey, $publicKey] = Token::generateKeyPair();

            // Locked, so two first tokens never sign with two keys
            $project = $authorization->skip(fn () => $dbForPlatform->withTransaction(function () use ($dbForPlatform, $project, $privateKey, $publicKey): Document {
                $locked = $dbForPlatform->getDocument('projects', $project->getId(), forUpdate: true);
                if ($locked->isEmpty()) {
                    throw new Exception(Exception::PROJECT_NOT_FOUND);
                }

                if (!empty($locked->getAttribute('privateKey')) && !empty($locked->getAttribute('publicKey'))) {
                    return $locked;
                }

                return $dbForPlatform->updateDocument('projects', $locked->getId(), new Document([
                    'privateKey' => $privateKey,
                    'publicKey' => $publicKey,
                ]));
            }));

            $authorization->skip(fn () => $dbForPlatform->purgeCachedDocument('projects', $project->getId()));
        }

        $protocol = System::getEnv('_APP_OPTIONS_FORCE_HTTPS', '') === 'disabled' ? 'http' : 'https';

        return new Token(
            $project->getAttribute('privateKey'),
            $project->getAttribute('publicKey'),
            $protocol . '://' . System::getEnv('_APP_DOMAIN', 'localhost') . '/v1/integrity/' . $project->getId(),
        );
    }
}
