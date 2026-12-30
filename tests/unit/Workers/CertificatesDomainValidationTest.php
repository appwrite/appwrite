<?php

declare(strict_types=1);

namespace Tests\Unit\Workers;

use Appwrite\Event\Certificate as CertificateEvent;
use Appwrite\Event\Event;
use Appwrite\Event\Message\Certificate as CertificateMessage;
use Appwrite\Event\Publisher\Certificate as CertificatePublisher;
use Appwrite\Event\Publisher\Func as FunctionPublisher;
use Appwrite\Event\Publisher\Mail as MailPublisher;
use Appwrite\Event\Publisher\Notification as NotificationPublisher;
use Appwrite\Event\Realtime;
use Appwrite\Event\Webhook;
use Appwrite\Platform\Modules\Proxy\Action;
use Appwrite\Platform\Workers\Certificates;
use PHPUnit\Framework\Attributes\AllowMockObjectsWithoutExpectations;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\MockObject\Stub;
use PHPUnit\Framework\TestCase;
use Tests\Unit\Event\MockPublisher;
use Tests\Unit\Platform\Modules\Proxy\ExposedAction;
use Tests\Unit\Platform\Modules\Proxy\RuleStore;
use Tests\Unit\Platform\Modules\Proxy\ZoneValidator;
use Utopia\Bus\Bus;
use Utopia\Cdn\Certificates\Provider;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Validator\Authorization;
use Utopia\DNS\Message\Record;
use Utopia\Queue\Message;
use Utopia\Queue\Queue;

require_once __DIR__ . '/../../../app/init.php';

/**
 * The proxy endpoints verify a domain's DNS before they enqueue generation.
 * The worker ran the same check again seconds later, and a transient failure
 * there wrote `unverified` over a status the endpoint had just written. The
 * domain here sits under a TLD no public suffix list knows, which the check
 * refuses before touching the network, so what the tests observe is whether
 * the check ran: a job that reaches issuance skipped it, a job that fails the
 * rule did not.
 */
#[AllowMockObjectsWithoutExpectations]
final class CertificatesDomainValidationTest extends TestCase
{
    private const DOMAIN = 'www.example.invalid';

    private const MAIN_DOMAIN = 'appwrite.example.invalid';

    private const PUBLIC_DOMAIN = 'shop.example.com';

    private const SITES_TARGET = 'appwrite.network';

    private const CERTIFICATES_QUEUE = 'v1-certificates';

    /** What the last job threw back to the queue, if anything. */
    private ?\Throwable $thrown = null;

    private MockPublisher $certificatesQueue;

    /**
     * @var array<string, string|false>
     */
    private array $env = [];

    protected function setUp(): void
    {
        $this->certificatesQueue = new MockPublisher();

        foreach (['_APP_DNS', '_APP_DOMAIN_TARGET_CAA', '_APP_DOMAIN_TARGET_CNAME', '_APP_DOMAIN_TARGET_A', '_APP_DOMAIN_TARGET_AAAA', '_APP_DOMAIN_SITES', '_APP_DOMAIN_FUNCTIONS', '_APP_DOMAIN_FUNCTIONS_FALLBACK', '_APP_EMAIL_CERTIFICATES', '_APP_OPENSSL_KEY_V1'] as $key) {
            $this->env[$key] = \getenv($key);
        }
        // What a queued mail is encrypted with
        \putenv('_APP_OPENSSL_KEY_V1=certificates-test-key');

        ZoneValidator::$zone = [];
        ZoneValidator::$unresolvable = [];
    }

    protected function tearDown(): void
    {
        foreach ($this->env as $key => $value) {
            \putenv($value === false ? $key : $key . '=' . $value);
        }

        ZoneValidator::$zone = [];
        ZoneValidator::$unresolvable = [];
    }

    public function testAJobFromAVerifiedEndpointReachesIssuanceWithoutASecondDnsCheck(): void
    {
        $certificates = $this->createMock(Provider::class);
        $certificates->method('isRenewRequired')->willReturn(true);
        $certificates->method('isInstantGeneration')->willReturn(false);
        $certificates->expects($this->once())->method('issueCertificate');

        $stored = $this->generate($certificates, skipDomainValidation: true);

        $this->assertSame(RULE_STATUS_CERTIFICATE_GENERATING, $stored['rules']['status']);
    }

