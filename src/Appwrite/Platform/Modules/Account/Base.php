<?php

namespace Appwrite\Platform\Modules\Account;

use Ahc\Jwt\JWT;
use Appwrite\Auth\AuthDevice;
use Appwrite\Auth\MFA\Type;
use Appwrite\Auth\SigningKey;
use Appwrite\Auth\Validator\EmailExchange;
use Appwrite\Bus\Events\EmailVerified;
use Appwrite\Bus\Events\SessionCreated;
use Appwrite\Detector\Detector;
use Appwrite\Event\Event;
use Appwrite\Event\Publisher\Delete as DeletePublisher;
use Appwrite\Event\Realtime;
use Appwrite\Extend\Exception;
use Appwrite\Geo\Geo;
use Appwrite\Messaging\Adapter\Mqtt;
use Appwrite\Platform\Action;
use Appwrite\Utopia\Database\Documents\Project;
use Appwrite\Utopia\Database\Documents\User;
use Appwrite\Utopia\Request;
use Appwrite\Utopia\Response;
use Utopia\Auth\Proof;
use Utopia\Auth\Proofs\Code as ProofsCode;
use Utopia\Auth\Proofs\Password as ProofsPassword;
use Utopia\Auth\Proofs\Token as ProofsToken;
use Utopia\Auth\Store;
use Utopia\Bus\Bus;
use Utopia\Config\Config;
use Utopia\Console\Console;
use Utopia\Database\Database;
use Utopia\Database\DateTime;
use Utopia\Database\Document;
use Utopia\Database\Exception\Duplicate;
use Utopia\Database\Id;
use Utopia\Database\Permission;
use Utopia\Database\Query;
use Utopia\Database\Role;
use Utopia\Database\Validator\Authorization;
use Utopia\Emails\Email;
use Utopia\Locale\Locale;
use Utopia\System\System;

abstract class Base extends Action
{
    /**
     * Where an OAuth2 provider sends the person back once they signed in there:
     * getOAuth2CallbackPath() on the host the request came to. The start of a flow
     * and its end must hand the provider the same URL, or it refuses the token
     * exchange, so both read it from here.
     */
    protected function getOAuth2Callback(string $provider, Document $project, Request $request): string
    {
        $protocol = System::getEnv('_APP_OPTIONS_FORCE_HTTPS') === 'disabled' ? 'http' : 'https';
        $port = $request->getPort();
        $callbackBase = $protocol . '://' . $request->getHostname();
        // An empty port means the host named none, so the scheme's default applies
        if ($port !== '' && $port !== ($protocol === 'https' ? '443' : '80')) {
            $callbackBase .= ':' . $port;
        }

        return $callbackBase . $this->getOAuth2CallbackPath($provider, $project);
    }

    /**
     * The route an OAuth2 provider sends the person back to. A flow that lands on
     * a route of its own overrides it, in the actions that route runs.
     */
    protected function getOAuth2CallbackPath(string $provider, Document $project): string
    {
        if ($project instanceof Project) {
            return $project->getOAuth2CallbackPath($provider);
        }

        return '/v1/account/sessions/oauth2/callback/' . $provider . '/' . $project->getId();
    }

    /**
     * What is known about the OAuth2 provider $provider: the `class` that talks to
     * it and its `name`, as the `oAuthProviders` config lists them. Empty for a
     * provider the config does not list. A flow whose provider is not in that
     * config overrides it and brings routes of its own: the stock routes accept
     * only the providers the config lists.
     *
     * @return array<string, mixed>
     */
    protected function getOAuth2Provider(string $provider): array
    {
        return Config::getParam('oAuthProviders', [])[$provider] ?? [];
    }

    /**
     * Console-only providers are listed so Console login can start a flow, but
     * they are not available on customer projects.
     */
    protected function assertOAuth2ProviderAvailable(string $provider, Document $project): void
    {
        if (!empty($this->getOAuth2Provider($provider)['console']) && $project->getId() !== 'console') {
            throw new Exception(Exception::PROJECT_PROVIDER_UNSUPPORTED);
        }
    }

    protected const OAUTH_DEFAULT_SUCCESS = '/auth/oauth2/success';
    protected const OAUTH_DEFAULT_FAILURE = '/auth/oauth2/failure';

