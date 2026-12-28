<?php

namespace Appwrite\Integrity;

/**
 * Who vouches for a client: the store's attestation for native apps, or a debug
 * token the project created for a device that cannot pass one.
 */
enum Provider: string
{
    case PlayIntegrity = 'play-integrity';
    case Debug = 'debug';
}
