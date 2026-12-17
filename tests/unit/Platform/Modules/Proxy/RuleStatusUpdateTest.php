<?php

declare(strict_types=1);

namespace Tests\Unit\Platform\Modules\Proxy;

use Appwrite\Bus\Events\RuleUpdated;
use Appwrite\Event\Event;
use Appwrite\Event\Publisher\Certificate as CertificatePublisher;
use Appwrite\Extend\Exception;
use Appwrite\Platform\Modules\Proxy\Action;
use Appwrite\Platform\Modules\Proxy\Http\Rules\Status\Update;
use Appwrite\Utopia\Response;
use PHPUnit\Framework\Attributes\AllowMockObjectsWithoutExpectations;
use PHPUnit\Framework\TestCase;
use Tests\Unit\Event\MockPublisher;
use Utopia\Bus\Bus;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Validator\Authorization;
use Utopia\DNS\Message\Record;
use Utopia\Queue\Queue;

#[AllowMockObjectsWithoutExpectations]
final class RuleStatusUpdateTest extends TestCase
{
    private const string DOMAIN = 'shop.example.com';

    private const string TARGET = 'fra.cloud.appwrite.io';

    private const string PROJECT = 'holder';

    private const string RULE = 'holderRule';

    private const string CERTIFICATES_QUEUE = 'v1-certificates';

    private const string CONTEST_MESSAGE = 'Another project tried to add this domain. Add a TXT record _appwrite.shop.example.com with the value holder, then verify the domain again.';

    /**
     * @var array<string, string|false>
     */
    private array $env = [];

    private RuleStore $store;

    private Database $dbForPlatform;

    private MockPublisher $certificatesQueue;

    /**
     * @var list<object>
     */
    private array $dispatched = [];

    private ?Document $responded = null;

    protected function setUp(): void
    {
        foreach (['_APP_DNS', '_APP_DOMAIN_TARGET_CAA', '_APP_DOMAIN_TARGET_CNAME', '_APP_DOMAIN_TARGET_A', '_APP_DOMAIN_TARGET_AAAA', '_APP_DOMAIN_SITES', '_APP_DOMAIN_FUNCTIONS', '_APP_DOMAIN_FUNCTIONS_FALLBACK'] as $key) {
            $this->env[$key] = \getenv($key);
            \putenv($key);
        }

        \putenv('_APP_DNS=1.1.1.1');
        \putenv('_APP_DOMAIN_TARGET_CNAME=' . self::TARGET);

        ZoneValidator::$zone = [self::DOMAIN => [Record::TYPE_CNAME => [self::TARGET]]];
        ZoneValidator::$unresolvable = [];

        $this->store = new RuleStore();
        $this->dbForPlatform = $this->store->wire($this->createStub(Database::class));
        $this->certificatesQueue = new MockPublisher();

        $this->store->put('rules', new Document([
            '$id' => self::RULE,
            'domain' => self::DOMAIN,
            'projectId' => self::PROJECT,
            'projectInternalId' => '9',
            'type' => 'api',
            'status' => RULE_STATUS_CREATED,
            'owner' => '',
            'deploymentId' => 'deployment1',
            'certificateId' => '',
        ]));
    }

    protected function tearDown(): void
    {
        foreach ($this->env as $key => $value) {
            \putenv($value === false ? $key : $key . '=' . $value);
        }

        ZoneValidator::$zone = [];
        ZoneValidator::$unresolvable = [];
    }

    public function testAContestDuringTheCheckFailsVerificationWithTheOwnershipRecord(): void
    {
        $this->store->interleaved[] = fn (RuleStore $store) => (new ExposedAction(ZoneValidator::class))->exposeMarkContested($store->get('rules', self::RULE), $this->dbForPlatform, new Authorization());

        try {
            $this->update();
            $this->fail('A rule contested while it was checked must not verify');
        } catch (Exception $err) {
            $this->assertSame(Exception::RULE_VERIFICATION_FAILED, $err->getType());
            $this->assertSame(self::CONTEST_MESSAGE, $err->getMessage());
        }

        $rule = $this->store->get('rules', self::RULE);
        $this->assertSame(RULE_STATUS_CREATED, $rule->getAttribute('status'));
        $this->assertTrue(Action::isContested($rule));
        $this->assertSame(0, $this->certificatesQueue->getQueueSize(new Queue(self::CERTIFICATES_QUEUE)));
    }

    public function testARuleMovedOnDuringTheCheckIsReturnedAsStored(): void
    {
        $this->store->interleaved[] = fn (RuleStore $store) => $store->touch('rules', self::RULE, ['status' => RULE_STATUS_CERTIFICATE_GENERATING]);

        $this->update();

        $this->assertSame(RULE_STATUS_CERTIFICATE_GENERATING, $this->responded?->getAttribute('status'));
        $this->assertCount(1, $this->dispatched, 'The checks stored on the rule changed it, so its update is announced');
        $this->assertInstanceOf(RuleUpdated::class, $this->dispatched[0]);
        $this->assertSame(0, $this->certificatesQueue->getQueueSize(new Queue(self::CERTIFICATES_QUEUE)), 'A rule another writer moved on is not queued again');
    }

    public function testABenignWriteDuringTheCheckStillVerifiesTheRule(): void
    {
        $this->store->interleaved[] = fn (RuleStore $store) => $store->touch('rules', self::RULE, ['deploymentId' => 'deployment2']);

        $this->update();

        $rule = $this->store->get('rules', self::RULE);
        $this->assertSame(RULE_STATUS_CERTIFICATE_GENERATING, $rule->getAttribute('status'));
        $this->assertSame('deployment2', $rule->getAttribute('deploymentId'));
        $this->assertSame(1, $this->certificatesQueue->getQueueSize(new Queue(self::CERTIFICATES_QUEUE)));
    }

    private function update(): void
    {
        $response = $this->createStub(Response::class);
        $response->method('dynamic')->willReturnCallback(function (Document $document): void {
            $this->responded = $document;
        });

        $bus = $this->createStub(Bus::class);
        $bus->method('dispatch')->willReturnCallback(function (object $event): void {
            $this->dispatched[] = $event;
        });

        (new Update(ZoneValidator::class))->action(
            self::RULE,
            $response,
            new CertificatePublisher($this->certificatesQueue, new Queue(self::CERTIFICATES_QUEUE)),
            $this->createStub(Event::class),
            new Document(['$id' => self::PROJECT, '$sequence' => '9']),
            $this->dbForPlatform,
            new Authorization(),
            $bus,
        );
    }
}
