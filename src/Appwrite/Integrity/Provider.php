<?php

namespace Appwrite\Integrity;

/**
 * Who vouches for a client: Appwrite's own proof-of-work challenge or a captcha
 * for web apps, the store's attestation for native apps.
 */
enum Provider: string
{
    case ProofOfWork = 'proof-of-work';
    case Turnstile = 'turnstile';
    case ReCaptcha = 'recaptcha';
    case PlayIntegrity = 'play-integrity';
}
