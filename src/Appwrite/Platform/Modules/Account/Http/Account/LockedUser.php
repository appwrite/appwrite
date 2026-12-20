<?php

namespace Appwrite\Platform\Modules\Account\Http\Account;

use Appwrite\Extend\Exception;
use Utopia\Auth\Proofs\Password as ProofsPassword;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Validator\Authorization;

trait LockedUser
{
    /**
     * Lock the user's row in the transaction that changes their credentials, and check again what the request was let
     * in on. Hashing a password takes long enough for the account to be blocked, or its password to be reset, since.
     *
     * @param string $password The password the caller proved the account with
     * @param string $verified The stored password it was checked against, empty when the user had none
     */
    private function lockUser(Database $dbForProject, Authorization $authorization, string $userId, string $password, string $verified): Document
    {
        $current = $authorization->skip(fn () => $dbForProject->getDocument('users', $userId, forUpdate: true));
        if ($current->isEmpty()) {
            throw new Exception(Exception::USER_NOT_FOUND);
        }

        if ($current->getAttribute('status') === false) {
            throw new Exception(Exception::USER_BLOCKED);
        }

        // A sign-in can store the same password under a newer hash, so a changed one is checked rather than refused
        $stored = (string) $current->getAttribute('password', '');
        if ($stored !== $verified) {
            $proof = ProofsPassword::createHash($current->getAttribute('hash'), $current->getAttribute('hashOptions'));
            if ($stored === '' || !$proof->verify($password, $stored)) {
                throw new Exception(Exception::USER_INVALID_CREDENTIALS);
            }
        }

        return $current;
    }
}
