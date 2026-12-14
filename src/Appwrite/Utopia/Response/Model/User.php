<?php

namespace Appwrite\Utopia\Response\Model;

use Appwrite\Utopia\Response;
use Appwrite\Utopia\Response\Model;
use Utopia\Database\Document;

class User extends Model
{
    public function __construct()
    {
        $this
            ->addRule('$id', [
                'type' => self::TYPE_STRING,
                'description' => 'User ID.',
                'default' => '',
                'example' => '5e5ea5c16897e',
            ])
            ->addRule('$createdAt', [
                'type' => self::TYPE_DATETIME,
                'description' => 'User creation date in ISO 8601 format.',
                'default' => '',
                'example' => self::TYPE_DATETIME_EXAMPLE,
            ])
            ->addRule('$updatedAt', [
                'type' => self::TYPE_DATETIME,
                'description' => 'User update date in ISO 8601 format.',
                'default' => '',
                'example' => self::TYPE_DATETIME_EXAMPLE,
            ])
            ->addRule('name', [
                'type' => self::TYPE_STRING,
                'description' => 'User name.',
                'default' => '',
                'example' => 'John Doe',
            ])
            ->addRule('password', [
                'type' => self::TYPE_STRING,
                'format' => 'password',
                'description' => 'Hashed user password.',
                'required' => false,
                'default' => '',
                'example' => '$argon2id$v=19$m=2048,t=4,p=3$aUZjLnliVWRINmFNTWMudg$5S+x+7uA31xFnrHFT47yFwcJeaP0w92L/4LdgrVRXxE',
                'credential' => true,
            ])
            ->addRule('hash', [
                'type' => self::TYPE_STRING,
                'description' => 'Password hashing algorithm.',
                'required' => false,
                'default' => '',
                'example' => 'argon2',
                'credential' => true,
            ])
            ->addRule('hashOptions', [
                'type' => [
                    Response::MODEL_ALGO_ARGON2,
                    Response::MODEL_ALGO_SCRYPT,
                    Response::MODEL_ALGO_SCRYPT_MODIFIED,
                    Response::MODEL_ALGO_BCRYPT,
                    Response::MODEL_ALGO_PHPASS,
                    Response::MODEL_ALGO_SHA,
                    Response::MODEL_ALGO_MD5, // keep least secure at the bottom. this order will be used in docs
                ],
                'description' => 'Password hashing algorithm configuration.',
                'required' => false,
                'default' => [],
                'example' => new \stdClass(),
                'array' => false,
                'credential' => true,
            ])
            ->addRule('registration', [
                'type' => self::TYPE_DATETIME,
                'description' => 'User registration date in ISO 8601 format.',
                'default' => '',
                'example' => self::TYPE_DATETIME_EXAMPLE,
            ])
            ->addRule('status', [
                'type' => self::TYPE_BOOLEAN,
                'description' => 'User status. Pass `true` for enabled and `false` for disabled.',
                'default' => true,
                'example' => true,
            ])
            ->addRule('labels', [
                'type' => self::TYPE_STRING,
                'description' => 'Labels for the user.',
                'default' => [],
                'example' => ['vip'],
                'array' => true,
            ])
            ->addRule('passwordUpdate', [
                'type' => self::TYPE_DATETIME,
                'description' => 'Password update time in ISO 8601 format.',
                'default' => '',
                'example' => self::TYPE_DATETIME_EXAMPLE,
            ])
            ->addRule('email', [
                'type' => self::TYPE_STRING,
                'description' => 'User email address.',
                'default' => '',
                'example' => 'john@appwrite.io',
            ])
            ->addRule('phone', [
                'type' => self::TYPE_STRING,
                'description' => 'User phone number in E.164 format.',
                'default' => '',
                'example' => '+4930901820',
            ])
            ->addRule('emailVerification', [
                'type' => self::TYPE_BOOLEAN,
                'description' => 'Email verification status.',
                'default' => false,
                'example' => true,
            ])
            ->addRule('emailPending', [
                'type' => self::TYPE_STRING,
                'description' => 'Email address waiting to be confirmed before it replaces the current one. Empty when no email change is pending.',
                'required' => false,
                'default' => '',
                'example' => 'john@appwrite.io',
            ])
            ->addRule('emailCanonical', [
                'type' => self::TYPE_STRING,
                'description' => 'Canonical form of the user email address.',
                'required' => false,
                'default' => '',
                'example' => 'john@appwrite.io',
            ])
            ->addRule('emailIsFree', [
                'type' => self::TYPE_BOOLEAN,
                'description' => 'Whether the user email is from a free email provider.',
                'required' => false,
                'default' => null,
                'example' => true,
            ])
            ->addRule('emailIsDisposable', [
                'type' => self::TYPE_BOOLEAN,
                'description' => 'Whether the user email is from a disposable email provider.',
                'required' => false,
                'default' => null,
                'example' => false,
            ])
            ->addRule('emailIsCorporate', [
                'type' => self::TYPE_BOOLEAN,
                'description' => 'Whether the user email is from a corporate domain.',
                'required' => false,
                'default' => null,
                'example' => true,
            ])
            ->addRule('emailIsCanonical', [
                'type' => self::TYPE_BOOLEAN,
                'description' => 'Whether the user email is in its canonical form.',
                'required' => false,
                'default' => null,
                'example' => true,
            ])
            ->addRule('passwordPwned', [
                'type' => self::TYPE_BOOLEAN,
                'description' => 'Whether the password was found in a known data breach the last time it was checked. Null when the password has never been checked.',
                'required' => false,
                'default' => null,
                'example' => false,
            ])
            ->addRule('phoneVerification', [
                'type' => self::TYPE_BOOLEAN,
                'description' => 'Phone verification status.',
                'default' => false,
                'example' => true,
            ])
            ->addRule('mfa', [
                'type' => self::TYPE_BOOLEAN,
                'description' => 'Multi factor authentication status.',
                'default' => false,
                'example' => true,
            ])
            ->addRule('prefs', [
                'type' => Response::MODEL_PREFERENCES,
                'description' => 'User preferences as a key-value object',
                'default' => new \stdClass(),
                'example' => ['theme' => 'pink', 'timezone' => 'UTC'],
            ])
            ->addRule('targets', [
                'type' => Response::MODEL_TARGET,
                'description' => 'A user-owned message receiver. A single user may have multiple e.g. emails, phones, and a browser. Each target is registered with a single provider.',
                'default' => [],
                'array' => true,
                'example' => [],
            ])
            ->addRule('accessedAt', [
                'type' => self::TYPE_DATETIME,
                'description' => 'Most recent access date in ISO 8601 format. This attribute is only updated again after ' . APP_USER_ACCESS / 60 / 60 . ' hours.',
                'default' => '',
                'example' => self::TYPE_DATETIME_EXAMPLE,
            ])
            ->addRule('impersonator', [
                'type' => self::TYPE_BOOLEAN,
                'description' => 'Whether the user can impersonate other users.',
                'required' => false,
                'default' => false,
                'example' => false,
            ])
            ->addRule('impersonatorUserId', [
                'type' => self::TYPE_STRING,
                'description' => 'ID of the original actor performing the impersonation. Present only when the current request is impersonating another user. Internal audit logs attribute the action to this user, while the impersonated target is recorded only in internal audit payload data.',
                'required' => false,
                'default' => null,
                'example' => '5e5ea5c16897e',
            ])
        ;
    }

    /**
     * Filter user document attributes for response output.
     *
     * @return Document
     */
    public function filter(Document $document): Document
    {
        $prefs = $document->getAttribute('prefs');
        if ($prefs instanceof Document) {
            $prefs = $prefs->getArrayCopy();
        }

        if (is_array($prefs) && empty($prefs)) {
            $document->setAttribute('prefs', new \stdClass());
        }
        return $document;
    }

    /**
     * Get Name
     *
     * @return string
     */
    public function getName(): string
    {
        return 'User';
    }

    /**
     * Get Type
     *
     * @return string
     */
    public function getType(): string
    {
        return Response::MODEL_USER;
    }
}