    /**
     * The account behind the token stored under $tokenId, when $secret matches that token. Only that token counts, so
     * an ID is worth one code and the route's per-ID limit caps guesses per code, as it did per account before.
     *
     * @param list<Proof> $proofs
     * @return array{0: User, 1: Document|false}
     */
    protected function verifyFiledToken(string $tokenId, string $secret, ?int $type, array $proofs, Database $dbForProject, Authorization $authorization): array
    {
        $token = $authorization->skip(fn () => $dbForProject->getDocument('tokens', $tokenId));
        // An account is read even for an unknown ID, so a dead ID answers in the time a live one takes
        /** @var User $owner */
        $owner = $authorization->skip(fn () => $dbForProject->getDocument('users', $token->getAttribute('userId', $tokenId)));

        foreach ($proofs as $proof) {
            $verified = $owner->isEmpty() ? false : $owner->tokenVerify($type, $secret, $proof);
            if ($verified && $verified->getId() === $token->getId()) {
                return [$owner, $verified];
            }
        }

        return [$owner, false];
    }

    /**
     * The token $tokenId names, or a token of the account it names: clients that predate tokenId send the account's ID
     * that magic URL and OAuth2 redirects and server-created tokens gave them.
     *
     * @param list<Proof> $proofs
     * @return array{0: User, 1: Document|false}
     */
    protected function verifyToken(string $tokenId, string $secret, ?int $type, array $proofs, Database $dbForProject, Authorization $authorization): array
    {
        [$owner, $verified] = $this->verifyFiledToken($tokenId, $secret, $type, $proofs, $dbForProject, $authorization);
        if ($verified) {
            return [$owner, $verified];
        }

        /** @var User $account */
        $account = $authorization->skip(fn () => $dbForProject->getDocument('users', $tokenId));

        foreach ($proofs as $proof) {
            $verified = $account->isEmpty() ? false : $account->tokenVerify($type, $secret, $proof);
            if ($verified) {
                return [$account, $verified];
            }
        }

        return [$account, false];
    }

    /**
     * The challenge a QR token is stored as, empty when $tokenId names none. The ID may name any other challenge, which
     * is no QR token. It belongs to no user until it is approved, so it is read past its permissions.
     */
    protected function getQRToken(string $tokenId, Database $dbForProject, Authorization $authorization, bool $forUpdate = false): Document
    {
        $challenge = $authorization->skip(fn () => $dbForProject->getDocument('challenges', $tokenId, forUpdate: $forUpdate));

        return $challenge->getAttribute('type') === CHALLENGE_TYPE_QR ? $challenge : new Document();
    }

    /**
     * What the API shows of a QR token: never its secret, and the device asking to be signed in by name.
     */
    protected function getQRTokenOutput(Document $token, Locale $locale): Document
    {
        $qr = $token->getAttribute('qr', []);
        $detector = new Detector($qr['userAgent'] ?? '');

        return new Document(\array_merge(
            [
                '$id' => $token->getId(),
                '$createdAt' => $token->getCreatedAt(),
                'url' => $qr['url'] ?? '',
                'phrase' => $qr['phrase'] ?? '',
                'status' => $this->getQRTokenStatus($token),
                'expire' => $token->getAttribute('expire'),
                'ip' => $qr['ip'] ?? '',
                'countryCode' => $qr['countryCode'] ?? '',
                'countryName' => $locale->getText('countries.' . ($qr['countryCode'] ?? ''), $locale->getText('locale.country.unknown')),
            ],
            $detector->getOS(),
            $detector->getClient(),
            $detector->getDevice()
        ));
    }

    /**
     * The status a QR token reads as. Nothing stores `expired`: a token still pending past its expiry reads as expired,
     * and a decision made in time stays the decision.
     */
    protected function getQRTokenStatus(Document $token): string
    {
        $status = $token->getAttribute('qr', [])['status'] ?? QR_TOKEN_STATUS_PENDING;
        if ($status === QR_TOKEN_STATUS_PENDING && DateTime::formatTz($token->getAttribute('expire')) < DateTime::formatTz(DateTime::now())) {
            return QR_TOKEN_STATUS_EXPIRED;
        }

        return $status;
    }

