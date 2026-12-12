<?php

namespace Appwrite\Platform\Modules\Project\Http\Project\Videos\Providers;

use Appwrite\Event\Event;
use Appwrite\Extend\Exception;
use Appwrite\Network\Validator\PublicURL;
use Appwrite\Utopia\Response;
use Appwrite\Utopia\Video\Transport;
use Appwrite\Video\Provider;
use Utopia\Client\Client;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Exception\Duplicate as DuplicateException;
use Utopia\Database\Id;
use Utopia\Database\Query;
use Utopia\Database\Validator\Authorization;
use Utopia\Http\Http;
use Utopia\Platform\Action;
use Utopia\Video\DRM\PlayReady;
use Utopia\Video\Exception\Input;

/**
 * Saving a video DRM provider, the step the create and update route of every
 * provider type share.
 *
 * Both end the same way: what is stored has to make a usable provider, an
 * enabled one has to have everything its type needs and fit beside the ones
 * already enabled, and the response carries no credential.
 */
abstract class Base extends Action
{
    /**
     * @param array<string, string> $credentials Secrets by name. Empty ones are not stored.
     * @param array<string, mixed> $options Settings by name. Empty ones are not stored.
     */
    protected function create(
        string $type,
        string $providerId,
        string $name,
        bool $enabled,
        array $credentials,
        array $options,
        Response $response,
        Database $dbForProject,
        Document $project,
        Authorization $authorization,
        Event $queueForEvents,
        Client $clientForVideos,
    ): void {
        $this->assertAllowed($type);

        // One account per type. Asked before the enable rules, which would
        // otherwise report the second account as a conflict with the first.
        $existing = $authorization->skip(fn () => $dbForProject->findOne('videosDrmProviders', [
            Query::equal('provider', [$type]),
        ]));

        if (!$existing->isEmpty()) {
            throw new Exception(Exception::VIDEO_PROVIDER_ALREADY_EXISTS);
        }

        $providerId = $providerId === 'unique()' ? Id::unique() : $providerId;

        $document = new Document([
            '$id' => $providerId,
            'name' => $name,
            'provider' => $type,
            'enabled' => $enabled,
            'credentials' => self::merge([], $credentials),
            'options' => self::merge([], $options),
            'search' => \implode(' ', [$providerId, $name, $type]),
        ]);

        $this->assertSavable($document, $dbForProject, $authorization, $clientForVideos);

        try {
            $provider = $authorization->skip(fn () => $dbForProject->createDocument('videosDrmProviders', $document));
        } catch (DuplicateException) {
            throw new Exception(Exception::VIDEO_PROVIDER_ALREADY_EXISTS);
        }

        $queueForEvents
            ->setParam('projectId', $project->getId())
            ->setParam('providerId', $provider->getId());

        $response
            ->setStatusCode(Response::STATUS_CODE_CREATED)
            ->dynamic($provider, Response::MODEL_VIDEO_PROVIDER);
    }

    /**
     * A null credential or option keeps what is stored; an empty one clears it.
     *
     * @param array<string, ?string> $credentials
     * @param array<string, mixed> $options
     */
    protected function update(
        string $type,
        string $providerId,
        ?string $name,
        ?bool $enabled,
        array $credentials,
        array $options,
        Response $response,
        Database $dbForProject,
        Document $project,
        Authorization $authorization,
        Event $queueForEvents,
        Client $clientForVideos,
    ): void {
        // The provider's row is the lock, held from the read to the write. The
        // videos worker takes it too while it makes a key from the seed, so a
        // seed change and a new key never overlap: the key is stored first and
        // refuses the change below, or it is made from the changed seed.
        $provider = $dbForProject->withTransaction(function () use ($type, $providerId, $name, $enabled, $credentials, $options, $dbForProject, $authorization, $clientForVideos): Document {
            $provider = $authorization->skip(fn () => $dbForProject->getDocument('videosDrmProviders', $providerId, forUpdate: true));

            if ($provider->isEmpty()) {
                throw new Exception(Exception::VIDEO_PROVIDER_NOT_FOUND);
            }

            if ($provider->getAttribute('provider') !== $type) {
                throw new Exception(Exception::VIDEO_PROVIDER_INCORRECT_TYPE);
            }

            $this->assertAllowed($type);

            $stored = (array) $provider->getAttribute('credentials', []);
            $settings = (array) $provider->getAttribute('options', []);

            // A secret is write-only, so it is only reused for the licence server
            // it was given for. Pointed elsewhere, it has to be given again.
            $endpoint = $options['endpoint'] ?? null;

            if ($endpoint !== null && $endpoint !== ($settings['endpoint'] ?? '')) {
                foreach (Provider::NEEDS[$type]['credentials'] as $secret) {
                    if (($credentials[$secret] ?? null) === null && ($stored[$secret] ?? '') !== '') {
                        throw new Exception(Exception::GENERAL_ARGUMENT_INVALID, 'Param "' . $secret . '" is required when changing the endpoint.');
                    }
                }
            }

            $updates = [
                'credentials' => self::merge($stored, $credentials),
                'options' => self::merge($settings, $options),
            ];

            if ($name !== null) {
                $updates['name'] = $name;
                $updates['search'] = \implode(' ', [$provider->getId(), $name, $type]);
            }

            if ($enabled !== null) {
                $updates['enabled'] = $enabled;
            }

            $this->assertSavable(new Document(\array_merge($provider->getArrayCopy(), $updates)), $dbForProject, $authorization, $clientForVideos);

            // Keys this provider issued were derived from its key seed, and its
            // licence server derives them again for every licence: under another
            // seed it would derive other keys. So the seed stays, neither changed
            // nor cleared, for as long as a video holds a key made from it.
            if ((new Provider($provider))->issues() && $updates['credentials'] !== $stored) {
                $issued = $authorization->skip(fn () => $dbForProject->findOne('videosDrmKeys', [
                    Query::equal('providerInternalId', [$provider->getSequence()]),
                ]));

                if (!$issued->isEmpty()) {
                    throw new Exception(Exception::VIDEO_PROVIDER_IN_USE);
                }
            }

            return $authorization->skip(fn () => $dbForProject->updateDocument('videosDrmProviders', $provider->getId(), new Document($updates)));
        });

        $queueForEvents
            ->setParam('projectId', $project->getId())
            ->setParam('providerId', $provider->getId());

        $response->dynamic($provider, Response::MODEL_VIDEO_PROVIDER);
    }

