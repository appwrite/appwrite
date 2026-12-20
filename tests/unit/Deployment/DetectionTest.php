<?php

declare(strict_types=1);

namespace Tests\Unit\Deployment;

use Appwrite\Deployment\Detection;
use PHPUnit\Framework\TestCase;
use Utopia\VCS\Adapter\Git;
use Utopia\VCS\Exception\FileNotFound;

final class DetectionTest extends TestCase
{
    public function testRenderingFindsStaticFallbackFile(): void
    {
        $detection = Detection::rendering('other', ['./main.html']);

        $this->assertSame('static', $detection->getName());
        $this->assertSame('main.html', $detection->getFallbackFile());
    }

    public function testRenderingFindsAstroSSR(): void
    {
        $detection = Detection::rendering('astro', ['./client/index.html', './server/entry.mjs']);

        $this->assertSame('ssr', $detection->getName());
        $this->assertNull($detection->getFallbackFile());
    }

    public function testPackagerComesFromTheLockfile(): void
    {
        $detection = new Detection($this->createStub(Git::class), 'acme', 'app');

        $this->assertSame('pnpm', $detection->packager(['package.json', 'pnpm-lock.yaml']));
    }

    public function testPackagerFallsBackToNpm(): void
    {
        $detection = new Detection($this->createStub(Git::class), 'acme', 'app');

        $this->assertSame('npm', $detection->packager(['README.md']));
    }

    public function testFrameworkReadsPackageJsonUnderTheRootDirectory(): void
    {
        $vcs = $this->createMock(Git::class);
        $vcs->expects($this->once())
            ->method('getRepositoryContent')
            ->with('acme', 'app', 'web/package.json')
            ->willReturn(['content' => '{"dependencies":{"next":"15.0.0"}}']);

        $detection = new Detection($vcs, 'acme', 'app', 'web/');

        $this->assertSame('nextjs', $detection->framework(['package.json', 'next.config.js'], 'npm')?->getName());
    }

    public function testFrameworkIsNullWithoutPackageJsonOrFrameworkFiles(): void
    {
        $vcs = $this->createStub(Git::class);
        $vcs->method('getRepositoryContent')->willThrowException(new FileNotFound());

        $detection = new Detection($vcs, 'acme', 'app');

        $this->assertNull($detection->framework(['README.md'], 'npm'));
    }

    public function testRuntimeMatchesFilesBeforeLanguages(): void
    {
        $detection = new Detection($this->createStub(Git::class), 'acme', 'app');

        $this->assertSame('node', $detection->runtime(['package-lock.json'], ['Python'], 'npm')?->getName());
    }

    public function testRuntimeMatchesLanguagesBeforeExtensions(): void
    {
        $detection = new Detection($this->createStub(Git::class), 'acme', 'app');

        $this->assertSame('python', $detection->runtime(['main.rb'], ['Python'], 'npm')?->getName());
    }

    public function testRuntimeIsNullWhenNothingMatches(): void
    {
        $detection = new Detection($this->createStub(Git::class), 'acme', 'app');

        $this->assertNull($detection->runtime(['README.md'], [], 'npm'));
    }

    public function testFunctionFrameworkOnASupportedRuntime(): void
    {
        $vcs = $this->createStub(Git::class);
        $vcs->method('getRepositoryContent')->willReturn(['content' => '{"dependencies":{"express":"5.0.0"}}']);

        $detection = new Detection($vcs, 'acme', 'app');

        $this->assertSame('express', $detection->functionFramework(['package.json', 'index.js'], 'npm', 'node-22'));
    }

    public function testFunctionFrameworkIsEmptyOnAnUnsupportedRuntime(): void
    {
        $vcs = $this->createStub(Git::class);
        $vcs->method('getRepositoryContent')->willReturn(['content' => '{"dependencies":{"express":"5.0.0"}}']);

        $detection = new Detection($vcs, 'acme', 'app');

        $this->assertSame('', $detection->functionFramework(['package.json', 'index.js'], 'npm', 'python-3.12'));
    }

    public function testMobileReadsManifestsUnderTheRootDirectory(): void
    {
        $vcs = $this->createMock(Git::class);
        $vcs->expects($this->once())
            ->method('getRepositoryContent')
            ->with('acme', 'app', 'mobile/pubspec.yaml')
            ->willReturn(['content' => "name: app\ndependencies:\n  flutter:\n    sdk: flutter\n"]);

        $detection = new Detection($vcs, 'acme', 'app', 'mobile/');

        $this->assertSame('flutter', $detection->mobile(['pubspec.yaml', 'lib']));
    }

    public function testMobileIsEmptyWithoutAMobileProject(): void
    {
        $vcs = $this->createStub(Git::class);
        $vcs->method('getRepositoryContent')->willThrowException(new FileNotFound());

        $detection = new Detection($vcs, 'acme', 'app');

        $this->assertSame('', $detection->mobile(['README.md']));
    }
}
