<?php

namespace Appwrite\Distribution\Check;

enum Code: string
{
    case ConnectionMissing = 'connection_missing';
    case ConnectionUnauthorized = 'connection_unauthorized';
    case StoreAppMissing = 'store_app_missing';
    case StoreFirstUploadRequired = 'store_first_upload_required';
    case SigningMissing = 'signing_missing';
    case SigningExpired = 'signing_expired';
    case SigningIdentifierMismatch = 'signing_identifier_mismatch';
    case VersionNotIncreasing = 'version_not_increasing';
    case TargetSdkTooLow = 'target_sdk_too_low';
    case RunnerUnavailable = 'runner_unavailable';
    case DeploymentTargetTooLow = 'deployment_target_too_low';
    case ListingFieldMissing = 'listing_field_missing';
    case PrivacyLabelsMissing = 'privacy_labels_missing';
    case RestApiDisabled = 'rest_api_disabled';
    case StoreAgreementRequired = 'store_agreement_required';
    case ConnectionRoleInsufficient = 'connection_role_insufficient';
    case StoreReviewInProgress = 'store_review_in_progress';
    case TrackInvalid = 'track_invalid';
    case ArtifactNotReady = 'artifact_not_ready';
    case ArtifactIdentifierMismatch = 'artifact_identifier_mismatch';
    case ListingFieldInvalid = 'listing_field_invalid';
    case ScreenshotSetInvalid = 'screenshot_set_invalid';
    case ScreenshotDimensionsInvalid = 'screenshot_dimensions_invalid';
    case DataSafetyMissing = 'data_safety_missing';
    case ExportComplianceMissing = 'export_compliance_missing';
    case StoreBusy = 'store_busy';

    /**
     * @return list<string>
     */
    public static function values(): array
    {
        return \array_map(static fn (self $code): string => $code->value, self::cases());
    }
}
