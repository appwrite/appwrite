<?php

declare(strict_types=1);

namespace Tests\Unit\Vcs;

use Appwrite\Auth\OAuth2;
use Appwrite\Auth\OAuth2\Exception as OAuth2Exception;
use Appwrite\Extend\Exception;
use Appwrite\Vcs\Factory;
use Appwrite\Vcs\InstallationTokens;
use Appwrite\Vcs\Locks;
use PHPUnit\Framework\MockObject\MockObject;
use PHPUnit\Framework\TestCase;
use Utopia\Cache\Cache;
use Utopia\Client\Adapter\Curl\Client as CurlAdapter;
use Utopia\Client\Client;
use Utopia\Database\Database;
use Utopia\Database\DateTime;
use Utopia\Database\Document;
use Utopia\Database\Exception\Duplicate;
use Utopia\Database\Query;
use Utopia\Database\Validator\Authorization;

final class InstallationTokensTest extends TestCase
{
    protected function db(): Database
    {
        $db = $this->createStub(Database::class);
        $db->method('getAuthorization')->willReturn(new Authorization());
        $db->method('getDocument')->willReturn(new Document());

        return $db;
    }

    public function testUnexpiredTokenIsNotRefreshed(): void
    {
        $installation = new Document([
            '$id' => 'installation1',
            'personalAccessToken' => 'valid-token',
            'personalRefreshToken' => 'valid-refresh',
            'personalAccessTokenExpiry' => DateTime::addSeconds(new \DateTime(), 3600),
        ]);

        $oauth2 = $this->fakeOAuth2();

        $result = (new InstallationTokens())->refresh($installation, $this->db(), $oauth2);

        $this->assertSame('valid-token', $result->getAttribute('personalAccessToken'));
        $this->assertSame(0, $oauth2->refreshCalls);
    }

    public function testMissingExpiryIsNotRefreshed(): void
    {
        $installation = new Document([
            '$id' => 'installation1',
            'personalAccessToken' => 'valid-token',
            'personalRefreshToken' => 'valid-refresh',
            'personalAccessTokenExpiry' => null,
        ]);

        $oauth2 = $this->fakeOAuth2();

        $result = (new InstallationTokens())->refresh($installation, $this->db(), $oauth2);

        $this->assertSame('valid-token', $result->getAttribute('personalAccessToken'));
        $this->assertSame(0, $oauth2->refreshCalls);
    }

    public function testInvalidExpiryIsNotRefreshed(): void
    {
        $installation = new Document([
            '$id' => 'installation1',
            'personalAccessToken' => 'valid-token',
            'personalRefreshToken' => 'valid-refresh',
            'personalAccessTokenExpiry' => 'not-a-date',
        ]);

        $oauth2 = $this->fakeOAuth2();

        $result = (new InstallationTokens())->refresh($installation, $this->db(), $oauth2);

        $this->assertSame('valid-token', $result->getAttribute('personalAccessToken'));
        $this->assertSame(0, $oauth2->refreshCalls);
    }

    public function testClearedInstallationIsReturnedWithoutCallingTheProvider(): void
    {
        // The state clear() leaves behind. GitHub works from here on its app credentials, and the
        // providers that need the token fail at the adapter with a definite reason.
        $installation = new Document([
            '$id' => 'installation1',
            'personalAccessToken' => '',
            'personalRefreshToken' => '',
            'personalAccessTokenExpiry' => null,
        ]);

        $db = $this->createMock(Database::class);
        $db->method('getAuthorization')->willReturn(new Authorization());
        $db->expects($this->never())->method('updateDocument');
        $db->expects($this->never())->method('createDocument');

        $oauth2 = $this->fakeOAuth2();

        $result = (new InstallationTokens())->refresh($installation, $db, $oauth2);

        $this->assertSame('', $result->getAttribute('personalAccessToken'));
        $this->assertSame(0, $oauth2->refreshCalls);
    }

