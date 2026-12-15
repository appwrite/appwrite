<?php

declare(strict_types=1);

namespace Utopia\Cdn\Tests\Certificates\Provider;

use PHPUnit\Framework\TestCase;
use Utopia\Cdn\Certificates\Provider\Fastly;
use Utopia\Cdn\Certificates\Status;
use Utopia\Cdn\Tests\TestClient;
use Utopia\Psr7\Response;
use Utopia\Psr7\Stream;

final class FastlyTest extends TestCase
{
    public function testIssueCreatesDomainAndTlsSubscription(): void
    {
        $client = new TestClient([
            $this->json('{"data":[]}'),
            $this->json('{}', 201),
            $this->json('{"data":[]}'),
            $this->json('{"data":{"id":"sub_1","attributes":{"state":"pending"}}}', 201),
        ]);

        $provider = new Fastly('token', 'service_1', client: $client);
        $this->assertNull($provider->issueCertificate('cert', 'example.com', null));

        $this->assertSame('POST', $client->calls[1]['method']);
        $this->assertSame('https://api.fastly.com/domain-management/v1/domains', $client->calls[1]['url']);
        $this->assertSame(['fqdn' => 'example.com', 'service_id' => 'service_1'], $client->calls[1]['body']);
        $this->assertSame('POST', $client->calls[3]['method']);
        $this->assertSame('example.com', $client->calls[3]['body']['data']['relationships']['tls_domains']['data'][0]['id']);
    }

    public function testIssueContinuesWithDomainAddedSinceLookup(): void
    {
        $client = new TestClient([
            $this->json('{"data":[]}'),
            $this->json('{"errors":[{"title":"Invalid value for fqdn","detail":"fqdn Domain name has already been taken"}]}', 400),
            $this->json('{"data":[{"id":"domain_1","fqdn":"example.com","service_id":"service_1","routing_configuration_id":null}]}'),
            $this->json('{"data":[]}'),
            $this->json('{"data":{"id":"sub_1","attributes":{"state":"pending"}}}', 201),
        ]);

        $this->assertNull(new Fastly('token', 'service_1', client: $client)->issueCertificate('cert', 'example.com', null));

        $this->assertSame(['GET', 'POST', 'GET', 'GET', 'POST'], array_column($client->calls, 'method'));
        $this->assertStringStartsWith('https://api.fastly.com/domain-management/v1/domains?', $client->calls[2]['url']);
        $this->assertSame('https://api.fastly.com/tls/subscriptions', $client->calls[4]['url']);
    }

    public function testIssueFailsWhenTakenDomainIsNotListed(): void
    {
        $client = new TestClient([
            $this->json('{"data":[]}'),
            $this->json('{"errors":[{"title":"Invalid value for fqdn","detail":"fqdn Domain name has already been taken"}]}', 400),
            $this->json('{"data":[]}'),
        ]);

        try {
            new Fastly('token', 'service_1', client: $client)->issueCertificate('cert', 'example.com', null);
            $this->fail('Expected the taken domain to fail.');
        } catch (\RuntimeException $error) {
            $this->assertStringContainsString('example.com as already taken', $error->getMessage());
        }

        $this->assertCount(3, $client->calls);
    }

    public function testIssueFailsOnOtherDomainCreationErrors(): void
    {
        $client = new TestClient([
            $this->json('{"data":[]}'),
            $this->json('{"errors":[{"title":"Invalid value for fqdn","detail":"fqdn is invalid"}]}', 400),
        ]);

        try {
            new Fastly('token', 'service_1', client: $client)->issueCertificate('cert', 'example.com', null);
            $this->fail('Expected domain creation to fail.');
        } catch (\RuntimeException $error) {
            $this->assertStringContainsString('add Fastly domain with status 400: fqdn is invalid', $error->getMessage());
        }

        $this->assertCount(2, $client->calls);
    }

