<?php

namespace Appwrite\Utopia\Database\Documents;

use Utopia\Database\Document;

class Project extends Document
{
    /**
     * Get the name of the cookie, and of the X-Fallback-Cookies entry, that carries a session of the project.
     */
    public function getSessionKey(): string
    {
        return 'a_session_' . $this->getId();
    }

    /**
     * Get the name of the cookie, and of the X-Fallback-Cookies entry, that carries the
     * account-switching device of the project. The device is the container that holds the
     * project's sessions on one device and tracks which of them is active.
     */
    public function getDeviceKey(): string
    {
        return 'a_device_' . $this->getId();
    }

    /**
     * Get the custom URL scheme a native app of the project is sent back to after an OAuth2 sign-in.
     */
    public function getCallbackScheme(): string
    {
        return 'appwrite-callback-' . $this->getId();
    }

    /**
     * Get the route an OAuth2 provider sends a person back to after signing in to the project with $provider.
     */
    public function getOAuth2CallbackPath(string $provider): string
    {
        return '/v1/account/sessions/oauth2/callback/' . $provider . '/' . $this->getId();
    }
}
