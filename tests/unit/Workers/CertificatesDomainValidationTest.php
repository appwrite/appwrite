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
use PHPUnit\Framework\MockObject\Stub;
use PHPUnit\Framework\TestCase;
use Tests\Unit\Event\MockPublisher;
use Tests\Unit\Platform\Modules\Proxy\ExposedAction;
use Tests\Unit\Platform\Modules\Proxy\RuleStore;
use Tests\Unit\Platform\Modules\Proxy\ZoneValidator;
use Utopia\Bus\Bus;
use Utopia\Cdn\Certificates\Provider;
use Utopia\Database\Database;
use Utopia\Database\DateTime;
use Utopia\Database\Document;
use Utopia\Database\Validator\Authorization;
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

    /** What the last job threw back to the queue, if anything. */
    private ?\Throwable $thrown = null;

    public function testAJobFromAVerifiedEndpointReachesIssuanceWithoutASecondDnsCheck(): void
    {
        $certificates = $this->createMock(Provider::class);
        $certificates->method('isRenewRequired')->willReturn(true);
        $certificates->method('isInstantGeneration')->willReturn(false);
        $certificates->expects($this->once())->method('issueCertificate');

        $writes = $this->generate($certificates, skipDomainValidation: true);

        $this->assertSame(RULE_STATUS_CERTIFICATE_GENERATING, $writes['rules']['status']);
    }

    public function testTheRenewCheckStaysInPlaceWhenOnlyDomainValidationIsSkipped(): void
    {
        // Unlike a forced job, this one still asks whether a renewal is needed.
        $certificates = $this->createMock(Provider::class);
        $certificates->method('isRenewRequired')->willReturn(false);
        $certificates->expects($this->never())->method('issueCertificate');

        $writes = $this->generate($certificates, skipDomainValidation: true);

        $this->assertSame(RULE_STATUS_CERTIFICATE_GENERATING, $writes['rules']['status']);
    }

    public function testAJobWithoutTheFlagStillChecksDns(): void
    {
        $certificates = $this->createMock(Provider::class);
        $certificates->expects($this->never())->method('issueCertificate');

        // The failure is emailed to the certificates address, which every deployment sets
        $previous = \getenv('_APP_EMAIL_CERTIFICATES');
        \putenv('_APP_EMAIL_CERTIFICATES=certificates@example.invalid');
        try {
            $writes = $this->generate($certificates, skipDomainValidation: false);
        } finally {
            \putenv($previous === false ? '_APP_EMAIL_CERTIFICATES' : '_APP_EMAIL_CERTIFICATES=' . $previous);
        }

        $this->assertSame(RULE_STATUS_CERTIFICATE_GENERATION_FAILED, $writes['rules']['status']);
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

        $stored = $store->get('rules', $rule->getId());
        $this->assertSame(RULE_STATUS_CREATED, $stored->getAttribute('status'), 'A contest landing while the certificate was issued must stop the promotion to verified');
        $this->assertTrue((new ExposedAction())->isContested($stored));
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
     * @return array<string, array<string, mixed>> the attributes written per collection
     */
    private function generate(Provider&Stub $certificates, bool $skipDomainValidation): array
    {
        $rule = new Document([
            '$id' => md5(self::DOMAIN),
            '$collection' => 'rules',
            'domain' => self::DOMAIN,
            'type' => 'deployment',
            'deploymentResourceType' => 'site',
            'status' => RULE_STATUS_CERTIFICATE_GENERATING,
            'owner' => '',
            'certificateId' => 'cert-1',
            'projectId' => 'project-1',
            'projectInternalId' => '1',
        ]);

        $certificate = new Document([
            '$id' => 'cert-1',
            '$collection' => 'certificates',
            '$updatedAt' => DateTime::now(),
            'domain' => self::DOMAIN,
            'attempts' => 0,
            'logs' => '',
        ]);

        $writes = [];

        $dbForPlatform = $this->createStub(Database::class);
        $dbForPlatform->method('getDocument')
            ->willReturnCallback(fn (string $collection, string $id): Document => match ($collection) {
                'rules' => $rule,
                'certificates' => $certificate,
                // No project row: the event fan-out stops there.
                default => new Document(),
            });
        $dbForPlatform->method('findOne')->willReturn($rule);
        $dbForPlatform->method('withRequestTimestamp')->willReturnCallback(fn (?\DateTime $requestTimestamp, callable $callback): mixed => $callback());
        $dbForPlatform->method('updateDocument')
            ->willReturnCallback(function (string $collection, string $id, Document $document) use (&$writes): Document {
                $writes[$collection] = $document->getArrayCopy();

                return new Document(\array_merge(['$id' => $id], $document->getArrayCopy()));
            });

        $this->runJob($certificates, $dbForPlatform, $skipDomainValidation);

        return $writes;
    }

    private function runJob(Provider&Stub $certificates, Database $dbForPlatform, bool $skipDomainValidation): void
    {
        $message = (new Message())->setPayload((new CertificateMessage(
            project: new Document(['$id' => 'project-1', '$sequence' => '1']),
            domain: new Document(['domain' => self::DOMAIN, 'domainType' => 'site']),
            action: CertificateEvent::ACTION_GENERATION,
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
                new CertificatePublisher(new MockPublisher(), new Queue('v1-certificates')),
                $certificates,
                [],
                [],
                $this->createStub(Authorization::class),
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
