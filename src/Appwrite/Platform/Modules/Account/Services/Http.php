<?php

namespace Appwrite\Platform\Modules\Account\Services;

use Appwrite\Platform\Modules\Account\Http\Account\Create as CreateAccount;
use Appwrite\Platform\Modules\Account\Http\Account\Delete as DeleteAccount;
use Appwrite\Platform\Modules\Account\Http\Account\Identities\Delete as DeleteIdentity;
use Appwrite\Platform\Modules\Account\Http\Account\Passkeys\Get as GetPasskey;
use Appwrite\Platform\Modules\Account\Http\Account\Recovery\Create as CreateRecovery;
use Appwrite\Platform\Modules\Account\Http\Account\Recovery\OTP\Create as CreateRecoveryOTP;
use Appwrite\Platform\Modules\Account\Http\Account\Recovery\OTP\Update as UpdateRecoveryOTP;
use Appwrite\Platform\Modules\Account\Http\Account\Recovery\Update as UpdateRecovery;
use Appwrite\Platform\Modules\Account\Http\Account\Sessions\Anonymous\Create as CreateAnonymousSession;
use Appwrite\Platform\Modules\Account\Http\Account\Sessions\Email\Create as CreateEmailPasswordSession;
use Appwrite\Platform\Modules\Account\Http\Account\Sessions\IdToken\Create as CreateIdTokenSession;
use Appwrite\Platform\Modules\Account\Http\Account\Sessions\MagicURL\Update as UpdateMagicURLSession;
use Appwrite\Platform\Modules\Account\Http\Account\Sessions\OAuth2\Callback\Create as CreateOAuth2Callback;
use Appwrite\Platform\Modules\Account\Http\Account\Sessions\OAuth2\Callback\Get as GetOAuth2Callback;
use Appwrite\Platform\Modules\Account\Http\Account\Sessions\OAuth2\Get as CreateOAuth2Session;
use Appwrite\Platform\Modules\Account\Http\Account\Sessions\OAuth2\Redirect\Get as GetOAuth2Redirect;
use Appwrite\Platform\Modules\Account\Http\Account\Sessions\Phone\Update as UpdatePhoneSession;
use Appwrite\Platform\Modules\Account\Http\Account\Sessions\Token\Create as CreateSession;
use Appwrite\Platform\Modules\Account\Http\Account\Sessions\Update as UpdateSession;
use Appwrite\Platform\Modules\Account\Http\Account\Status\Update as UpdateStatus;
use Appwrite\Platform\Modules\Account\Http\Account\Targets\Push\Create as CreatePushTarget;
use Appwrite\Platform\Modules\Account\Http\Account\Targets\Push\Delete as DeletePushTarget;
use Appwrite\Platform\Modules\Account\Http\Account\Targets\Push\Update as UpdatePushTarget;
use Appwrite\Platform\Modules\Account\Http\Account\Tokens\Email\Create as CreateEmailToken;
use Appwrite\Platform\Modules\Account\Http\Account\Tokens\MagicURL\Create as CreateMagicURLToken;
use Appwrite\Platform\Modules\Account\Http\Account\Tokens\OAuth2\Get as CreateOAuth2Token;
use Appwrite\Platform\Modules\Account\Http\Account\Tokens\Passkey\Create as CreatePasskeyToken;
use Appwrite\Platform\Modules\Account\Http\Account\Tokens\Passkey\Update as UpdatePasskeyToken;
use Appwrite\Platform\Modules\Account\Http\Account\Tokens\Phone\Create as CreatePhoneToken;
use Appwrite\Platform\Modules\Account\Http\Account\Tokens\QR\Create as CreateQRToken;
use Appwrite\Platform\Modules\Account\Http\Account\Tokens\QR\Get as GetQRToken;
use Appwrite\Platform\Modules\Account\Http\Account\Tokens\QR\Status\Get as GetQRTokenStatus;
use Appwrite\Platform\Modules\Account\Http\Account\Tokens\QR\Status\Update as UpdateQRTokenStatus;
use Appwrite\Platform\Modules\Account\Http\Account\Verifications\Email\Create as CreateEmailVerification;
use Appwrite\Platform\Modules\Account\Http\Account\Verifications\Email\OTP\Create as CreateEmailVerificationOTP;
use Appwrite\Platform\Modules\Account\Http\Account\Verifications\Email\OTP\Update as UpdateEmailVerificationOTP;
use Appwrite\Platform\Modules\Account\Http\Account\Verifications\Email\Update as UpdateEmailVerification;
use Appwrite\Platform\Modules\Account\Http\Account\Verifications\Phone\Create as CreatePhoneVerification;
use Appwrite\Platform\Modules\Account\Http\Account\Verifications\Phone\Update as UpdatePhoneVerification;
use Utopia\Platform\Service;