    public function testIssueReassignsDetachedDomainOnceTlsIsIssued(): void
    {
        $client = new TestClient([
            $this->json('{"data":[{"id":"domain_1","fqdn":"example.com","service_id":null,"routing_configuration_id":null}]}'),
            $this->json('{"active_version":{"number":3,"domains":[{"name":"other.example.com"}]}}'),
            $this->json('{"data":[{"id":"sub_1","attributes":{"state":"issued"}}]}'),
            $this->json('{"data":[{"id":"sub_1","attributes":{"state":"issued"}}]}'),
            $this->json('{"id":"domain_1","fqdn":"example.com","service_id":"service_1","routing_configuration_id":null}'),
        ]);

        new Fastly('token', 'service_1', client: $client)->issueCertificate('cert', 'example.com', null);

        $this->assertSame(['GET', 'GET', 'GET', 'GET', 'PATCH'], array_column($client->calls, 'method'));
        $this->assertSame('https://api.fastly.com/service/service_1/details', $client->calls[1]['url']);
        $this->assertStringStartsWith('https://api.fastly.com/tls/subscriptions?', $client->calls[2]['url']);
        $this->assertStringStartsWith('https://api.fastly.com/tls/subscriptions?', $client->calls[3]['url']);
        $this->assertSame('https://api.fastly.com/domain-management/v1/domains/domain_1', $client->calls[4]['url']);
        $this->assertSame(['service_id' => 'service_1'], $client->calls[4]['body']);
    }

    public function testIssueDoesNotReassignDetachedDomainWhileTlsIsPending(): void
    {
        $client = new TestClient([
            $this->json('{"data":[{"id":"domain_1","fqdn":"example.com","service_id":null,"routing_configuration_id":null}]}'),
            $this->json('{"active_version":{"number":3,"domains":[]}}'),
            $this->json('{"data":[{"id":"sub_1","attributes":{"state":"pending"}}]}'),
            $this->json('{"data":[{"id":"sub_1","attributes":{"state":"pending"}}]}'),
        ]);

        $this->assertNull(new Fastly('token', 'service_1', client: $client)->issueCertificate('cert', 'example.com', null));

        $this->assertSame(['GET', 'GET', 'GET', 'GET'], array_column($client->calls, 'method'));
    }

    public function testIssueFailsBeforeTlsWhenReassignedDomainHasNoId(): void
    {
        $client = new TestClient([
            $this->json('{"data":[{"fqdn":"example.com","service_id":"old_service"}]}'),
        ]);

        try {
            new Fastly('token', 'new_service', client: $client)->issueCertificate('cert', 'example.com', null);
            $this->fail('Expected the domain without an ID to fail.');
        } catch (\RuntimeException $error) {
            $this->assertStringContainsString('missing its ID', $error->getMessage());
        }

        $this->assertCount(1, $client->calls);
    }

    public function testIssueLeavesClassicDomainOnTheServiceUntouched(): void
    {
        $client = new TestClient([
            $this->json('{"data":[{"id":"domain_1","fqdn":"example.com","service_id":null,"routing_configuration_id":null}]}'),
            $this->json('{"active_version":{"number":3,"domains":[{"name":"example.com"}]}}'),
        ]);

        $this->assertNull(new Fastly('token', 'service_1', client: $client)->issueCertificate('cert', 'example.com', null));

        $this->assertCount(2, $client->calls);
        $this->assertSame('https://api.fastly.com/service/service_1/details', $client->calls[1]['url']);
    }

    public function testIssueLeavesRoutedDomainUntouched(): void
    {
        $client = new TestClient([
            $this->json('{"data":[{"id":"domain_1","fqdn":"example.com","service_id":null,"routing_configuration_id":"routing_1"}]}'),
        ]);

        $this->assertNull(new Fastly('token', 'service_1', client: $client)->issueCertificate('cert', 'example.com', null));

        $this->assertCount(1, $client->calls);
    }

