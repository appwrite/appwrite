//! Appwrite errors (`Appwrite\Extend\Exception` + `app/config/errors.php`).

use std::borrow::Cow;
use std::fmt;
use std::panic::Location;
use std::sync::Arc;

use crate::platform::DatabaseFailure;

macro_rules! error_types {
    ($( $variant:ident => ($name:literal, $code:literal, $description:literal), )*) => {
        /// Error types with their wire name, default HTTP code and description.
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum ErrorType {
            $( $variant, )*
            /// A type an edition built on CE defines (Cloud's `project_paused`), as its PHP
            /// extends `Appwrite\Extend\Exception` with types of its own.
            Custom(&'static CustomType),
        }

        impl ErrorType {
            /// Wire `type` string.
            pub const fn name(self) -> &'static str {
                match self { $( ErrorType::$variant => $name, )* ErrorType::Custom(t) => t.name }
            }

            /// Default HTTP status code.
            pub const fn code(self) -> u16 {
                match self { $( ErrorType::$variant => $code, )* ErrorType::Custom(t) => t.code }
            }

            /// Default message.
            pub const fn description(self) -> &'static str {
                match self { $( ErrorType::$variant => $description, )* ErrorType::Custom(t) => t.description }
            }

            /// Whether a server error of this type is logged and reported (`errors.php`'s
            /// `publish`, `Exception::isPublishable()`): every type but those whose entry says
            /// `'publish' => false`.
            pub const fn publish(self) -> bool {
                match self {
                    ErrorType::UserAuthMethodUnsupported
                    | ErrorType::GeneralServiceUnavailable
                    | ErrorType::HealthQueueSizeExceeded => false,
                    ErrorType::Custom(t) => t.publish,
                    _ => true,
                }
            }
        }
    };
}