    protected function createSession(string $tokenId, string $secret, Request $request, Response $response, User $user, Database $dbForProject, Document $project, array $platform, Locale $locale, Geo $geo, Event $queueForEvents, Bus $bus, Store $store, ProofsToken $proofForToken, ProofsCode $proofForCode, bool $domainVerification, ?string $cookieDomain, Authorization $authorization, Mqtt $mqtt, Realtime $queueForRealtime, ?Document $authDevice, DeletePublisher $publisherForDeletes): void
    {
        // Attempt to decode secret as a JWT (used by OAuth2 token flow to carry provider info)
        $oauthProvider = null;
        $oauthIdentity = null;
        try {
            $payload = SigningKey::decode($secret, maxAge: 60);

            if (empty($payload['provider'])) {
                throw new Exception(Exception::USER_INVALID_TOKEN);
            }

            $oauthProvider = $payload['provider'];
            $oauthIdentity = $payload['identity'] ?? null;
            $secret = $payload['secret'];
        } catch (\Ahc\Jwt\JWTException) {
            // Not a JWT — use secret as-is (non-OAuth flows)
        }

        [$userFromRequest, $verifiedToken] = $this->verifyToken($tokenId, $secret, null, [$proofForToken, $proofForCode], $dbForProject, $authorization);

        if (!$verifiedToken) {
            // Could mean invalid/expired JWT, or expired secret
            throw new Exception(Exception::USER_INVALID_TOKEN);
        }

        // OAuth2 tokens must have a provider from the JWT
        if ($verifiedToken->getAttribute('type') === TOKEN_TYPE_OAUTH2 && $oauthProvider === null) {
            throw new Exception(Exception::USER_INVALID_TOKEN);
        }

        $user->setAttributes($userFromRequest->getArrayCopy());

        $duration = $project->getAttribute('auths', [])['duration'] ?? TOKEN_EXPIRATION_LOGIN_LONG;
        $detector = new Detector($request->getUserAgent('UNKNOWN'));
        $sessionSecret = $proofForToken->generate();

        $factor = (match ($verifiedToken->getAttribute('type')) {
            TOKEN_TYPE_MAGIC_URL,
            TOKEN_TYPE_OAUTH2,
            TOKEN_TYPE_EMAIL => Type::EMAIL,
            TOKEN_TYPE_PHONE => Type::PHONE,
            TOKEN_TYPE_GENERIC => 'token',
            TOKEN_TYPE_PASSKEY => Type::PASSKEY,
            TOKEN_TYPE_QR => 'qr',
            default => throw new Exception(Exception::USER_INVALID_TOKEN)
        });

        $provider = match ($verifiedToken->getAttribute('type')) {
            TOKEN_TYPE_MAGIC_URL => SESSION_PROVIDER_MAGIC_URL,
            TOKEN_TYPE_PHONE => SESSION_PROVIDER_PHONE,
            TOKEN_TYPE_OAUTH2 => $oauthProvider,
            TOKEN_TYPE_PASSKEY => SESSION_PROVIDER_PASSKEY,
            TOKEN_TYPE_QR => SESSION_PROVIDER_QR,
            default => SESSION_PROVIDER_TOKEN,
        };

        // An account can hold several identities with one provider, and the token names the one that signed in:
        // the session is that identity's and no other's. A token issued before it named one falls back to any of them
        $identityQueries = [
            Query::equal('userInternalId', [$user->getSequence()]),
            Query::equal('provider', [$oauthProvider]),
        ];
        if (\is_string($oauthIdentity) && $oauthIdentity !== '') {
            $identityQueries[] = Query::equal('$id', [$oauthIdentity]);
        }

        // For OAuth2 tokens, carry the provider credentials from the identity onto the session,
        // mirroring the cookie-based createOAuth2Session flow.
        $providerCredentials = [];
        if ($verifiedToken->getAttribute('type') === TOKEN_TYPE_OAUTH2) {
            $identity = $authorization->skip(fn () => $dbForProject->findOne('identities', $identityQueries));

            if (!$identity->isEmpty()) {
                $providerCredentials = [
                    'providerUid' => $identity->getAttribute('providerUid'),
                    'providerAccessToken' => $identity->getAttribute('providerAccessToken'),
                    'providerRefreshToken' => $identity->getAttribute('providerRefreshToken'),
                    'providerAccessTokenExpiry' => $identity->getAttribute('providerAccessTokenExpiry'),
                ];
            }
        }

        $geoRecord = $geo->get($request->getClientIP());
        $session = new Document(array_merge(
            [
                '$id' => Id::unique(),
                'userId' => $user->getId(),
                'userInternalId' => $user->getSequence(),
                // The account switching device the session joins, when the browser holds one
                'deviceId' => $authDevice?->getId() ?? '',
                'deviceInternalId' => $authDevice?->getSequence() ?? '',
                'provider' => $provider,
                'secret' => $proofForToken->hash($sessionSecret), // One way hash encryption to protect DB leak
                'userAgent' => $request->getUserAgent('UNKNOWN'),
                'ip' => $request->getClientIP(),
                'factors' => [$factor],
                'countryCode' => \strtolower($geoRecord->getCountryCode()),
                'continentCode' => $geoRecord->getContinentCode() === '--' ? null : $geoRecord->getContinentCode(),
                'latitude' => $geoRecord->getLatitude(),
                'longitude' => $geoRecord->getLongitude(),
                'timeZone' => $geoRecord->getTimeZone(),
                'weatherCode' => $geoRecord->getWeatherCode(),
                'postalCode' => $geoRecord->getPostalCode(),
                'autonomousSystemNumber' => $geoRecord->getAutonomousSystemNumber(),
                'autonomousSystemOrganization' => $geoRecord->getAutonomousSystemOrganization(),
                'connectionType' => $geoRecord->getConnectionType(),
                'connectionUsageType' => $geoRecord->getConnectionUsageType(),
                'connectionOrganization' => $geoRecord->getConnectionOrganization(),
                'isp' => $geoRecord->getIsp(),
                'expire' => DateTime::addSeconds(new \DateTime(), $duration)
            ],
            $providerCredentials,
            $detector->getOS(),
            $detector->getClient(),
            $detector->getDevice()
        ));

        if ($verifiedToken->getAttribute('type') === TOKEN_TYPE_OAUTH2) {
            $identity = $authorization->skip(fn () => $dbForProject->findOne('identities', $identityQueries));

            if ($identity->isEmpty()) {
                throw new Exception(Exception::USER_INVALID_TOKEN);
            }

            $session
                ->setAttribute('providerUid', $identity->getAttribute('providerUid'))
                ->setAttribute('providerRefreshToken', $identity->getAttribute('providerRefreshToken'))
                ->setAttribute('providerAccessToken', $identity->getAttribute('providerAccessToken'))
                ->setAttribute('providerAccessTokenExpiry', $identity->getAttribute('providerAccessTokenExpiry'))
                ->setAttribute('factors', \array_merge($session->getAttribute('factors', []), ['oauth2']));
        }

        // A user-verified passkey proves possession and a biometric or PIN, so it counts as both factors
        if ($verifiedToken->getAttribute('type') === TOKEN_TYPE_PASSKEY) {
            $session
                ->setAttribute('factors', [Type::PASSKEY, Type::USER_VERIFICATION])
                ->setAttribute('mfaUpdatedAt', DateTime::now());
        }

        // The device that approved holds the second factor already, so the user is not asked for it again. Nothing was
        // verified on this device, so mfaUpdatedAt stays empty and changing MFA settings here still needs a challenge
        if ($verifiedToken->getAttribute('type') === TOKEN_TYPE_QR) {
            $qrToken = $this->getQRToken($verifiedToken->getId(), $dbForProject, $authorization);

            if ($qrToken->getAttribute('qr', [])['mfa'] ?? false) {
                $session->setAttribute('factors', [$factor, 'mfa']);
            }
        }

        $authorization->addRole(Role::user($user->getId())->toString());

        // Magic URL and email OTP prove the email, a phone OTP proves the phone
        $verification = match ($verifiedToken->getAttribute('type')) {
            TOKEN_TYPE_MAGIC_URL, TOKEN_TYPE_EMAIL => 'emailVerification',
            TOKEN_TYPE_PHONE => 'phoneVerification',
            default => null,
        };

        // Claim the token and issue the session together: of concurrent exchanges only the one that deletes the token
        // gets a session, and a failed insert rolls the claim back so the token can be retried. The user row lock
        // orders this against an address change, which deletes the token and resets the verification it proves
        $claimed = false;
        $emailVerified = false;
        $session = $dbForProject->withTransaction(function () use ($dbForProject, $authorization, $verifiedToken, $session, $user, $verification, $project, &$claimed, &$emailVerified, $mqtt) {
            $claimed = false; // A retried attempt starts over
            $emailVerified = false;
            /** @var User $locked */
            $locked = $authorization->skip(fn () => $dbForProject->getDocument('users', $user->getId(), forUpdate: true));

            if (!$authorization->skip(fn () => $dbForProject->deleteDocument('tokens', $verifiedToken->getId()))) {
                throw new Exception(Exception::USER_INVALID_TOKEN);
            }

            // Proving an unverified email or phone claims the account, so whoever registered it keeps no other way in.
            // MFA in force is left alone: the address alone must not discard a second factor, so the session stays short of
            // factors and the address stays unverified until the account is signed into with that factor
            $guarded = $locked->getMinimumFactors() > 1;
            if ($verification !== null && !$locked->getAttribute($verification, false) && !$guarded) {
                $proven = $verification === 'phoneVerification' ? MESSAGE_TYPE_SMS : MESSAGE_TYPE_EMAIL;
                $authorization->skip(fn () => User::revokeCredentials($dbForProject, $user, $project, $proven, $mqtt));
                $claimed = true;
            }

            $session = $dbForProject->createDocument('sessions', $session
                ->setAttribute('$permissions', [
                    Permission::read(Role::user($user->getId())),
                    Permission::update(Role::user($user->getId())),
                    Permission::delete(Role::user($user->getId())),
                ]));

            if ($verification !== null && !$guarded) {
                $emailVerified = $verification === 'emailVerification' && !$locked->getAttribute('emailVerification', false);
                $dbForProject->updateDocument('users', $user->getId(), new Document([$verification => true]));
                $user->setAttribute($verification, true);
            }

            return $session;
        });

        $dbForProject->purgeCachedDocument('users', $user->getId());

        if ($claimed) {
            try {
                $mqtt->revoke($project->getId(), $user->getId());
            } catch (\Throwable $error) {
                Console::error('Failed to revoke MQTT connections: ' . $error->getMessage());
            }

            // Sent before the request's own event, which would otherwise reach the registrant with the claimant's data
            (clone $queueForRealtime)
                ->reset()
                ->setProject($project)
                ->setEvent('users.[userId].sessions.delete')
                ->setParam('userId', $user->getId())
                ->trigger();
        }

        if ($emailVerified) {
            $bus->dispatch(new EmailVerified(user: $user->getArrayCopy(), project: $project->getArrayCopy()));
        }

        $bus->dispatch(new SessionCreated(
            user: $user->getArrayCopy(),
            project: $project->getArrayCopy(),
            session: $session->getArrayCopy(),
            locale: $locale->default,
        ));

        $encoded = $store
            ->setProperty('id', $user->getId())
            ->setProperty('secret', $sessionSecret)
            ->encode();

        if (!$domainVerification) {
            $response->addHeader('X-Fallback-Cookies', \json_encode([$store->getKey() => $encoded]));
        }

        $expire = DateTime::addSeconds(new \DateTime(), $duration);
        $protocol = $request->getProtocol();

        $response
            ->addCookie($store->getKey() . '_legacy', $encoded, (new \DateTime($expire))->getTimestamp(), '/', $cookieDomain, ('https' == $protocol), true, null)
            ->addCookie($store->getKey(), $encoded, (new \DateTime($expire))->getTimestamp(), '/', $cookieDomain, ('https' == $protocol), true, Config::getParam('cookieSamesite'))
            ->setStatusCode(Response::STATUS_CODE_CREATED);

        // The session joins the account switching device and becomes its active one, before the
        // response goes out so the device reads consistently on the client's next request
        if ($authDevice !== null) {
            $authDevice = AuthDevice::attach($dbForProject, $authorization, $proofForToken, $authDevice, $session, $publisherForDeletes, $project, $mqtt);
            AuthDevice::refreshCookie($request, $response, $project, $authDevice, $protocol, $domainVerification, $cookieDomain);
        }

        $countryName = $locale->getText('countries.' . strtolower($session->getAttribute('countryCode')), $locale->getText('locale.country.unknown'));

        $session
            ->setAttribute('current', true)
            ->setAttribute('countryName', $countryName)
            ->setAttribute('userName', $user->getAttribute('name', ''))
            ->setAttribute('expire', $expire)
            ->setAttribute('secret', $encoded)
        ;

        $queueForEvents
            ->setParam('userId', $user->getId())
            ->setParam('sessionId', $session->getId())
            ->setPayload($response->output($session, Response::MODEL_SESSION), sensitive: ['secret', 'providerAccessToken', 'providerRefreshToken']);

        $response->dynamic($session, Response::MODEL_SESSION);
    }