    public function testExpiredTokenIsRefreshedAndPersisted(): void
    {
        $db = $this->stored($this->expired());

        $db->expects($this->once())
            ->method('updateDocument')
            ->with('installations', 'installation1', $this->callback(function (Document $update) {
                $this->assertSame('fresh-token', $update->getAttribute('personalAccessToken'));
                $this->assertSame('fresh-refresh', $update->getAttribute('personalRefreshToken'));
                return true;
            }))
            ->willReturnArgument(2);

        $oauth2 = $this->fakeOAuth2();

        $result = (new InstallationTokens())->refresh($this->expired(), $db, $oauth2);

        $this->assertSame('fresh-token', $result->getAttribute('personalAccessToken'));
        $this->assertSame(1, $oauth2->refreshCalls);
    }

    public function testTokenAboutToExpireIsRefreshed(): void
    {
        $db = $this->stored($this->expired());
        $db->expects($this->once())->method('updateDocument')->willReturnArgument(2);

        $oauth2 = $this->fakeOAuth2();

        // A token handed out now must outlast the work it is handed out for
        $installation = $this->expired()->setAttribute('personalAccessTokenExpiry', DateTime::addSeconds(new \DateTime(), InstallationTokens::EXPIRY_MARGIN - 60));
        $result = (new InstallationTokens())->refresh($installation, $db, $oauth2);

        $this->assertSame('fresh-token', $result->getAttribute('personalAccessToken'));
        $this->assertSame(1, $oauth2->refreshCalls);
    }

    public function testFallsBackToIdentityWhenInstallationHasNoTokens(): void
    {
        $installation = new Document(['$id' => 'installation1']);
        $identity = new Document([
            'providerAccessToken' => 'identity-token',
            'providerRefreshToken' => 'identity-refresh',
            'providerAccessTokenExpiry' => DateTime::addSeconds(new \DateTime(), 3600),
        ]);

        $oauth2 = $this->fakeOAuth2();

        $result = (new InstallationTokens())->refresh($installation, $this->db(), $oauth2, $identity);

        $this->assertSame('identity-token', $result->getAttribute('personalAccessToken'));
        $this->assertSame('identity-refresh', $result->getAttribute('personalRefreshToken'));
        $this->assertSame($identity->getAttribute('providerAccessTokenExpiry'), $result->getAttribute('personalAccessTokenExpiry'));
    }

    public function testMissingRefreshTokenThrowsClearError(): void
    {
        $installation = new Document([
            '$id' => 'installation1',
            'personalAccessToken' => 'stale-token',
            'personalRefreshToken' => null,
            'personalAccessTokenExpiry' => DateTime::addSeconds(new \DateTime(), -3600),
        ]);

        $oauth2 = $this->fakeOAuth2();

        try {
            (new InstallationTokens())->refresh($installation, $this->db(), $oauth2);
            $this->fail('Expected an Exception');
        } catch (Exception $e) {
            $this->assertSame(Exception::GENERAL_PROVIDER_FAILURE, $e->getType());
        }

        $this->assertSame(0, $oauth2->refreshCalls);
    }

    public function testFailedRefreshThrows(): void
    {
        $oauth2 = $this->fakeOAuth2(emptyUserId: true);

        $this->expectException(Exception::class);
        $this->expectExceptionMessage('Failed to refresh OAuth2 access token');
        (new InstallationTokens())->refresh($this->expired(), $this->stored($this->expired()), $oauth2);
    }

    public function testRotatedTokenIsPersistedWhenVerificationFails(): void
    {
        $db = $this->stored($this->expired());

        // The provider rotated the family, so the new pair has to land even though the call after it failed.
        $db->expects($this->once())
            ->method('updateDocument')
            ->with('installations', 'installation1', $this->callback(function (Document $update) {
                $this->assertSame('fresh-refresh', $update->getAttribute('personalRefreshToken'));
                return true;
            }))
            ->willReturnArgument(2);

        $oauth2 = $this->fakeOAuth2(emptyUserId: true);

        try {
            (new InstallationTokens())->refresh($this->expired(), $db, $oauth2);
            $this->fail('Expected an Exception');
        } catch (Exception $e) {
            $this->assertSame(Exception::GENERAL_PROVIDER_FAILURE, $e->getType());
        }
    }