error_types! {
    GeneralUnknown => ("general_unknown", 500, "An unknown error has occurred. Please check the logs for more information."),
    GeneralServerError => ("general_server_error", 500, "An internal server error occurred."),
    GeneralMock => ("general_mock", 400, "General errors thrown by the mock controller used for testing."),
    GeneralAccessForbidden => ("general_access_forbidden", 401, "Access to this API is forbidden."),
    GeneralUnknownOrigin => ("general_unknown_origin", 403, "The request originated from an unknown origin. If you trust this domain, please list it as a trusted platform in the Appwrite console."),
    GeneralApiDisabled => ("general_api_disabled", 403, "The requested API is disabled. You can enable the API from the Appwrite console."),
    GeneralServiceDisabled => ("general_service_disabled", 403, "The requested service is disabled. You can enable the service from the Appwrite console."),
    GeneralUnauthorizedScope => ("general_unauthorized_scope", 401, "The current user or API key does not have the required scopes to access the requested resource."),
    GeneralRegionAccessDenied => ("general_region_access_denied", 451, "Your location is not supported due to legal requirements."),
    GeneralRateLimitExceeded => ("general_rate_limit_exceeded", 429, "Rate limit for the current endpoint has been exceeded. Please try again after some time."),
    GeneralArgumentInvalid => ("general_argument_invalid", 400, "The request contains one or more invalid arguments. Please refer to the endpoint documentation."),
    GeneralQueryInvalid => ("general_query_invalid", 400, "The query's syntax is invalid. Please check the query and try again."),
    GeneralRouteNotFound => ("general_route_not_found", 404, "Route not found. Please ensure the endpoint is configured correctly and that the API route is valid for this SDK version. Refer to the API docs for more details."),
    GeneralCursorNotFound => ("general_cursor_not_found", 400, "The cursor is invalid. This can happen if the item represented by the cursor has been deleted."),
    GeneralProtocolUnsupported => ("general_protocol_unsupported", 426, "The request cannot be fulfilled with the current protocol. Please check the value of the _APP_OPTIONS_FORCE_HTTPS environment variable."),
    GeneralBadRequest => ("general_bad_request", 400, "There was an error processing your request. Please check the inputs and try again."),
    GeneralInvalidEmail => ("general_invalid_email", 400, "Value must be a valid email address."),
    GeneralInvalidPhone => ("general_invalid_phone", 400, "Value must be a valid phone number. Format this number with a leading '+' and a country code, e.g., +16175551212."),
    GeneralNotImplemented => ("general_not_implemented", 405, "This method was not fully implemented yet. If you believe this is a mistake, please upgrade your Appwrite server version."),
    GeneralFeatureUnsupported => ("general_feature_unsupported", 400, "This feature is not supported with your current configuration."),
    GeneralCacheUnavailable => ("general_cache_unavailable", 503, "The cache could not confirm the request's changes, so they may or may not have been applied. Read the affected resources back before retrying."),
    GeneralServiceUnavailable => ("general_service_unavailable", 503, "The request could not be completed and was not applied. This is usually transient. Please try again."),
    GeneralPwnedPasswordsUnavailable => ("general_pwned_passwords_unavailable", 503, "The breached password service could not be reached, so the password could not be verified. Please try again later."),
    ProjectNotFound => ("project_not_found", 404, "Project with the requested ID could not be found. Please check the value of the X-Appwrite-Project header to ensure the correct project ID is being used."),
    ScheduleNotFound => ("schedule_not_found", 404, "Schedule with the requested ID could not be found."),
    ProjectKeyExpired => ("project_key_expired", 401, "The project key has expired. Please generate a new key using the Appwrite console."),
    ProjectIdMissing => ("project_id_missing", 403, "When using project API key, make sure to pass x-appwrite-project header with your project ID."),
    UserIdMissing => ("user_id_missing", 403, "When using account API key, make sure to pass x-appwrite-user header with your user ID."),
    OrganizationIdMissing => ("organization_id_missing", 403, "When using organization API key, make sure to pass x-appwrite-organization header with your organization ID."),
    AccountKeyExpired => ("account_key_expired", 401, "The account API key has expired. Please generate a new key using the Appwrite console."),
    UserUnauthorized => ("user_unauthorized", 401, "The current user is not authorized to perform the requested action."),
    UserJwtInvalid => ("user_jwt_invalid", 401, "The JWT token is invalid. Please check the value of the X-Appwrite-JWT header to ensure the correct token is being used."),
    UserJwtAndCookieSet => ("user_jwt_and_cookie_set", 403, "JWT and cookie used in the same request. Use either `setJWT` or `setCookie`. Learn about which authentication method to use in the SSR docs: https://appwrite.io/docs/products/auth/server-side-rendering"),
    UserApiKeyAndSessionSet => ("user_api_key_and_session_set", 403, "API key and session used in the same request. Use either `setSession` or `setKey`. Learn about which authentication method to use in the SSR docs: https://appwrite.io/docs/products/auth/server-side-rendering"),
    UserBlocked => ("user_blocked", 403, "The current user has been blocked."),
    UserPasswordResetRequired => ("user_password_reset_required", 412, "The current user requires a password reset."),
    UserSessionAlreadyExists => ("user_session_already_exists", 401, "Creation of a session is prohibited when a session is active."),
    UserChallengeRequired => ("user_challenge_required", 401, "A recently successful challenge is required to complete this action. A challenge is considered recent for 5 minutes."),
    UserReauthenticationRequired => ("user_reauthentication_required", 401, "This action requires a recent sign-in. Sign in again or complete an MFA challenge, then retry."),
    UserAuthMethodUnsupported => ("user_auth_method_unsupported", 501, "The requested authentication method is either disabled or unsupported. Please check the supported authentication methods in the Appwrite console."),
    UserMoreFactorsRequired => ("user_more_factors_required", 401, "More factors are required to complete the sign in process."),
    UserImpersonationReadOnly => ("user_impersonation_read_only", 403, "This account action is not allowed while impersonating a user."),
    UserNotFound => ("user_not_found", 404, "User with the requested ID could not be found."),
    UserAlreadyExists => ("user_already_exists", 409, "A user with the same id, email, or phone already exists in this project."),
    UserEmailAlreadyExists => ("user_email_already_exists", 409, "A user with the same email already exists in the current project."),
    UserPhoneAlreadyExists => ("user_phone_already_exists", 409, "A user with the same phone number already exists in the current project."),
    UserSessionNotFound => ("user_session_not_found", 404, "The current user session could not be found."),
    UserDeviceNotFound => ("user_device_not_found", 404, "The requested account switching device could not be found. Create one with the create device endpoint first."),
    UserDeviceSessionNotFound => ("user_device_session_not_found", 404, "The requested session is not held by this account switching device."),
    UserIdentityNotFound => ("user_identity_not_found", 404, "The identity could not be found. Please sign in with OAuth provider to create identity first."),
    UserTargetNotFound => ("user_target_not_found", 404, "The target could not be found."),
    UserTargetAlreadyExists => ("user_target_already_exists", 409, "A target with the same ID already exists."),
    UserPasswordRecentlyUsed => ("password_recently_used", 400, "The password you are trying to use is similar to your previous password. For your security, please choose a different password and try again."),
    UserPasswordPersonalData => ("password_personal_data", 400, "The password you are trying to use contains references to your name, email, phone or userID. For your security, please choose a different password and try again."),
    UserPasswordPwned => ("password_pwned", 400, "The password you are trying to use has been exposed in a known data breach. For your security, please choose a different password and try again."),
    UserEmailDisposable => ("user_email_disposable", 400, "Disposable email addresses are not allowed. Please use a permanent email address."),
    UserEmailFree => ("user_email_free", 400, "Free email addresses are not allowed. Please use a business or custom-domain email address."),
    UserEmailNotCanonical => ("user_email_not_canonical", 400, "This email address must already be in its canonical form. Please remove aliases, tags, or provider-specific variations and try again."),
    UserEmailNotCorporate => ("user_email_not_corporate", 400, "Only corporate email addresses are allowed. Please use a work email address and try again."),
    UserInvalidToken => ("user_invalid_token", 401, "Invalid token passed in the request."),
    UserRecoveryCodesAlreadyExists => ("user_recovery_codes_already_exists", 409, "The current user already generated recovery codes and they can only be read once for security reasons."),
    UserRecoveryCodesNotFound => ("user_recovery_codes_not_found", 404, "Recovery codes could not be found on the current user."),
    UserAuthenticatorNotFound => ("user_authenticator_not_found", 404, "Authenticator could not be found on the current user."),
    UserAuthenticatorLastFactor => ("user_authenticator_last_factor", 400, "This authenticator is the last verified factor of a user with MFA enabled. Disable MFA before deleting it."),
    UserPasskeyNotFound => ("user_passkey_not_found", 404, "Passkey with the requested ID could not be found on the current user."),
    UserInvalidCredentials => ("user_invalid_credentials", 401, "Invalid credentials. Please check the email and password."),
    UserEmailNotFound => ("user_email_not_found", 400, "User email could not be found."),
    UserEmailAlreadyVerified => ("user_email_already_verified", 409, "User email is already verified"),
    UserPhoneNotFound => ("user_phone_not_found", 400, "The current user does not have a phone number associated with their account."),
    UserPhoneAlreadyVerified => ("user_phone_already_verified", 409, "User phone is already verified"),
    DatabaseQueryOrderNull => ("database_query_order_null", 400, "The order attribute/column had a null value. Cursor pagination requires all documents/rows order attribute/column values are non-null."),
    DatabaseTimeout => ("database_timeout", 408, "Database timed out. Try adjusting your queries or adding an index."),
    DatabaseNotFound => ("database_not_found", 404, "Database with the requested ID '%s' could not be found."),
    DatabaseQueryOutOfRange => ("database_query_out_of_range", 400, "The query computed a value outside the range the database can represent. Try narrowing the query or aggregating a different attribute/column."),
    CollectionNotFound => ("collection_not_found", 404, "Collection with the requested ID '%s' could not be found."),
    TableNotFound => ("table_not_found", 404, "Table with the requested ID '%s' could not be found."),
    DocumentNotFound => ("document_not_found", 404, "Document with the requested ID '%s' could not be found."),
    RowNotFound => ("row_not_found", 404, "Row with the requested ID '%s' could not be found."),
    TransactionNotFound => ("transaction_not_found", 404, "Transaction with the requested ID '%s' could not be found."),
    TransactionExpired => ("transaction_expired", 410, "The transaction has expired. Please create a new transaction and try again."),
    TransactionLimitExceeded => ("transaction_limit_exceeded", 400, "The maximum number of operations per transaction has been exceeded."),
    TransactionNotReady => ("transaction_not_ready", 400, "The transaction is not ready yet. Please try again later."),
    TransactionInvalid => ("transaction_invalid", 400, "The transaction is invalid. Please check the transaction state and try again."),
    TransactionFailed => ("transaction_failed", 400, "The transaction has errored. Please check the transaction data and try again."),
    TransactionConflict => ("transaction_conflict", 409, "The transaction has a conflict. Please resolve the conflict and try again."),
    ProviderNotFound => ("provider_not_found", 404, "Provider with the requested ID could not be found."),
    DocumentAlreadyExists => ("document_already_exists", 409, "Document with the requested ID '%s' already exists. Try again with a different ID or use ID.unique() to generate a unique ID."),
    RowAlreadyExists => ("row_already_exists", 409, "Row with the requested ID '%s' already exists. Try again with a different ID or use ID.unique() to generate a unique ID."),
    DocumentMissingData => ("document_missing_data", 400, "The document data is missing. Try again with document data populated"),
    RowMissingData => ("row_missing_data", 400, "The row data is missing. Try again with row data populated."),
    DocumentMissingPayload => ("document_missing_payload", 400, "The document data and permissions are missing. You must provide either document data or permissions to be updated."),
    RowMissingPayload => ("row_missing_payload", 400, "The row data and permissions are missing. You must provide either row data or permissions to be updated."),
    RowInvalidStructure => ("row_invalid_structure", 400, "The row structure is invalid. Please ensure the columns match the table definition."),
    DocumentUniqueConstraintViolation => ("document_unique_constraint_violation", 409, "Document violates a unique attribute constraint. Try again with different value(s)."),
    RowUniqueConstraintViolation => ("row_unique_constraint_violation", 409, "Row violates a unique column constraint. Try again with different value(s)."),
    DocumentUpdateConflict => ("document_update_conflict", 409, "Remote document is newer than local."),
    RowUpdateConflict => ("row_update_conflict", 409, "Remote row is newer than local."),
    DocumentDeleteRestricted => ("document_delete_restricted", 403, "Document cannot be deleted because it is referenced by another document."),
    RowDeleteRestricted => ("row_delete_restricted", 403, "Row cannot be deleted because it is referenced by another row."),
    IndexNotFound => ("index_not_found", 404, "Index with the requested key '%s' could not be found."),
    ColumnIndexNotFound => ("column_index_not_found", 404, "Index with the requested key '%s' could not be found."),
    AttributeNotFound => ("attribute_not_found", 404, "Attribute with the requested key '%s' could not be found."),
    AttributeTypeInvalid => ("attribute_type_invalid", 400, "The attribute '%s' type is invalid."),
    ColumnTypeInvalid => ("column_type_invalid", 400, "The column '%s' type is invalid."),
    AttributeDefaultUnsupported => ("attribute_default_unsupported", 400, "Default values cannot be set for array or required attributes."),
    ColumnDefaultUnsupported => ("column_default_unsupported", 400, "Default values cannot be set for array or required columns."),
    AttributeAlreadyExists => ("attribute_already_exists", 409, "Attribute with the requested key '%s' already exists. Attribute keys must be unique, try again with a different key."),
    ColumnAlreadyExists => ("column_already_exists", 409, "Column with the requested key '%s' already exists. Column keys must be unique, try again with a different key."),
    AttributeValueInvalid => ("attribute_value_invalid", 400, "The attribute value is invalid. Please check the type, range and value of the attribute."),
    ColumnValueInvalid => ("column_value_invalid", 400, "The column value is invalid. Please check the type, range and value of the column."),
    AttributeInvalidResize => ("attribute_invalid_resize", 400, "Existing data is too large for new size, truncate your existing data then try again."),
    ColumnInvalidResize => ("column_invalid_resize", 400, "Existing data is too large for new size, truncate your existing data then try again."),
    ColumnNotFound => ("column_not_found", 404, "Column with the requested key '%s' could not be found."),
    AttributeLimitExceeded => ("attribute_limit_exceeded", 400, "The maximum number or size of attributes for collection '%s' has been reached."),
    AttributeTypeNotSupported => ("ATTRIBUTE_TYPE_NOT_SUPPORTED", 400, "Attribute type '%s' is not supported."),
    ColumnLimitExceeded => ("column_limit_exceeded", 400, "The maximum number or size of columns for table '%s' has been reached."),
    ColumnTypeNotSupported => ("COLUMN_TYPE_NOT_SUPPORTED", 400, "Column type '%s' is not supported."),
    DatabaseAlreadyExists => ("database_already_exists", 409, "Database with the requested ID '%s' already exists. Try again with a different ID or use ID.unique() to generate a unique ID."),
    CollectionAlreadyExists => ("collection_already_exists", 409, "A collection with the requested ID '%s' already exists. Try again with a different ID or use ID.unique() to generate a unique ID."),
    TableAlreadyExists => ("table_already_exists", 409, "A table with the requested ID '%s' already exists. Try again with a different ID or use ID.unique() to generate a unique ID."),
    IndexInvalid => ("index_invalid", 400, "Index invalid."),
    ColumnIndexInvalid => ("column_index_invalid", 400, "Index invalid."),
    IndexAlreadyExists => ("index_already_exists", 409, "Index with the requested key '%s' already exists. Try again with a different key."),
    ColumnIndexAlreadyExists => ("column_index_already_exists", 409, "Index with the requested key '%s' already exists. Try again with a different key."),
    IndexLimitExceeded => ("index_limit_exceeded", 400, "The maximum number of indexes for collection '%s' has been reached."),
    ColumnIndexLimitExceeded => ("column_index_limit_exceeded", 400, "The maximum number of indexes for table '%s' has been reached."),
    IndexDependency => ("index_dependency", 409, "Attribute '%s' cannot be renamed or deleted. Please remove the associated index first."),
    ColumnIndexDependency => ("column_index_dependency", 409, "Column '%s' cannot be renamed or deleted. Please remove the associated index first."),
    AttributeNotAvailable => ("attribute_not_available", 400, "The requested attribute '%s' is not yet available. Please try again later."),
    ColumnNotAvailable => ("column_not_available", 400, "The requested column '%s' is not yet available. Please try again later."),
    AttributeUnknown => ("attribute_unknown", 400, "The attribute '%s' required for the index could not be found. Please confirm all your attributes are in the available state."),
    ColumnUnknown => ("column_unknown", 400, "The column '%s' required for the index could not be found. Please confirm all your columns are in the available state."),
    RelationshipValueInvalid => ("relationship_value_invalid", 400, "The relationship value is invalid."),
    ProviderIncorrectType => ("provider_incorrect_type", 400, "Provider with the requested ID is of the incorrect type."),
    ProviderAlreadyExists => ("provider_already_exists", 409, "Provider with the requested ID already exists."),
    ProviderMissingCredentials => ("provider_missing_credentials", 400, "Provider with the requested ID is missing credentials."),
    DocumentInvalidStructure => ("document_invalid_structure", 400, "The document structure is invalid. Please ensure the attributes match the collection definition."),
    GeneralResourceLocked => ("general_resource_locked", 409, "The requested resource is currently being modified by another request. Please retry after a brief delay."),
    GeneralSmtpDisabled => ("general_smtp_disabled", 503, "SMTP is disabled on your Appwrite instance. You can <a href=\"/docs/email-delivery\">learn more about setting up SMTP</a> in our docs."),
    GeneralPhoneDisabled => ("general_phone_disabled", 503, "Phone provider is not configured. Please check the _APP_SMS_PROVIDER environment variable of your Appwrite server."),
    UserCountExceeded => ("user_count_exceeded", 400, "The current project has exceeded the maximum number of users. Please check your user limit in the Appwrite console."),
    TeamNotFound => ("team_not_found", 404, "Team with the requested ID could not be found."),
    TeamInviteNotFound => ("team_invite_not_found", 404, "The requested team invitation could not be found."),
    TeamInvalidSecret => ("team_invalid_secret", 401, "The team invitation secret is invalid. Please request a new invitation and try again."),
    TeamMembershipMismatch => ("team_membership_mismatch", 404, "The membership ID does not belong to the team ID."),
    TeamInviteMismatch => ("team_invite_mismatch", 401, "The invite does not belong to the current user."),
    TeamAlreadyExists => ("team_already_exists", 409, "Team with requested ID already exists. Please choose a different ID and try again."),
    OrganizationCreationProhibited => ("organization_creation_prohibited", 403, "This self-hosted instance already has an organization. Ask an organization owner to invite you instead."),
    MembershipNotFound => ("membership_not_found", 404, "Membership with the requested ID could not be found."),
    MembershipAlreadyExists => ("membership_already_exists", 409, "Membership with the requested ID already exists. Try again with a different ID or use ID.unique() to generate a unique ID."),
    MembershipAlreadyConfirmed => ("membership_already_confirmed", 409, "Membership is already confirmed."),
    MembershipDeletionProhibited => ("membership_deletion_prohibited", 400, "Membership deletion is prohibited."),
    MembershipDowngradeProhibited => ("membership_downgrade_prohibited", 400, "Membership role downgrade is prohibited."),
    // Account sign-in (sessions, tokens, MFA, passkeys, OAuth2).
    UserConsoleCountExceeded => ("user_console_count_exceeded", 501, "Sign up to the console is restricted. You can contact an administrator to update console sign up restrictions by setting _APP_CONSOLE_WHITELIST_ROOT to \"disabled\"."),
    UserEmailNotWhitelisted => ("user_email_not_whitelisted", 401, "Console registration is restricted to specific emails. Contact your administrator for more information."),
    UserIpNotWhitelisted => ("user_ip_not_whitelisted", 401, "Console registration is restricted to specific IPs. Contact your administrator for more information."),
    UserAnonymousConsoleProhibited => ("user_anonymous_console_prohibited", 401, "Anonymous users cannot be created for the console project."),
    UserPhoneNotVerified => ("user_phone_not_verified", 400, "User phone is not verified"),
    UserEmailNotVerified => ("user_email_not_verified", 400, "User email is not verified"),
    UserMissingId => ("user_missing_id", 400, "Missing ID from OAuth2 provider."),
    UserAuthenticatorAlreadyVerified => ("user_authenticator_already_verified", 409, "This authenticator is already verified on the current user."),
    UserPasskeyAlreadyExists => ("user_passkey_already_exists", 409, "This passkey is already registered in the project."),
    UserPasskeyLimitExceeded => ("user_passkey_limit_exceeded", 400, "The maximum number of passkeys for this user has been reached. Delete an existing passkey to add a new one."),
    UserPasskeyInvalid => ("user_passkey_invalid", 401, "The passkey credential could not be verified. Please restart the ceremony and try again."),
    UserOauth2TokenInvalid => ("user_oauth2_token_invalid", 401, "The provided ID token is invalid, expired, or failed verification."),
    UserOauth2StateInvalid => ("user_oauth2_state_invalid", 401, "The OAuth2 sign-in was not started from this browser, or it took too long to complete. Please start the sign-in again."),
    UserOauth2ProviderError => ("user_oauth2_provider_error", 424, "OAuth2 provider returned some error."),
    UserOauth2ProviderFailure => ("user_oauth2_provider_failure", 424, "%s couldn't complete sign-in (%s). Please try again."),
    UserOauth2BadRequest => ("user_oauth2_bad_request", 400, "OAuth2 provider rejected the bad request."),
    UserOauth2Unauthorized => ("user_oauth2_unauthorized", 401, "OAuth2 provider rejected the unauthorized request."),
    UserJwtCreationDenied => ("user_jwt_creation_denied", 403, "A JWT cannot be created from a request authorized with a JWT. Authenticate with a session cookie or session header instead."),
    ProjectProviderDisabled => ("project_provider_disabled", 412, "The chosen OAuth provider is disabled. You can enable the OAuth provider using the Appwrite console."),
    ProjectProviderUnsupported => ("project_provider_unsupported", 400, "The chosen OAuth provider is unsupported. Please check the <a href=\"/docs/client/account?sdk=web-default#accountCreateOAuth2Session\">Create OAuth2 Session docs</a> for the complete list of supported OAuth providers."),
    ProjectInvalidSuccessUrl => ("project_invalid_success_url", 400, "Invalid redirect URL for OAuth success."),
    ProjectInvalidFailureUrl => ("project_invalid_failure_url", 400, "Invalid redirect URL for OAuth failure."),
    StorageFileAlreadyExists => ("storage_file_already_exists", 409, "A storage file with the requested ID already exists."),
    StorageFileNotFound => ("storage_file_not_found", 404, "The requested file could not be found."),
    StorageDeviceNotFound => ("storage_device_not_found", 400, "The requested storage device could not be found."),
    AvatarNotFound => ("avatar_not_found", 404, "The request avatar could not be found."),
    AvatarImageNotFound => ("avatar_image_not_found", 404, "The requested image was not found at the URL."),
    AvatarRemoteUrlFailed => ("avatar_remote_url_failed", 404, "Failed to fetch favicon from the requested URL."),
    AvatarIconNotFound => ("avatar_icon_not_found", 404, "The requested favicon could not be found."),
    AvatarSvgSanitizationFailed => ("avatar_svg_sanitization_failed", 400, "SVG sanitization failed."),
    StorageFileEmpty => ("storage_file_empty", 400, "Empty file passed to the endpoint."),
    StorageFileTypeUnsupported => ("storage_file_type_unsupported", 400, "The given file extension is not supported."),
    StorageImageResolutionExceeded => ("storage_image_resolution_exceeded", 400, "The image resolution exceeds the maximum allowed for processing."),
    StorageInvalidFileSize => ("storage_invalid_file_size", 400, "The file size is either not valid or exceeds the maximum allowed size. Please check the file or the value of the _APP_STORAGE_LIMIT environment variable."),
    StorageInvalidFile => ("storage_invalid_file", 403, "The uploaded file is invalid. Please check the file and try again."),
    StorageBucketAlreadyExists => ("storage_bucket_already_exists", 409, "A storage bucket with the requested ID already exists. Try again with a different ID or use ID.unique() to generate a unique ID."),
    StorageBucketNotFound => ("storage_bucket_not_found", 404, "Storage bucket with the requested ID could not be found."),
    StorageInvalidContentRange => ("storage_invalid_content_range", 400, "The content range is invalid. Please check the value of the Content-Range header."),
    StorageInvalidRange => ("storage_invalid_range", 416, "The requested range is not satisfiable. Please check the value of the Range header."),
    StorageInvalidAppwriteId => ("storage_invalid_appwrite_id", 400, "The value for x-appwrite-id header is invalid. Please check the value of the x-appwrite-id header is a valid id and not unique()."),
    StorageFileNotPublic => ("storage_file_not_public", 403, "The requested file is not publicly readable."),
    StorageBucketTransformationsDisabled => ("storage_bucket_transformations_disabled", 403, "Image transformations are disabled for the requested bucket."),
    FunctionRuntimeFrozen => ("function_runtime_frozen", 400, "The runtime version has reached its end of life and is frozen, so new builds on it are refused. Switch the function or site to a supported version to build again."),
    FunctionEntrypointMissing => ("function_entrypoint_missing", 404, "Entrypoint for your Appwrite Function is missing. Please specify it when making deployment or update the entrypoint under your function's \"Settings\" > \"Configuration\" > \"Entrypoint\"."),
    DeploymentInvalidFileSize => ("deployment_invalid_file_size", 400, "The deployment file size is either not valid or exceeds the maximum allowed size. Please check the file or the value of the _APP_COMPUTE_SIZE_LIMIT environment variable."),
    VariableInvalidKey => ("variable_invalid_key", 400, "Variable key is not a valid environment variable name. Update or delete the variable, then retry the deployment."),
    FunctionRuntimeNotDetected => ("function_runtime_not_detected", 400, "Function runtime could not be detected."),
    FunctionRuntimeDeprecated => ("function_runtime_deprecated", 400, "The requested runtime version has reached its end of life and is deprecated. Pick a supported version for new functions and sites."),
    FunctionRuntimeUnsupported => ("function_runtime_unsupported", 404, "The requested runtime is either inactive or unsupported. Please check the value of the _APP_FUNCTIONS_RUNTIMES environment variable."),
    FunctionSynchronousTimeout => ("function_synchronous_timeout", 408, "Synchronous function execution timed out. Use asynchronous execution instead, or ensure the execution duration doesn't exceed 30 seconds."),
    BuildNotReady => ("build_not_ready", 400, "Build with the requested ID is building and not ready for execution."),
    BuildAlreadyCompleted => ("build_already_completed", 400, "Build with the requested ID is already completed and cannot be canceled."),
    FunctionAlreadyExists => ("function_already_exists", 409, "Function with the requested ID already exists. Try again with a different ID or use ID.unique() to generate a unique ID."),
    FunctionNotFound => ("function_not_found", 404, "Function with the requested ID could not be found."),
    InstallationNotFound => ("installation_not_found", 404, "Installation with the requested ID could not be found. Check to see if the ID is correct, or create the installation."),
    ProviderRepositoryNotFound => ("provider_repository_not_found", 404, "VCS (Version Control System) repository with the requested ID could not be found. Check to see if the ID is correct, and if the installation you provided still has access to it."),
    GeneralProviderFailure => ("general_provider_failure", 400, "VCS (Version Control System) provider failed to process the request. We believe this is an error with the VCS provider. Try again, or contact support for more information."),
    FunctionTemplateNotFound => ("function_template_not_found", 404, "Function Template with the requested ID could not be found."),
    SiteNotFound => ("site_not_found", 404, "Site with the requested ID could not be found."),
    SiteAlreadyExists => ("site_already_exists", 409, "Site with the requested ID already exists. Try again with a different ID or use ID.unique() to generate a unique ID."),
    SiteTemplateNotFound => ("site_template_not_found", 404, "Site Template with the requested ID could not be found."),
    LogNotFound => ("log_not_found", 404, "Log with the requested ID could not be found."),
    DeploymentNotFound => ("deployment_not_found", 404, "Deployment with the requested ID could not be found."),
    MigrationProviderError => ("migration_provider_error", 400, "An error occurred on the provider's side. Please try again later."),
    MigrationInProgress => ("migration_in_progress", 409, "Migration is already in progress. You can check the status of the migration in your Appwrite Console's \"Settings\" > \"Migrations\"."),
    MigrationNotFound => ("migration_not_found", 404, "Migration with the requested ID could not be found. Please verify that the provided ID is correct and try again."),
    PresenceNotFound => ("presence_not_found", 404, "Presence with the requested ID could not be found."),
    PresenceAlreadyExists => ("presence_already_exists", 409, "Presence with the requested ID '%s' already exists. Try again with a different ID or use ID.unique() to generate a unique ID."),
    ReviewNotFound => ("review_not_found", 404, "Review with the requested ID could not be found."),
    ReviewLearningNotFound => ("review_learning_not_found", 404, "Learning with the requested ID could not be found."),
    ReviewChatNotFound => ("review_chat_not_found", 404, "No answer was queued for the requested comment on this repository and pull request."),
    ReviewStatusInvalid => ("review_status_invalid", 409, "The review has already ended and its status can no longer change."),
    RepositoryNotFound => ("repository_not_found", 404, "Repository with the requested ID could not be found. Check to see if the ID is correct, or create the repository."),
    InsightNotFound => ("insight_not_found", 404, "Insight with the requested ID could not be found."),
    ReportNotFound => ("report_not_found", 404, "Report with the requested ID could not be found."),
    MonitorNotFound => ("monitor_not_found", 404, "Monitor with the requested ID could not be found."),
    MonitorAlreadyExists => ("monitor_already_exists", 409, "Monitor with the same ID already exists. Try again with a different ID."),
    MonitorRulesInvalid => ("monitor_rules_invalid", 400, "The monitor's rules are invalid. A usage monitor takes one rule comparing a metric with a threshold, optionally scoped with equal('resourceType') and equal('resourceId') rules."),
    MonitorTypeMismatch => ("monitor_type_mismatch", 400, "The monitor is of a different type. Update it with the route for its type."),
    MonitorResourceNotFound => ("monitor_resource_not_found", 400, "The resource the monitor watches could not be found in this project."),
    AlertNotFound => ("alert_not_found", 404, "Alert with the requested ID could not be found."),
    AlertResolved => ("alert_resolved", 400, "The alert has resolved. Only a firing alert can be acknowledged."),
    EscalationNotFound => ("escalation_not_found", 404, "Escalation with the requested ID could not be found in this organization."),
    EscalationAlreadyExists => ("escalation_already_exists", 409, "Escalation with the same ID already exists. Try again with a different ID."),
    EscalationInUse => ("escalation_in_use", 409, "The escalation is used by a monitor. Move its monitors to another escalation or to `notify` roles first."),
    EscalationMemberNotFound => ("escalation_member_not_found", 400, "A step names a user who is not a member of the organization."),
    ResourceAlreadyExists => ("resource_already_exists", 409, "Resource with the requested ID already exists. Please choose a different ID and try again."),
    WebhookAlreadyExists => ("webhook_already_exists", 409, "Webhook with the same ID already exists. Try again with a different ID."),
    WebhookNotFound => ("webhook_not_found", 404, "Webhook with the requested ID could not be found."),
    PlatformNotFound => ("platform_not_found", 404, "Platform with the requested ID could not be found."),
    PlatformAlreadyExists => ("platform_already_exists", 409, "This platform ID is already in use. Platform IDs must be unique across projects on the same Appwrite instance. Try a different ID."),
    KeyNotFound => ("key_not_found", 404, "Key with the requested ID could not be found."),
    KeyAlreadyExists => ("key_already_exists", 409, "Key with the same ID already exists. Try again with a different ID."),
    KeyCreationDenied => ("key_creation_denied", 403, "This request cannot create or change the key. A JWT cannot create or change keys, an API key cannot create another stored API key, and a key never gives out scopes it does not hold or an expiry later than its own. Authenticate with a session instead, or use the ephemeral key endpoint for a short-lived key within your key's grant."),
    MockNumberAlreadyExists => ("mock_number_already_exists", 409, "Mock number with the requested number already exists. Try again with a different number. or update OTP of existing mock number."),
    MockNumberNotFound => ("mock_number_not_found", 404, "Mock number with the requested number could not be found."),
    MockNumberLimitExceeded => ("mock_number_limit_exceeded", 400, "The maximum number of mock phones for this project has been reached."),
    PlatformMethodUnsupported => ("platform_method_unsupported", 400, "The requested platform has invalid type. Please use corresponding update method for the platform type."),
    VideoProfileNotFound => ("video_profile_not_found", 404, "Video profile with the requested ID could not be found."),
    VideoProfileAlreadyExists => ("video_profile_already_exists", 409, "A video profile with the same ID, or the same width, height, bitrates, and codec, already exists."),
    VideoCodecDisabled => ("video_codec_disabled", 400, "The requested video codec is not enabled on this instance."),
    RuleResourceNotFound => ("rule_resource_not_found", 404, "Resource could not be found. Please check if the resourceId and resourceType are correct, or if the resource actually exists."),
    RuleAlreadyExists => ("rule_already_exists", 409, "Domain is already used. Please try again with a different domain."),
    RuleNotFound => ("rule_not_found", 404, "Rule with the requested ID could not be found. Please check if the ID provided is correct or if the rule actually exists."),
    ExecutionInProgress => ("execution_in_progress", 400, "Can't delete ongoing execution. Please wait for execution to finish before deleting it."),
    ExecutionNotFound => ("execution_not_found", 404, "Execution with the requested ID could not be found."),
    VariableAlreadyExists => ("variable_already_exists", 409, "Variable with the same ID already exists in this project. Try again with a different ID."),
    VariableCannotUnsetSecret => ("variable_cannot_unset_secret", 400, "Secret variables cannot be marked as non-secret. Please re-create the variable if this is your intention."),
    VariableNotFound => ("variable_not_found", 404, "Variable with the requested ID could not be found."),
    TopicNotFound => ("topic_not_found", 404, "Topic with the request ID could not be found."),
    TopicAlreadyExists => ("topic_already_exists", 409, "Topic with the request ID already exists."),
    SubscriberNotFound => ("subscriber_not_found", 404, "Subscriber with the request ID could not be found."),
    SubscriberAlreadyExists => ("subscriber_already_exists", 409, "Subscriber with the request ID already exists."),
    TargetProviderInvalidType => ("target_provider_invalid_type", 400, "Target has an invalid provider type."),
    MessageNotFound => ("message_not_found", 404, "Message with the requested ID could not be found."),
    MessageAlreadyExists => ("message_already_exists", 409, "Message with the requested ID already exists. Try again with a different ID or use ID.unique() to generate a unique ID."),
    MessageMissingTarget => ("message_missing_target", 400, "Message with the requested ID has no recipients (topics, users, targets, or emails)."),
    MessageAlreadySent => ("message_already_sent", 400, "Message with the requested ID has already been sent."),
    MessageAlreadyProcessing => ("message_already_processing", 400, "Message with the requested ID is already being processed."),
    MessageAlreadyFailed => ("message_already_failed", 400, "Message with the requested ID has already failed."),
    MessageAlreadyScheduled => ("message_already_scheduled", 400, "Message with the requested ID has already been scheduled for delivery."),
    MessageTargetNotEmail => ("message_target_not_email", 400, "Message with the target ID is not an email target."),
    MessageTargetNotSms => ("message_target_not_sms", 400, "Message with the target ID is not an SMS target."),
    MessageTargetNotPush => ("message_target_not_push", 400, "Message with the target ID is not a push target."),
    MessageMissingSchedule => ("message_missing_schedule", 400, "Message can not have status scheduled without a schedule."),
    HealthQueueSizeExceeded => ("health_queue_size_exceeded", 503, "Queue size threshold hit."),
    HealthCertificateExpired => ("health_certificate_expired", 404, "The SSL certificate for the specified domain has expired and is no longer valid."),
    HealthInvalidHost => ("health_invalid_host", 404, "Failed to establish a connection to the specified domain. Please verify the domain name and ensure that the server is running and accessible."),
    TokenNotFound => ("token_not_found", 404, "The requested file token could not be found."),
    TokenResourceTypeInvalid => ("token_resource_type_invalid", 400, "The resource type for the token is invalid."),
    VideoNotFound => ("video_not_found", 404, "Video with the requested ID could not be found."),
    VideoAlreadyExists => ("video_already_exists", 409, "A video with the same ID already exists in this project."),
    VideoNotValid => ("video_not_valid", 400, "The requested file is not a valid video or audio file."),
    VideoCodecOutputUnsupported => ("video_codec_output_unsupported", 400, "The requested output format is not supported for this video codec."),
    VideoRenditionNotFound => ("video_rendition_not_found", 404, "Video rendition with the requested ID could not be found."),
    VideoRenditionAlreadyExists => ("video_rendition_already_exists", 409, "A rendition with the same profile and output already exists for this video. Delete it before creating again."),
    VideoRenditionInProgress => ("video_rendition_in_progress", 409, "Cannot delete a video or rendition while a rendition is still being encoded. Wait for the job to finish, or wait until a stuck rendition is older than the retention window."),
    VideoRenditionSegmentNotFound => ("video_rendition_segment_not_found", 404, "Video rendition segment with the requested ID could not be found."),
    VideoCaptionNotFound => ("video_caption_not_found", 404, "Video caption with the requested ID could not be found."),
    VideoCaptionNotValid => ("video_caption_not_valid", 400, "The requested file is not a valid caption file."),
    VideoCaptionInProgress => ("video_caption_in_progress", 409, "Cannot delete a caption while it is processing. Wait for the job to finish, or wait until a stuck caption is older than the retention window."),
    VideoCaptionSegmentNotFound => ("video_caption_segment_not_found", 404, "Video caption segment with the requested ID could not be found."),
    VideoThumbnailNotFound => ("video_thumbnail_not_found", 404, "Video thumbnail with the requested ID could not be found."),
    VideoTimelinesNotFound => ("video_timelines_not_found", 404, "Video timeline could not be found. The video may still be processing."),
    VideoTimelineInProgress => ("video_timeline_in_progress", 409, "Cannot delete a video while its timeline is being generated. Wait for the job to finish, or wait until a stuck timeline is older than the retention window."),
    VideoProtectionOutputUnsupported => ("video_protection_output_unsupported", 400, "A protected video cannot be packaged as HLS, whose segments are MPEG-TS. Create a CMAF rendition instead; HLS players read it too."),
    VideoProtectionUnavailable => ("video_protection_unavailable", 409, "No enabled video DRM provider can license this video for the requested DRM system. Connect and enable a provider in the project settings."),
    VideoProtectionInUse => ("video_protection_in_use", 409, "The protection of a video cannot change while it has renditions. Delete its renditions first, then change the protection and create them again."),
    VideoKeyNotFound => ("video_key_not_found", 404, "The video has no encryption key for this output yet. Licences can be requested once a rendition of the output is ready."),
    VideoLicenseNotValid => ("video_license_not_valid", 400, "The licence request is not valid. Send the request body exactly as the device's DRM module wrote it."),
    VideoLicenseFailed => ("video_license_failed", 424, "The DRM provider refused or failed the licence request. Check the provider's credentials and endpoint."),
}

