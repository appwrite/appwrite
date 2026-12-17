<?php

namespace Appwrite\SMTP;

/**
 * How the instance SMTP server is reached, as _APP_SMTP_SECURE names it. The value is the
 * secure prefix the SMTP adapter takes.
 */
enum Secure: string
{
    case Tls = 'tls';
    case Ssl = 'ssl';
    case None = 'none';
    case Legacy = '';

    public function isPlaintext(): bool
    {
        return match ($this) {
            self::Tls, self::Ssl => false,
            self::None, self::Legacy => true,
        };
    }

    public function warning(): ?string
    {
        return match ($this) {
            self::Tls, self::Ssl => null,
            self::None => '_APP_SMTP_SECURE is none, so mail and SMTP credentials are sent in plaintext. Set it to tls for STARTTLS or ssl for implicit TLS.',
            self::Legacy => '_APP_SMTP_SECURE is empty, so mail and SMTP credentials are sent in plaintext. An empty value is deprecated: set it to tls for STARTTLS, ssl for implicit TLS, or none to keep plaintext explicitly.',
        };
    }
}