    public function testTlsConfigurationActivatesIssuedCertificate(): void
    {
        $client = new TestClient([
            $this->json('{"data":[{"id":"sub_1","attributes":{"state":"issued"},"relationships":{"tls_certificates":{"data":[{"id":"cert_1","type":"tls_certificate"}]},"tls_domains":{"data":[{"id":"example.com","type":"tls_domain"}]}}}]}'),
            $this->json('{"data":[]}'),
            $this->json('{}', 201),
        ]);

        $status = new Fastly('token', 'service_1', client: $client, tlsConfigurationId: 'tls_config_1')
            ->getCertificateStatus('example.com', null);

        $this->assertSame(Status::ISSUED, $status);
        $this->assertCount(3, $client->calls);
        $this->assertStringContainsString('filter%5Btls_configuration.id%5D=tls_config_1', $client->calls[1]['url']);
        $this->assertSame('POST', $client->calls[2]['method']);
        $this->assertSame('https://api.fastly.com/tls/activations', $client->calls[2]['url']);
        $this->assertSame([
            'data' => [
                'type' => 'tls_activation',
                'relationships' => [
                    'tls_certificate' => ['data' => ['type' => 'tls_certificate', 'id' => 'cert_1']],
                    'tls_configuration' => ['data' => ['type' => 'tls_configuration', 'id' => 'tls_config_1']],
                    'tls_domain' => ['data' => ['type' => 'tls_domain', 'id' => 'example.com']],
                ],
            ],
        ], $client->calls[2]['body']);
    }

    public function testIssuedCertificateWithoutATlsConfigurationIsNotActivated(): void
    {
        $client = new TestClient([
            $this->json('{"data":[{"id":"sub_1","attributes":{"state":"issued"},"relationships":{"tls_certificates":{"data":[{"id":"cert_1","type":"tls_certificate"}]}}}]}'),
        ]);

        $status = new Fastly('token', 'service_1', client: $client)->getCertificateStatus('example.com', null);

        $this->assertSame(Status::ISSUED, $status);
        $this->assertCount(1, $client->calls);
    }

    public function testBlockedTlsLeavesVersionlessDomainOnItsCurrentService(): void
    {
        $blocked = json_encode([
            'data' => [[
                'id' => 'sub_1',
                'attributes' => ['state' => 'pending'],
                'relationships' => ['tls_authorizations' => ['data' => [['id' => 'auth_1', 'type' => 'tls_authorization']]]],
            ]],
            'included' => [[
                'id' => 'auth_1',
                'type' => 'tls_authorization',
                'attributes' => [
                    'state' => 'blocked',
                    'challenges' => [['type' => 'managed-dns', 'record_type' => 'CNAME', 'record_name' => '_acme-challenge.example.com', 'values' => ['token.fastly-validations.com']]],
                ],
            ]],
        ], JSON_THROW_ON_ERROR);
        $client = new TestClient([
            $this->json('{"data":[{"id":"domain_1","fqdn":"example.com","service_id":"old_service"}]}'),
            $this->json($blocked),
            $this->json($blocked),
        ]);

        $renewDate = new Fastly('token', 'service_1', client: $client)->issueCertificate('cert', 'example.com', null);

        $this->assertNull($renewDate);
        $this->assertSame(['GET', 'GET', 'GET'], array_column($client->calls, 'method'));
    }

    public function testIssueReassignsVersionlessDomainFromAnotherService(): void
    {
        $client = new TestClient([
            $this->json('{"data":[{"id":"domain_1","fqdn":"example.com","service_id":"old_service"}]}'),
            $this->json('{"data":[{"id":"sub_1","attributes":{"state":"issued"}}]}'),
            $this->json('{"data":[{"id":"sub_1","attributes":{"state":"issued"}}]}'),
            $this->json('{"id":"domain_1","fqdn":"example.com","service_id":"new_service"}'),
        ]);

        new Fastly('token', 'new_service', client: $client)->issueCertificate('cert', 'example.com', null);

        $this->assertCount(4, $client->calls);
        $this->assertStringStartsWith('https://api.fastly.com/tls/subscriptions?', $client->calls[1]['url']);
        $this->assertStringStartsWith('https://api.fastly.com/tls/subscriptions?', $client->calls[2]['url']);
        $this->assertSame('PATCH', $client->calls[3]['method']);
        $this->assertSame('https://api.fastly.com/domain-management/v1/domains/domain_1', $client->calls[3]['url']);
        $this->assertSame(['service_id' => 'new_service'], $client->calls[3]['body']);
    }

