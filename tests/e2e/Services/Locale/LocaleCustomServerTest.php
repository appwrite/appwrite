<?php

declare(strict_types=1);

namespace Tests\E2E\Services\Locale;

use Tests\E2E\Client;
use Tests\E2E\Scopes\ProjectCustom;
use Tests\E2E\Scopes\Scope;
use Tests\E2E\Scopes\SideServer;
use Utopia\Database\Document;
use Utopia\Database\Query;

final class LocaleCustomServerTest extends Scope
{
    use LocaleBase;
    use ProjectCustom;
    use SideServer;

    public function testGetLocalizedGeoRecord(): void
    {
        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-locale' => 'es',
        ], $this->getHeaders());

        // The embedded database has a US record and no record for the documentation range.
        foreach ([
            ['8.8.8.8', 'US', 'Estados Unidos', 'NA', 'América del Norte', 'USD'],
            ['192.0.2.1', '--', 'Desconocido', '--', 'Desconocido', ''],
        ] as [$ip, $countryCode, $country, $continentCode, $continent, $currency]) {
            $response = $this->client->call(Client::METHOD_GET, '/locale', array_merge($headers, [
                'x-forwarded-ip' => $ip,
            ]));

            $this->assertSame(200, $response['headers']['status-code']);
            $this->assertSame($ip, $response['body']['ip']);
            $this->assertSame($countryCode, $response['body']['countryCode']);
            $this->assertSame($country, $response['body']['country']);
            $this->assertSame($continentCode, $response['body']['continentCode']);
            $this->assertSame($continent, $response['body']['continent']);
            $this->assertFalse($response['body']['eu']);
            $this->assertSame($currency, $response['body']['currency']);
        }
    }

    public function testListWithQueries(): void
    {
        $list = fn (string $path, array $queries, array $headers = []): array => $this->client->call(Client::METHOD_GET, $path, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders(), $headers), ['queries' => \array_map(fn (Query $query): string => $query->toString(), $queries)]);

        /**
         * Test for SUCCESS
         */
        // Filters run on the translated names
        $countries = $list('/locale/countries', [Query::equal('code', ['DE'])], ['x-appwrite-locale' => 'es']);
        $this->assertSame(200, $countries['headers']['status-code']);
        $this->assertSame(1, $countries['body']['total']);
        $this->assertSame('Alemania', $countries['body']['countries'][0]['name']);

        $countries = $list('/locale/countries/eu', [Query::startsWith('name', 'Ge')]);
        $this->assertSame(['DE'], \array_column($countries['body']['countries'], 'code'));

        $phones = $list('/locale/countries/phones', [Query::equal('code', ['+1'])]);
        $this->assertSame(200, $phones['headers']['status-code']);
        $this->assertContains('US', \array_column($phones['body']['phones'], 'countryCode'));
        $this->assertSame(['+1'], \array_values(\array_unique(\array_column($phones['body']['phones'], 'code'))));
        $this->assertSame(\count($phones['body']['phones']), $phones['body']['total']);
        $this->assertLessThan($list('/locale/countries/phones', [])['body']['total'], $phones['body']['total']);

        $currencies = $list('/locale/currencies', [Query::greaterThan('rounding', 0), Query::orderAsc('code')]);
        $this->assertSame(200, $currencies['headers']['status-code']);
        $this->assertContains('CHF', \array_column($currencies['body']['currencies'], 'code'));
        foreach ($currencies['body']['currencies'] as $currency) {
            $this->assertGreaterThan(0, $currency['rounding']);
        }

        $languages = $list('/locale/languages', [Query::equal('code', ['fr'])]);
        $this->assertSame('French', $languages['body']['languages'][0]['name']);

        $codes = $list('/locale/codes', [Query::startsWith('code', 'en-')]);
        $this->assertContains('en-us', \array_column($codes['body']['localeCodes'], 'code'));
        $this->assertNotContains('en', \array_column($codes['body']['localeCodes'], 'code'));
        foreach ($codes['body']['localeCodes'] as $code) {
            $this->assertStringStartsWith('en-', $code['code']);
        }

        $continents = $list('/locale/continents', [Query::equal('code', ['EU'])]);
        $this->assertSame(['EU'], \array_column($continents['body']['continents'], 'code'));
        $this->assertSame(1, $continents['body']['total']);

        // Paging keeps the full total
        $all = $list('/locale/codes', []);
        $page = $list('/locale/codes', [Query::limit(2), Query::offset(1)]);
        $this->assertSame(\array_slice($all['body']['localeCodes'], 1, 2), $page['body']['localeCodes']);
        $this->assertSame($all['body']['total'], $page['body']['total']);

        $continents = $list('/locale/continents', [Query::orderAsc('code'), Query::cursorAfter(new Document(['$id' => 'EU']))]);
        $this->assertSame(['NA', 'OC', 'SA'], \array_column($continents['body']['continents'], 'code'));

        /**
         * Test for FAILURE
         */
        $currencies = $list('/locale/currencies', [Query::equal('locations', ['US'])]);
        $this->assertSame(400, $currencies['headers']['status-code']);
        $this->assertSame('general_argument_invalid', $currencies['body']['type']);

        $continents = $list('/locale/continents', [Query::cursorAfter(new Document(['$id' => 'XX']))]);
        $this->assertSame(400, $continents['headers']['status-code']);
        $this->assertSame('general_cursor_not_found', $continents['body']['type']);
    }

    /**
     * A server that calls on behalf of an end user names the user's address in X-Forwarded-IP,
     * and only a valid IP is taken.
     */
    public function testGetForwardedIp(): void
    {
        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders());

        $direct = $this->client->call(Client::METHOD_GET, '/locale', $headers);
        $this->assertEquals(200, $direct['headers']['status-code']);
        $this->assertNotFalse(\filter_var($direct['body']['ip'], FILTER_VALIDATE_IP));

        /**
         * Test for SUCCESS
         */
        foreach (['191.0.113.195', '2001:db8::195'] as $value) {
            $response = $this->client->call(Client::METHOD_GET, '/locale', array_merge($headers, [
                'x-forwarded-ip' => $value,
            ]));
            $this->assertEquals(200, $response['headers']['status-code']);
            $this->assertEquals($value, $response['body']['ip']);
        }

        /**
         * Test for FAILURE
         */
        $invalid = [
            'not-an-ip',
            '191.0.113.197, 10.0.0.1',
            '191.0.113.197<script>',
            '999.0.113.197',
            '',
        ];
        foreach ($invalid as $value) {
            $response = $this->client->call(Client::METHOD_GET, '/locale', array_merge($headers, [
                'x-forwarded-ip' => $value,
            ]));
            $this->assertEquals(200, $response['headers']['status-code']);
            $this->assertEquals($direct['body']['ip'], $response['body']['ip'], "Forwarded value '{$value}' should fall back to the request address");
        }
    }
}
