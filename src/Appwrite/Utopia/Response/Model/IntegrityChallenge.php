<?php

namespace Appwrite\Utopia\Response\Model;

use Appwrite\Utopia\Response;
use Appwrite\Utopia\Response\Model;

class IntegrityChallenge extends Model
{
    public function __construct()
    {
        $this
            ->addRule('$id', [
                'type' => self::TYPE_STRING,
                'description' => 'Challenge ID. Send it back with the answer to receive an integrity token.',
                'default' => '',
                'example' => 'bb8ea5c16897e9',
            ])
            ->addRule('challenge', [
                'type' => self::TYPE_STRING,
                'description' => 'Play Integrity only: the value to attest. Pass its hex SHA-256 as the requestHash of the Play Integrity token. Empty for proof-of-work.',
                'default' => '',
                'example' => '9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08',
            ])
            ->addRule('cloudProjectNumber', [
                'type' => self::TYPE_STRING,
                'description' => 'Play Integrity only: the Google Cloud project number to prepare the standard Play Integrity request with. Empty for proof-of-work.',
                'default' => '',
                'example' => '123456789012',
            ])
            ->addRule('nonce', [
                'type' => self::TYPE_STRING,
                'description' => 'Proof-of-work only: the nonce to hash. The answer is a string where the SHA-256 of nonce, a colon and the answer starts with at least `difficulty` zero bits. Empty for Play Integrity.',
                'default' => '',
                'example' => '5e5ea5c16897e5e5e3b4e9a3c7f0d2a1',
            ])
            ->addRule('difficulty', [
                'type' => self::TYPE_INTEGER,
                'description' => 'Proof-of-work only: leading zero bits the hash must have. 0 for Play Integrity.',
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
