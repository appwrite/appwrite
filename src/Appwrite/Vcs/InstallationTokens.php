<?php

namespace Appwrite\Vcs;

use Appwrite\Auth\OAuth2;
use Appwrite\Auth\OAuth2\Exception as OAuth2Exception;
use Appwrite\Extend\Exception;
use Utopia\Console\Console;
use Utopia\Database\Database;
use Utopia\Database\DateTime;
use Utopia\Database\Document;
use Utopia\Database\Exception\Duplicate;
use Utopia\Database\Query;

class InstallationTokens
{
    /**
     * Seconds before its expiry from which a token is refreshed.
     */
    public const int EXPIRY_MARGIN = 300;

    /**
     * Seconds after which a lock that was not released is taken over. A holder makes at most three
     * provider calls of 30 seconds each.
     */
    public const int LOCK_ABANDONED_AFTER = 180;

    private const int LOCK_ATTEMPTS = 9;

    private const string LOCK_COLLECTION = 'vcsCommentLocks';

    private const string RECONNECT = 'Failed to refresh OAuth2 access token. Please reconnect the installation.';

    private const string SIGN_IN = 'Failed to refresh OAuth2 access token. Please sign in with GitHub again.';

    /**
     * Refreshes an installation's token, resolving the OAuth2 client for its provider.
     */
    public function refreshForInstallation(Document $installation, Database $dbForPlatform, Factory $vcsFactory): Document
    {
        // Only personal installations carry OAuth tokens to refresh. An app
        // installation (a GitHub App, an Origin app) authenticates per request
        // with an app-signed JWT and may have no OAuth2 client to resolve at all.
        if (!$installation->getAttribute('personal', false)) {
            return $installation;
        }

        $provider = $installation->getAttribute('provider', 'github');

        // A personal GitHub installation still calls GitHub as the App. Refreshing its unused
        // OAuth pair here only races concurrent requests on GitHub's refresh token rotation.
        if ($provider === 'github') {
            return $installation;
        }

        return $this->refresh($installation, $dbForPlatform, $vcsFactory->oauth2FromProvider($provider));
    }

    public function refresh(Document $installation, Database $dbForPlatform, OAuth2 $oauth2, ?Document $identity = null): Document
    {
        $installation = $this->withIdentity($installation, $identity);

        if (!$this->isExpired($installation->getAttribute('personalAccessTokenExpiry'))) {
            return $installation;
        }

        if (empty($installation->getAttribute('personalRefreshToken'))) {
            throw new Exception(Exception::GENERAL_PROVIDER_FAILURE, 'This installation has no refresh token on file. Please reconnect it.');
        }

        // Providers rotate refresh tokens: two requests exchanging the same one revokes the family.
        // The comment lock collection is reused for simplicity: it holds nothing but ids, and the
        // prefix keeps these apart from the provider comment ids stored alongside them. Ideally
        // this moves to a generic lock collection.
        $lock = 'installation-' . $installation->getId();
        $holder = $this->acquire($dbForPlatform, $lock);

        if ($holder === null) {
            // The holder outlasted our wait. Reuse its token if it landed, never replay ours.
            return $this->getUsableInstallation($dbForPlatform, $installation->getId());
        }

        try {
            $current = $this->read($dbForPlatform, 'installations', $installation->getId());

            if ($current->isEmpty()) {
                throw new Exception(Exception::INSTALLATION_NOT_FOUND);
            }

            // The lock holder may have refreshed already.
            if ($this->isUsable($current)) {
                return $current;
            }

            return $this->exchange($current, $dbForPlatform, $oauth2, $identity, fn () => $this->isHeld($dbForPlatform, $lock, $holder));
        } finally {
            $this->release($dbForPlatform, $lock, $holder);
        }
    }