    /**
     * An external sign-in that reaches an account only through its email address, rather than through an identity
     * already linked to it, proves control of that mailbox and nothing more. The session it creates carries the oauth2
     * factor, which stands in for a second factor, and the identity it links keeps signing in the same way, so an
     * account that requires a second factor is not adopted like this. Its owner signs in with that factor and connects
     * the provider from the signed-in session. An edition whose sign-in issues only a first factor, and so still goes
     * through the MFA challenge, can override this to allow adoption for that provider.
     */
    protected function canAdoptByEmail(User $user, string $provider): bool
    {
        return $user->getMinimumFactors() < 2;
    }


    /**
     * Resolve the ID token to a user: an existing identity wins, then a
     * verified-email match adopts the account, otherwise a new user is
     * created. Mutates `$user` in place. Shared by every external identity sign-in; mirrors the browser OAuth2 flow.
     *
     * @return array{?Document, ?Document, ?Document} the user and email target created by
     *     this request, if any, so they can be rolled back later, and the identity an existing
     *     user was resolved through, which must still exist when the sign-in is persisted
     */
    protected function resolveUser(User $user, string $provider, string $sub, string $providerEmail, bool $isVerified, string $name, Database $dbForProject, Document $project, array $plan, ProofsPassword $proofForPassword, Authorization $authorization, Mqtt $mqtt, Realtime $queueForRealtime, Bus $bus, ?EmailExchange $emailExchange = null): array
    {
        $identity = $dbForProject->findOne('identities', [
            Query::equal('provider', [$provider]),
            Query::equal('providerUid', [$sub]),
        ]);

        $ground = null;
        if (!$identity->isEmpty()) {
            $user->setAttributes($dbForProject->getDocument('users', $identity->getAttribute('userId'))->getArrayCopy());
            $ground = $identity;
        }

        $email = $providerEmail;
        $emails = [$email];
        $emailMetadata = [
            'emailCanonical' => null,
            'emailIsCanonical' => null,
            'emailIsCorporate' => null,
            'emailIsDisposable' => null,
            'emailIsFree' => null,
        ];
        $canonicalize = false;
        if ($user->isEmpty() && !empty($providerEmail)) {
            [$email, $emails, $emailMetadata, $canonicalize] = $this->parseEmail($providerEmail, $isVerified, $project, $plan);
        }

        // If user is not found, check if there is a user with the same email
        if ($user->isEmpty() && !empty($email)) {
            $userWithEmail = $dbForProject->findOne('users', [
                Query::equal('email', $emails),
            ]);
            if (!$userWithEmail->isEmpty()) {
                if (!$isVerified) {
                    throw new Exception(Exception::GENERAL_BAD_REQUEST);
                }
                $user->setAttributes($userWithEmail->getArrayCopy());
                // The provider verified this address, or its canonical form on the same domain
                if ((new Email($user->getAttribute('email')))->getDomain() === (new Email($providerEmail))->getDomain()) {
                    // Proving an unverified address claims the account, so whoever registered it keeps no other way in.
                    // The claim takes the user row lock, so of two concurrent claims only the first revokes, and a
                    // request that re-checks the account under the same lock finds it already claimed
                    $address = $user->getAttribute('email');
                    $claimed = $authorization->skip(fn () => User::claim($dbForProject, $user, $project, mqtt: $mqtt));

                    if ($user->getAttribute('email') !== $address) {
                        throw new Exception(Exception::GENERAL_BAD_REQUEST);
                    }

                    if ($claimed) {
                        $dbForProject->purgeCachedDocument('users', $user->getId());

                        // The claim is what verified the address, before the caller reads the stored row
                        $bus->dispatch(new EmailVerified(user: $user->getArrayCopy(), project: $project->getArrayCopy()));

                        try {
                            $mqtt->revoke($project->getId(), $user->getId());
                        } catch (\Throwable $error) {
                            Console::error('Failed to revoke MQTT connections: ' . $error->getMessage());
                        }

                        // Sent before the request's own event, which would otherwise reach the registrant with the claimant's data
                        (clone $queueForRealtime)
                            ->reset()
                            ->setProject($project)
                            ->setEvent('users.[userId].sessions.delete')
                            ->setParam('userId', $user->getId())
                            ->trigger();
                    }
                }
                // After the claim: an unverified address has just had its registrant's credentials, MFA included,
                // revoked, so only an account whose address was already proven is refused here
                if (!$this->canAdoptByEmail($user, $provider)) {
                    throw new Exception(Exception::USER_MORE_FACTORS_REQUIRED);
                }
            }
        }

        // If user is not found, check if there is an identity with the same email
        if ($user->isEmpty() && !empty($providerEmail)) {
            $identityWithMatchingEmail = $dbForProject->findOne('identities', [
                Query::equal('providerEmail', [$providerEmail]),
            ]);
            if (!$identityWithMatchingEmail->isEmpty()) {
                if (!$isVerified) {
                    throw new Exception(Exception::GENERAL_BAD_REQUEST);
                }
                $user->setAttributes($dbForProject->getDocument('users', $identityWithMatchingEmail->getAttribute('userId'))->getArrayCopy());
                if (!$this->canAdoptByEmail($user, $provider)) {
                    throw new Exception(Exception::USER_MORE_FACTORS_REQUIRED);
                }
                $ground = $identityWithMatchingEmail;
            }
        }

        if (!$user->isEmpty()) {
            return [null, null, $ground];
        }

        // Last option -> create the user
        $limit = $project->getAttribute('auths', [])['limit'] ?? 0;
        if ($limit !== 0) {
            $total = $dbForProject->count('users', max: APP_LIMIT_USERS);
            if ($total >= $limit) {
                throw new Exception(Exception::USER_COUNT_EXCEEDED);
            }
        }

        $this->assertEmailPolicy($emailMetadata, $email, $canonicalize, $project, $plan, $emailExchange);

        try {
            $userId = Id::unique();
            $user->setAttributes([
                '$id' => $userId,
                '$permissions' => [
                    Permission::read(Role::any()),
                    Permission::update(Role::user($userId)),
                    Permission::delete(Role::user($userId)),
                ],
                'email' => $email ?: null,
                'emailVerification' => !empty($email) && $isVerified, // Trust the provider's attestation, not the mere fact an email was returned
                'status' => true,
                'password' => null,
                'hash' => $proofForPassword->getHash()->getName(),
                'hashOptions' => $proofForPassword->getHash()->getOptions(),
                'passwordUpdate' => null,
                'registration' => DateTime::now(),
                'reset' => false,
                'name' => $name,
                'mfa' => false,
                'prefs' => new \stdClass(),
                'sessions' => null,
                'tokens' => null,
                'memberships' => null,
                'authenticators' => null,
                'search' => implode(' ', \array_filter([$userId, $email, $name])),
                'accessedAt' => DateTime::now(),
                'emailCanonical' => $emailMetadata['emailCanonical'],
                'emailIsCanonical' => $emailMetadata['emailIsCanonical'],
                'emailIsCorporate' => $emailMetadata['emailIsCorporate'],
                'emailIsDisposable' => $emailMetadata['emailIsDisposable'],
                'emailIsFree' => $emailMetadata['emailIsFree'],
            ]);

            $user->removeAttribute('$sequence');
            $userDoc = $authorization->skip(fn () => $dbForProject->createDocument('users', $user));
            $newTarget = null;
            if (!empty($email)) {
                $newTarget = $dbForProject->createDocument('targets', new Document([
                    '$permissions' => [
                        Permission::read(Role::user($user->getId())),
                        Permission::update(Role::user($user->getId())),
                        Permission::delete(Role::user($user->getId())),
                    ],
                    'userId' => $userDoc->getId(),
                    'userInternalId' => $userDoc->getSequence(),
                    'providerType' => MESSAGE_TYPE_EMAIL,
                    'identifier' => $email,
                ]));
            }

            return [$userDoc, $newTarget, null];
        } catch (Duplicate) {
            throw new Exception(Exception::USER_ALREADY_EXISTS);
        }
    }

