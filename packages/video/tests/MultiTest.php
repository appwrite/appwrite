<?php

declare(strict_types=1);

namespace Utopia\Video\Tests;

use Utopia\Video\DRM\ClearKey;
use Utopia\Video\DRM\FairPlay;
use Utopia\Video\DRM\Multi;
use Utopia\Video\DRM\PlayReady;
use Utopia\Video\DRM\Widevine;
use Utopia\Video\Exception\Input;
use Utopia\Video\Exception\Unsupported;
use Utopia\Video\Protection;

final class MultiTest extends Providers
{
    protected function provider(): \Utopia\Video\DRM\Multi
    {
        return new Multi(
            new Widevine('widevine_test', \str_repeat('1a', 32), \str_repeat('d5', 16)),
            new PlayReady('https://playready.example.test/'),
        );
    }

    public function testLicensesEverySystemItsProvidersServe(): void
    {
        $this->assertEqualsCanonicalizing([Protection::WIDEVINE, Protection::PLAYREADY], $this->provider()->systems());
    }

    public function testHandsEachRequestToTheProviderOfItsSystem(): void
    {
        $transport = new FakeTransport('<licence/>');
        $multi = $this->provider();
        $multi->setTransport($transport);

        $multi->license(Protection::PLAYREADY, '<challenge/>', $this->protection());

        $this->assertCount(1, $transport->sent);
        $this->assertStringStartsWith('https://playready.example.test/', $transport->sent[0]['url']);
    }

    public function testRefusesTwoProvidersForOneSystem(): void
    {
        $this->expectException(Input::class);
        $this->expectExceptionMessage('playready is served by both');

        new Multi(new PlayReady('https://a.example.test/'), new PlayReady('https://b.example.test/'));
    }

    public function testServesTheCertificateOfItsFairPlayProvider(): void
    {
        $multi = new Multi(new ClearKey(), new FairPlay(self::certificate(), 'https://ksm.example.test/fairplay', \str_repeat('s', 32)));

        $this->assertSame(self::certificate(), $multi->certificate());
    }

    public function testHasNoCertificateWithoutFairPlay(): void
    {
        $this->expectException(Unsupported::class);

        $this->provider()->certificate();
    }

    public function testNeedsAtLeastOneProvider(): void
    {
        $this->expectException(Input::class);

        new Multi();
    }
}
