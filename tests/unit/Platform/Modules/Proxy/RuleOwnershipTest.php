<?php

declare(strict_types=1);

namespace Tests\Unit\Platform\Modules\Proxy;

use Appwrite\Extend\Exception;
use Appwrite\Platform\Modules\Proxy\Action;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use Utopia\Bus\Bus;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Validator\Authorization;
use Utopia\DNS\Message\Record;

final class RuleOwnershipTest extends TestCase
{
    private const string DOMAIN = 'shop.example.com';

    private const string PROOF = '_appwrite.shop.example.com';

    private const string TARGET = 'fra.cloud.appwrite.io';

    private const string HOLDER = 'holder';

    private const string CLAIMANT = 'shop';

    private const string CLAIM_MESSAGE = 'Domain is already used by another project. Add a TXT record _appwrite.shop.example.com with the value shop, to claim the domain.';

    private const string CONTEST_MESSAGE = 'Another project tried to add this domain. Add a TXT record _appwrite.shop.example.com with the value holder, then verify the domain again.';

    /**
     * @var array<string, string|false>
     */
    private array $env = [];

    private RuleStore $store;

    private Database $dbForPlatform;

    protected function setUp(): void
    {
        foreach (['_APP_DNS', '_APP_DOMAIN_TARGET_CAA', '_APP_DOMAIN_TARGET_CNAME', '_APP_DOMAIN_TARGET_A', '_APP_DOMAIN_TARGET_AAAA', '_APP_DOMAIN_SITES'] as $key) {
            $this->env[$key] = \getenv($key);
            \putenv($key);
        }

        \putenv('_APP_DNS=1.1.1.1');
        \putenv('_APP_DOMAIN_TARGET_CNAME=' . self::TARGET);

        ZoneValidator::$zone = [self::DOMAIN => [Record::TYPE_CNAME => [self::TARGET]]];
        ZoneValidator::$unresolvable = [];

        $this->store = new RuleStore();
        $this->dbForPlatform = $this->store->wire($this->createStub(Database::class));
    }

    protected function tearDown(): void
    {
        foreach ($this->env as $key => $value) {
            \putenv($value === false ? $key : $key . '=' . $value);
        }

        ZoneValidator::$zone = [];
        ZoneValidator::$unresolvable = [];
    }

    public function testDomainWithoutOwnershipProofVerifiesByItsTargetAlone(): void
    {
        $this->expectNotToPerformAssertions();

        $this->verify($this->rule(self::CLAIMANT));
    }

    public function testOwnershipProofOfTheClaimingProjectVerifies(): void
    {
        $this->expectNotToPerformAssertions();

        ZoneValidator::$zone[self::PROOF] = [Record::TYPE_TXT => [self::CLAIMANT]];

        $this->verify($this->rule(self::CLAIMANT));
    }

    public function testOwnershipProofOfAnotherProjectFailsVerification(): void
    {
        ZoneValidator::$zone[self::PROOF] = [Record::TYPE_TXT => [self::CLAIMANT]];

        try {
            $this->verify($this->rule('squatter'));
            $this->fail('A hostname proven to belong to another project must not verify');
        } catch (Exception $err) {
            $this->assertSame(Exception::RULE_VERIFICATION_FAILED, $err->getType());
        }
    }

    public function testOwnershipProofClaimsADomainHeldByALiveProject(): void
    {
        ZoneValidator::$zone[self::PROOF] = [Record::TYPE_TXT => [self::CLAIMANT]];
        $this->hold('squatter', RULE_STATUS_CERTIFICATE_GENERATING);

        $rule = $this->action()->exposeCreateRule($this->rule(self::CLAIMANT), $this->dbForPlatform, new Authorization(), $this->createStub(Bus::class));

        $this->assertSame(['squatterRule'], $this->store->deleted);
        $this->assertSame(self::CLAIMANT, $rule->getAttribute('projectId'));
    }

    public function testClaimingADomainDeletesTheReleasedRulesCertificate(): void
    {
        ZoneValidator::$zone[self::PROOF] = [Record::TYPE_TXT => [self::CLAIMANT]];
        $this->hold('squatter', RULE_STATUS_CERTIFICATE_GENERATING, certificateId: 'squatterCertificate');

        $this->action()->exposeCreateRule($this->rule(self::CLAIMANT), $this->dbForPlatform, new Authorization(), $this->createStub(Bus::class));

        $this->assertSame(['squatterRule', 'squatterCertificate'], $this->store->deleted);
    }