    /**
     * Create the (provider, sub) identity for the user with the given attributes, or
     * apply the changes to the one that exists. Guards against attaching an email
     * already bound to another user's identity.
     *
     * @param array<string, mixed> $attributes Provider-specific attributes stored with a new identity
     * @param array<string, mixed> $changes Attributes refreshed on an existing identity
     */
    protected function upsertIdentity(User $user, string $provider, string $sub, string $providerEmail, array $attributes, array $changes, Database $dbForProject, Authorization $authorization, ?Document $newUser, ?Document $newTarget): void
    {
        $conflict = null;

        try {
            $this->writeIdentity($user, $provider, $sub, $providerEmail, $attributes, $changes, $dbForProject, $conflict);
        } catch (Duplicate) {
            // The (provider, providerUid) unique index guards the same identity being connected to two users
            $conflict = Exception::USER_ALREADY_EXISTS;
        }

        if ($conflict !== null) {
            $this->dropNewUser($dbForProject, $authorization, $newUser, $newTarget);
            throw new Exception($conflict);
        }
    }

    /**
     * The write behind upsertIdentity(), for a caller that persists the sign-in in a transaction of its own and
     * cleans up after a conflict once that has rolled back. Returns the identity it linked, or null when it
     * refreshed the one that exists or the link did not hold, in which case `$conflict` names the error to fail
     * with. A link made inside a transaction is confirmed with User::confirmIdentity() after the commit.
     *
     * @param array<string, mixed> $attributes Provider-specific attributes stored with a new identity
     * @param array<string, mixed> $changes Attributes refreshed on an existing identity
     * @throws Duplicate when (provider, sub) is already linked to another user
     */
    protected function writeIdentity(Document $user, string $provider, string $sub, string $providerEmail, array $attributes, array $changes, Database $dbForProject, ?string &$conflict): ?Document
    {
        $conflict = null;

        $identity = $dbForProject->findOne('identities', [
            Query::equal('userInternalId', [$user->getSequence()]),
            Query::equal('provider', [$provider]),
            Query::equal('providerUid', [$sub]),
        ]);

        if (!$identity->isEmpty()) {
            if ($changes !== []) {
                $dbForProject->updateDocument('identities', $identity->getId(), new Document($changes));
            }

            return null;
        }

        $identity = new Document(\array_merge([
            '$id' => Id::unique(),
            '$permissions' => [
                Permission::read(Role::any()),
                Permission::update(Role::user($user->getId())),
                Permission::delete(Role::user($user->getId())),
            ],
            'userInternalId' => $user->getSequence(),
            'userId' => $user->getId(),
            'provider' => $provider,
            'providerUid' => $sub,
            'providerEmail' => $providerEmail,
        ], $attributes));

        if (!User::linkIdentity($dbForProject, $identity)) {
            /** Return a generic bad request to prevent exposing existing accounts */
            $conflict = Exception::GENERAL_BAD_REQUEST;

            return null;
        }

        return $identity;
    }

