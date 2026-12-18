<?php

namespace Appwrite\Utopia\Response\Model;

use Appwrite\Utopia\Response;
use Appwrite\Utopia\Response\Model;

class IntegrityToken extends Model
{
    public function __construct()
    {
        $this
            ->addRule('token', [
                'type' => self::TYPE_STRING,
                'format' => 'password',
                'description' => 'Integrity token. Send it in the X-Appwrite-Integrity header until it expires.',
                'default' => '',
                'example' => 'eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJzdWIiOiIxMjM0NTY3ODkwIiwibmFtZSI6IkpvaG4gRG9lIiwiaWF0IjoxNTE2MjM5MDIyfQ.SflKxwRJSMeKKF2QT4fwpMeJf36POk6yJV_adQssw5c',
            ])
            ->addRule('expire', [
                'type' => self::TYPE_DATETIME,
                'description' => 'Token expiration date in ISO 8601 format.',
                'default' => '',
                'example' => self::TYPE_DATETIME_EXAMPLE,
            ])
            ->addRule('ttl', [
                'type' => self::TYPE_INTEGER,
                'description' => 'Token lifetime in seconds, so a client can refresh it without relying on its own clock.',
                'default' => 0,
                'example' => 3600,
            ])
        ;
    }

    public function getName(): string
    {
        return 'Integrity Token';
    }

    public function getType(): string
    {
        return Response::MODEL_INTEGRITY_TOKEN;
    }
}
