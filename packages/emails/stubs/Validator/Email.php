<?php

// Registered by the utopia PHP extension (crates/extension in appwrite/appwrite). This file only
// declares the class for static analysis and editors; it is never loaded.

namespace Utopia\Emails\Validator;

use Utopia\Validator\Validator;

/**
 * Email
 *
 * Validate that a value is a valid email address
 */
class Email extends Validator
{
    protected bool $allowEmpty;

    public function __construct(bool $allowEmpty = false)
    {
    }

    /**
     * Get Description
     *
     * Returns validator description
     */
    public function getDescription(): string
    {
    }

    /**
     * Is valid
     *
     * Validation will pass when $value is a valid email address
     *
     * @param  mixed  $value
     */
    public function isValid($value): bool
    {
    }

    /**
     * Is array
     *
     * Function will return true if object is array.
     */
    public function isArray(): bool
    {
    }

    /**
     * Get Type
     *
     * Returns validator type.
     */
    public function getType(): string
    {
    }
}