    public function testDomainHeldByALiveProjectStaysWithoutOwnershipProof(): void
    {
        $this->hold('squatter', RULE_STATUS_CERTIFICATE_GENERATING);

        $err = $this->refusedClaim();

        $this->assertSame(Exception::RULE_CLAIM_REQUIRED, $err->getType());
        $this->assertSame(409, $err->getCode());
        $this->assertSame(self::CLAIM_MESSAGE, $err->getMessage());
        $this->assertSame([], $this->store->deleted);
    }

    public function testDomainHeldByTheClaimingProjectIsNotReplaced(): void
    {
        ZoneValidator::$zone[self::PROOF] = [Record::TYPE_TXT => [self::CLAIMANT]];
        $this->hold(self::CLAIMANT, RULE_STATUS_CERTIFICATE_GENERATING);

        $err = $this->refusedClaim();

        $this->assertSame(Exception::RULE_ALREADY_EXISTS, $err->getType(), 'A project proving the domain is its own must not replace the rule it already has for it');
        $this->assertSame([], $this->store->deleted);
    }

    public function testUnresolvableOwnershipProofFailsVerification(): void
    {
        ZoneValidator::$zone[self::PROOF] = [Record::TYPE_TXT => [self::CLAIMANT]];
        ZoneValidator::$unresolvable = [Record::TYPE_TXT];

        try {
            $this->verify($this->rule('squatter'));
            $this->fail('A proof that cannot be resolved must not be read as a domain nobody claimed');
        } catch (Exception $err) {
            $this->assertSame(Exception::RULE_VERIFICATION_FAILED, $err->getType());
        }
    }

    public function testUnresolvableOwnershipProofDoesNotClaimAHeldDomain(): void
    {
        ZoneValidator::$zone[self::PROOF] = [Record::TYPE_TXT => [self::CLAIMANT]];
        ZoneValidator::$unresolvable = [Record::TYPE_TXT];
        $this->hold('squatter', RULE_STATUS_CERTIFICATE_GENERATING);

        $err = $this->refusedClaim();

        $this->assertSame(Exception::RULE_CLAIM_REQUIRED, $err->getType(), 'A domain held by a live project must stay put while its owner cannot be heard from');
        $this->assertSame([], $this->store->deleted);
    }

    /**
     * @return \Iterator<string, array{string}>
     */
    public static function unverifiedStatuses(): \Iterator
    {
        yield 'created' => [RULE_STATUS_CREATED];
        yield 'verifying' => [RULE_STATUS_CERTIFICATE_GENERATING];
        yield 'unverified' => [RULE_STATUS_CERTIFICATE_GENERATION_FAILED];
    }

    #[DataProvider('unverifiedStatuses')]
    public function testRefusedClaimMakesAnUnprovenHolderProveTheDomain(string $status): void
    {
        $held = $this->hold(self::HOLDER, $status);

        $err = $this->refusedClaim();

        $this->assertSame(Exception::RULE_CLAIM_REQUIRED, $err->getType());
        $this->assertSame(self::CLAIM_MESSAGE, $err->getMessage());

        $held = $this->store->get('rules', $held->getId());
        $this->assertSame(RULE_STATUS_CREATED, $held->getAttribute('status'), 'A contested rule waits for its proof in created');

        $marker = $this->store->get('ruleRecords', $this->markerId($held));
        $this->assertSame(Action::OWNERSHIP_TYPE, $marker->getAttribute('type'));
        $this->assertSame(self::DOMAIN, $marker->getAttribute('name'));
        $this->assertSame(self::HOLDER, $marker->getAttribute('expected'));
        $this->assertSame('missing', $marker->getAttribute('status'));
        $this->assertSame(self::CONTEST_MESSAGE, $marker->getAttribute('message'));
        $this->assertTrue($marker->getAttribute('required'));
        $this->assertTrue($this->action()->isContested($held));

        try {
            $this->verify($held);
            $this->fail('A contested rule must not verify on its CNAME alone');
        } catch (Exception $err) {
            $this->assertSame(Exception::RULE_VERIFICATION_FAILED, $err->getType());
            $this->assertSame(self::CONTEST_MESSAGE, $err->getMessage());
        }
    }

    public function testUncontestedStoredRuleVerifiesOnItsTargetAlone(): void
    {
        $held = $this->hold(self::HOLDER, RULE_STATUS_CREATED);

        $this->verify($held);

        $this->assertSame(['CNAME'], $this->typesOf($held));
    }

    public function testVerifiedRuleRenewsOnItsTargetAlone(): void
    {
        $held = $this->hold(self::HOLDER, RULE_STATUS_VERIFIED);
        $this->mark($held);
        $held = $this->store->get('rules', $held->getId());

        $this->verify($held);

        $this->assertSame(['CNAME'], $this->typesOf($held));
    }

