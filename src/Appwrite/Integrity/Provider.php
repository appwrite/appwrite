<?php

namespace Appwrite\Integrity;

/**
 * Who vouches for a client: a captcha for web apps, the store's attestation
 * for native apps.
 */
enum Provider: string
{
    case Turnstile = 'turnstile';
    case ReCaptcha = 'recaptcha';
    case PlayIntegrity = 'play-integrity';
}
