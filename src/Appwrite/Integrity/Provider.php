<?php

namespace Appwrite\Integrity;

/**
 * Who vouches for a client: Appwrite's own proof-of-work challenge or a captcha
 * for web apps, the store's attestation for native apps, or a debug token the
 * project created for a device that cannot pass either.
 */
enum Provider: string
{
    case ProofOfWork = 'proof-of-work';
    case Turnstile = 'turnstile';
    case ReCaptcha = 'recaptcha';
    case PlayIntegrity = 'play-integrity';
    case Debug = 'debug';
}