    public function testContestedHolderWithTheProofVerifies(): void
    {
        ZoneValidator::$zone[self::PROOF] = [Record::TYPE_TXT => [self::HOLDER]];
        $held = $this->hold(self::HOLDER, RULE_STATUS_CREATED);
        $this->mark($held);
        $held = $this->store->get('rules', $held->getId());

        $this->verify($held);

        $this->assertSame(['CNAME', Action::OWNERSHIP_TYPE], $this->typesOf($held));
        $this->action()->exposeUpdateRecords($held, $this->dbForPlatform);

        $proof = $this->store->get('ruleRecords', $this->markerId($held));
        $this->assertSame('verified', $proof->getAttribute('status'));
        $this->assertFalse($proof->getAttribute('required'));
        $this->assertSame('', $proof->getAttribute('message'));
        $this->assertFalse($this->action()->isContested($this->store->get('rules', $held->getId())));
    }

    /**
     * @return \Iterator<string, array{string, bool, bool}> Holder status, a stored proof, a published proof
     */
    public static function provenHolders(): \Iterator
    {
        yield 'stored proof' => [RULE_STATUS_CERTIFICATE_GENERATING, true, false];
        yield 'published proof' => [RULE_STATUS_CERTIFICATE_GENERATING, false, true];
        yield 'verified rule' => [RULE_STATUS_VERIFIED, false, false];
    }

    #[DataProvider('provenHolders')]
    public function testRefusedClaimLeavesAProvenHolderUntouched(string $status, bool $stored, bool $published): void
    {
        $held = $this->hold(self::HOLDER, $status);
        if ($stored) {
            $this->mark($held, ['status' => 'verified', 'required' => false, 'message' => '']);
        }
        if ($published) {
            ZoneValidator::$zone[self::PROOF] = [Record::TYPE_TXT => [self::HOLDER]];
        }
        $before = $this->store->get('rules', $held->getId());

        $err = $this->refusedClaim();

        $this->assertSame(Exception::RULE_CLAIM_REQUIRED, $err->getType());
        $after = $this->store->get('rules', $held->getId());
        $this->assertSame($before->getArrayCopy(), $after->getArrayCopy(), 'A holder that proved its domain is neither marked nor demoted');
        $this->assertSame([], $this->store->updates);
    }

    /**
     * @return \Iterator<string, array{bool}>
     */
    public static function contests(): \Iterator
    {
        yield 'uncontested' => [false];
        yield 'contested' => [true];
    }

    #[DataProvider('contests')]
    public function testOwnershipProofNeverStandsInForAMissingTarget(bool $contested): void
    {
        ZoneValidator::$zone = [self::PROOF => [Record::TYPE_TXT => [self::HOLDER]]];
        $held = $this->hold(self::HOLDER, RULE_STATUS_CREATED);
        if ($contested) {
            $this->mark($held);
        }
        $held = $this->store->get('rules', $held->getId());

        try {
            $this->verify($held);
            $this->fail('A domain that does not point here must not verify on its ownership proof');
        } catch (Exception $err) {
            $this->assertSame(Exception::RULE_VERIFICATION_FAILED, $err->getType());
            $this->assertNotSame(self::CONTEST_MESSAGE, $err->getMessage());
        }

        $this->assertSame(['CNAME'], $this->typesOf($held));
    }

    public function testUpdateRecordsKeepsARequiredOwnershipRecord(): void
    {
        $held = $this->hold(self::HOLDER, RULE_STATUS_CREATED);
        $this->mark($held);
        $this->store->put('ruleRecords', new Document([
            '$id' => \md5($held->getSequence() . ':A'),
            'ruleInternalId' => $held->getSequence(),
            'type' => 'A',
            'required' => false,
        ]));

        $checked = $this->store->get('rules', $held->getId());
        $checked->setAttribute('records', [[
            'type' => 'CNAME',
            'name' => self::DOMAIN,
            'expected' => self::TARGET,
            'current' => [self::TARGET],
            'regions' => [],
            'status' => 'verified',
            'message' => '',
            'required' => false,
        ]]);

        $rule = $this->action()->exposeUpdateRecords($checked, $this->dbForPlatform);

        $types = \array_map(fn (Document $record) => $record->getAttribute('type'), $rule->getAttribute('records', []));
        \sort($types);
        $this->assertSame(['CNAME', Action::OWNERSHIP_TYPE], $types, 'A check that started before the contest keeps the marker and drops only stale rows');
        $this->assertTrue($this->action()->isContested($rule));
    }