class Http extends Service
{
    public function __construct()
    {
        $this->type = Service::TYPE_HTTP;
        $this
            ->addAction('create', CreateAccount::class)
            ->addAction('delete', DeleteAccount::class)
            ->addAction('updateSession', UpdateSession::class)
            ->addAction('createEmailPasswordSession', CreateEmailPasswordSession::class)
            ->addAction('createAnonymousSession', CreateAnonymousSession::class)
            ->addAction('createSession', CreateSession::class)
            ->addAction('createOAuth2Session', CreateOAuth2Session::class)
            ->addAction('getOAuth2Callback', GetOAuth2Callback::class)
            ->addAction('createOAuth2Callback', CreateOAuth2Callback::class)
            ->addAction('getOAuth2Redirect', GetOAuth2Redirect::class)
            ->addAction('createOAuth2Token', CreateOAuth2Token::class)
            ->addAction('createMagicURLToken', CreateMagicURLToken::class)
            ->addAction('createEmailToken', CreateEmailToken::class)
            ->addAction('updateMagicURLSession', UpdateMagicURLSession::class)
            ->addAction('updatePhoneSession', UpdatePhoneSession::class)
            ->addAction('createPhoneToken', CreatePhoneToken::class)
            ->addAction('updateStatus', UpdateStatus::class)
            ->addAction('createRecovery', CreateRecovery::class)
            ->addAction('updateRecovery', UpdateRecovery::class)
            ->addAction('createRecoveryOTP', CreateRecoveryOTP::class)
            ->addAction('updateRecoveryOTP', UpdateRecoveryOTP::class)
            ->addAction('createEmailVerification', CreateEmailVerification::class)
            ->addAction('updateEmailVerification', UpdateEmailVerification::class)
            ->addAction('createPhoneVerification', CreatePhoneVerification::class)
            ->addAction('updatePhoneVerification', UpdatePhoneVerification::class)
            ->addAction('createPushTarget', CreatePushTarget::class)
            ->addAction('updatePushTarget', UpdatePushTarget::class)
            ->addAction('deletePushTarget', DeletePushTarget::class)
            ->addAction('deleteIdentity', DeleteIdentity::class)
            ->addAction('createEmailVerificationOTP', CreateEmailVerificationOTP::class)
            ->addAction('updateEmailVerificationOTP', UpdateEmailVerificationOTP::class)
            ->addAction('createIdTokenSession', CreateIdTokenSession::class)
            ->addAction('getPasskey', GetPasskey::class)
            ->addAction('createPasskeyToken', CreatePasskeyToken::class)
            ->addAction('updatePasskeyToken', UpdatePasskeyToken::class)
            ->addAction('createQRToken', CreateQRToken::class)
            ->addAction('getQRToken', GetQRToken::class)
            ->addAction('updateQRTokenStatus', UpdateQRTokenStatus::class)
            ->addAction('getQRTokenStatus', GetQRTokenStatus::class);
    }
}
