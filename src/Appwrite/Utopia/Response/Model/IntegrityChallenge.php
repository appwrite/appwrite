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
                'description' => 'The value to attest. Pass its hex SHA-256 as the requestHash of the Play Integrity token.',
                'default' => '',
                'example' => '9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08',
            ])
            ->addRule('cloudProjectNumber', [
                'type' => self::TYPE_STRING,
                'description' => 'Google Cloud project number to prepare the standard Play Integrity request with.',
                'default' => '',
                'example' => '123456789012',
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