    /**
     * A licence server's address: a public URL, over https outside development,
     * where the licence servers of the e2e suite are mocks on the instance
     * itself. A PlayReady template is checked as the URL it becomes.
     */
    protected function assertEndpoint(string $endpoint, PublicURL $publicURL): void
    {
        $url = \str_replace(PlayReady::PLACEHOLDERS, 'x', $endpoint);

        if (!$publicURL->isValid($url)) {
            throw new Exception(Exception::GENERAL_ARGUMENT_INVALID, 'Invalid `endpoint` param: ' . $publicURL->getDescription());
        }

        if (\parse_url($url, PHP_URL_SCHEME) !== 'https' && !Http::isDevelopment()) {
            throw new Exception(Exception::GENERAL_ARGUMENT_INVALID, 'Invalid `endpoint` param: a licence server is reached over https only.');
        }
    }

    private function assertAllowed(string $type): void
    {
        if (!Provider::allowed($type)) {
            throw new Exception(Exception::GENERAL_NOT_IMPLEMENTED, 'The ' . $type . ' video provider is only available in development mode.');
        }
    }

    /**
     * What is about to be stored has to work: complete credentials make a
     * usable provider, and an enabled provider has everything its type needs
     * and fits beside the providers already enabled.
     */
    private function assertSavable(Document $document, Database $dbForProject, Authorization $authorization, Client $clientForVideos): void
    {
        $provider = new Provider($document);
        $missing = $provider->missing();

        if ($provider->enabled() && $missing !== []) {
            throw new Exception(Exception::VIDEO_PROVIDER_MISSING_CREDENTIALS, 'The video provider cannot be enabled without: ' . \implode(', ', $missing) . '.');
        }

        if ($missing === []) {
            try {
                $provider->adapter(new Transport($clientForVideos));
            } catch (Input $error) {
                throw new Exception(Exception::GENERAL_ARGUMENT_INVALID, $error->getMessage());
            }
        }

        if (!$provider->enabled()) {
            return;
        }

        $enabled = $authorization->skip(fn () => $dbForProject->find('videosDrmProviders', [
            Query::equal('enabled', [true]),
            Query::limit(APP_LIMIT_SUBQUERY),
        ]));

        $conflict = $provider->conflict(\array_map(fn (Document $other) => new Provider($other), $enabled));

        if ($conflict !== null) {
            throw new Exception(Exception::VIDEO_PROVIDER_CONFLICT, $conflict);
        }
    }

    /**
     * Applies changes to stored values: null keeps a value, an empty one clears it.
     *
     * @param array<string, mixed> $stored
     * @param array<string, mixed> $changes
     * @return array<string, mixed>
     */
    private static function merge(array $stored, array $changes): array
    {
        foreach ($changes as $name => $value) {
            if ($value === null) {
                continue;
            }

            if ($value === '' || $value === 0) {
                unset($stored[$name]);

                continue;
            }

            $stored[$name] = $value;
        }

        return $stored;
    }
}