    public function testRefusedRefreshTokenIsCleared(): void
    {
        $db = $this->stored($this->expired());

        $db->expects($this->once())
            ->method('updateDocument')
            ->with('installations', 'installation1', $this->callback(function (Document $update) {
                $this->assertSame('', $update->getAttribute('personalAccessToken'));
                $this->assertSame('', $update->getAttribute('personalRefreshToken'));
                $this->assertNull($update->getAttribute('personalAccessTokenExpiry'));
                return true;
            }))
            ->willReturnArgument(2);

        $oauth2 = $this->fakeOAuth2(refresh: 'refused');

        $this->expectException(Exception::class);
        (new InstallationTokens())->refresh($this->expired(), $db, $oauth2);
    }

    public function testInvalidGrantIsCleared(): void
    {
        $db = $this->stored($this->expired());

        $db->expects($this->once())
            ->method('updateDocument')
            ->with('installations', 'installation1', $this->callback(function (Document $update) {
                $this->assertSame('', $update->getAttribute('personalRefreshToken'));
                return true;
            }))
            ->willReturnArgument(2);

        $oauth2 = $this->fakeOAuth2(refresh: 'invalidGrant');

        $this->expectException(Exception::class);
        (new InstallationTokens())->refresh($this->expired(), $db, $oauth2);
    }

    public function testEmptyTokenResponseIsNotPersisted(): void
    {
        $db = $this->stored($this->expired());

        // A provider that answers without a token leaves nothing worth writing, and the stored
        // pair may still be good, so it has to survive.
        $db->expects($this->never())->method('updateDocument');

        $oauth2 = $this->fakeOAuth2(refresh: 'empty');

        $this->expectException(Exception::class);
        (new InstallationTokens())->refresh($this->expired(), $db, $oauth2);
    }

    public function testFailedRefreshCallIsNotPersisted(): void
    {
        $db = $this->stored($this->expired());

        $db->expects($this->never())->method('updateDocument');

        $oauth2 = $this->fakeOAuth2(refresh: 'throw');

        $this->expectException(Exception::class);
        (new InstallationTokens())->refresh($this->expired(), $db, $oauth2);
    }

    public function testTokenRefreshedByLockHolderIsReused(): void
    {
        $db = $this->stored(new Document([
            '$id' => 'installation1',
            'personalAccessToken' => 'already-refreshed-token',
            'personalRefreshToken' => 'already-refreshed-refresh',
            'personalAccessTokenExpiry' => DateTime::addSeconds(new \DateTime(), 3600),
        ]));
        $db->expects($this->never())->method('updateDocument');

        $oauth2 = $this->fakeOAuth2();

        $result = (new InstallationTokens())->refresh($this->expired(), $db, $oauth2);

        $this->assertSame('already-refreshed-token', $result->getAttribute('personalAccessToken'));
        $this->assertSame(0, $oauth2->refreshCalls);
    }

    public function testRefreshIsSerializedByLock(): void
    {
        $db = $this->stored($this->expired());
        $db->method('updateDocument')->willReturnArgument(2);
        $db->expects($this->once())->method('createDocument')->with('vcsCommentLocks');
        $db->expects($this->once())
            ->method('deleteDocuments')
            ->with('vcsCommentLocks', [Query::equal('$sequence', ['1'])]);

        $oauth2 = $this->fakeOAuth2();

        (new InstallationTokens())->refresh($this->expired(), $db, $oauth2);

        $this->assertSame(1, $oauth2->refreshCalls);
    }

    public function testLockIsReleasedWhenRefreshFails(): void
    {
        $db = $this->stored($this->expired());
        $db->expects($this->once())->method('deleteDocuments')->with('vcsCommentLocks');

        $oauth2 = $this->fakeOAuth2(refresh: 'throw');

        $this->expectException(Exception::class);
        $this->expectExceptionMessage('Failed to refresh OAuth2 access token');
        (new InstallationTokens())->refresh($this->expired(), $db, $oauth2);
    }

