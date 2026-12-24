<?php

namespace Appwrite\Utopia\Response\Model;

use Appwrite\Integrity\Mode;
use Appwrite\Integrity\Token;
use Appwrite\Utopia\Response;

class PolicyIntegrity extends PolicyBase
{
    public array $conditions = [
        '$id' => 'integrity',
    ];

    public function __construct()
    {
        parent::__construct();

        $this->addRule('mode', [
            'type' => self::TYPE_ENUM,
            'description' => 'How client requests without a valid integrity token are treated: disabled, monitor or enforced.',
            'default' => Mode::Disabled->value,
            'example' => Mode::Monitor->value,
            'enum' => \array_column(Mode::cases(), 'value'),
            'enumSDKName' => 'IntegrityMode',
        ]);

        $this->addRule('duration', [
            'type' => self::TYPE_INTEGER,
            'description' => 'Integrity token lifetime in seconds.',
            'default' => Token::DURATION,
            'example' => Token::DURATION,
        ]);
    }

    public function getName(): string
    {
        return 'Policy Integrity';
    }

    public function getType(): string
    {
        return Response::MODEL_POLICY_INTEGRITY;
    }
}
