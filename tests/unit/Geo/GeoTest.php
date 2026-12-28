<?php

declare(strict_types=1);

namespace Tests\Unit\Geo;

use Appwrite\Geo\Client;
use Appwrite\Geo\Geo;
use PHPUnit\Framework\TestCase;
use Swoole\Table;
use Utopia\Config\Config;
use Utopia\Locale\Locale;

final class GeoTest extends TestCase
{
    public function testCachePreservesPremiumGeoAttributes(): void
    {
        Config::setParam('locale-eu', []);
        Config::setParam('locale-currencies', []);
        Locale::setLanguageFromArray('en', []);

        $client = $this->createMock(Client::class);
        $client->expects($this->once())
            ->method('lookup')
            ->with('203.0.113.10')
            ->willReturn([
                'countryCode' => 'DE',
                'continentCode' => 'EU',
                'city' => ['en' => 'Frankfurt'],
                'subdivisions' => [
                    ['iso_code' => 'HE', 'names' => ['en' => 'Hesse']],
                ],
                'isp' => 'Example ISP',
            ]);

        $cache = new Table(16);
        $cache->column('value', Table::TYPE_STRING, Geo::CACHE_VALUE_SIZE);
        $cache->create();

        $geo = new Geo($client, new Locale('en'), $cache);
        $geo->get('203.0.113.10');
        $cached = $geo->get('203.0.113.10');

        $this->assertSame('Frankfurt', $cached->getAttribute('city'));
        $this->assertSame('Hesse', $cached->getAttribute('subdivisions')[0]['names']['en']);
        $this->assertSame('Example ISP', $cached->getAttribute('isp'));
    }

    public function testEmbeddedDatabaseAnswersWithoutClient(): void
    {
        Config::setParam('locale-eu', ['DE']);
        Config::setParam('locale-currencies', [['code' => 'USD', 'locations' => ['US']]]);
        Locale::setLanguageFromArray('en', []);

        $geo = new Geo(null, new Locale('en'));

        $record = $geo->get('8.8.8.8');
        $this->assertSame('US', $record->getCountryCode());
        $this->assertSame('NA', $record->getContinentCode());
        $this->assertSame('USD', $record->getCurrency());
        $this->assertFalse($record->isEu());
        $this->assertNull($record->getAttribute('city'));
    }

    public function testEmbeddedDatabaseHasNoCountryForPrivateOrInvalidAddress(): void
    {
        Config::setParam('locale-eu', []);
        Config::setParam('locale-currencies', []);
        Locale::setLanguageFromArray('en', []);

        $geo = new Geo(null, new Locale('en'));

        $this->assertTrue($geo->get('10.0.0.1')->isEmpty());
        $this->assertSame('10.0.0.1', $geo->get('10.0.0.1')->getIp());
        $this->assertTrue($geo->get('not an ip')->isEmpty());
        $this->assertSame('0.0.0.0', $geo->get('not an ip')->getIp());
    }
}
