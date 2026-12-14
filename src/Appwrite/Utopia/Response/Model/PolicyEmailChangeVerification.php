<?php

namespace Appwrite\Utopia\Response\Model;

use Appwrite\Utopia\Response;

class PolicyEmailChangeVerification extends PolicyBase
{
    public array $conditions = [
        '$id' => 'email-change-verification',
    ];

    public function __construct()
    {
        parent::__construct();

        $this->addRule('enabled', [
            'type' => self::TYPE_BOOLEAN,
            'description' => 'Whether a new email address must be confirmed before it replaces the current one.',
            'default' => false,
            'example' => true,
        ]);
    }

    public function getName(): string
    {
        return 'Policy Email Change Verification';
    }

    public function getType(): string
    {
        return Response::MODEL_POLICY_EMAIL_CHANGE_VERIFICATION;
    }
}