    /**
     * Delete the user and email target a sign-in created, when what it went on to link did not hold.
     */
    protected function dropNewUser(Database $dbForProject, Authorization $authorization, ?Document $newUser, ?Document $newTarget): void
    {
        if ($newUser === null) {
            return;
        }

        $authorization->skip(function () use ($dbForProject, $newUser, $newTarget) {
            if ($newTarget !== null) {
                $dbForProject->deleteDocument('targets', $newTarget->getId());
            }
            $dbForProject->deleteDocument('users', $newUser->getId());
        });
    }

    /**
     * Parse and optionally canonicalize the provider email, producing the
     * email to store, the list of equivalent emails to match against, and the
     * email metadata attributes.
     *
     * @return array{string, string[], array<string, mixed>, bool}
     */
    protected function parseEmail(string $providerEmail, bool $isVerified, Document $project, array $plan): array
    {
        try {
            $parsedEmail = new Email($providerEmail);
            $canonical = $parsedEmail->getCanonical();
            $canonicalize = (
                $project->getId() === 'console'
                || empty($plan)
                || ($plan['supportsCanonicalEmailValidation'] ?? false)
            )
                && ($project->getAttribute('auths', [])['canonicalEmails'] ?? false)
                && $isVerified;
            // Keep the provider domain for delivery (e.g. live.com must
            // not become outlook.com). Still canonicalize the local part.
            if ($canonicalize) {
                $canonicalLocal = \explode('@', $canonical, 2)[0];
                $providerDomain = \explode('@', \mb_strtolower($providerEmail), 2)[1] ?? '';
                $email = $canonicalLocal . '@' . $providerDomain;
            } else {
                $email = $providerEmail;
            }
            // Match existing users by the provider's own address only, never by a cross-domain canonical form
            $emails = \array_values(\array_unique(\array_filter([$email, $providerEmail, \mb_strtolower($providerEmail)])));
            $emailMetadata = [
                'emailCanonical' => $canonical,
                'emailIsCanonical' => \mb_strtolower($email) === $canonical,
                'emailIsCorporate' => $parsedEmail->isCorporate(),
                'emailIsDisposable' => $parsedEmail->isDisposable(),
                'emailIsFree' => $parsedEmail->isFree(),
            ];

            return [$email, $emails, $emailMetadata, $canonicalize];
        } catch (\Throwable) {
            throw new Exception(Exception::GENERAL_INVALID_EMAIL);
        }
    }

