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
        $this->dbForPlatform->getDocument('rules', $held->getId());

        $err = $this->refusedClaim();

        $this->assertSame(Exception::RULE_CLAIM_REQUIRED, $err->getType());
        $this->assertSame(self::CLAIM_MESSAGE, $err->getMessage());

        $held = $this->store->get('rules', $held->getId());
        $this->assertSame(RULE_STATUS_CREATED, $held->getAttribute('status'), 'A contested rule waits for its proof in created');

        $marker = $this->store->get('ruleRecords', $this->markerId($held));
        $this->assertSame(Action::OWNERSHIP_TYPE, $marker->getAttribute('type'));
        $this->assertSame(self::DOMAIN, $marker->getAttribute('name'));
        $this->assertSame(self::HOLDER, $marker->getAttribute('expected'));
        $this->assertSame(Action::RECORD_STATUS_MISSING, $marker->getAttribute('status'));
        $this->assertSame(self::CONTEST_MESSAGE, $marker->getAttribute('message'));
        $this->assertTrue($marker->getAttribute('required'));
        $this->assertTrue(Action::isContested($held));
        $this->assertTrue(Action::isContested($this->dbForPlatform->getDocument('rules', $held->getId())), 'A rule cached before the contest must not be read without its marker');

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
        $this->assertSame(Action::RECORD_STATUS_VERIFIED, $proof->getAttribute('status'));
        $this->assertFalse($proof->getAttribute('required'));
        $this->assertSame('', $proof->getAttribute('message'));
        $this->assertFalse(Action::isContested($this->store->get('rules', $held->getId())));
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
            $this->mark($held, ['status' => Action::RECORD_STATUS_VERIFIED, 'required' => false, 'message' => '']);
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
        $this->assertTrue(Action::isContested($rule));
    }

    public function testUnsavedRuleIsNeverContested(): void
    {
        $marker = ['type' => Action::OWNERSHIP_TYPE, 'required' => true];

        $unsaved = $this->rule(self::HOLDER)->setAttribute('records', [$marker]);
        $stored = $this->rule(self::HOLDER)->setAttribute('$sequence', '9')->setAttribute('records', [$marker]);

        $this->assertFalse(Action::isContested($unsaved));
        $this->assertTrue(Action::isContested($stored));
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

    public function testPromotionReadBeforeAContestCannotVerifyTheRule(): void
    {
        $held = $this->hold(self::HOLDER, RULE_STATUS_CERTIFICATE_GENERATING);
        $read = $this->store->get('rules', $held->getId());
        $promoted = new Document();
        $this->store->beforeRecord[] = function () use ($read, &$promoted): void {
            $promoted = $this->action()->exposeTransitionRule($read, RULE_STATUS_CERTIFICATE_GENERATING, new Document(['status' => RULE_STATUS_VERIFIED]), $this->dbForPlatform, new Authorization());
        };

        $this->refusedClaim();

        $this->assertNull($promoted, 'A promotion landing as the contest is written must not verify the rule');
        $stored = $this->store->get('rules', $held->getId());
        $this->assertSame(RULE_STATUS_CREATED, $stored->getAttribute('status'));
        $this->assertTrue(Action::isContested($stored), 'The holder must still prove its domain');
    }

    public function testDemotionIsRetriedAfterABenignWrite(): void
    {
        $held = $this->hold(self::HOLDER, RULE_STATUS_CERTIFICATE_GENERATING);
        $this->store->interleaved[] = fn (RuleStore $store) => $store->touch('rules', $held->getId(), ['deploymentId' => 'deployment2']);

        $this->refusedClaim();

        $held = $this->store->get('rules', $held->getId());
        $this->assertSame(RULE_STATUS_CREATED, $held->getAttribute('status'));
        $this->assertSame('deployment2', $held->getAttribute('deploymentId'));
        $this->assertTrue(Action::isContested($held));
    }

    public function testDemotionLandsAfterTwoInterleavedWrites(): void
    {
        $held = $this->hold(self::HOLDER, RULE_STATUS_CERTIFICATE_GENERATING);
        $this->store->interleaved[] = fn (RuleStore $store) => $store->touch('rules', $held->getId(), ['deploymentId' => 'deployment2']);
        $this->store->interleaved[] = fn (RuleStore $store) => $store->touch('rules', $held->getId(), ['deploymentId' => 'deployment3']);

        $this->refusedClaim();

        $held = $this->store->get('rules', $held->getId());
        $this->assertSame(RULE_STATUS_CREATED, $held->getAttribute('status'), 'A demotion that met two benign writes must still land');
        $this->assertSame('deployment3', $held->getAttribute('deploymentId'));
        $this->assertTrue(Action::isContested($held));
    }

    public function testDemotionUnderConstantWritesStillMovesTheRule(): void
    {
        $held = $this->hold(self::HOLDER, RULE_STATUS_CERTIFICATE_GENERATING);
        for ($write = 0; $write < 50; $write++) {
            $this->store->interleaved[] = fn (RuleStore $store) => $store->touch('rules', $held->getId(), ['deploymentId' => 'deployment' . $write]);
        }

        $this->refusedClaim();

        $stored = $this->store->get('rules', $held->getId());
        $this->assertSame(RULE_STATUS_CERTIFICATE_GENERATING, $stored->getAttribute('status'));
        $this->assertTrue(Action::isContested($stored), 'A rule the demotion could not reach keeps its marker');

        $ruleUpdates = \array_values(\array_filter($this->store->updates, fn (array $update) => $update['collection'] === 'rules'));
        $this->assertSame([], \end($ruleUpdates)['attributes'], 'Out of attempts, only the update time moves, so an earlier promotion conflicts');
    }

    public function testDemotionOfARuleReadWithoutAnUpdateTimeStaysConditional(): void
    {
        $held = $this->hold(self::HOLDER, RULE_STATUS_CERTIFICATE_GENERATING);
        $read = $this->store->get('rules', $held->getId());
        $read->removeAttribute('$updatedAt');
        $this->store->interleaved[] = fn (RuleStore $store) => $store->touch('rules', $held->getId(), ['status' => RULE_STATUS_VERIFIED]);

        $this->action()->exposeMarkContested($read, $this->dbForPlatform, new Authorization());

        $this->assertSame(RULE_STATUS_VERIFIED, $this->store->get('rules', $held->getId())->getAttribute('status'), 'A demotion must not overwrite a rule that verified meanwhile');
        $this->assertTrue($this->store->get('ruleRecords', $this->markerId($held))->isEmpty());
    }

    /**
     * @return \Iterator<string, array{string, string, bool, bool}> Holder status, owner, a stored proof, a published proof
     */
    public static function uncontestableHolders(): \Iterator
    {
        yield 'verified rule' => [RULE_STATUS_VERIFIED, '', false, false];
        yield 'appwrite owned rule' => [RULE_STATUS_CERTIFICATE_GENERATING, RULE_OWNER_APPWRITE, false, false];
        yield 'stored proof' => [RULE_STATUS_CERTIFICATE_GENERATING, '', true, false];
        yield 'published proof' => [RULE_STATUS_CERTIFICATE_GENERATING, '', false, true];
    }

    #[DataProvider('uncontestableHolders')]
    public function testMarkingAnUncontestableHolderDirectlyChangesNothing(string $status, string $owner, bool $stored, bool $published): void
    {
        $held = $this->hold(self::HOLDER, $status, owner: $owner);
        if ($stored) {
            $this->mark($held, ['status' => Action::RECORD_STATUS_VERIFIED, 'required' => false, 'message' => '']);
        }
        if ($published) {
            ZoneValidator::$zone[self::PROOF] = [Record::TYPE_TXT => [self::HOLDER]];
        }
        $before = $this->store->get('rules', $held->getId());

        $this->action()->exposeMarkContested($held, $this->dbForPlatform, new Authorization());

        $this->assertSame($before->getArrayCopy(), $this->store->get('rules', $held->getId())->getArrayCopy());
        $this->assertSame([], $this->store->updates);
    }

    public function testMarkingAHolderReadBeforeItsProofWasStoredChangesNothing(): void
    {
        $held = $this->hold(self::HOLDER, RULE_STATUS_CERTIFICATE_GENERATING);
        $read = $this->store->get('rules', $held->getId());
        $this->assertSame([], $read->getAttribute('records'));

        $this->mark($held, ['status' => Action::RECORD_STATUS_VERIFIED, 'required' => false, 'message' => '']);
        $before = $this->store->get('rules', $held->getId());

        $this->action()->exposeMarkContested($read, $this->dbForPlatform, new Authorization());

        $this->assertSame($before->getArrayCopy(), $this->store->get('rules', $held->getId())->getArrayCopy(), 'A proof stored after the rule was read still keeps the rule uncontested');
        $this->assertSame([], $this->store->updates);
    }

    public function testMarkingAHolderWhoseProofCannotBeResolvedContestsIt(): void
    {
        ZoneValidator::$zone[self::PROOF] = [Record::TYPE_TXT => [self::HOLDER]];
        ZoneValidator::$unresolvable = [Record::TYPE_TXT];
        $held = $this->hold(self::HOLDER, RULE_STATUS_CERTIFICATE_GENERATING);

        $this->action()->exposeMarkContested($held, $this->dbForPlatform, new Authorization());

        $held = $this->store->get('rules', $held->getId());
        $this->assertSame(RULE_STATUS_CREATED, $held->getAttribute('status'));
        $this->assertTrue(Action::isContested($held));
    }

    /**
     * @return \Iterator<string, array{string, string}> Owner of the held rule, platform sites domain
     */
    public static function appwriteHolders(): \Iterator
    {
        yield 'appwrite owned rule' => [RULE_OWNER_APPWRITE, ''];
        yield 'platform domain' => ['', 'example.com'];
    }

    #[DataProvider('appwriteHolders')]
    public function testClaimOnAnAppwriteDomainIsRefusedAsExisting(string $owner, string $sites): void
    {
        \putenv('_APP_DOMAIN_SITES=' . $sites);
        $held = $this->hold(self::HOLDER, RULE_STATUS_CERTIFICATE_GENERATING, owner: $owner);

        $err = $this->refusedClaim();

        $this->assertSame(Exception::RULE_ALREADY_EXISTS, $err->getType());
        $this->assertSame(RULE_STATUS_CERTIFICATE_GENERATING, $this->store->get('rules', $held->getId())->getAttribute('status'));
        $this->assertTrue($this->store->get('ruleRecords', $this->markerId($held))->isEmpty());
    }

    /**
     * Appwrite's rules belong to the console project, which is never stored in the projects
     * collection, so a claim must not read the rule as orphaned, with or without a proof.
     */
    #[DataProvider('consoleClaims')]
    public function testClaimOnAConsoleRuleIsRefusedAsExisting(bool $proven): void
    {
        if ($proven) {
            ZoneValidator::$zone[self::PROOF] = [Record::TYPE_TXT => [self::CLAIMANT]];
        }

        $held = $this->store->put('rules', new Document([
            '$id' => 'consoleRule',
            'domain' => self::DOMAIN,
            'projectId' => 'console',
            'projectInternalId' => '',
            'type' => 'api',
            'status' => RULE_STATUS_VERIFIED,
            'owner' => '',
            'certificateId' => 'consoleCertificate',
        ]));

        $err = $this->refusedClaim();

        $this->assertSame(Exception::RULE_ALREADY_EXISTS, $err->getType());
        $this->assertSame([], $this->store->deleted);
        $this->assertFalse($this->store->get('rules', $held->getId())->isEmpty());
    }

    /**
     * @return \Iterator<string, array{bool}>
     */
    public static function consoleClaims(): \Iterator
    {
        yield 'without ownership proof' => [false];
        yield 'with ownership proof' => [true];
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
    private function hold(string $holder, string $status, string $certificateId = '', string $owner = ''): Document
    {
        $this->store->put('projects', new Document(['$id' => $holder]));

        return $this->store->put('rules', new Document([
            '$id' => $holder . 'Rule',
            'domain' => self::DOMAIN,
            'projectId' => $holder,
            'projectInternalId' => '9',
            'type' => 'api',
            'status' => $status,
            'owner' => $owner,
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
            'status' => Action::RECORD_STATUS_MISSING,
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