    public function testUnsavedRuleIsNeverContested(): void
    {
        $marker = ['type' => Action::OWNERSHIP_TYPE, 'required' => true];

        $unsaved = $this->rule(self::HOLDER)->setAttribute('records', [$marker]);
        $stored = $this->rule(self::HOLDER)->setAttribute('$sequence', '9')->setAttribute('records', [$marker]);

        $this->assertFalse($this->action()->isContested($unsaved));
        $this->assertTrue($this->action()->isContested($stored));
    }

    public function testDemotionThatMeetsAVerificationLeavesTheHolderUnmarked(): void
    {
        $held = $this->hold(self::HOLDER, RULE_STATUS_CERTIFICATE_GENERATING);
        $this->store->interleaved[] = fn (RuleStore $store) => $store->touch('rules', $held->getId(), ['status' => RULE_STATUS_VERIFIED]);

        $err = $this->refusedClaim();

        $this->assertSame(Exception::RULE_CLAIM_REQUIRED, $err->getType());
        $this->assertSame(RULE_STATUS_VERIFIED, $this->store->get('rules', $held->getId())->getAttribute('status'));
        $this->assertTrue($this->store->get('ruleRecords', $this->markerId($held))->isEmpty(), 'A rule that verified first keeps no contest');
    }

    public function testDemotionIsRetriedAfterABenignWrite(): void
    {
        $held = $this->hold(self::HOLDER, RULE_STATUS_CERTIFICATE_GENERATING);
        $this->store->interleaved[] = fn (RuleStore $store) => $store->touch('rules', $held->getId(), ['deploymentId' => 'deployment2']);

        $this->refusedClaim();

        $held = $this->store->get('rules', $held->getId());
        $this->assertSame(RULE_STATUS_CREATED, $held->getAttribute('status'));
        $this->assertSame('deployment2', $held->getAttribute('deploymentId'));
        $this->assertTrue($this->action()->isContested($held));
    }

    private function action(): ExposedAction
    {
        return new ExposedAction(ZoneValidator::class);
    }

    private function verify(Document $rule): void
    {
        $this->action()->exposeVerifyRule($rule, $this->dbForPlatform, new Authorization());
    }

    private function refusedClaim(): Exception
    {
        try {
            $this->action()->exposeCreateRule($this->rule(self::CLAIMANT), $this->dbForPlatform, new Authorization(), $this->createStub(Bus::class));
        } catch (Exception $err) {
            return $err;
        }

        $this->fail('A hostname held by a live project must not be claimed without proof');
    }

    private function rule(string $projectId): Document
    {
        return new Document([
            '$id' => 'rule1',
            'domain' => self::DOMAIN,
            'projectId' => $projectId,
            'projectInternalId' => '1',
            'type' => 'api',
        ]);
    }

    /**
     * A live project's stored rule for the domain
     */
    private function hold(string $holder, string $status, string $certificateId = ''): Document
    {
        $this->store->put('projects', new Document(['$id' => $holder]));

        return $this->store->put('rules', new Document([
            '$id' => $holder . 'Rule',
            'domain' => self::DOMAIN,
            'projectId' => $holder,
            'projectInternalId' => '9',
            'type' => 'api',
            'status' => $status,
            'owner' => '',
            'deploymentId' => 'deployment1',
            'certificateId' => $certificateId,
        ]));
    }

    /**
     * Store the ownership record of a rule another project contested
     *
     * @param array<string, mixed> $attributes
     */
    private function mark(Document $rule, array $attributes = []): void
    {
        $this->store->put('ruleRecords', new Document([
            '$id' => $this->markerId($rule),
            'projectInternalId' => $rule->getAttribute('projectInternalId'),
            'ruleInternalId' => $rule->getSequence(),
            'ruleId' => $rule->getId(),
            'type' => Action::OWNERSHIP_TYPE,
            'name' => self::DOMAIN,
            'expected' => $rule->getAttribute('projectId'),
            'current' => [],
            'regions' => [],
            'status' => 'missing',
            'message' => self::CONTEST_MESSAGE,
            'required' => true,
            ...$attributes,
        ]));
    }

    private function markerId(Document $rule): string
    {
        return \md5($rule->getSequence() . ':' . Action::OWNERSHIP_TYPE);
    }

    /**
     * @return list<string> Record types verifyRule() left on the rule
     */
    private function typesOf(Document $rule): array
    {
        return \array_column($rule->getAttribute('records', []), 'type');
    }
}
