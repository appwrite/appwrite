<?php

namespace Appwrite\Utopia\Response\Model;

use Appwrite\Utopia\Response;
use Appwrite\Utopia\Response\Model;

class QRTokenApproval extends Model
{
    public function __construct()
    {
        $this
            ->addRule('tokenId', [
                'type' => self::TYPE_STRING,
                'description' => 'QR token ID.',
                'default' => '',
                'example' => 'bb8ea5c16897e',
            ])
            ->addRule('status', [
                'type' => self::TYPE_STRING,
                'description' => 'QR token status. Possible values are: `pending`, `approved`, `rejected`, or `expired`.',
                'default' => 'pending',
                'example' => 'approved',
            ])
            ->addRule('userId', [
                'type' => self::TYPE_STRING,
                'description' => 'ID of the user who approved the token. Empty unless the token is approved.',
                'default' => '',
                'example' => '5e5ea5c168bb8',
            ])
        ;
    }

    public function getName(): string
    {
        return 'QR Token Approval';
    }

    public function getType(): string
    {
        return Response::MODEL_QR_TOKEN_APPROVAL;
    }
}