    public function testPendingTlsDoesNotReassignVersionlessDomain(): void
    {
        $client = new TestClient([
            $this->json('{"data":[{"id":"domain_1","fqdn":"example.com","service_id":"old_service"}]}'),
            $this->json('{"data":[{"id":"sub_1","attributes":{"state":"pending"}}]}'),
            $this->json('{"data":[{"id":"sub_1","attributes":{"state":"pending"}}]}'),
        ]);

        $this->assertNull(new Fastly('token', 'new_service', client: $client)->issueCertificate('cert', 'example.com', null));

        $this->assertCount(3, $client->calls);
        $this->assertSame('GET', $client->calls[2]['method']);
        $this->assertStringStartsWith('https://api.fastly.com/tls/subscriptions?', $client->calls[2]['url']);
    }

    public function testFailedVersionlessReassignmentLeavesDomainAndTlsUntouched(): void
    {
        $client = new TestClient([
            $this->json('{"data":[{"id":"domain_1","fqdn":"example.com","service_id":"old_service"}]}'),
            $this->json('{"data":[{"id":"sub_1","attributes":{"state":"issued"}}]}'),
            $this->json('{"data":[{"id":"sub_1","attributes":{"state":"issued"}}]}'),
            $this->json('{"msg":"service unavailable"}', 503),
        ]);

        try {
            new Fastly('token', 'new_service', client: $client)->issueCertificate('cert', 'example.com', null);
            $this->fail('Expected domain reassignment to fail.');
        } catch (\RuntimeException $error) {
            $this->assertStringContainsString('reassign Fastly domain', $error->getMessage());
        }

        $this->assertCount(4, $client->calls);
        $this->assertStringStartsWith('https://api.fastly.com/tls/subscriptions?', $client->calls[1]['url']);
        $this->assertStringStartsWith('https://api.fastly.com/tls/subscriptions?', $client->calls[2]['url']);
        $this->assertSame('PATCH', $client->calls[3]['method']);
    }

    public function testTlsFailureStopsBeforeVersionlessDomainReassignment(): void
    {
        $client = new TestClient([
            $this->json('{"data":[{"id":"domain_1","fqdn":"example.com","service_id":"old_service"}]}'),
            $this->json('{"msg":"TLS unavailable"}', 503),
        ]);

        try {
            new Fastly('token', 'new_service', client: $client)->issueCertificate('cert', 'example.com', null);
            $this->fail('Expected TLS issuance to fail.');
        } catch (\RuntimeException $error) {
            $this->assertStringContainsString('fetch Fastly TLS subscriptions', $error->getMessage());
        }

        $this->assertCount(2, $client->calls);
        $this->assertStringStartsWith('https://api.fastly.com/tls/subscriptions?', $client->calls[1]['url']);
    }

    public function testRenewIsRequiredWhenDomainBelongsToAnotherService(): void
    {
        $client = new TestClient([
            $this->json('{"data":[{"id":"domain_1","fqdn":"example.com","service_id":"old_service"}]}'),
        ]);

        $renewRequired = new Fastly('token', 'new_service', client: $client)
            ->isRenewRequired('example.com', null);

        $this->assertTrue($renewRequired);
        $this->assertCount(1, $client->calls);
    }

    public function testRenewIsNotRequiredForClassicDomain(): void
    {
        $client = new TestClient([
            $this->json('{"data":[{"id":"domain_1","fqdn":"example.com"}]}'),
            $this->json('{"active_version":{"number":3,"domains":[{"name":"example.com"}]}}'),
        ]);

        $renewRequired = new Fastly('token', 'service_1', client: $client)
            ->isRenewRequired('example.com', null);

        $this->assertFalse($renewRequired);
        $this->assertCount(2, $client->calls);
        $this->assertSame('https://api.fastly.com/service/service_1/details', $client->calls[1]['url']);
    }

    public function testRenewIsRequiredForDetachedDomain(): void
    {
        $client = new TestClient([
            $this->json('{"data":[{"id":"domain_1","fqdn":"example.com","service_id":null,"routing_configuration_id":null}]}'),
            $this->json('{"active_version":{"number":3,"domains":[{"name":"other.example.com"}]}}'),
        ]);

        $renewRequired = new Fastly('token', 'service_1', client: $client)
            ->isRenewRequired('example.com', null);

        $this->assertTrue($renewRequired);
        $this->assertCount(2, $client->calls);
    }

