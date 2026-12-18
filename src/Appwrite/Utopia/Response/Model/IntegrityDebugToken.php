<?php

namespace Appwrite\Utopia\Response\Model;

use Appwrite\Utopia\Response;
use Appwrite\Utopia\Response\Model;

class IntegrityDebugToken extends Model
{
    public function __construct()
    {
        $this
            ->addRule('$id', [
                'type' => self::TYPE_STRING,
                'description' => 'Debug token ID.',
                'default' => '',
                'example' => '5e5ea5c16897e',
            ])
            ->addRule('$createdAt', [
                'type' => self::TYPE_DATETIME,
                'description' => 'Debug token creation date in ISO 8601 format.',
                'default' => '',
                'example' => self::TYPE_DATETIME_EXAMPLE,
            ])
            ->addRule('name', [
                'type' => self::TYPE_STRING,
                'description' => 'Debug token name.',
                'default' => '',
                'example' => 'Android emulator',
            ])
            ->addRule('secret', [
                'type' => self::TYPE_STRING,
                'format' => 'password',
                'description' => 'Debug token secret, returned only when the token is created. Empty everywhere else.',
                'default' => '',
                'example' => '9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08',
            ])
        ;
    }

    public function getName(): string
    {
        return 'Integrity Debug Token';
    }

    public function getType(): string
    {
        return Response::MODEL_INTEGRITY_DEBUG_TOKEN;
    }
}