    /**
     * Enforce the project's email policies (disposable, canonical, free,
     * corporate), each gated on plan support, and the mail servers the
     * console refuses.
     */
    protected function assertEmailPolicy(array $emailMetadata, string $email, bool $canonicalize, Document $project, array $plan, ?EmailExchange $emailExchange = null): void
    {
        if (empty($email)) {
            return;
        }

        if ((($project->getId() === 'console') || empty($plan) || ($plan['supportsDisposableEmailValidation'] ?? false)) && ($project->getAttribute('auths', [])['disposableEmails'] ?? false) && $emailMetadata['emailIsDisposable']) {
            throw new Exception(Exception::USER_EMAIL_DISPOSABLE);
        }

        // When $canonicalize is true we already applied delivery-safe
        // local-part normalization while preserving the provider domain.
        if ((($project->getId() === 'console') || empty($plan) || ($plan['supportsCanonicalEmailValidation'] ?? false)) && ($project->getAttribute('auths', [])['canonicalEmails'] ?? false) && $emailMetadata['emailIsCanonical'] === false && !$canonicalize) {
            throw new Exception(Exception::USER_EMAIL_NOT_CANONICAL);
        }

        if ((($project->getId() === 'console') || empty($plan) || ($plan['supportsFreeEmailValidation'] ?? false)) && ($project->getAttribute('auths', [])['freeEmails'] ?? false) && $emailMetadata['emailIsFree']) {
            throw new Exception(Exception::USER_EMAIL_FREE);
        }

        if ((($project->getId() === 'console') || empty($plan) || ($plan['supportsCorporateEmailValidation'] ?? false)) && ($project->getAttribute('auths', [])['corporateEmails'] ?? false) && !$emailMetadata['emailIsCorporate']) {
            throw new Exception(Exception::USER_EMAIL_NOT_CORPORATE);
        }

        if ($project->getId() === 'console' && !$emailMetadata['emailIsFree'] && $emailExchange?->isValid($email) === false) {
            throw new Exception(Exception::USER_EMAIL_DISPOSABLE);
        }
    }
}