    public function testRenewIsNotRequiredForRoutedDomain(): void
    {
        $client = new TestClient([
            $this->json('{"data":[{"id":"domain_1","fqdn":"example.com","service_id":null,"routing_configuration_id":"routing_1"}]}'),
        ]);

        $renewRequired = new Fastly('token', 'service_1', client: $client)
            ->isRenewRequired('example.com', null);

        $this->assertFalse($renewRequired);
        $this->assertCount(1, $client->calls);
    }

    public function testDomainLookupFollowsNextCursor(): void
    {
        $client = new TestClient([
            $this->json('{"data":[{"id":"domain_0","fqdn":"www.example.com","service_id":"service_1"}],"meta":{"next_cursor":"cursor_2","limit":100}}'),
            $this->json('{"data":[{"id":"domain_1","fqdn":"example.com","service_id":"service_1"}],"meta":{"limit":100}}'),
            $this->json('{"data":[{"id":"sub_1","attributes":{"state":"issued"}}]}'),
        ]);

        $renewRequired = new Fastly('token', 'service_1', client: $client)
            ->isRenewRequired('example.com', null);

        $this->assertFalse($renewRequired);
        $this->assertCount(3, $client->calls);
        $this->assertSame('https://api.fastly.com/domain-management/v1/domains?fqdn=example.com&limit=100', $client->calls[0]['url']);
        $this->assertSame('https://api.fastly.com/domain-management/v1/domains?fqdn=example.com&limit=100&cursor=cursor_2', $client->calls[1]['url']);
        $this->assertStringStartsWith('https://api.fastly.com/tls/subscriptions?', $client->calls[2]['url']);
    }

    public function testDomainLookupStopsAfterItsPageLimit(): void
    {
        $pages = [];
        for ($page = 1; $page <= 11; $page++) {
            $pages[] = $this->json('{"data":[{"id":"domain_' . $page . '","fqdn":"' . $page . '.example.com"}],"meta":{"next_cursor":"cursor_' . ($page + 1) . '"}}');
        }
        $client = new TestClient($pages);

        try {
            new Fastly('token', 'service_1', client: $client)->deleteCertificate('example.com');
            $this->fail('Expected the domain lookup to stop.');
        } catch (\RuntimeException $error) {
            $this->assertStringContainsString('span more than 10 pages', $error->getMessage());
        }

        $this->assertCount(10, $client->calls);
    }

    public function testRenewDelegatesToTlsWhenDomainBelongsToService(): void
    {
        $client = new TestClient([
            $this->json('{"data":[{"id":"domain_1","fqdn":"example.com","service_id":"service_1"}]}'),
            $this->json('{"data":[{"id":"sub_1","attributes":{"state":"issued"}}]}'),
        ]);

        $renewRequired = new Fastly('token', 'service_1', client: $client)
            ->isRenewRequired('example.com', null);

        $this->assertFalse($renewRequired);
        $this->assertCount(2, $client->calls);
    }

    public function testDeleteRemovesVersionlessSubscriptionBeforeDomain(): void
    {
        $client = new TestClient([
            $this->json('{"data":[{"id":"domain_1","fqdn":"example.com","service_id":"service_1"}]}'),
            $this->json('{"data":[{"id":"sub_1","attributes":{"state":"issued"}}]}'),
            new Response(204),
            new Response(204),
        ]);

        new Fastly('token', 'service_1', client: $client)->deleteCertificate('example.com');

        $this->assertCount(4, $client->calls);
        $this->assertSame('DELETE', $client->calls[2]['method']);
        $this->assertSame('https://api.fastly.com/tls/subscriptions/sub_1?force=true', $client->calls[2]['url']);
        $this->assertSame('DELETE', $client->calls[3]['method']);
        $this->assertSame('https://api.fastly.com/domain-management/v1/domains/domain_1', $client->calls[3]['url']);
    }