    /**
     * The caller's own GitHub access token, for an installation without tokens of its own. A
     * refreshed pair goes back on the identity it came from, never on the shared installation.
     */
    public function refreshIdentity(Document $identity, Database $dbForPlatform, OAuth2 $oauth2): string
    {
        $accessToken = $identity->getAttribute('providerAccessToken', '');

        if (!$this->isExpired($identity->getAttribute('providerAccessTokenExpiry'))) {
            return $accessToken;
        }

        // Same rotation race as installations: one exchange per identity at a time.
        $lock = 'identity-' . $identity->getId();
        $holder = $this->acquire($dbForPlatform, $lock);

        if ($holder === null) {
            return $this->getUsableIdentity($dbForPlatform, $identity->getId());
        }

        try {
            $current = $this->read($dbForPlatform, 'identities', $identity->getId());

            if ($current->isEmpty()) {
                throw new Exception(Exception::USER_IDENTITY_NOT_FOUND);
            }

            // The holder outlasted our wait or already refreshed: use what it stored, never replay ours.
            if (!$this->isExpired($current->getAttribute('providerAccessTokenExpiry'))) {
                return $current->getAttribute('providerAccessToken', '');
            }

            $refreshToken = $current->getAttribute('providerRefreshToken') ?? '';

            if (!\is_string($refreshToken)) {
                throw new Exception(Exception::GENERAL_PROVIDER_FAILURE, self::SIGN_IN);
            }

            if (!$this->isHeld($dbForPlatform, $lock, $holder)) {
                throw new Exception(Exception::GENERAL_RESOURCE_LOCKED);
            }

            try {
                $oauth2->refreshTokens($refreshToken);
            } catch (\Throwable) {
                throw new Exception(Exception::GENERAL_PROVIDER_FAILURE, self::SIGN_IN);
            }

            $accessToken = $oauth2->getAccessToken('');
            if (empty($accessToken)) {
                throw new Exception(Exception::GENERAL_PROVIDER_FAILURE, self::SIGN_IN);
            }

            $stored = $this->replace($dbForPlatform, 'identities', $current, 'providerRefreshToken', new Document([
                'providerAccessToken' => $accessToken,
                'providerRefreshToken' => $oauth2->getRefreshToken(''),
                'providerAccessTokenExpiry' => DateTime::addSeconds(new \DateTime(), (int)$oauth2->getAccessTokenExpiry('')),
            ]));

            return $stored === null
                ? $this->getUsableIdentity($dbForPlatform, $identity->getId())
                : $accessToken;
        } finally {
            $this->release($dbForPlatform, $lock, $holder);
        }
    }

    /**
     * Takes a refresh lock, or takes over one left behind, and returns the sequence that proves
     * who holds it. Null when another holder outlasts the wait.
     */
    private function acquire(Database $dbForPlatform, string $lock): ?string
    {
        for ($attempt = 1; $attempt <= self::LOCK_ATTEMPTS; $attempt++) {
            try {
                return $this->lock($dbForPlatform, $lock);
            } catch (Duplicate) {
                // Held by another request
            } catch (\Throwable $error) {
                if ($attempt === self::LOCK_ATTEMPTS) {
                    Console::warning('Error creating vcs lock ' . $lock . ': ' . $error->getMessage());
                }
            }

            \sleep(1);
        }

        return null;
    }

    private function lock(Database $dbForPlatform, string $lock): string
    {
        $create = fn (): string => (string) $dbForPlatform->createDocument(self::LOCK_COLLECTION, new Document(['$id' => $lock]))->getSequence();

        return $dbForPlatform->getAuthorization()->skip(function () use ($dbForPlatform, $lock, $create): string {
            try {
                return $create();
            } catch (Duplicate $error) {
                $current = $dbForPlatform->findOne(self::LOCK_COLLECTION, [Query::equal('$id', [$lock])]);

                if ($current->isEmpty() || new \DateTime($current->getCreatedAt()) >= new \DateTime('-' . self::LOCK_ABANDONED_AFTER . ' seconds')) {
                    throw $error;
                }

                // Only the row read above is removed, so of several takers one creates the next.
                $this->remove($dbForPlatform, (string) $current->getSequence());

                return $create();
            }
        });
    }