/// An error type of an edition built on CE, as its `errors.php` entry: wire name, default HTTP
/// code, description, and whether a server error of it is logged and reported.
#[derive(Debug, PartialEq, Eq)]
pub struct CustomType {
    pub name: &'static str,
    pub code: u16,
    pub description: &'static str,
    /// `'publish'`: `false` for an entry that says `'publish' => false`, which PHP's span
    /// exporters then leave out (`Exception::isPublishable()`); `true` otherwise.
    pub publish: bool,
}

/// The type of a request a database pool lent no connection in time
/// ([`utopia_database::adapter::pool::is_exhausted`]): CE's `general_unknown`, 500, as PHP's
/// `Http::error()` wraps the pool's `\Exception`, kept apart so an edition can answer it with
/// its own ([`crate::platform::Hooks::database_failure`]).
pub static POOL_EXHAUSTED: CustomType = CustomType {
    name: ErrorType::GeneralUnknown.name(),
    code: 500,
    description: ErrorType::GeneralUnknown.description(),
    publish: true,
};

/// The type of a request whose commit could not be confirmed
/// ([`utopia_database::Kind::Unconfirmed`]): CE's `general_unknown`, 500, kept apart as
/// [`POOL_EXHAUSTED`] is.
pub static COMMIT_UNCONFIRMED: CustomType = CustomType {
    name: ErrorType::GeneralUnknown.name(),
    code: 500,
    description: ErrorType::GeneralUnknown.description(),
    publish: true,
};

