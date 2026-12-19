<?php

namespace Appwrite\Utopia\Response\Model;

use Ahc\Jwt\JWT;
use Appwrite\Auth\SigningKey;
use Appwrite\Utopia\Response;
use Appwrite\Utopia\Response\Model;
use Utopia\Database\Document;

class ResourceToken extends Model
{
    public function __construct()
    {
        parent::__construct(Response::MODEL_RESOURCE_TOKEN);
    }

    public function filter(Document $document): Document
    {
        $expire = $document->getAttribute('expire');

        // Use a large but reasonable maxAge to avoid auto-exp when we set explicit exp
        $jwt = new JWT(SigningKey::current(), RESOURCE_TOKEN_ALGORITHM, RESOURCE_TOKEN_MAX_AGE, RESOURCE_TOKEN_LEEWAY); // 10 years

        $payload = [
            'tokenId' => $document->getId(),
            'resourceId' => $document->getAttribute('resourceId'),
            'resourceType' => $document->getAttribute('resourceType'),
            'resourceInternalId' => $document->getAttribute('resourceInternalId'),
        ];

        $createdDate = new \DateTime($document->getCreatedAt());
        $payload['iat'] = $createdDate->getTimestamp();

        // Set explicit expiration in JWT payload if we have an expiry date
        if ($expire !== null) {
            $expiryDate = new \DateTime($expire);
            $payload['exp'] = $expiryDate->getTimestamp();
        }

        $secret = $jwt->encode($payload);

        $document->setAttribute('secret', $secret);

        return $document;
    }
}