    private function isHeld(Database $dbForPlatform, string $lock, string $holder): bool
    {
        return !$dbForPlatform->getAuthorization()->skip(fn () => $dbForPlatform->findOne(self::LOCK_COLLECTION, [
            Query::equal('$id', [$lock]),
            Query::equal('$sequence', [$holder]),
        ]))->isEmpty();
    }

    /**
     * Releases a lock that is still the holder's own. A failure leaves it to be taken over, and
     * does not replace the outcome of the refresh.
     */
    private function release(Database $dbForPlatform, string $lock, string $holder): void
    {
        try {
            $dbForPlatform->getAuthorization()->skip(fn () => $this->remove($dbForPlatform, $holder));
        } catch (\Throwable $error) {
            Console::warning('Error releasing vcs lock ' . $lock . ': ' . $error->getMessage());
        }
    }

    private function remove(Database $dbForPlatform, string $holder): void
    {
        $dbForPlatform->deleteDocuments(self::LOCK_COLLECTION, [Query::equal('$sequence', [$holder])]);
    }

    private function read(Database $dbForPlatform, string $collection, string $id): Document
    {
        try {
            return $dbForPlatform->getAuthorization()->skip(fn () => $dbForPlatform->getDocument($collection, $id));
        } catch (\Throwable) {
            throw new Exception(Exception::GENERAL_RESOURCE_LOCKED);
        }
    }

    /**
     * Stores a pair over the one it replaces, and returns null when another pair was stored since.
     */
    private function replace(Database $dbForPlatform, string $collection, Document $current, string $key, Document $pair): ?Document
    {
        return $dbForPlatform->getAuthorization()->skip(fn () => $dbForPlatform->withTransaction(function () use ($dbForPlatform, $collection, $current, $key, $pair): ?Document {
            $stored = $dbForPlatform->getDocument($collection, $current->getId(), forUpdate: true);

            if ($stored->isEmpty() || $stored->getAttribute($key) !== $current->getAttribute($key)) {
                return null;
            }

            return $dbForPlatform->updateDocument($collection, $current->getId(), clone $pair);
        }));
    }

    private function withIdentity(Document $installation, ?Document $identity): Document
    {
        return (clone $installation)
            ->setAttribute('personalAccessToken', $installation->getAttribute('personalAccessToken') ?? $identity?->getAttribute('providerAccessToken'))
            ->setAttribute('personalRefreshToken', $installation->getAttribute('personalRefreshToken') ?? $identity?->getAttribute('providerRefreshToken'))
            ->setAttribute('personalAccessTokenExpiry', $installation->getAttribute('personalAccessTokenExpiry') ?? $identity?->getAttribute('providerAccessTokenExpiry'));
    }