/// The type of a request whose connection to the database was refused or closed
/// ([`utopia_database::connection::is_unreachable`]): CE's `general_unknown`, 500, kept apart as
/// [`POOL_EXHAUSTED`] is. Whether the request may have stored something is
/// [`utopia_database::adapter::pool::may_have_applied`]'s to say.
pub static UNREACHABLE: CustomType = CustomType {
    name: ErrorType::GeneralUnknown.name(),
    code: 500,
    description: ErrorType::GeneralUnknown.description(),
    publish: true,
};

/// [`UNREACHABLE`] for a transaction whose connection was lost before its commit: nothing of it is
/// stored, whatever the request committed before it.
pub static LOST_BEFORE_COMMIT: CustomType = CustomType { ..UNREACHABLE };

/// The type of a request the proxy in front of the database had no connection for in time
/// ([`CONNECT_TIMEOUT`]): CE's `general_unknown`, 500, kept apart as [`POOL_EXHAUSTED`] is.
pub static CONNECTION_TIMEOUT: CustomType = CustomType {
    name: ErrorType::GeneralUnknown.name(),
    code: 500,
    description: ErrorType::GeneralUnknown.description(),
    publish: true,
};

/// The error number ProxySQL answers with when its connect budget ends before it has a
/// connection to the database. No statement was sent.
const CONNECT_TIMEOUT: i64 = 9001;

