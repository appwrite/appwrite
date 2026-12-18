<?php

namespace Appwrite\Platform\Modules\Project\Http\Project\Policies;

use Appwrite\Auth\Passkey\Ceremony;
use Appwrite\Integrity\Mode;
use Appwrite\Integrity\Token;
use Appwrite\SDK\AuthType;
use Appwrite\SDK\Method;
use Appwrite\SDK\Response as SDKResponse;
use Appwrite\Utopia\Response;
use Utopia\Database\Document;
use Utopia\Platform\Action;
use Utopia\Platform\Enum;
use Utopia\Platform\Scope\HTTP;
use Utopia\Validator\WhiteList;

class Get extends Action
{
    use HTTP;

    public static function getName()
    {
        return 'getProjectPolicy';
    }

    public function __construct()
    {
        $policies = $this->getPolicies();
        $policyIds = \array_keys($policies);

        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_GET)
            ->setHttpPath('/v1/project/policies/:policyId')
            ->desc('Get project policy')
            ->groups(['api', 'project'])
            ->label('scope', ['policies.read', 'project.policies.read'])
            ->label('sdk', new Method(
                namespace: 'project',
                group: 'policies',
                name: 'getPolicy',
                description: <<<EOT
                Get a policy by its unique ID. This endpoint returns the current configuration for the requested project policy.
                EOT,
                auth: [AuthType::ADMIN, AuthType::KEY],
                responses: [
                    new SDKResponse(
                        code: Response::STATUS_CODE_OK,
                        model: \array_values($policies),
                    )
                ]
            ))
            ->param('policyId', '', new WhiteList($policyIds, true), 'Policy ID. Can be one of: ' . \implode(', ', $policyIds) . '.', enum: new Enum(name: 'ProjectPolicyId'))
            ->inject('response')
            ->inject('project')
            ->callback($this->action(...));
    }

    public function action(
        string $policyId,
        Response $response,
        Document $project,
    ): void {
        $resolved = $this->resolvePolicy($policyId, $project);

        if ($resolved === null) {
            throw new \LogicException('Unknown policy ID: ' . $policyId);
        }

        [$policy, $model] = $resolved;

        $response->dynamic($policy, $model);
    }

    /**
     * @return array<string, string>
     */
    protected function getPolicies(): array
    {
        return [
            'password-dictionary' => Response::MODEL_POLICY_PASSWORD_DICTIONARY,
            'password-history' => Response::MODEL_POLICY_PASSWORD_HISTORY,
            'password-strength' => Response::MODEL_POLICY_PASSWORD_STRENGTH,
            'password-personal-data' => Response::MODEL_POLICY_PASSWORD_PERSONAL_DATA,
            'password-pwned' => Response::MODEL_POLICY_PASSWORD_PWNED,
            'password-rotation' => Response::MODEL_POLICY_PASSWORD_ROTATION,
            'session-alert' => Response::MODEL_POLICY_SESSION_ALERT,
            'session-duration' => Response::MODEL_POLICY_SESSION_DURATION,
            'session-invalidation' => Response::MODEL_POLICY_SESSION_INVALIDATION,
            'session-limit' => Response::MODEL_POLICY_SESSION_LIMIT,
            'user-limit' => Response::MODEL_POLICY_USER_LIMIT,
            'membership-privacy' => Response::MODEL_POLICY_MEMBERSHIP_PRIVACY,
            'mfa-factors' => Response::MODEL_POLICY_MFA_FACTORS,
            'deny-aliased-email' => Response::MODEL_POLICY_DENY_ALIASED_EMAIL,
            'deny-disposable-email' => Response::MODEL_POLICY_DENY_DISPOSABLE_EMAIL,
            'deny-free-email' => Response::MODEL_POLICY_DENY_FREE_EMAIL,
            'deny-corporate-email' => Response::MODEL_POLICY_DENY_CORPORATE_EMAIL,
            'deny-realtime-guests' => Response::MODEL_POLICY_DENY_REALTIME_GUESTS,
            'passkey' => Response::MODEL_POLICY_PASSKEY,
            'account-devices' => Response::MODEL_POLICY_ACCOUNT_DEVICES,
            'integrity' => Response::MODEL_POLICY_INTEGRITY,
        ];
    }

    /**
     * @return ?array<mixed>
     */
    protected function resolvePolicy(string $policyId, Document $project): ?array
    {
        $auths = $project->getAttribute('auths', []);

        return match ($policyId) {
            'password-dictionary' => [
                new Document([
                    '$id' => 'password-dictionary',
                    'enabled' => $auths['passwordDictionary'] ?? false,
                    'denyList' => $auths['passwordDictionaryDenyList'] ?? [],
                ]),
                Response::MODEL_POLICY_PASSWORD_DICTIONARY,
            ],
            'password-history' => [
                new Document([
                    '$id' => 'password-history',
                    'total' => $auths['passwordHistory'] ?? 0,
                ]),
                Response::MODEL_POLICY_PASSWORD_HISTORY,
            ],
            'password-strength' => [
                new Document(\array_merge([
                    'min' => 8,
                    'uppercase' => false,
                    'lowercase' => false,
                    'number' => false,
                    'symbols' => false,
                ], $auths['passwordStrength'] ?? [], [
                    '$id' => 'password-strength',
                ])),
                Response::MODEL_POLICY_PASSWORD_STRENGTH,
            ],
            'password-personal-data' => [
                new Document([
                    '$id' => 'password-personal-data',
                    'enabled' => $auths['personalDataCheck'] ?? false,
                    'denyList' => $auths['personalDataDenyList'] ?? [],
                ]),
                Response::MODEL_POLICY_PASSWORD_PERSONAL_DATA,
            ],
            'password-pwned' => [
                new Document(\array_merge([
                    'enabled' => true,
                    'sessions' => false,
                    'users' => false,
                ], $auths['passwordPwned'] ?? [], [
                    '$id' => 'password-pwned',
                ])),
                Response::MODEL_POLICY_PASSWORD_PWNED,
            ],
            'password-rotation' => [
                new Document([
                    '$id' => 'password-rotation',
                    'enabled' => $auths['passwordRotation']['enabled'] ?? false,
                    'maxAge' => $auths['passwordRotation']['maxAge'] ?? 31536000,
                ]),
                Response::MODEL_POLICY_PASSWORD_ROTATION,
            ],
            'session-alert' => [
                new Document([
                    '$id' => 'session-alert',
                    'enabled' => $auths['sessionAlerts'] ?? false,
                ]),
                Response::MODEL_POLICY_SESSION_ALERT,
            ],
            'session-duration' => [
                new Document([
                    '$id' => 'session-duration',
                    'duration' => $auths['duration'] ?? TOKEN_EXPIRATION_LOGIN_LONG,
                ]),
                Response::MODEL_POLICY_SESSION_DURATION,
            ],
            'session-invalidation' => [
                new Document([
                    '$id' => 'session-invalidation',
                    'enabled' => $auths['invalidateSessions'] ?? true,
                ]),
                Response::MODEL_POLICY_SESSION_INVALIDATION,
            ],
            'session-limit' => [
                new Document([
                    '$id' => 'session-limit',
                    'total' => $auths['maxSessions'] ?? 0,
                ]),
                Response::MODEL_POLICY_SESSION_LIMIT,
            ],
            'user-limit' => [
                new Document([
                    '$id' => 'user-limit',
                    'total' => $auths['limit'] ?? 0,
                ]),
                Response::MODEL_POLICY_USER_LIMIT,
            ],
            'membership-privacy' => [
                new Document([
                    '$id' => 'membership-privacy',
                    'userId' => $auths['membershipsUserId'] ?? false,
                    'userEmail' => $auths['membershipsUserEmail'] ?? false,
                    'userPhone' => $auths['membershipsUserPhone'] ?? false,
                    'userName' => $auths['membershipsUserName'] ?? false,
                    'userMFA' => $auths['membershipsMfa'] ?? false,
                    'userAccessedAt' => $auths['membershipsUserAccessedAt'] ?? false,
                ]),
                Response::MODEL_POLICY_MEMBERSHIP_PRIVACY,
            ],
            'mfa-factors' => [
                new Document(\array_merge([
                    'totp' => true,
                    'email' => true,
                    'phone' => true,
                    'custom' => false,
                ], $auths['mfaFactors'] ?? [], [
                    '$id' => 'mfa-factors',
                ])),
                Response::MODEL_POLICY_MFA_FACTORS,
            ],
            'deny-aliased-email' => [
                new Document([
                    '$id' => 'deny-aliased-email',
                    'enabled' => $auths['canonicalEmails'] ?? false,
                ]),
                Response::MODEL_POLICY_DENY_ALIASED_EMAIL,
            ],
            'deny-disposable-email' => [
                new Document([
                    '$id' => 'deny-disposable-email',
                    'enabled' => $auths['disposableEmails'] ?? false,
                ]),
                Response::MODEL_POLICY_DENY_DISPOSABLE_EMAIL,
            ],
            'deny-free-email' => [
                new Document([
                    '$id' => 'deny-free-email',
                    'enabled' => $auths['freeEmails'] ?? false,
                ]),
                Response::MODEL_POLICY_DENY_FREE_EMAIL,
            ],
            'deny-corporate-email' => [
                new Document([
                    '$id' => 'deny-corporate-email',
                    'enabled' => $auths['corporateEmails'] ?? false,
                ]),
                Response::MODEL_POLICY_DENY_CORPORATE_EMAIL,
            ],
            'deny-realtime-guests' => [
                new Document([
                    '$id' => 'deny-realtime-guests',
                    'enabled' => $auths['realtimeGuests'] ?? false,
                ]),
                Response::MODEL_POLICY_DENY_REALTIME_GUESTS,
            ],
            'passkey' => [
                new Document([
                    '$id' => 'passkey',
                    'rpId' => $auths['passkeyRpId'] ?? '',
                    'origins' => Ceremony::getOrigins($project),
                ]),
                Response::MODEL_POLICY_PASSKEY,
            ],
            'account-devices' => [
                new Document([
                    '$id' => 'account-devices',
                    'enabled' => $auths['accountDevices'] ?? true,
                ]),
                Response::MODEL_POLICY_ACCOUNT_DEVICES,
            ],
            'integrity' => [
                new Document([
                    '$id' => 'integrity',
                    'mode' => $auths['integrity'] ?? Mode::Disabled->value,
                    'duration' => $auths['integrityDuration'] ?? Token::DURATION,
                ]),
                Response::MODEL_POLICY_INTEGRITY,
            ],
            default => null,
        };
    }
}