    /**
     * @param Document $current The installation as stored, whose pair the new one replaces
     * @param callable(): bool $isHeld
     */
    private function exchange(Document $current, Database $dbForPlatform, OAuth2 $oauth2, ?Document $identity, callable $isHeld): Document
    {
        // A stored token that does not decrypt is neither null nor text. It is not missing, so
        // nothing may be stored over it.
        foreach (['personalAccessToken', 'personalRefreshToken'] as $key) {
            if (!\is_string($current->getAttribute($key) ?? '')) {
                throw new Exception(Exception::GENERAL_PROVIDER_FAILURE, self::RECONNECT);
            }
        }

        $refreshToken = $this->withIdentity($current, $identity)->getAttribute('personalRefreshToken');

        if (empty($refreshToken)) {
            throw new Exception(Exception::GENERAL_PROVIDER_FAILURE, 'This installation has no refresh token on file. Please reconnect it.');
        }

        if (!$isHeld()) {
            throw new Exception(Exception::GENERAL_RESOURCE_LOCKED);
        }

        try {
            $tokens = $oauth2->refreshTokens($refreshToken);
        } catch (OAuth2Exception $err) {
            $this->clear($current, $dbForPlatform, $err->getError());

            throw new Exception(Exception::GENERAL_PROVIDER_FAILURE, self::RECONNECT);
        } catch (\Throwable) {
            throw new Exception(Exception::GENERAL_PROVIDER_FAILURE, self::RECONNECT);
        }

        // GitHub answers a refused token with a 200 and an error body rather than a 4xx.
        $this->clear($current, $dbForPlatform, $tokens['error'] ?? '');

        $accessToken = $oauth2->getAccessToken('');

        // No token and no stated reason, so the provider may simply not have answered. Persisting
        // an empty token here would replace a pair that is possibly still good.
        if (empty($accessToken)) {
            throw new Exception(Exception::GENERAL_PROVIDER_FAILURE, self::RECONNECT);
        }

        // The provider has already rotated the family, so persist before anything else can fail.
        // Webhooks refresh as a guest, who may not update the installation: the write is the system's.
        $installation = $this->replace($dbForPlatform, 'installations', $current, 'personalRefreshToken', new Document([
            'personalAccessToken' => $accessToken,
            'personalRefreshToken' => $oauth2->getRefreshToken(''),
            'personalAccessTokenExpiry' => DateTime::addSeconds(new \DateTime(), (int)$oauth2->getAccessTokenExpiry('')),
        ]));

        if ($installation === null) {
            return $this->getUsableInstallation($dbForPlatform, $current->getId());
        }

        if (empty($oauth2->getUserID($accessToken))) {
            throw new Exception(Exception::GENERAL_PROVIDER_FAILURE, self::RECONNECT);
        }

        return $installation;
    }

    /**
     * Drops the stored pair when the provider states it refused the token, so later calls stop
     * replaying it. Only an explicit refusal counts: a timeout or a 5xx may pass, and clearing on
     * those would force a reconnect that was never needed.
     */
    private function clear(Document $current, Database $dbForPlatform, mixed $error): void
    {
        if (!\is_string($error) || !\in_array($error, ['invalid_grant', 'bad_refresh_token'], true)) {
            return;
        }

        $this->replace($dbForPlatform, 'installations', $current, 'personalRefreshToken', new Document([
            'personalAccessToken' => '',
            'personalRefreshToken' => '',
            'personalAccessTokenExpiry' => null,
        ]));
    }

    /**
     * Whether a token is expired or about to: one handed out must last for the work it is handed
     * out for, such as a review that renews its token only once it is close to expiring.
     */
    protected function isExpired(?string $expiry): bool
    {
        if (empty($expiry)) {
            return false;
        }

        try {
            return new \DateTime($expiry) < new \DateTime('+' . self::EXPIRY_MARGIN . ' seconds');
        } catch (\Throwable) {
            return false;
        }
    }

    protected function isUsable(Document $installation): bool
    {
        return !$installation->isEmpty()
            && !empty($installation->getAttribute('personalAccessToken'))
            && !$this->isExpired($installation->getAttribute('personalAccessTokenExpiry'));
    }

    private function getUsableInstallation(Database $dbForPlatform, string $id): Document
    {
        $current = $this->read($dbForPlatform, 'installations', $id);

        return $this->isUsable($current) ? $current : throw new Exception(Exception::GENERAL_RESOURCE_LOCKED);
    }

    private function getUsableIdentity(Database $dbForPlatform, string $id): string
    {
        $current = $this->read($dbForPlatform, 'identities', $id);
        $accessToken = $current->getAttribute('providerAccessToken');

        return \is_string($accessToken) && $accessToken !== '' && !$this->isExpired($current->getAttribute('providerAccessTokenExpiry'))
            ? $accessToken
            : throw new Exception(Exception::GENERAL_RESOURCE_LOCKED);
    }
}