/// The type of a write the database rolled back over a lock another writer held
/// ([`utopia_database::Kind::Contention`], once the library's own tries are used up): CE's
/// `general_unknown`, 500, kept apart as [`POOL_EXHAUSTED`] is.
pub static CONTENTION: CustomType = CustomType {
    name: ErrorType::GeneralUnknown.name(),
    code: 500,
    description: ErrorType::GeneralUnknown.description(),
    publish: true,
};

/// Status codes that pass through to clients; everything else becomes 500.
const PUBLIC_CODES: [u16; 17] = [400, 401, 402, 403, 404, 405, 408, 409, 410, 412, 416, 422, 424, 429, 451, 501, 503];

/// An API error.
#[derive(Debug, Clone)]
pub struct Error {
    pub kind: ErrorType,
    pub message: Cow<'static, str>,
    pub code: u16,
    pub location: &'static Location<'static>,
    /// The connection pool a database failure came from ([`Error::database_failure`]).
    pub pool: Option<Arc<str>>,
}

impl Error {
    /// Error with the default message.
    #[track_caller]
    pub fn new(kind: ErrorType) -> Self {
        Self {
            kind,
            message: Cow::Borrowed(kind.description()),
            code: kind.code(),
            location: Location::caller(),
            pool: None,
        }
    }

