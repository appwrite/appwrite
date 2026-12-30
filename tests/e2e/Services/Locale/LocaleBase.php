<?php

namespace Tests\E2E\Services\Locale;

use Exception;
use Tests\E2E\Client;
use Utopia\Database\Document;
use Utopia\Database\Query;

trait LocaleBase
{
    public function testGetLocale(): array
    {
        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_GET, '/locale', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals($response['headers']['status-code'], 200);
        $this->assertArrayHasKey('ip', $response['body']);
        $this->assertArrayHasKey('countryCode', $response['body']);
        $this->assertArrayHasKey('country', $response['body']);
        $this->assertArrayHasKey('continent', $response['body']);
        $this->assertArrayHasKey('continentCode', $response['body']);
        $this->assertArrayHasKey('eu', $response['body']);
        $this->assertArrayHasKey('currency', $response['body']);

        /**
         * Test for FAILURE
         */

        return [];
    }

    public function testGetCountries(): array
    {
        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_GET, '/locale/countries', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals($response['headers']['status-code'], 200);
        $this->assertIsArray($response['body']);
        $this->assertEquals(197, $response['body']['total']);
        $this->assertEquals($response['body']['countries'][0]['name'], 'Afghanistan');
        $this->assertEquals($response['body']['countries'][0]['code'], 'AF');

        // Test locale code change to ES

        $response = $this->client->call(Client::METHOD_GET, '/locale/countries', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-locale' => 'es',
        ]);

        $this->assertEquals($response['headers']['status-code'], 200);
        $this->assertIsArray($response['body']);
        $this->assertEquals(197, $response['body']['total']);
        $this->assertEquals($response['body']['countries'][0]['name'], 'Afganistán');
        $this->assertEquals($response['body']['countries'][0]['code'], 'AF');

        /**
         * Test for FAILURE
         */