    public function testFailedTlsDeletionLeavesVersionlessDomainUntouched(): void
    {
        $client = new TestClient([
            $this->json('{"data":[{"id":"domain_1","fqdn":"example.com","service_id":"service_1"}]}'),
            $this->json('{"data":[{"id":"sub_1","attributes":{"state":"issued"}}]}'),
            $this->json('{"msg":"server error"}', 500),
        ]);

        try {
            new Fastly('token', 'service_1', client: $client)->deleteCertificate('example.com');
            $this->fail('Expected TLS subscription deletion to fail.');
        } catch (\RuntimeException $error) {
            $this->assertStringContainsString('Failed to delete Fastly TLS subscription', $error->getMessage());
        }

        $this->assertCount(3, $client->calls);
        $this->assertSame('https://api.fastly.com/tls/subscriptions/sub_1?force=true', $client->calls[2]['url']);
    }

    public function testRetryAfterFailedDomainDeletionDeletesTheDomain(): void
    {
        // The first attempt removed the subscription, then the domain delete failed
        $client = new TestClient([
            $this->json('{"data":[{"id":"domain_1","fqdn":"example.com","service_id":"service_1"}]}'),
            $this->json('{"data":[]}'),
            new Response(204),
        ]);

        new Fastly('token', 'service_1', client: $client)->deleteCertificate('example.com');

        $this->assertCount(3, $client->calls);
        $this->assertSame('DELETE', $client->calls[2]['method']);
        $this->assertSame('https://api.fastly.com/domain-management/v1/domains/domain_1', $client->calls[2]['url']);
    }

    public function testFailedVersionlessDomainDeletionThrows(): void
    {
        $client = new TestClient([
            $this->json('{"data":[{"id":"domain_1","fqdn":"example.com","service_id":"service_1"}]}'),
            $this->json('{"data":[]}'),
            $this->json('{"msg":"domain is still active"}', 409),
        ]);

        try {
            new Fastly('token', 'service_1', client: $client)->deleteCertificate('example.com');
            $this->fail('Expected domain deletion to fail.');
        } catch (\RuntimeException $error) {
            $this->assertStringContainsString('delete Fastly domain', $error->getMessage());
        }

        $this->assertCount(3, $client->calls);
    }

    public function testVersionlessDomainOwnedByAnotherServiceIsNotDeleted(): void
    {
        $client = new TestClient([
            $this->json('{"data":[{"id":"domain_1","fqdn":"example.com","service_id":"other_service"}]}'),
        ]);

        new Fastly('token', 'service_1', client: $client)->deleteCertificate('example.com');

        $this->assertCount(1, $client->calls);
        $this->assertStringContainsString('/domain-management/v1/domains?', $client->calls[0]['url']);
    }

    public function testDeleteActivatesClassicServiceWithoutDomainBeforeRemovingTls(): void
    {
        $client = new TestClient([
            $this->json('{"data":[{"id":"domain_1","fqdn":"example.com"}]}'),
            $this->json('{"active_version":{"number":3,"domains":[{"name":"example.com"}]}}'),
            $this->json('{"number":4}'),
            $this->json('{}'),
            $this->json('{}'),
            $this->json('{"active":false}'),
            $this->json('{"active":true}'),
            $this->json('{"data":[{"id":"sub_1","attributes":{"state":"issued"}}]}'),
            new Response(204),
        ]);

        $provider = new Fastly(
            'token',
            'service_1',
            client: $client,
            deploymentPollAttempts: 2,
            deploymentPollIntervalMilliseconds: 0,
        );
        $provider->deleteCertificate('example.com');

        $this->assertSame('PUT', $client->calls[2]['method']);
        $this->assertSame('https://api.fastly.com/service/service_1/version/3/clone', $client->calls[2]['url']);
        $this->assertSame('https://api.fastly.com/service/service_1/version/4/domain/example.com', $client->calls[3]['url']);
        $this->assertSame('https://api.fastly.com/service/service_1/version/4/activate', $client->calls[4]['url']);
        $this->assertSame('https://api.fastly.com/tls/subscriptions/sub_1?force=true', $client->calls[8]['url']);
    }

