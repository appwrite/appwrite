<?php

// Non-allowlisted names — the class, not a ticket leftover.
// ruleid: php.appwrite.skip-ungated-load
$transaction = $authorization->skip(fn () => $dbForProject->getDocument('transactions', $transactionId));

// ruleid: php.appwrite.skip-ungated-load
$file = $authorization->skip(fn () => $dbForProject->findOne('files', []));

// ruleid: php.appwrite.skip-ungated-load
$legacy = Authorization::skip(fn () => $dbForProject->getDocument('transactions', $transactionId));

// ruleid: php.appwrite.skip-ungated-load
$novel = $authorization->skip(fn () => $dbForProject->getDocument('privateKeys', $id));

// ok: php.appwrite.skip-ungated-load
$transaction = ($isAPIKey || $isPrivilegedUser)
    ? $authorization->skip(fn () => $dbForProject->getDocument('transactions', $transactionId))
    : $dbForProject->getDocument('transactions', $transactionId);

// ok: php.appwrite.skip-ungated-load
if ($isAPIKey || $isPrivilegedUser) {
    $file = $authorization->skip(fn () => $dbForProject->getDocument('files', $fileId));
} else {
    $file = $dbForProject->getDocument('files', $fileId);
}

// ok: php.appwrite.skip-ungated-load
$database = $authorization->skip(fn () => $dbForProject->getDocument('databases', $databaseId));

// ok: php.appwrite.skip-ungated-load
$file = $authorization->skip(fn () => $dbForProject->getDocument('bucket_' . $bucket->getSequence(), $fileId));

// ok: php.appwrite.skip-ungated-load
$cacheLog = $authorization->skip(fn () => $dbForProject->getDocument('cache', $key));

// Transfers have no document permissions; their routes check the sender or the secret themselves.
// ok: php.appwrite.skip-ungated-load
$transfer = $authorization->skip(fn () => $dbForPlatform->getDocument('transfers', $transferId));

// Wrapped project keys: read only by the key store by internal id, never by a caller's id.
// ok: php.appwrite.skip-ungated-load
$row = $authorization->skip(fn () => $dbForPlatform->getDocument('projectKeys', $id));

// Intentional lookup / subquery collections (allowlisted).
// ok: php.appwrite.skip-ungated-load
$user = $authorization->skip(fn () => $dbForProject->getDocument('users', $userId));

// ok: php.appwrite.skip-ungated-load
$session = $authorization->skip(fn () => $dbForProject->find('sessions', []));

// Account switching device: secret-gated lookup by cookie-provided id, like sessions.
// ok: php.appwrite.skip-ungated-load
$device = $authorization->skip(fn () => $dbForProject->getDocument('devices', $deviceId));

// Generated / variable table name.
// ok: php.appwrite.skip-ungated-load
$resource = $authorization->skip(fn () => $dbForProject->getDocument($collection, $resourceId));

// ruleid: php.appwrite.skip-ungated-load
$transaction = $authorization->skip(fn () => $dbForProject->withTransaction(function () use ($dbForProject, $transactionId) {
    return $dbForProject->getDocument('transactions', $transactionId, forUpdate: true);
}));

// ok: php.appwrite.skip-ungated-load
$transaction = ($isAPIKey || $isPrivilegedUser)
    ? $authorization->skip(fn () => $dbForProject->withTransaction(function () use ($dbForProject, $transactionId) {
        return $dbForProject->getDocument('transactions', $transactionId, forUpdate: true);
    }))
    : $dbForProject->withTransaction(function () use ($dbForProject, $transactionId) {
        return $dbForProject->getDocument('transactions', $transactionId, forUpdate: true);
    });

// Video child / profile collections (no per-document ACL; parent is gated first).
// ok: php.appwrite.skip-ungated-load
$profile = $authorization->skip(fn () => $dbForProject->getDocument('videosProfiles', $profileId));

// ok: php.appwrite.skip-ungated-load
$rendition = $authorization->skip(fn () => $dbForProject->getDocument('videosRenditions', $renditionId));

// Video DRM providers are project settings behind their own scope, and a
// video's keys are loaded once the video itself is authorized (no per-document ACL).
// ok: php.appwrite.skip-ungated-load
$provider = $authorization->skip(fn () => $dbForProject->getDocument('videosDrmProviders', $providerId));

// ok: php.appwrite.skip-ungated-load
$key = $authorization->skip(fn () => $dbForProject->findOne('videosDrmKeys', []));

// Bare videos without a privileged/API-key gate stays an error.
// ruleid: php.appwrite.skip-ungated-load
$video = $authorization->skip(fn () => $dbForProject->getDocument('videos', $videoId));