    public function testTheRenewCheckStaysInPlaceWhenOnlyDomainValidationIsSkipped(): void
    {
        // Unlike a forced job, this one still asks whether a renewal is needed.
        $certificates = $this->createMock(Provider::class);
        $certificates->method('isRenewRequired')->willReturn(false);
        $certificates->expects($this->never())->method('issueCertificate');

        $stored = $this->generate($certificates, skipDomainValidation: true);

        $this->assertSame(RULE_STATUS_CERTIFICATE_GENERATING, $stored['rules']['status']);
    }

    public function testAJobWithoutTheFlagStillChecksDns(): void
    {
        $certificates = $this->createMock(Provider::class);
        $certificates->expects($this->never())->method('issueCertificate');

        // The failure is emailed to the certificates address, which every deployment sets
        \putenv('_APP_EMAIL_CERTIFICATES=certificates@example.invalid');

        $stored = $this->generate($certificates, skipDomainValidation: false);

        $this->assertSame(RULE_STATUS_CERTIFICATE_GENERATION_FAILED, $stored['rules']['status']);
        // The domain's DNS failing is recorded above and retried by maintenance. Thrown back,
        // the queue would redeliver it at once, spending an attempt and emailing on each run.
        $this->assertNull($this->thrown, 'A DNS failure must end the job, not hand it back to the queue');
    }

    public function testAContestDuringGenerationLeavesTheRuleUnverified(): void
    {
        $store = new RuleStore();
        $rule = $this->storeRule($store);

        $certificates = $this->createMock(Provider::class);
        $certificates->method('isRenewRequired')->willReturn(true);
        $certificates->method('isInstantGeneration')->willReturn(true);
        $certificates->expects($this->once())->method('issueCertificate')->willReturnCallback(function () use ($store, $rule): ?string {
            (new ExposedAction(ZoneValidator::class))->exposeMarkContested($store->get('rules', $rule->getId()), $this->platform($store), new Authorization());

            return null;
        });

        $this->runJob($certificates, $this->platform($store), skipDomainValidation: true);

        $this->assertNull($this->thrown);
        $stored = $store->get('rules', $rule->getId());
        $this->assertSame(RULE_STATUS_CREATED, $stored->getAttribute('status'), 'A contest landing while the certificate was issued must stop the promotion to verified');
        $this->assertTrue(Action::isContested($stored));
    }

    /**
     * @return \Iterator<string, array{bool}> Whether the provider issues instantly, so a failure is final rather than awaited
     */
    public static function issuanceFailures(): \Iterator
    {
        yield 'failed' => [true];
        yield 'awaiting the provider' => [false];
    }

    #[DataProvider('issuanceFailures')]
    public function testAFailedIssuanceAfterAContestKeepsTheDemotion(bool $instant): void
    {
        \putenv('_APP_EMAIL_CERTIFICATES=certificates@example.invalid');
        $store = new RuleStore();
        $rule = $this->storeRule($store);
        $failure = new \Exception('Issuance failed');

        $certificates = $this->createMock(Provider::class);
        $certificates->method('isRenewRequired')->willReturn(true);
        $certificates->method('isInstantGeneration')->willReturn($instant);
        $certificates->expects($this->once())->method('issueCertificate')->willReturnCallback(function () use ($store, $rule, $failure): never {
            (new ExposedAction(ZoneValidator::class))->exposeMarkContested($store->get('rules', $rule->getId()), $this->platform($store), new Authorization());

            throw $failure;
        });

        $this->runJob($certificates, $this->platform($store), skipDomainValidation: true);

        $this->assertSame($instant ? $failure : null, $this->thrown);
        $stored = $store->get('rules', $rule->getId());
        $this->assertSame(RULE_STATUS_CREATED, $stored->getAttribute('status'), 'A failure recorded after a contest must not overwrite the demotion');
        $this->assertTrue(Action::isContested($stored));
        $this->assertSame('cert-1', $stored->getAttribute('certificateId'));
        $this->assertStringContainsString('SSL certificate issuance failed', (string) $stored->getAttribute('logs'));
    }