    public function testLockLeftBehindIsTakenOver(): void
    {
        $db = $this->createMock(Database::class);
        $db->method('getAuthorization')->willReturn(new Authorization());
        $db->method('getDocument')->willReturn($this->expired());
        $db->method('withTransaction')->willReturnCallback(fn (callable $callback): mixed => $callback());
        $db->method('updateDocument')->willReturnArgument(2);
        $db->method('findOne')->willReturnOnConsecutiveCalls($this->lock('1', -Locks::ABANDONED_AFTER - 1), $this->lock('2'));

        $attempts = 0;
        $db->expects($this->exactly(2))
            ->method('createDocument')
            ->willReturnCallback(function () use (&$attempts) {
                return ++$attempts === 1 ? throw new Duplicate('Document already exists') : $this->lock('2');
            });

        $removed = [];
        $db->method('deleteDocuments')->willReturnCallback(function (string $collection, array $queries) use (&$removed) {
            $removed[] = $queries[0]->getValue();
            return 1;
        });

        $oauth2 = $this->fakeOAuth2();
        $result = (new InstallationTokens())->refresh($this->expired(), $db, $oauth2);

        $this->assertSame('fresh-token', $result->getAttribute('personalAccessToken'));
        $this->assertSame(1, $oauth2->refreshCalls);
        // The lock left behind by its own sequence, then the one taken
        $this->assertSame(['1', '2'], $removed);
    }

    public function testPairOfTheIdentityIsStoredOnAnInstallationWithoutTokens(): void
    {
        $installation = new Document(['$id' => 'installation1']);
        $identity = new Document([
            'providerAccessToken' => 'identity-token',
            'providerRefreshToken' => 'identity-refresh',
            'providerAccessTokenExpiry' => DateTime::addSeconds(new \DateTime(), -3600),
        ]);

        $db = $this->stored($installation);
        $db->expects($this->once())->method('updateDocument')->with('installations', 'installation1')->willReturnArgument(2);

        $oauth2 = $this->fakeOAuth2();
        $result = (new InstallationTokens())->refresh($installation, $db, $oauth2, $identity);

        $this->assertSame('fresh-token', $result->getAttribute('personalAccessToken'));
        $this->assertSame('identity-refresh', $oauth2->refreshToken);
    }

    public function testPairStoredSinceIsKept(): void
    {
        $stored = new Document([
            '$id' => 'installation1',
            'personalAccessToken' => 'newer-token',
            'personalRefreshToken' => 'newer-refresh',
            'personalAccessTokenExpiry' => DateTime::addSeconds(new \DateTime(), 3600),
        ]);

        $db = $this->stored($this->expired(), $stored, $stored);
        $db->expects($this->never())->method('updateDocument');

        $result = (new InstallationTokens())->refresh($this->expired(), $db, $this->fakeOAuth2());

        $this->assertSame('newer-token', $result->getAttribute('personalAccessToken'));
    }

    public function testUnreadableTokenIsKept(): void
    {
        $db = $this->stored($this->expired()->setAttribute('personalRefreshToken', false));
        $db->expects($this->never())->method('updateDocument');

        $oauth2 = $this->fakeOAuth2();

        try {
            (new InstallationTokens())->refresh($this->expired(), $db, $oauth2);
            $this->fail('Expected an Exception');
        } catch (Exception $e) {
            $this->assertSame(Exception::GENERAL_PROVIDER_FAILURE, $e->getType());
        }

        $this->assertSame(0, $oauth2->refreshCalls);
    }

    /**
     * @param Document ...$installations What each read of the installation returns
     */
    private function stored(Document ...$installations): Database&MockObject
    {
        $db = $this->createMock(Database::class);
        $db->method('getAuthorization')->willReturn(new Authorization());
        $db->method('createDocument')->willReturn($this->lock('1'));
        $db->method('findOne')->willReturn($this->lock('1'));
        $db->method('withTransaction')->willReturnCallback(fn (callable $callback): mixed => $callback());

        $reads = \count($installations);
        $db->method('getDocument')->willReturnCallback(function () use (&$installations, &$reads) {
            return $reads-- > 1 ? \array_shift($installations) : $installations[0];
        });

        return $db;
    }

    private function lock(string $sequence, int $age = 0): Document
    {
        return new Document([
            '$id' => 'installation-installation1',
            '$sequence' => $sequence,
            '$createdAt' => DateTime::addSeconds(new \DateTime(), $age),
        ]);
    }

