<?php

namespace Appwrite\Utopia\Response\Model;

use Appwrite\Utopia\Response;
use Appwrite\Utopia\Response\Model;

class IntegrityChallenge extends Model
{
    public function __construct()
    {
        $this
            ->addRule('token', [
                'type' => self::TYPE_STRING,
                'description' => 'Challenge token. Send it back with the answer to create an integrity token.',
                'default' => '',
                'example' => 'eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJzdWIiOiIxMjM0NTY3ODkwIiwibmFtZSI6IkpvaG4gRG9lIiwiaWF0IjoxNTE2MjM5MDIyfQ.SflKxwRJSMeKKF2QT4fwpMeJf36POk6yJV_adQssw5c',
            ])
            ->addRule('nonce', [
                'type' => self::TYPE_STRING,
                'description' => 'Nonce to hash. The answer is a string where the SHA-256 of nonce, a colon and the answer starts with at least `difficulty` zero bits.',
                'default' => '',
                'example' => '5e5ea5c16897e5e5e3b4e9a3c7f0d2a1',
            ])
            ->addRule('difficulty', [
                'type' => self::TYPE_INTEGER,
                'description' => 'Leading zero bits the hash must have.',
                'default' => 0,
                'example' => 18,
            ])
            ->addRule('expire', [
                'type' => self::TYPE_DATETIME,
                'description' => 'Challenge expiration date in ISO 8601 format.',
                'default' => '',
                'example' => self::TYPE_DATETIME_EXAMPLE,
            ])
        ;
    }

    public function getName(): string
    {
        return 'Integrity Challenge';
    }

    public function getType(): string
    {
        return Response::MODEL_INTEGRITY_CHALLENGE;
    }
}