    public function testAContestDuringVerificationLeavesTheRuleCreated(): void
    {
        $store = new RuleStore();
        $rule = $this->storePublicRule($store);
        $store->interleaved[] = fn (RuleStore $store) => (new ExposedAction(ZoneValidator::class))->exposeMarkContested($store->get('rules', $rule->getId()), $this->platform($store), new Authorization());

        $this->runJob($this->createStub(Provider::class), $this->platform($store), skipDomainValidation: false, action: CertificateEvent::ACTION_DOMAIN_VERIFICATION, domain: self::PUBLIC_DOMAIN);

        $this->assertNull($this->thrown);
        $stored = $store->get('rules', $rule->getId());
        $this->assertSame(RULE_STATUS_CREATED, $stored->getAttribute('status'), 'A contest landing while DNS was checked must stop the promotion to verifying');
        $this->assertTrue(Action::isContested($stored));
        $this->assertSame(0, $this->certificatesQueue->getQueueSize(new Queue(self::CERTIFICATES_QUEUE)), 'No certificate is ordered for a rule left created');
    }

    public function testABenignWriteDuringVerificationStillPromotesTheRule(): void
    {
        $store = new RuleStore();
        $rule = $this->storePublicRule($store);
        $store->interleaved[] = fn (RuleStore $store) => $store->touch('rules', $rule->getId(), ['deploymentId' => 'deployment-2']);

        $this->runJob($this->createStub(Provider::class), $this->platform($store), skipDomainValidation: false, action: CertificateEvent::ACTION_DOMAIN_VERIFICATION, domain: self::PUBLIC_DOMAIN);

        $this->assertNull($this->thrown);
        $stored = $store->get('rules', $rule->getId());
        $this->assertSame(RULE_STATUS_CERTIFICATE_GENERATING, $stored->getAttribute('status'));
        $this->assertSame('deployment-2', $stored->getAttribute('deploymentId'));
        $this->assertSame(1, $this->certificatesQueue->getQueueSize(new Queue(self::CERTIFICATES_QUEUE)));
    }

    public function testGenerationSkipsAContestedRuleWithoutItsProof(): void
    {
        $store = new RuleStore();
        $rule = $this->storeRule($store);
        $store->put('ruleRecords', new Document([
            '$id' => \md5($rule->getSequence() . ':' . Action::OWNERSHIP_TYPE),
            'ruleInternalId' => $rule->getSequence(),
            'type' => Action::OWNERSHIP_TYPE,
            'name' => self::DOMAIN,
            'expected' => 'project-1',
            'status' => 'missing',
            'required' => true,
        ]));

        $certificates = $this->createMock(Provider::class);
        $certificates->method('isRenewRequired')->willReturn(true);
        $certificates->method('isInstantGeneration')->willReturn(true);
        $certificates->expects($this->never())->method('issueCertificate');

        $this->runJob($certificates, $this->platform($store), skipDomainValidation: true);

        $this->assertSame(RULE_STATUS_CERTIFICATE_GENERATING, $store->get('rules', $rule->getId())->getAttribute('status'));
        $this->assertSame([], $store->updates, 'A skipped issuance demotes nothing');
    }

    public function testABenignWriteDuringGenerationStillVerifiesTheRule(): void
    {
        $store = new RuleStore();
        $rule = $this->storeRule($store);

        $certificates = $this->createMock(Provider::class);
        $certificates->method('isRenewRequired')->willReturn(true);
        $certificates->method('isInstantGeneration')->willReturn(true);
        $certificates->expects($this->once())->method('issueCertificate')->willReturnCallback(function () use ($store, $rule): ?string {
            $store->touch('rules', $rule->getId(), ['deploymentId' => 'deployment-2']);

            return null;
        });

        $this->runJob($certificates, $this->platform($store), skipDomainValidation: true);

        $stored = $store->get('rules', $rule->getId());
        $this->assertSame(RULE_STATUS_VERIFIED, $stored->getAttribute('status'));
        $this->assertSame('cert-1', $stored->getAttribute('certificateId'));
        $this->assertSame('deployment-2', $stored->getAttribute('deploymentId'));

        $ruleUpdates = \array_values(\array_filter($store->updates, fn (array $update) => $update['collection'] === 'rules'));
        $this->assertSame(['status', 'certificateId', 'logs'], \end($ruleUpdates)['attributes'], 'The retried promotion writes only what the job changed');
    }

