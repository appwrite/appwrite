<?php

declare(strict_types=1);

namespace Tests\E2E\Services\DocumentsDB;

use Tests\E2E\Scopes\ApiDocumentsDB;
use Tests\E2E\Scopes\ProjectCustom;
use Tests\E2E\Scopes\Scope;
use Tests\E2E\Scopes\SideConsole;
use Tests\E2E\Services\Databases\DatabasesBase;
use Tests\E2E\Traits\DatabasesUrlHelpers;

final class DocumentsDBConsoleClientTest extends Scope
{
    // ACID and transaction permission tests need a user session; they run in the CustomClient class.
    use DatabasesBase {
        testAtomicity as private;
        testConsistency as private;
        testIsolation as private;
        testDurability as private;
        testCollectionCreatePermissionDenied as private;
        testCollectionUpdatePermissionDenied as private;
        testCommitAuthorizationFailureResetsStatus as private;
        testCollectionDeletePermissionDenied as private;
        testDocumentLevelUpdatePermissionGranted as private;
        testDocumentLevelDeletePermissionGranted as private;
        testCannotSetUnauthorizedRolePermissions as private;
        testCannotStageUnauthorizedAggregatePermissions as private;
        testStagingExpandsAggregatePermissionsForPrivilegedCallers as private;
        testStagingExpandsAggregatePermissionsForBulkCreate as private;
        testStagingExpandsAggregatePermissionsForBulkUpsert as private;
        testStagingExpandsAggregatePermissionsForBulkUpdate as private;
        testStagingRejectsScalarPermissions as private;
        testCannotSetUnauthorizedRelatedPermissions as private;
        testCannotRecreateRelatedWithUnauthorizedPermissions as private;
        testCannotStageUnauthorizedRelatedPermissionsOnUpdate as private;
        testSuccessfulStagingWithProperPermissions as private;
        testRecordRouteStagesOnlyPermittedCreate as private;
        testRecordRouteStagesOnlyPermittedUpdate as private;
        testStagingALinkByIdChecksRelatedRecordPermissions as private;
        testStagingAManyToOneLinkNeedsOnlyReadOnTheLinkedRecord as private;
        testCannotUpdateNonExistentDocument as private;
        testCannotDeleteNonExistentDocument as private;
        testCanUpdateDocumentCreatedInPreviousBatch as private;
        testUserCannotReadAnotherUsersTransaction as private;
        testUserCannotListAnotherUsersTransactions as private;
        testUserCannotUpdateAnotherUsersTransaction as private;
        testUserCannotDeleteAnotherUsersTransaction as private;
        testUserCannotAddOperationsToAnotherUsersTransaction as private;
        testUserCannotReadAnotherUsersStagedDocuments as private;
        testUserCannotStageRecordsInAnotherUsersTransaction as private;
        testUserCannotStageBulkOperations as private;
        testAuthenticatedUserCanListTheirOwnTransactions as private;
        testAuthenticatedUserCanDeleteTheirOwnTransaction as private;
    }
    use ProjectCustom;
    use SideConsole;
    use ApiDocumentsDB;
    use DatabasesUrlHelpers;
}
