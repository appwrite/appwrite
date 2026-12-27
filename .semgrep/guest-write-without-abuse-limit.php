<?php

use Utopia\Http\Http;

class GuestWriteFixture
{
    public function bad(): void
    {
        // ruleid: php.appwrite.guest-write-without-abuse-limit
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_POST)
            ->setHttpPath('/v1/things')
            ->groups(['api'])
            ->label('scope', 'documents.write')
            ->callback($this->action(...));
    }

    public function good(): void
    {
        // ok: php.appwrite.guest-write-without-abuse-limit
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_POST)
            ->setHttpPath('/v1/things')
            ->groups(['api'])
            ->label('scope', 'documents.write')
            ->label('abuse', [Limit::attempts(['ip', 'url'], 60)])
            ->callback($this->action(...));
    }

    public function privileged(): void
    {
        // ok: php.appwrite.guest-write-without-abuse-limit
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_POST)
            ->setHttpPath('/v1/things')
            ->groups(['api'])
            ->label('scope', 'things.write')
            ->callback($this->action(...));
    }

    public function read(): void
    {
        // ok: php.appwrite.guest-write-without-abuse-limit
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_GET)
            ->setHttpPath('/v1/things')
            ->groups(['api'])
            ->label('scope', 'public')
            ->callback($this->action(...));
    }

    public function providerWebhook(): void
    {
        // ok: php.appwrite.guest-write-without-abuse-limit
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_POST)
            ->setHttpPath('/v1/vcs/github/events')
            ->groups(['api', 'vcs'])
            ->label('scope', 'public')
            ->callback($this->action(...));
    }
}

class GuestWriteCallbackFixture extends Action
{
    public function redirectOnly(): void
    {
        // ok: php.appwrite.guest-write-without-abuse-limit
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_POST)
            ->setHttpPath('/v1/account/sessions/oauth2/callback/:provider/:projectId')
            ->groups(['account'])
            ->label('scope', 'public')
            ->inject('request')
            ->inject('response')
            ->callback($this->action(...));
    }
}

class GuestWriteCallbackWriteFixture extends Action
{
    public function callbackWrite(): void
    {
        // ruleid: php.appwrite.guest-write-without-abuse-limit
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_POST)
            ->setHttpPath('/v1/account/sessions/oauth2/callback/:provider/:projectId')
            ->groups(['account'])
            ->label('scope', 'public')
            ->inject('response')
            ->inject('dbForProject')
            ->callback($this->action(...));
    }

    public function injectBeforePath(): void
    {
        // ruleid: php.appwrite.guest-write-without-abuse-limit
        $this
            ->inject('dbForProject')
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_POST)
            ->setHttpPath('/v1/account/sessions/oauth2/callback/:provider/:projectId')
            ->groups(['account'])
            ->label('scope', 'public')
            ->inject('response')
            ->callback($this->action(...));
    }

    public function callbackOther(): void
    {
        // ruleid: php.appwrite.guest-write-without-abuse-limit
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_POST)
            ->setHttpPath('/v1/account/sessions/oauth2/callback/:provider/:projectId')
            ->groups(['account'])
            ->label('scope', 'public')
            ->inject('request')
            ->inject('response')
            ->callback($this->open(...));
    }
}

class GuestWriteSplitInjectFixture extends Action
{
    public function __construct()
    {
        $this->inject('dbForProject');

        // ruleid: php.appwrite.guest-write-without-abuse-limit
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_POST)
            ->setHttpPath('/v1/account/sessions/oauth2/callback/:provider/:projectId')
            ->groups(['account'])
            ->label('scope', 'public')
            ->inject('request')
            ->inject('response')
            ->callback($this->action(...));
    }
}

class GuestWriteDynamicInjectFixture extends Action
{
    public function __construct(string $dependency)
    {
        $this->inject($dependency);

        // ruleid: php.appwrite.guest-write-without-abuse-limit
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_POST)
            ->setHttpPath('/v1/account/sessions/oauth2/callback/:provider/:projectId')
            ->groups(['account'])
            ->label('scope', 'public')
            ->inject('request')
            ->inject('response')
            ->callback($this->action(...));
    }
}

class GuestWriteSignedFixture extends Action
{
    public function __construct()
    {
        // ok: php.appwrite.guest-write-without-abuse-limit
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_POST)
            ->setHttpPath('/v1/jobs/event')
            ->groups(['api'])
            ->label('scope', 'public')
            ->callback($this->action(...));
    }

    public function action(Request $request): void
    {
        $body = $request->getRawPayload();
        if (!JobsSecret::verify($body, $request->getHeaderLine('x-signature-256'), $this->secret)) {
            throw new Exception(Exception::USER_UNAUTHORIZED);
        }
        $this->save();
    }
}

class GuestWriteUnsignedFixture extends Action
{
    public function __construct()
    {
        // ruleid: php.appwrite.guest-write-without-abuse-limit
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_POST)
            ->setHttpPath('/v1/jobs/event')
            ->groups(['api'])
            ->label('scope', 'public')
            ->callback($this->action(...));
    }

    public function action(Request $request): void
    {
        JobsSecret::verify($request->getRawPayload(), '', $this->secret);
        $this->save();
    }
}

class GuestWriteAlternateCallbackFixture extends Action
{
    public function __construct()
    {
        // ruleid: php.appwrite.guest-write-without-abuse-limit
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_POST)
            ->setHttpPath('/v1/jobs/event')
            ->groups(['api'])
            ->label('scope', 'public')
            ->callback($this->open(...));
    }

    public function action(Request $request): void
    {
        if (!JobsSecret::verify($request->getRawPayload(), '', $this->secret)) {
            throw new Exception(Exception::USER_UNAUTHORIZED);
        }
    }

    public function open(Request $request): void
    {
        $this->save();
    }
}

class GuestWriteQueryFixture extends XList
{
    public function __construct()
    {
        // ruleid: php.appwrite.guest-write-without-abuse-limit
        $this
            ->setHttpMethod(self::HTTP_REQUEST_METHOD_POST)
            ->setHttpPath('/v1/things/query')
            ->groups(['api'])
            ->label('scope', 'documents.read')
            ->callback($this->action(...));
    }
}

// ruleid: php.appwrite.guest-write-without-abuse-limit
Http::patch('/v1/things/:thingId')
    ->groups(['api'])
    ->label('scope', 'public')
    ->action(function () {
    });

// ok: php.appwrite.guest-write-without-abuse-limit
Http::post('/v1/mock/things')
    ->groups(['mock'])
    ->label('scope', 'public')
    ->action(function () {
    });