    /**
     * Runs one generation job for a rule in `verifying`.
     *
     * @return array<string, array<string, mixed>> the stored rule and certificate after the job
     */
    private function generate(Provider&Stub $certificates, bool $skipDomainValidation): array
    {
        $store = new RuleStore();
        $rule = $this->storeRule($store);

        $this->runJob($certificates, $this->platform($store), $skipDomainValidation);

        return [
            'rules' => $store->get('rules', $rule->getId())->getArrayCopy(),
            'certificates' => $store->get('certificates', 'cert-1')->getArrayCopy(),
        ];
    }

    private function runJob(Provider&Stub $certificates, Database $dbForPlatform, bool $skipDomainValidation, string $action = CertificateEvent::ACTION_GENERATION, string $domain = self::DOMAIN): void
    {
        $message = (new Message())->setPayload((new CertificateMessage(
            project: new Document(['$id' => 'project-1', '$sequence' => '1']),
            domain: new Document(['domain' => $domain, 'domainType' => 'site']),
            action: $action,
            validationDomain: self::MAIN_DOMAIN,
            skipDomainValidation: $skipDomainValidation,
        ))->toArray());

        try {
            (new Certificates(ZoneValidator::class))->action(
                $message,
                $dbForPlatform,
                new MailPublisher(new MockPublisher(), new Queue('v1-mails')),
                new NotificationPublisher(new MockPublisher(), new Queue('v1-notifications')),
                $this->createStub(Event::class),
                $this->createStub(Webhook::class),
                new FunctionPublisher(new MockPublisher(), new Queue('v1-functions')),
                $this->createStub(Realtime::class),
                new CertificatePublisher($this->certificatesQueue, new Queue(self::CERTIFICATES_QUEUE)),
                $certificates,
                [],
                [],
                new Authorization(),
                (new Bus())->setResolver(static fn (): null => null),
            );
        } catch (\Throwable $error) {
            // The worker rethrows an issuance failure after recording it; the
            // records are what these tests read.
            $this->thrown = $error;
        }
    }

    private function platform(RuleStore $store): Database
    {
        return $store->wire($this->createStub(Database::class));
    }

    /**
     * A site rule in `created` for a public domain whose CNAME points here, as stored
     */
    private function storePublicRule(RuleStore $store): Document
    {
        \putenv('_APP_DNS=1.1.1.1');
        foreach (['_APP_DOMAIN_TARGET_CAA', '_APP_DOMAIN_TARGET_CNAME', '_APP_DOMAIN_TARGET_A', '_APP_DOMAIN_TARGET_AAAA', '_APP_DOMAIN_FUNCTIONS', '_APP_DOMAIN_FUNCTIONS_FALLBACK'] as $key) {
            \putenv($key);
        }
        \putenv('_APP_DOMAIN_SITES=' . self::SITES_TARGET);
        ZoneValidator::$zone = [self::PUBLIC_DOMAIN => [Record::TYPE_CNAME => [self::SITES_TARGET]]];

        return $store->put('rules', new Document([
            '$id' => md5(self::PUBLIC_DOMAIN),
            'domain' => self::PUBLIC_DOMAIN,
            'type' => 'deployment',
            'deploymentResourceType' => 'site',
            'deploymentId' => 'deployment-1',
            'status' => RULE_STATUS_CREATED,
            'owner' => '',
            'certificateId' => '',
            'projectId' => 'project-1',
            'projectInternalId' => '1',
        ]));
    }

    /**
     * A site rule in `verifying` with its certificate, as stored
     */
    private function storeRule(RuleStore $store): Document
    {
        $store->put('certificates', new Document([
            '$id' => 'cert-1',
            'domain' => self::DOMAIN,
            'attempts' => 0,
            'logs' => '',
        ]));

        return $store->put('rules', new Document([
            '$id' => md5(self::DOMAIN),
            'domain' => self::DOMAIN,
            'type' => 'deployment',
            'deploymentResourceType' => 'site',
            'deploymentId' => 'deployment-1',
            'status' => RULE_STATUS_CERTIFICATE_GENERATING,
            'owner' => '',
            'certificateId' => 'cert-1',
            'projectId' => 'project-1',
            'projectInternalId' => '1',
        ]));
    }
}