    /// Error with a custom message.
    #[track_caller]
    pub fn with_message(kind: ErrorType, message: impl Into<Cow<'static, str>>) -> Self {
        Self { kind, message: message.into(), code: kind.code(), location: Location::caller(), pool: None }
    }

    /// Error with a custom message and status code.
    #[track_caller]
    pub fn with_code(kind: ErrorType, message: impl Into<Cow<'static, str>>, code: u16) -> Self {
        Self { kind, message: message.into(), code, location: Location::caller(), pool: None }
    }

    /// Error with the default message, its `%s` replaced by `params` in order
    /// (`new Exception($type, params: $params)`, which `sprintf()`s them).
    #[track_caller]
    pub fn with_params(kind: ErrorType, params: &[&str]) -> Self {
        let mut message = String::new();
        let mut params = params.iter();
        let mut rest = kind.description();
        while let Some(at) = rest.find("%s") {
            message.push_str(&rest[..at]);
            message.push_str(params.next().copied().unwrap_or(""));
            rest = &rest[at + 2..];
        }
        message.push_str(rest);
        Self::with_message(kind, message)
    }

    /// `Invalid `<key>` param: <description>`.
    #[track_caller]
    pub fn invalid_param(key: &str, description: &str) -> Self {
        Self::with_message(ErrorType::GeneralArgumentInvalid, format!("Invalid `{key}` param: {description}"))
    }