        return [];
    }

    public function testListCountriesWithMembershipFilter(): void
    {
        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-locale' => 'es',
        ], $this->getHeaders());

        // Both pages start with Germany, but only the worldwide total includes the US.
        foreach (['/locale/countries' => 2, '/locale/countries/eu' => 1] as $path => $total) {
            $response = $this->client->call(Client::METHOD_GET, $path, $headers, [
                'queries' => [
                    Query::equal('code', ['US', 'DE'])->toString(),
                    Query::orderAsc('code')->toString(),
                    Query::limit(1)->toString(),
                ],
            ]);

            $this->assertSame(200, $response['headers']['status-code'], $path);
            $this->assertSame($total, $response['body']['total'], $path);
            $this->assertSame(['DE'], \array_column($response['body']['countries'], 'code'), $path);
            $this->assertSame('Alemania', $response['body']['countries'][0]['name'], $path);
        }
    }

    public function testGetCountriesEU(): array
    {
        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_GET, '/locale/countries/eu', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals($response['headers']['status-code'], 200);
        $this->assertEquals(27, $response['body']['total']);
        $this->assertIsArray($response['body']['countries']);
        $this->assertEquals($response['body']['countries'][0]['name'], 'Austria');
        $this->assertEquals($response['body']['countries'][0]['code'], 'AT');

        // Test locale code change to ES

        $response = $this->client->call(Client::METHOD_GET, '/locale/countries/eu', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-locale' => 'es',
        ]);

        $this->assertEquals($response['headers']['status-code'], 200);
        $this->assertEquals(27, $response['body']['total']);
        $this->assertIsArray($response['body']['countries']);
        $this->assertEquals($response['body']['countries'][0]['name'], 'Alemania');
        $this->assertEquals($response['body']['countries'][0]['code'], 'DE');


        /**
         * Test for FAILURE
         */

        return [];
    }

    public function testGetCountriesPhones(): array
    {
        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_GET, '/locale/countries/phones', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals($response['headers']['status-code'], 200);
        $this->assertIsArray($response['body']);
        $this->assertEquals(196, $response['body']['total']);
        $this->assertIsArray($response['body']['phones']);
        $this->assertEquals($response['body']['phones'][0]['code'], '+1');
        $this->assertEquals($response['body']['phones'][0]['countryName'], 'Canada');
        $this->assertEquals($response['body']['phones'][0]['countryCode'], 'CA');

        /**
         * Test for FAILURE
         */

        return [];
    }

    public function testListCountriesPhonesWithSharedPrefix(): void
    {
        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-locale' => 'es',
        ], $this->getHeaders());

        foreach ([['CA', 'Canadá'], ['US', 'Estados Unidos']] as $offset => [$country, $name]) {
            $response = $this->client->call(Client::METHOD_GET, '/locale/countries/phones', $headers, [
                'queries' => [
                    Query::equal('code', ['+1'])->toString(),
                    Query::limit(1)->toString(),
                    Query::offset($offset)->toString(),
                ],
            ]);

            $this->assertSame(200, $response['headers']['status-code']);
            $this->assertSame(2, $response['body']['total']);
            $this->assertSame([$country], \array_column($response['body']['phones'], 'countryCode'));
            $this->assertSame($name, $response['body']['phones'][0]['countryName']);
        }
    }

    public function testListContinentsByTranslatedName(): void
    {
        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-locale' => 'es',
        ], $this->getHeaders());

        foreach (['NA', 'SA'] as $offset => $code) {
            $response = $this->client->call(Client::METHOD_GET, '/locale/continents', $headers, [
                'queries' => [
                    Query::startsWith('name', 'América')->toString(),
                    Query::offset($offset)->toString(),
                    Query::limit(1)->toString(),
                ],
            ]);

            $this->assertSame(200, $response['headers']['status-code']);
            $this->assertSame(2, $response['body']['total']);
            $this->assertSame([$code], \array_column($response['body']['continents'], 'code'));
        }
    }

    public function testGetContinents(): array
    {
        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_GET, '/locale/continents', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals($response['headers']['status-code'], 200);
        $this->assertEquals(7, $response['body']['total']);
        $this->assertIsArray($response['body']['continents']);
        $this->assertEquals($response['body']['continents'][0]['code'], 'AF');
        $this->assertEquals($response['body']['continents'][0]['name'], 'Africa');

        // Test locale code change to ES
        $response = $this->client->call(Client::METHOD_GET, '/locale/continents', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-locale' => 'es',
        ]);

        $this->assertEquals($response['headers']['status-code'], 200);
        $this->assertEquals(7, $response['body']['total']);
        $this->assertIsArray($response['body']['continents']);
        $this->assertEquals($response['body']['continents'][0]['code'], 'NA');
        $this->assertEquals($response['body']['continents'][0]['name'], 'América del Norte');

        // An unknown code is not shortened to its language
        $response = $this->client->call(Client::METHOD_GET, '/locale/continents', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-locale' => 'es-unknown',
        ]);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame('Africa', $response['body']['continents'][0]['name']);

        /**
         * Test for FAILURE
         */

        return [];
    }

    public function testGetCurrencies(): array
    {
        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_GET, '/locale/currencies', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals($response['headers']['status-code'], 200);
        $this->assertIsArray($response['body']);
        $this->assertEquals(120, $response['body']['total']);
        $this->assertEquals($response['body']['currencies'][0]['symbol'], '$');
        $this->assertEquals($response['body']['currencies'][0]['name'], 'US Dollar');
        $this->assertArrayNotHasKey('locations', $response['body']['currencies'][0]);

        $currencies = \array_column($response['body']['currencies'], null, 'code');

        // Current ISO 4217 codes, redenominated with two minor units
        foreach (['BYN', 'VES', 'ZMW'] as $code) {
            $this->assertArrayHasKey($code, $currencies);
            $this->assertEquals(2, $currencies[$code]['decimalDigits']);
        }

        // Withdrawn codes stay listed so stored values keep resolving
        foreach (['BYR', 'VEF', 'ZMK'] as $code) {
            $this->assertArrayHasKey($code, $currencies);
        }

        /**
         * Test for FAILURE
         */

        return [];
    }

    public function testListCurrenciesByRounding(): void
    {
        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders());

        $queries = [
            Query::equal('decimalDigits', [2])->toString(),
            Query::greaterThan('rounding', 0.01)->toString(),
        ];

        foreach ([true, false] as $includeTotal) {
            $response = $this->client->call(Client::METHOD_GET, '/locale/currencies', $headers, [
                'queries' => $queries,
                'total' => $includeTotal,
            ]);

            $this->assertSame(200, $response['headers']['status-code']);
            $this->assertSame($includeTotal ? 1 : 0, $response['body']['total']);
            $this->assertSame(['CHF'], \array_column($response['body']['currencies'], 'code'));
            $this->assertSame(2, $response['body']['currencies'][0]['decimalDigits']);
            $this->assertSame(0.05, $response['body']['currencies'][0]['rounding']);
        }
    }

    public function testGetLanguages(): array
    {
        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_GET, '/locale/languages', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals($response['headers']['status-code'], 200);
        $this->assertIsArray($response['body']);
        $this->assertEquals(187, $response['body']['total']);

        $this->assertEquals($response['body']['languages'][0]['code'], 'aa');
        $this->assertEquals($response['body']['languages'][0]['name'], 'Afar');
        $this->assertEquals($response['body']['languages'][0]['nativeName'], 'Afar');

        $this->assertEquals($response['body']['languages'][186]['code'], 'zu');
        $this->assertEquals($response['body']['languages'][186]['name'], 'Zulu');
        $this->assertEquals($response['body']['languages'][186]['nativeName'], 'isiZulu');

        $sign = $response['body']['languages'][\array_search('sgn', \array_column($response['body']['languages'], 'code'), true)];
        $this->assertEquals('Sign Languages', $sign['name']);
        $this->assertEquals('Sign Languages', $sign['nativeName']);

        /**
         * Test for FAILURE
         */

        return [];
    }

    public function testListLanguagesByNativeName(): void
    {
        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders());

        $queries = [
            Query::equal('nativeName', ['Deutsch', 'Español'])->toString(),
            Query::orderDesc('code')->toString(),
            Query::limit(1)->toString(),
        ];

        foreach ([true, false] as $includeTotal) {
            $response = $this->client->call(Client::METHOD_GET, '/locale/languages', $headers, [
                'queries' => $queries,
                'total' => $includeTotal,
            ]);

            $this->assertSame(200, $response['headers']['status-code']);
            $this->assertSame($includeTotal ? 2 : 0, $response['body']['total']);
            $this->assertSame(['es'], \array_column($response['body']['languages'], 'code'));
            $this->assertSame('Español', $response['body']['languages'][0]['nativeName']);
        }
    }

    public function testListCodesWithFilteredCursor(): void
    {
        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders());

        $queries = [
            Query::equal('code', ['fr', 'en', 'de'])->toString(),
            Query::orderAsc('code')->toString(),
            Query::cursorAfter(new Document(['$id' => 'de']))->toString(),
            Query::limit(1)->toString(),
        ];

        // The cursor and limit narrow the page, while total counts all filtered codes.
        foreach ([true, false] as $includeTotal) {
            $response = $this->client->call(Client::METHOD_GET, '/locale/codes', $headers, [
                'queries' => $queries,
                'total' => $includeTotal,
            ]);

            $this->assertSame(200, $response['headers']['status-code']);
            $this->assertSame($includeTotal ? 3 : 0, $response['body']['total']);
            $this->assertSame(['en'], \array_column($response['body']['localeCodes'], 'code'));
        }
    }

    public function testListCodesWithoutLimit(): void
    {
        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders());

        $all = $this->client->call(Client::METHOD_GET, '/locale/codes', $headers);
        $this->assertSame(200, $all['headers']['status-code']);
        $codes = \array_column($all['body']['localeCodes'], 'code');
        $this->assertGreaterThan(25, \count($codes));
        \sort($codes);

        $ordered = $this->client->call(Client::METHOD_GET, '/locale/codes', $headers, [
            'queries' => [Query::orderAsc('code')->toString()],
        ]);
        $this->assertSame(200, $ordered['headers']['status-code']);
        $this->assertSame($codes, \array_column($ordered['body']['localeCodes'], 'code'));

        $missing = $this->client->call(Client::METHOD_GET, '/locale/codes', $headers, [
            'queries' => [Query::cursorAfter(new Document(['$id' => 'missing']))->toString()],
        ]);
        $this->assertSame(400, $missing['headers']['status-code']);
        $this->assertSame('general_cursor_not_found', $missing['body']['type']);
    }

    public function testListCodesQueryAttributes(): void
    {
        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders());

        $response = $this->client->call(Client::METHOD_GET, '/locale/codes', $headers, [
            'queries' => [Query::equal('$id', ['en'])->toString()],
        ]);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(['en'], \array_column($response['body']['localeCodes'], 'code'));

        foreach ([Query::orderAsc('$createdAt'), Query::select(['name'])] as $query) {
            $response = $this->client->call(Client::METHOD_GET, '/locale/codes', $headers, [
                'queries' => [$query->toString()],
            ]);
            $this->assertSame(400, $response['headers']['status-code']);
            $this->assertSame('general_argument_invalid', $response['body']['type']);
        }
    }

    public function testListTotal(): void
    {
        $lists = [
            '/locale/codes' => 'localeCodes',
            '/locale/countries' => 'countries',
            '/locale/countries/eu' => 'countries',
            '/locale/countries/phones' => 'phones',
            '/locale/continents' => 'continents',
            '/locale/currencies' => 'currencies',
            '/locale/languages' => 'languages',
        ];

        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders());

        foreach ($lists as $path => $key) {
            $response = $this->client->call(Client::METHOD_GET, $path, $headers, ['total' => true]);
            $this->assertEquals(200, $response['headers']['status-code'], $path);
            $this->assertSame(['total', $key], \array_keys($response['body']), $path);
            $this->assertEquals(\count($response['body'][$key]), $response['body']['total'], $path);
            $this->assertGreaterThan(0, $response['body']['total'], $path);

            $response = $this->client->call(Client::METHOD_GET, $path, $headers, ['total' => false]);
            $this->assertEquals(200, $response['headers']['status-code'], $path);
            $this->assertEquals(0, $response['body']['total'], $path);
            $this->assertNotEmpty($response['body'][$key], $path);
        }
    }

    public function testLanguages(): array
    {
        /**
         * Test for SUCCESS
         */
        $languages           = \json_decode((string) \file_get_contents(__DIR__ . '/../../../../app/config/locale/codes.json'), true, 512, JSON_THROW_ON_ERROR);
        $defaultCountries    = array_keys(\json_decode((string) \file_get_contents(__DIR__ . '/../../../../app/config/locale/countries.json'), true, 512, JSON_THROW_ON_ERROR));
        $defaultContinents   = array_keys(\json_decode((string) \file_get_contents(__DIR__ . '/../../../../app/config/locale/continents.json'), true, 512, JSON_THROW_ON_ERROR));

        foreach ($languages as $lang) {
            $response = $this->client->call(Client::METHOD_GET, '/locale/countries', [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-locale' => $lang['code'],
            ]);

            if (!\is_array($response['body']['countries'])) {
                throw new Exception('Failed to iterate locale: ' . $lang);
            }

            foreach ($response['body']['countries'] as $i => $code) {
                $this->assertContains($code['code'], $defaultCountries, $code['code'] . ' country should be removed from ' . $lang['code']);
            }

            $this->assertEquals($response['headers']['status-code'], 200);
            $this->assertEquals(197, $response['body']['total']);

            $response = $this->client->call(Client::METHOD_GET, '/locale/continents', [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-locale' => $lang['code'],
            ]);

            foreach ($response['body']['continents'] as $i => $code) {
                $this->assertContains($code['code'], $defaultContinents, $code['code'] . ' continent should be removed from ' . $lang['code']);
            }

            $this->assertEquals($response['headers']['status-code'], 200);
            $this->assertEquals(7, $response['body']['total']);
        }

        /**
         * Test for FAILURE
         */

        return [];
    }

    public function testFallbackLocale()
    {
        $en = 'A mock translation for testing purposes.';
        $de = 'Eine Beispielübersetzung für Testzwecke.';

        $response = $this->client->call(Client::METHOD_GET, '/mock/tests/locale', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ]);

        $this->assertEquals($response['headers']['status-code'], 200);
        $this->assertEquals($en, $response['body']);

        $response = $this->client->call(Client::METHOD_GET, '/mock/tests/locale', [
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-locale' => 'en'
        ]);

        $this->assertEquals($response['headers']['status-code'], 200);
        $this->assertEquals($en, $response['body']);

        $response = $this->client->call(Client::METHOD_GET, '/mock/tests/locale', [
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-locale' => 'de'
        ]);

        $this->assertEquals($response['headers']['status-code'], 200);
        $this->assertEquals($de, $response['body']);

        $response = $this->client->call(Client::METHOD_GET, '/mock/tests/locale', [
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-locale' => 'cs'
        ]);

        $this->assertEquals($response['headers']['status-code'], 200);
        $this->assertEquals($en, $response['body']);

        $response = $this->client->call(Client::METHOD_GET, '/mock/tests/locale', [
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-locale' => 'non-existing'
        ]);

        $this->assertEquals($response['headers']['status-code'], 200);
        $this->assertEquals($en, $response['body']);

        $response = $this->client->call(Client::METHOD_GET, '/mock/tests/locale', [
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-locale' => ''
        ]);

        $this->assertEquals($response['headers']['status-code'], 200);
        $this->assertEquals($en, $response['body']);
    }
}
