<?php

namespace Appwrite\Utopia\Database\Validator;

/**
 * An ID a role can name, as a user's and a team's must: a role takes the identifier "0" as empty and leaves it out.
 */
class RoleId extends CustomId
{
    #[\Override]
    public function isValid($value): bool
    {
        return $value !== '0' && parent::isValid($value);
    }
}
