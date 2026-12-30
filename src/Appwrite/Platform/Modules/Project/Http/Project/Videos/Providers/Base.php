<?php

namespace Appwrite\Platform\Modules\Project\Http\Project\Videos\Providers;

use Appwrite\Event\Event;
use Appwrite\Extend\Exception;
use Appwrite\Locking\Locks;
use Appwrite\Network\Validator\PublicURL;
use Appwrite\Utopia\Response;
use Appwrite\Video\Provider;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Exception\Duplicate as DuplicateException;
use Utopia\Database\Id;
use Utopia\Database\Query;
use Utopia\Database\Validator\Authorization;
use Utopia\Http\Http;
use Utopia\Lock\Exception\Contention;
use Utopia\Platform\Action;

/**
 * Saving a video DRM provider, the step the create and update route of every
 * provider type share.
 *
 * Both end the same way: what is stored has to be usable, an enabled provider
 * has to have everything its type needs and fit beside the ones already
 * enabled, and the response carries no credential.
 */
abstract class Base extends Action
{
    /**
     * Seconds the project's providers stay locked if the request holding them dies.
     */
    private const int LOCK_TTL = 30;

    /**
     * Seconds a change waits for another one to finish before it gives up.
     */
    private const float LOCK_WAIT = 10.0;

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
        PublicURL $publicURL,
        Provider $videoDrmProvider,
        Locks $locks,
    ): void {
        $this->assertAllowed($type, $videoDrmProvider);
        $this->assertEndpoints($options, $publicURL);

        $provider = $this->alone($locks, $project, function () use ($type, $providerId, $name, $enabled, $credentials, $options, $dbForProject, $authorization, $videoDrmProvider): Document {
            // One account per type. Asked before the enable rules, which would
            // otherwise report the second account as a conflict with the first.
            $existing = $authorization->skip(fn () => $dbForProject->findOne('videosDrmProviders', [
                Query::equal('provider', [$type]),
            ]));

            if (!$existing->isEmpty()) {
                throw new Exception(Exception::VIDEO_DRM_PROVIDER_ALREADY_EXISTS);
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

            $this->assertSavable($document, $dbForProject, $authorization, $videoDrmProvider);

            try {
                return $authorization->skip(fn () => $dbForProject->createDocument('videosDrmProviders', $document));
            } catch (DuplicateException) {
                throw new Exception(Exception::VIDEO_DRM_PROVIDER_ALREADY_EXISTS);
            }
        });

        $queueForEvents
            ->setParam('projectId', $project->getId())
            ->setParam('providerId', $provider->getId());

        $response
            ->setStatusCode(Response::STATUS_CODE_CREATED)
            ->dynamic($provider, Response::MODEL_VIDEO_DRM_PROVIDER);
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
        PublicURL $publicURL,
        Provider $videoDrmProvider,
        Locks $locks,
    ): void {
        $this->assertEndpoints($options, $publicURL);

        // The provider's row is locked from the read to the write, so two
        // changes to one provider never overwrite each other: each merges into
        // what the other stored.
        $provider = $this->alone($locks, $project, fn () => $dbForProject->withTransaction(function () use ($type, $providerId, $name, $enabled, $credentials, $options, $dbForProject, $authorization, $videoDrmProvider): Document {
            $provider = $authorization->skip(fn () => $dbForProject->getDocument('videosDrmProviders', $providerId, forUpdate: true));

            if ($provider->isEmpty()) {
                throw new Exception(Exception::VIDEO_DRM_PROVIDER_NOT_FOUND);
            }

            if ($provider->getAttribute('provider') !== $type) {
                throw new Exception(Exception::VIDEO_DRM_PROVIDER_INCORRECT_TYPE);
            }

            $this->assertAllowed($type, $videoDrmProvider);

            $stored = (array) $provider->getAttribute('credentials', []);
            $settings = (array) $provider->getAttribute('options', []);

            // A secret is write-only, so it is only reused for the licence
            // service it was given for: pointed at another one, it has to be
            // given again. Otherwise whoever may change a provider could have
            // it sign for a service of their own. A cleared endpoint points it
            // at no service at all, so clearing one needs no secret.
            foreach ($options as $option => $endpoint) {
                if (!\str_ends_with($option, 'Endpoint') || $endpoint === null || $endpoint === '' || $endpoint === ($settings[$option] ?? '')) {
                    continue;
                }

                foreach ($credentials as $secret => $given) {
                    if ($given === null && ($stored[$secret] ?? '') !== '') {
                        throw new Exception(Exception::GENERAL_ARGUMENT_INVALID, 'Param "' . $secret . '" is required when changing an endpoint.');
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

            $this->assertSavable(new Document(\array_merge($provider->getArrayCopy(), $updates)), $dbForProject, $authorization, $videoDrmProvider);

            return $authorization->skip(fn () => $dbForProject->updateDocument('videosDrmProviders', $provider->getId(), new Document($updates)));
        }));

        $queueForEvents
            ->setParam('projectId', $project->getId())
            ->setParam('providerId', $provider->getId());

        $response->dynamic($provider, Response::MODEL_VIDEO_DRM_PROVIDER);
    }

    /**
     * Runs a change to the project's providers while no other one runs.
     *
     * Whether a provider can be enabled is read off the other providers, and a
     * row lock holds only one of them: two providers enabled at the same moment
     * would each find the other disabled, and both would be stored licensing
     * the same system. So one change at a time looks and stores.
     *
     * @param callable(): Document $change
     */
    private function alone(Locks $locks, Document $project, callable $change): Document
    {
        try {
            return $locks->withLock('lock:project:' . $project->getSequence() . ':videosDrmProviders', self::LOCK_TTL, fn () => $change(), self::LOCK_WAIT);
        } catch (Contention) {
            throw new Exception(Exception::GENERAL_RESOURCE_LOCKED);
        }
    }

    private function assertAllowed(string $type, Provider $videoDrmProvider): void
    {
        if (!$videoDrmProvider->allowed($type)) {
            throw new Exception(Exception::GENERAL_NOT_IMPLEMENTED, 'The ' . $type . ' video DRM provider is only available in development mode.');
        }
    }

    /**
     * A licence service's address: a public URL, over https outside
     * development, where the licence services of the e2e suite are mocks on
     * the instance itself.
     *
     * @param array<string, mixed> $options
     */
    private function assertEndpoints(array $options, PublicURL $publicURL): void
    {
        foreach ($options as $option => $endpoint) {
            if (!\str_ends_with($option, 'Endpoint') || $endpoint === null || $endpoint === '') {
                continue;
            }

            if (!$publicURL->isValid($endpoint)) {
                throw new Exception(Exception::GENERAL_ARGUMENT_INVALID, 'Invalid `' . $option . '` param: ' . $publicURL->getDescription());
            }

            if (\parse_url($endpoint, PHP_URL_SCHEME) !== 'https' && !Http::isDevelopment()) {
                throw new Exception(Exception::GENERAL_ARGUMENT_INVALID, 'Invalid `' . $option . '` param: A licence service is reached over https only.');
            }
        }
    }

    /**
     * What is about to be stored has to work: every value is one the provider
     * can be used with, and an enabled provider has everything its type needs
     * and fits beside the providers already enabled.
     */
    private function assertSavable(Document $document, Database $dbForProject, Authorization $authorization, Provider $videoDrmProvider): void
    {
        $invalid = $videoDrmProvider->invalid($document);

        if ($invalid !== null) {
            throw new Exception(Exception::GENERAL_ARGUMENT_INVALID, $invalid);
        }

        if (!$document->getAttribute('enabled', false)) {
            return;
        }

        $missing = $videoDrmProvider->missing($document);

        if ($missing !== []) {
            throw new Exception(Exception::VIDEO_DRM_PROVIDER_MISSING_CREDENTIALS, 'The video DRM provider cannot be enabled without: ' . \implode(', ', $missing) . '.');
        }

        $enabled = $authorization->skip(fn () => $dbForProject->find('videosDrmProviders', [
            Query::equal('enabled', [true]),
            Query::limit(APP_LIMIT_SUBQUERY),
        ]));

        $conflict = $videoDrmProvider->conflict($document, $enabled);

        if ($conflict !== null) {
            throw new Exception(Exception::VIDEO_DRM_PROVIDER_CONFLICT, $conflict);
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