    public function testClassicDomainConflictStopsBeforeActivationAndTlsDeletion(): void
    {
        $client = new TestClient([
            $this->json('{"data":[{"id":"domain_1","fqdn":"example.com"}]}'),
            $this->json('{"active_version":{"number":3,"domains":[{"name":"example.com"}]}}'),
            $this->json('{"number":4}'),
            $this->json('{"msg":"version is locked"}', 409),
        ]);

        try {
            new Fastly('token', 'service_1', client: $client)->deleteCertificate('example.com');
            $this->fail('Expected classic domain deletion to fail.');
        } catch (\RuntimeException $error) {
            $this->assertStringContainsString('remove classic Fastly domain', $error->getMessage());
        }

        $this->assertCount(4, $client->calls);
        $this->assertSame('DELETE', $client->calls[3]['method']);
        $this->assertSame('https://api.fastly.com/service/service_1/version/4/domain/example.com', $client->calls[3]['url']);
    }

    public function testClassicDomainOwnedByAnotherServiceLeavesTlsUntouched(): void
    {
        $client = new TestClient([
            $this->json('{"data":[{"id":"domain_1","fqdn":"example.com"}]}'),
            $this->json('{"active_version":{"number":3,"domains":[{"name":"other.example.com"}]}}'),
        ]);

        new Fastly('token', 'service_1', client: $client)->deleteCertificate('example.com');

        $this->assertCount(2, $client->calls);
        $this->assertSame('https://api.fastly.com/service/service_1/details', $client->calls[1]['url']);
    }

    public function testDeleteLeavesRoutedDomainUntouched(): void
    {
        // Even when the configured service's active version also lists the hostname
        $client = new TestClient([
            $this->json('{"data":[{"id":"domain_1","fqdn":"example.com","service_id":null,"routing_configuration_id":"routing_1"}]}'),
            $this->json('{"active_version":{"number":3,"domains":[{"name":"example.com"}]}}'),
        ]);

        new Fastly('token', 'service_1', client: $client)->deleteCertificate('example.com');

        $this->assertCount(1, $client->calls);
    }

    public function testRenewIsRequiredForDetachedDomainOnServiceWithoutActiveVersion(): void
    {
        $client = new TestClient([
            $this->json('{"data":[{"id":"domain_1","fqdn":"example.com","service_id":null,"routing_configuration_id":null}]}'),
            $this->json('{"active_version":null}'),
        ]);

        $renewRequired = new Fastly('token', 'service_1', client: $client)
            ->isRenewRequired('example.com', null);

        $this->assertTrue($renewRequired);
        $this->assertCount(2, $client->calls);
    }

    public function testDeleteOnServiceWithoutActiveVersionLeavesTlsUntouched(): void
    {
        $client = new TestClient([
            $this->json('{"data":[{"id":"domain_1","fqdn":"example.com"}]}'),
            $this->json('{"active_version":null}'),
        ]);

        new Fastly('token', 'service_1', client: $client)->deleteCertificate('example.com');

        $this->assertCount(2, $client->calls);
        $this->assertSame('https://api.fastly.com/service/service_1/details', $client->calls[1]['url']);
    }

    public function testDeleteStillRemovesOrphanedTlsSubscription(): void
    {
        $client = new TestClient([
            $this->json('{"data":[]}'),
            $this->json('{"data":[{"id":"sub_1","attributes":{"state":"issued"}}]}'),
            new Response(204),
        ]);

        new Fastly('token', 'service_1', client: $client)->deleteCertificate('example.com');

        $this->assertCount(3, $client->calls);
        $this->assertSame('https://api.fastly.com/tls/subscriptions/sub_1?force=true', $client->calls[2]['url']);
    }

    public function testCertificateExpiryDelegatesToTls(): void
    {
        $client = new TestClient([
            $this->json('{"data":[{"id":"sub_1","attributes":{"state":"issued"},"relationships":{"tls_certificates":{"data":[{"id":"cert_1","type":"tls_certificate"}]}}}],"included":[{"id":"cert_1","type":"tls_certificate","attributes":{"not_after":"2027-02-01T00:00:00Z"}}]}'),
        ]);

        $this->assertSame('2027-02-01 00:00:00.000', new Fastly('token', 'service_1', client: $client)->getCertificateExpiry('Example.com', null));
        $this->assertCount(1, $client->calls);
        $this->assertStringContainsString('filter%5Btls_domains.id%5D=example.com', $client->calls[0]['url']);
    }

    private function json(string $body, int $status = 200): Response
    {
        return new Response($status, body: new Stream($body));
    }
}
