<?php

declare(strict_types=1);

namespace Tests\Unit\Utopia\Database\Documents;

use Appwrite\Utopia\Database\Documents\Project;
use PHPUnit\Framework\TestCase;

final class ProjectTest extends TestCase
{
    public function testSessionKeyIsNamedByTheProject(): void
    {
        $this->assertSame('a_session_console', (new Project(['$id' => 'console']))->getSessionKey());
        $this->assertSame('a_session_my-app', (new Project(['$id' => 'my-app']))->getSessionKey());
    }

    public function testCallbackSchemeIsNamedByTheProject(): void
    {
        $this->assertSame('appwrite-callback-my-app', (new Project(['$id' => 'my-app']))->getCallbackScheme());
    }

    public function testOAuth2CallbackPathIsNamedByTheProject(): void
    {
        $this->assertSame('/v1/account/sessions/oauth2/callback/github/my-app', (new Project(['$id' => 'my-app']))->getOAuth2CallbackPath('github'));
    }

    public function testAddressIsTheProject(): void
    {
        $this->assertSame(['project' => 'my-app'], (new Project(['$id' => 'my-app']))->getAddress());
    }

    public function testAddressOfAnEnvironmentIsItsProjectAndEnvironmentId(): void
    {
        $environment = new Project(['$id' => 'internal', 'parentId' => 'my-app', 'environmentId' => 'stage']);

        $this->assertSame(['project' => 'my-app', 'environment' => 'stage'], $environment->getAddress());
    }
}