    protected function expired(): Document
    {
        return new Document([
            '$id' => 'installation1',
            'personalAccessToken' => 'stale-token',
            'personalRefreshToken' => 'stale-refresh',
            'personalAccessTokenExpiry' => DateTime::addSeconds(new \DateTime(), -3600),
        ]);
    }

    public function testGithubProviderSkipsPersonalTokenRefresh(): void
    {
        $installation = new Document([
            '$id' => 'installation1',
            'provider' => 'github',
            'personal' => true,
            'personalAccessToken' => 'stale-token',
            'personalRefreshToken' => 'stale-refresh',
            'personalAccessTokenExpiry' => DateTime::addSeconds(new \DateTime(), -3600),
        ]);

        // Empty registry: oauth2FromProvider('github') would throw if it were
        // ever called, proving GitHub never reaches the OAuth2 refresh path.
        $vcsFactory = new Factory($this->createStub(Cache::class), new Client(new CurlAdapter()), []);

        $result = (new InstallationTokens())->refreshForInstallation($installation, $this->db(), $vcsFactory);

        $this->assertSame('stale-token', $result->getAttribute('personalAccessToken'));
    }

    public function testNonGithubProviderStillRefreshesPersonalToken(): void
    {
        $oauth2 = $this->fakeOAuth2();
        $vcsFactory = new Factory($this->createStub(Cache::class), new Client(new CurlAdapter()), [
            'gitlab' => [
                'oauth2' => fn () => $oauth2,
                'variables' => [],
            ],
        ]);

        $db = $this->stored($this->expired());
        $db->expects($this->once())->method('updateDocument')->willReturnArgument(2);

        $installation = new Document([
            '$id' => 'installation1',
            'provider' => 'gitlab',
            'personal' => true,
            'personalAccessToken' => 'stale-token',
            'personalRefreshToken' => 'stale-refresh',
            'personalAccessTokenExpiry' => DateTime::addSeconds(new \DateTime(), -3600),
        ]);

        $result = (new InstallationTokens())->refreshForInstallation($installation, $db, $vcsFactory);

        $this->assertSame('fresh-token', $result->getAttribute('personalAccessToken'));
        $this->assertSame(1, $oauth2->refreshCalls);
    }

    /**
     * @param string $refresh One of: ok, refused, invalidGrant, empty, throw.
     */
    protected function fakeOAuth2(bool $emptyUserId = false, string $refresh = 'ok')
    {
        return new class ($emptyUserId, $refresh) extends OAuth2 {
            public int $refreshCalls = 0;
            public string $refreshToken = '';
            protected array $tokens = [];

            public function __construct(protected bool $emptyUserId, protected string $refresh)
            {
                parent::__construct(new Client(new CurlAdapter()), 'id', 'secret', '');
            }

            public function getName(): string
            {
                return 'fake';
            }

            public function getLoginURL(): string
            {
                return '';
            }

            protected function getTokens(string $code): array
            {
                return $this->tokens;
            }

            public function refreshTokens(string $refreshToken): array
            {
                $this->refreshCalls++;
                $this->refreshToken = $refreshToken;

                // GitHub states a refused token in a 200 body; GitLab and Gitea answer 400.
                // A request that never completed states nothing at all.
                $this->tokens = match ($this->refresh) {
                    'refused' => ['error' => 'bad_refresh_token'],
                    'invalidGrant' => throw new OAuth2Exception('{"error":"invalid_grant"}', 400),
                    'empty' => [],
                    'throw' => throw new \RuntimeException('connection timed out'),
                    default => [
                        'access_token' => 'fresh-token',
                        'refresh_token' => 'fresh-refresh',
                        'expires_in' => 3600,
                    ],
                };

                return $this->tokens;
            }

            public function getUserID(string $accessToken): string
            {
                return $this->emptyUserId ? '' : 'user1';
            }

            public function getUserEmail(string $accessToken): string
            {
                return '';
            }

            public function isEmailVerified(string $accessToken): bool
            {
                return true;
            }

            public function getUserName(string $accessToken): string
            {
                return '';
            }
        };
    }
}
