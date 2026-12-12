<?php

namespace Appwrite\Platform\Modules\Videos\Http\Videos\Outputs\Licenses;

use Appwrite\Extend\Exception;
use Appwrite\Platform\Modules\Videos\Base as VideosAction;
use Appwrite\Utopia\Database\Documents\User;
use Appwrite\Utopia\Request;
use Appwrite\Utopia\Response;
use Appwrite\Utopia\Video\Transport;
use Appwrite\Video\Provider;
use Utopia\Client\Client;
use Utopia\Database\Database;
use Utopia\Database\Query;
use Utopia\Database\Validator\Authorization;
use Utopia\Span\Span;
use Utopia\Video\Exception\Input;
use Utopia\Video\Exception\Runtime;
use Utopia\Video\Exception\Unsupported;
use Utopia\Video\Key;
use Utopia\Video\Protection;

/**
 * Turning a device's licence request into a licence, shared by the route of
 * every DRM system.
 *
 * The request goes no further than the permission check unless the viewer may
 * read the video: only then is the video's key loaded and handed, with the
 * device's request, to the project's provider for the system. The provider
 * never decides who may watch; it only seals the key for the device.
 */
abstract class Base extends VideosAction
{
    /** Bytes a licence request may carry. A device's request is a few kilobytes. */
    protected const MAX_REQUEST = 65536;

    /** Licence requests one caller may send for one video in a minute. */
    protected const RATE = 60;

    /**
     * @param string $type The content type of the licence, as the device's DRM module expects it.
     */
    protected function license(
        string $system,
        string $type,
        string $videoId,
        string $output,
        Request $request,
        Response $response,
        Database $dbForProject,
        User $user,
        Authorization $authorization,
        Client $clientForVideos
    ): void {
        [$protection, $provider] = $this->load($system, $videoId, $output, $dbForProject, $user, $authorization);

        $challenge = $request->getRawPayload();

        if ($challenge === '' || \strlen($challenge) > self::MAX_REQUEST) {
            throw new Exception(Exception::VIDEO_LICENSE_NOT_VALID, 'The licence request has to carry the request the device wrote, of at most ' . self::MAX_REQUEST . ' bytes.');
        }

        Span::add('license.system', $system);
        Span::add('provider.id', $provider->id());

        try {
            $license = $provider->adapter(new Transport($clientForVideos))->license($system, $challenge, $protection, $provider->policy());
        } catch (Unsupported $error) {
            throw new Exception(Exception::VIDEO_PROTECTION_UNAVAILABLE, $error->getMessage());
        } catch (Input $error) {
            throw new Exception(Exception::VIDEO_LICENSE_NOT_VALID, $error->getMessage());
        } catch (Runtime $error) {
            // The provider's own words stay on the span: they can name the account.
            Span::add('license.error', $error->getMessage());
            Span::add('license.status', $error->getCode());
            throw new Exception(Exception::VIDEO_LICENSE_FAILED);
        }

        $response
            ->setContentType($type)
            ->addHeader('Cache-Control', 'no-store')
            ->send($license);
    }

    /**
     * The certificate an Apple device encrypts its licence request to, served
     * to viewers who may read the video.
     */
    protected function certificate(
        string $videoId,
        string $output,
        Response $response,
        Database $dbForProject,
        User $user,
        Authorization $authorization,
        Client $clientForVideos
    ): void {
        [, $provider] = $this->load(Protection::FAIRPLAY, $videoId, $output, $dbForProject, $user, $authorization);

        try {
            $certificate = $provider->adapter(new Transport($clientForVideos))->certificate();
        } catch (Unsupported|Input $error) {
            throw new Exception(Exception::VIDEO_PROTECTION_UNAVAILABLE, $error->getMessage());
        }

        $response
            ->setContentType('application/octet-stream')
            ->addHeader('Cache-Control', 'no-store')
            ->send($certificate);
    }

    /**
     * The video's protection for $output and the provider licensing $system,
     * once the viewer is known to be allowed to read the video.
     *
     * @return array{0: Protection, 1: Provider}
     */
    private function load(
        string $system,
        string $videoId,
        string $output,
        Database $dbForProject,
        User $user,
        Authorization $authorization
    ): array {
        $video = self::getAuthorizedVideo($dbForProject, $authorization, $user, $videoId);

        $scheme = self::encryption($output);

        if ($scheme === '') {
            throw new Exception(Exception::VIDEO_PROTECTION_OUTPUT_UNSUPPORTED);
        }

        if (!\in_array($system, Protection::PLAYS[$scheme], true)) {
            throw new Exception(Exception::VIDEO_PROTECTION_UNAVAILABLE, \ucfirst($system) . ' cannot play the ' . $scheme . ' encryption of ' . $output . '.');
        }

        // Only a protected video has keys, which keeps a project whose
        // migration has not added the collection yet off it.
        if ($video->getAttribute('protection', self::PROTECTION_NONE) !== self::PROTECTION_DRM) {
            throw new Exception(Exception::VIDEO_KEY_NOT_FOUND);
        }

        $row = $authorization->skip(fn () => $dbForProject->findOne('videosDrmKeys', [
            Query::equal('videoInternalId', [$video->getSequence()]),
            Query::equal('scheme', [$scheme]),
        ]));

        if ($row->isEmpty() || (string) $row->getAttribute('value', '') === '') {
            throw new Exception(Exception::VIDEO_KEY_NOT_FOUND);
        }

        $provider = $this->provider($system, $dbForProject, $authorization);

        // A provider that issues keys can only license the ones it made: its
        // licence server derives them, and would derive another one here.
        if ($provider->issues() && (string) $row->getAttribute('providerId', '') !== $provider->id()) {
            throw new Exception(Exception::VIDEO_PROTECTION_UNAVAILABLE, 'The key of this video was not made by the provider that licenses ' . $system . '.');
        }

        $iv = (string) $row->getAttribute('iv', '');

        $key = new Key(
            (string) $row->getAttribute('kid', ''),
            (string) $row->getAttribute('value', ''),
            $iv === '' ? null : $iv,
        );

        return [new Protection($scheme, $key), $provider];
    }

    /**
     * The enabled provider that licenses $system.
     */
    private function provider(string $system, Database $dbForProject, Authorization $authorization): Provider
    {
        $enabled = $authorization->skip(fn () => $dbForProject->find('videosDrmProviders', [
            Query::equal('enabled', [true]),
            Query::limit(APP_LIMIT_SUBQUERY),
        ]));

        foreach ($enabled as $document) {
            $provider = new Provider($document);

            if (Provider::allowed($provider->type()) && \in_array($system, $provider->systems(), true)) {
                return $provider;
            }
        }

        throw new Exception(Exception::VIDEO_PROTECTION_UNAVAILABLE);
    }
}