    /// `Param "<key>" is not optional.`
    #[track_caller]
    pub fn missing_param(key: &str) -> Self {
        Self::with_message(ErrorType::GeneralArgumentInvalid, format!("Param \"{key}\" is not optional."))
    }

    /// Unexpected internal failure (logged, rendered as 500).
    #[track_caller]
    pub fn internal(message: impl Into<Cow<'static, str>>) -> Self {
        Self::with_code(ErrorType::GeneralUnknown, message, 500)
    }

    /// A write the database rolled back over a lock another writer held ([`CONTENTION`]),
    /// logged under its own message. Whether something of the request was stored before is
    /// [`utopia_database::adapter::pool::may_have_applied`]'s to say: a transaction that was
    /// rolled back leaves it as it was.
    #[track_caller]
    pub fn contention(error: &utopia_database::Error) -> Self {
        tracing::warn!(error = %error, "database write contention");
        Self::with_code(ErrorType::Custom(&CONTENTION), error.to_string(), 500)
    }

    /// The status code sent to clients.
    pub fn status(&self) -> u16 {
        if PUBLIC_CODES.contains(&self.code) { self.code } else { 500 }
    }

    /// The message sent to clients (`Server Error` for masked codes).
    pub fn public_message(&self) -> &str {
        if PUBLIC_CODES.contains(&self.code) { &self.message } else { "Server Error" }
    }

    pub fn is_server_error(&self) -> bool {
        self.status() >= 500
    }

    /// A transaction whose connection was lost before its commit ([`LOST_BEFORE_COMMIT`]).
    #[track_caller]
    pub fn lost_before_commit(message: String) -> Self {
        Error::with_code(ErrorType::Custom(&LOST_BEFORE_COMMIT), message, 500)
    }

    /// Whether nothing of what failed is stored ([`Error::lost_before_commit`]).
    pub fn nothing_stored(&self) -> bool {
        matches!(self.kind, ErrorType::Custom(kind) if std::ptr::eq(kind, &LOST_BEFORE_COMMIT))
    }

    /// The database failure an edition may answer with a type of its own
    /// ([`POOL_EXHAUSTED`], [`COMMIT_UNCONFIRMED`], [`UNREACHABLE`], [`CONNECTION_TIMEOUT`],
    /// [`CONTENTION`]).
    pub fn database_failure(&self) -> Option<DatabaseFailure> {
        let ErrorType::Custom(kind) = self.kind else { return None };
        if std::ptr::eq(kind, &POOL_EXHAUSTED) {
            Some(DatabaseFailure::PoolExhausted)
        } else if std::ptr::eq(kind, &COMMIT_UNCONFIRMED) {
            Some(DatabaseFailure::CommitUnconfirmed)
        } else if std::ptr::eq(kind, &UNREACHABLE) || std::ptr::eq(kind, &LOST_BEFORE_COMMIT) {
            Some(DatabaseFailure::Unreachable)
        } else if std::ptr::eq(kind, &CONNECTION_TIMEOUT) {
            Some(DatabaseFailure::ConnectionTimeout)
        } else if std::ptr::eq(kind, &CONTENTION) {
            Some(DatabaseFailure::Contention)
        } else {
            None
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} ({}): {}", self.kind.name(), self.code, self.message)
    }
}

impl std::error::Error for Error {}

/// A device's exceptions keep their code only when it is a missing file's.
impl From<utopia_storage::Error> for Error {
    #[track_caller]
    fn from(error: utopia_storage::Error) -> Self {
        match error {
            utopia_storage::Error::NotFound { message, code: 404 } => {
                Error::with_code(ErrorType::GeneralUnknown, message, 404)
            }
            other => Error::internal(other.to_string()),
        }
    }
}

/// Database exceptions as the API reports them: the error hook's mapping
/// (`general.php`: authorization, timeout, cache, structure) and the ones actions
/// catch (duplicates, invalid queries, null cursor order values).
impl From<utopia_database::Error> for Error {
    #[track_caller]
    fn from(err: utopia_database::Error) -> Self {
        use utopia_database::Kind;
        if utopia_database::adapter::pool::Lane::is_shed(&err) {
            // A shadow process's long read, shed: counted and logged as such
            // ([`crate::shadow::Shadow::shed`]), and its request answered as shed.
            return Error::internal(err.message().to_owned());
        }
        if utopia_database::adapter::pool::is_exhausted(&err) {
            tracing::warn!(error = err.message(), "database pool exhausted");
            return Error::with_code(ErrorType::Custom(&POOL_EXHAUSTED), err.message().to_owned(), 500);
        }
        // First: an unconfirmed commit carries the driver error that ended it, and stays one.
        if err.is_a(Kind::Unconfirmed) {
            tracing::error!(error = %err, "database commit unconfirmed");
            return Error::with_code(ErrorType::Custom(&COMMIT_UNCONFIRMED), err.to_string(), 500);
        }
        if utopia_database::connection::is_unreachable(&err) {
            tracing::error!(error = %err, "database error");
            let timed_out = std::iter::successors(Some(&err), |error| error.previous())
                .any(|error| error.kind() == Kind::Driver && error.driver_code() == Some(CONNECT_TIMEOUT));
            let kind = if timed_out { &CONNECTION_TIMEOUT } else { &UNREACHABLE };
            return Error {
                pool: err.pool().map(Arc::from),
                ..Error::with_code(ErrorType::Custom(kind), err.to_string(), 500)
            };
        }
        if err.is_a(Kind::Duplicate) {
            return Error::with_message(ErrorType::DocumentAlreadyExists, err.message().to_owned());
        }
        match err.kind() {
            Kind::Authorization => Error::new(ErrorType::UserUnauthorized),
            Kind::Timeout => Error::new(ErrorType::DatabaseTimeout),
            Kind::CacheUnavailable => {
                tracing::error!(error = %err, "database error");
                Error::new(ErrorType::GeneralCacheUnavailable)
            }
            Kind::Structure => Error::with_message(ErrorType::GeneralArgumentInvalid, err.message().to_owned()),
            Kind::Query => Error::with_message(ErrorType::GeneralQueryInvalid, err.message().to_owned()),
            Kind::Order => Error::with_message(
                ErrorType::DatabaseQueryOrderNull,
                format!(
                    "The order attribute '{}' had a null value. Cursor pagination requires all documents order attribute values are non-null.",
                    err.attribute().unwrap_or("")
                ),
            ),
            _ => {
                tracing::error!(error = %err, "database error");
                Error::internal(err.to_string())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masking() {
        let e = Error::new(ErrorType::GeneralProtocolUnsupported);
        assert_eq!(e.status(), 500);
        assert_eq!(e.public_message(), "Server Error");
        let e = Error::new(ErrorType::UserNotFound);
        assert_eq!(e.status(), 404);
        assert_eq!(e.kind.name(), "user_not_found");
    }

    /// A database pool that lent no connection in time answers `general_unknown`, 500, as PHP's
    /// `Http::error()` wraps the pool's `\Exception`, told apart from other failures.
    #[test]
    fn a_pool_exhaustion_is_general_unknown_told_apart() {
        let exhausted = utopia_database::Error::new(
            utopia_database::Kind::Exception,
            "Pool 'database_db_main' could not provide a connection within 10s (size 24, active 24, idle 0)",
        )
        .with_string_code(utopia_database::adapter::pool::EXHAUSTED_STATE.as_bytes());
        let error = Error::from(exhausted);
        assert_eq!(error.database_failure(), Some(DatabaseFailure::PoolExhausted));
        assert_eq!(error.kind.name(), "general_unknown");
        assert_eq!(error.status(), 500);
        assert_eq!(error.public_message(), "Server Error");
        let other = Error::from(utopia_database::Error::new(utopia_database::Kind::Exception, "Pool 'x' broke"));
        assert_eq!(other.database_failure(), None);
        assert_eq!(other.kind, ErrorType::GeneralUnknown);
    }

    /// A commit that could not be confirmed answers `general_unknown`, 500, told apart from
    /// other failures, also from a pool exhaustion.
    #[test]
    fn an_unconfirmed_commit_is_general_unknown_told_apart() {
        let error = Error::from(utopia_database::Error::unconfirmed("The commit could not be confirmed"));
        assert_eq!(error.database_failure(), Some(DatabaseFailure::CommitUnconfirmed));
        assert_eq!((error.kind.name(), error.status()), ("general_unknown", 500));
        assert_eq!(error.public_message(), "Server Error");
    }

    /// A connection to the database that was refused or closed answers `general_unknown`, 500,
    /// told apart from other failures; a driver error of a statement that ran is not one, and
    /// an unconfirmed commit stays an unconfirmed commit.
    #[test]
    fn an_unreachable_database_is_general_unknown_told_apart() {
        let driver = |state: &str, code: i64, message: &str| {
            utopia_database::Error::new(utopia_database::Kind::Driver, message)
                .with_string_code(state.as_bytes())
                .with_driver_code(code)
        };
        for unreachable in [
            driver("HY000", 9001, "SQLSTATE[HY000]: General error: 9001 Max connect timeout reached"),
            driver("HY000", 9002, "SQLSTATE[HY000]: General error: 9002 Max connect failure"),
            driver("HY000", 2002, "SQLSTATE[HY000] [2002] Connection timed out"),
            driver("08001", 0, "SQLSTATE[08001]: could not connect to server"),
            driver("08006", 0, "SQLSTATE[08006] [7] timeout expired"),
            driver("08006", 0, "SQLSTATE[08006]: server closed the connection unexpectedly"),
        ] {
            let failure = match unreachable.driver_code() {
                Some(CONNECT_TIMEOUT) => DatabaseFailure::ConnectionTimeout,
                _ => DatabaseFailure::Unreachable,
            };
            let error = Error::from(unreachable);
            assert_eq!(error.database_failure(), Some(failure));
            assert_eq!((error.kind.name(), error.status()), ("general_unknown", 500));
            assert_eq!(error.public_message(), "Server Error");
        }
        // A commit that could not be confirmed stays one, whatever ended it.
        for (state, code) in [("HY000", 1053), ("HY000", 9001), ("HY000", 9002), ("08003", 0), ("08006", 0)] {
            let ended = driver(state, code, "SQLSTATE: the connection was closed");
            let unconfirmed = utopia_database::Error::unconfirmed("Failed to commit").with_previous(ended);
            let error = Error::from(unconfirmed);
            assert_eq!(error.database_failure(), Some(DatabaseFailure::CommitUnconfirmed), "{state} {code}");
        }
        let ran = Error::from(driver("HY000", 1205, "SQLSTATE[HY000]: General error: 1205 Lock wait timeout exceeded"));
        assert_eq!(ran.database_failure(), None);
    }

    /// A write rolled back over a lock answers `general_unknown`, 500, told apart from other
    /// failures; the conversion of a database error alone does not tell it apart.
    #[test]
    fn a_write_rolled_back_over_a_lock_is_general_unknown_told_apart() {
        let lost = utopia_database::Error::new(utopia_database::Kind::Contention, "Deadlock detected");
        let error = Error::contention(&lost);
        assert_eq!(error.database_failure(), Some(DatabaseFailure::Contention));
        assert_eq!((error.kind.name(), error.status()), ("general_unknown", 500));
        assert_eq!(error.public_message(), "Server Error");
        assert_eq!(Error::from(lost).database_failure(), None);
    }

    /// A write whose cache purge could not be confirmed answers `general_cache_unavailable`, 503,
    /// with the type's own message; an unconfirmed commit stays one.
    #[test]
    fn a_cache_failure_is_general_cache_unavailable() {
        let failed = utopia_database::Error::new(utopia_database::Kind::CacheUnavailable, "Failed to flush the cache");
        let error = Error::from(failed.clone());
        assert_eq!((error.kind, error.status()), (ErrorType::GeneralCacheUnavailable, 503));
        assert_eq!(error.public_message(), ErrorType::GeneralCacheUnavailable.description());
        assert_eq!(error.database_failure(), None);
        let unconfirmed = utopia_database::Error::unconfirmed("Failed to commit").with_previous(failed);
        assert_eq!(Error::from(unconfirmed).database_failure(), Some(DatabaseFailure::CommitUnconfirmed));
    }

    #[test]
    fn params_fill_the_description_as_sprintf_does() {
        let e = Error::with_params(ErrorType::DocumentNotFound, &["d1"]);
        assert_eq!(e.message, "Document with the requested ID 'd1' could not be found.");
        assert_eq!(e.status(), 404);
    }

    #[test]
    fn a_custom_type_carries_its_own_name_code_and_description() {
        static PAUSED: CustomType = CustomType {
            name: "project_paused",
            code: 403,
            description: "The project has been paused.",
            publish: true,
        };
        let e = Error::new(ErrorType::Custom(&PAUSED));
        assert_eq!(e.kind.name(), "project_paused");
        assert_eq!(e.status(), 403);
        assert_eq!(e.public_message(), "The project has been paused.");
        assert_eq!(e.kind, ErrorType::Custom(&PAUSED));
        assert_ne!(e.kind, ErrorType::ProjectNotFound);
    }
}
