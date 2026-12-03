<?php

namespace Appwrite\Platform\Modules\Proxy;

use Appwrite\Bus\Events\RuleCreated;
use Appwrite\Bus\Events\RuleDeleted;
use Appwrite\Extend\Exception;
use Appwrite\Network\Validator\DNS as ValidatorDNS;
use Appwrite\Platform\Action as PlatformAction;
use Appwrite\Utopia\Database\Validator\CustomId;
use Swoole\Coroutine;
use Swoole\Coroutine\WaitGroup;
use Utopia\Bus\Bus;
use Utopia\Database\Database;
use Utopia\Database\DateTime;
use Utopia\Database\Document;
use Utopia\Database\Exception\Conflict;
use Utopia\Database\Exception\Duplicate;
use Utopia\Database\Query;
use Utopia\Database\Validator\Authorization;
use Utopia\DNS\Message\Record;
use Utopia\Domains\Domain;
use Utopia\Span\Span;
use Utopia\System\System;
use Utopia\Validator\Domain as ValidatorDomain;
use Utopia\Validator\IP;

class Action extends PlatformAction
{
    /**
     * Prefix of the DNS name holding a domain's ownership proof, a TXT record
     * naming the project the domain's owner assigned it to
     */
    public const string OWNERSHIP_PREFIX = '_appwrite.';

    /**
     * Type of the ruleRecords row holding a rule's ownership proof. Its name is the
     * bare domain, as the record name OWNERSHIP_PREFIX adds may not fit the row.
     */
    public const string OWNERSHIP_TYPE = 'TXT';

    public function __construct(protected string $dnsValidatorClass = ValidatorDNS::class)
    {
    }

    protected function createRule(Document $rule, Database $dbForPlatform, Authorization $authorization, Bus $bus): Document
    {
        // The checks verifyRule() left on the rule are stored once the rule exists
        $records = $rule->getAttribute('records', []);

        try {
            return $this->created($authorization->skip(fn () => $dbForPlatform->createDocument('rules', $rule)), $records, $dbForPlatform, $authorization, $bus);
        } catch (Duplicate) {
            if (!$this->releaseDomain($rule, $dbForPlatform, $authorization, $bus)) {
                throw new Exception(Exception::RULE_ALREADY_EXISTS);
            }
        }

        try {
            return $this->created($authorization->skip(fn () => $dbForPlatform->createDocument('rules', $rule)), $records, $dbForPlatform, $authorization, $bus);
        } catch (Duplicate) {
            throw new Exception(Exception::RULE_ALREADY_EXISTS);
        }
    }

    /**
     * @param array<array<string, mixed>> $records Checks from verifyRule(), stored with the new rule
     */
    private function created(Document $rule, array $records, Database $dbForPlatform, Authorization $authorization, Bus $bus): Document
    {
        if (!empty($records)) {
            $rule->setAttribute('records', $records);
            $rule = $authorization->skip(fn () => $this->updateRecords($rule, $dbForPlatform));
        }

        $bus->dispatch(new RuleCreated($rule->getArrayCopy()));

        return $rule;
    }

    /**
     * Store the DNS record checks verifyRule() left on a rule, one ruleRecords row per record type
     *
     * A row is updated in place, so its update time is the last check. Rows for record types
     * no longer checked, such as a CAA target that was unset, are removed.
     *
     * @param Document $rule Stored rule carrying the checks from verifyRule()
     * @return Document The rule read again, with the checks just stored
     */
    protected function updateRecords(Document $rule, Database $dbForPlatform): Document
    {
        $existing = [];
        $stale = [];
        foreach ($dbForPlatform->find('ruleRecords', [
            Query::equal('ruleInternalId', [$rule->getSequence()]),
            Query::limit(APP_LIMIT_SUBQUERY),
        ]) as $record) {
            $existing[$record->getId()] = true;

            // A check that started before another project contested the domain does not clear the contest
            if (!$this->isContestMarker($record)) {
                $stale[$record->getId()] = true;
            }
        }

        // A check that finds DNS unchanged writes nothing, so the update time is set on every check
        $checkedAt = DateTime::now();

        foreach ($rule->getAttribute('records', []) as $record) {
            $recordId = \md5($rule->getSequence() . ':' . $record['type']);
            $check = [
                '$updatedAt' => $checkedAt,
                'name' => $record['name'],
                'expected' => $record['expected'],
                'current' => $record['current'],
                'regions' => $record['regions'] ?? [],
                'status' => $record['status'],
                'message' => $record['message'],
                'required' => $record['required'],
            ];

            if (isset($existing[$recordId])) {
                unset($stale[$recordId]);
                $dbForPlatform->updateDocument('ruleRecords', $recordId, new Document($check));
                continue;
            }

            try {
                $dbForPlatform->createDocument('ruleRecords', new Document([
                    '$id' => $recordId,
                    '$permissions' => [],
                    'projectInternalId' => $rule->getAttribute('projectInternalId', ''),
                    'ruleInternalId' => $rule->getSequence(),
                    'ruleId' => $rule->getId(),
                    'type' => $record['type'],
                    ...$check,
                ]));
            } catch (Duplicate) {
                // A concurrent check stored it first
                $dbForPlatform->updateDocument('ruleRecords', $recordId, new Document($check));
            }
        }

        foreach (\array_keys($stale) as $recordId) {
            $dbForPlatform->deleteDocument('ruleRecords', $recordId);
        }

        $dbForPlatform->purgeCachedDocument('rules', $rule->getId());

        return $dbForPlatform->getDocument('rules', $rule->getId());
    }

    /**
     * Free a domain held by an existing rule, when the claiming rule is entitled to it
     *
     * A domain is freed when the rule holding it is orphaned, its project having
     * been deleted, or when the domain's owner published an ownership proof for
     * the claiming project. DNS is the only authority on whose domain it is.
     *
     * @param Document $rule Rule claiming the domain
     * @return bool Whether the domain is free for the claiming rule
     */
    private function releaseDomain(Document $rule, Database $dbForPlatform, Authorization $authorization, Bus $bus): bool
    {
        $existingRule = $authorization->skip(function () use ($rule, $dbForPlatform) {
            $existingRule = $dbForPlatform->findOne('rules', [
                Query::equal('domain', [$rule->getAttribute('domain', '')]),
            ]);
            if (!$existingRule->isEmpty()) {
                return $existingRule;
            }

            return $dbForPlatform->getDocument('rules', $rule->getId());
        });

        if ($existingRule->isEmpty()) {
            return true;
        }

        if ($existingRule->getAttribute('domain', '') !== $rule->getAttribute('domain', '')) {
            return false;
        }

        $projectId = $existingRule->getAttribute('projectId', '');
        if (empty($projectId)) {
            return false;
        }

        // A project that already holds the domain keeps its rule, proof or not
        if ($projectId === $rule->getAttribute('projectId', '')) {
            return false;
        }

        $project = $authorization->skip(fn () => $dbForPlatform->getDocument('projects', $projectId));
        if (!$project->isEmpty() && !$this->hasOwnershipProof($rule)) {
            $this->refuseClaim($existingRule, $rule, $dbForPlatform, $authorization);

            return false;
        }

        $authorization->skip(fn () => $dbForPlatform->deleteDocument('rules', $existingRule->getId()));

        // No deletes job runs for this rule, so its record checks go here
        $authorization->skip(fn () => $dbForPlatform->deleteDocuments('ruleRecords', [
            Query::equal('ruleInternalId', [$existingRule->getSequence()]),
        ]));

        // The claiming rule gets a certificate of its own
        $certificateId = $existingRule->getAttribute('certificateId', '');
        if ($certificateId !== '') {
            $authorization->skip(fn () => $dbForPlatform->deleteDocument('certificates', $certificateId));
        }

        $bus->dispatch(new RuleDeleted($existingRule->getArrayCopy()));

        return true;
    }

    /**
     * Refuse a claim on a domain a live project holds, without ownership proof
     *
     * A holder that has not proven the domain yet must prove it from then on, so a
     * squatter's rule can no longer verify once the real owner points the domain.
     *
     * @param Document $held Rule holding the domain
     * @param Document $claim Rule claiming the domain
     * @throws Exception Always, telling the claimant how to prove the domain is theirs
     */
    protected function refuseClaim(Document $held, Document $claim, Database $dbForPlatform, Authorization $authorization): void
    {
        if ($this->isContestable($held, $dbForPlatform, $authorization)) {
            $this->markContested($held, $dbForPlatform, $authorization);
        }

        throw new Exception(Exception::RULE_CLAIM_REQUIRED, 'Domain is already used by another project. Add a TXT record ' . self::OWNERSHIP_PREFIX . $claim->getAttribute('domain', '') . ' with the value ' . $claim->getAttribute('projectId', '') . ', to claim the domain.');
    }

    /**
     * Whether a held rule can still be made to prove its domain
     *
     * A verified rule changes hands only through the claimant's proof, and a holder
     * that proved its domain already is never asked again.
     */
    private function isContestable(Document $held, Database $dbForPlatform, Authorization $authorization): bool
    {
        if ($held->getAttribute('status') === RULE_STATUS_VERIFIED || $held->getAttribute('owner') === RULE_OWNER_APPWRITE || $this->isAppwriteOwned($held->getAttribute('domain', ''))) {
            return false;
        }

        foreach ($this->withRecords($held, $dbForPlatform, $authorization)->getAttribute('records', []) as $record) {
            $record = $record instanceof Document ? $record : new Document($record);
            if ($record->getAttribute('type') === self::OWNERSHIP_TYPE && $record->getAttribute('status') === 'verified') {
                return false;
            }
        }

        return !$this->hasOwnershipProof($held);
    }

    /**
     * Require a held rule to prove its domain before it verifies
     *
     * Stores the ownership record as required, then sends an unverified rule back to
     * created. The demotion only lands on the rule as read, so a verification that read
     * it earlier fails to promote it, and a rule that verified meanwhile keeps its domain.
     */
    protected function markContested(Document $held, Database $dbForPlatform, Authorization $authorization): void
    {
        $domain = $held->getAttribute('domain', '');
        $projectId = $held->getAttribute('projectId', '');
        $recordId = \md5($held->getSequence() . ':' . self::OWNERSHIP_TYPE);
        $marker = [
            'name' => $domain,
            'expected' => $projectId,
            'current' => [],
            'regions' => [],
            'status' => 'missing',
            'message' => $this->contestMessage($domain, $projectId),
            'required' => true,
        ];

        $authorization->skip(function () use ($dbForPlatform, $held, $recordId, $marker): void {
            try {
                $dbForPlatform->createDocument('ruleRecords', new Document([
                    '$id' => $recordId,
                    '$permissions' => [],
                    'projectInternalId' => $held->getAttribute('projectInternalId', ''),
                    'ruleInternalId' => $held->getSequence(),
                    'ruleId' => $held->getId(),
                    'type' => self::OWNERSHIP_TYPE,
                    ...$marker,
                ]));
            } catch (Duplicate) {
                $dbForPlatform->updateDocument('ruleRecords', $recordId, new Document($marker));
            }
        });

        if (!$this->demote($held, $dbForPlatform, $authorization)) {
            $authorization->skip(fn () => $dbForPlatform->deleteDocument('ruleRecords', $recordId));
        }

        $authorization->skip(fn () => $dbForPlatform->purgeCachedDocument('rules', $held->getId()));
    }

    /**
     * Send a contested rule back to created, retrying once after a concurrent write
     *
     * @return bool False when the rule was verified or deleted meanwhile, so it keeps no contest
     */
    private function demote(Document $held, Database $dbForPlatform, Authorization $authorization): bool
    {
        $rule = $held;

        for ($attempt = 0; $attempt < 2; $attempt++) {
            try {
                $authorization->skip(fn () => $dbForPlatform->withRequestTimestamp($this->readAt($rule), fn () => $dbForPlatform->updateDocument('rules', $rule->getId(), new Document([
                    'status' => RULE_STATUS_CREATED,
                    '$updatedAt' => DateTime::now(),
                ]))));

                return true;
            } catch (Conflict) {
                $rule = $authorization->skip(function () use ($dbForPlatform, $held): Document {
                    $dbForPlatform->purgeCachedDocument('rules', $held->getId());

                    return $dbForPlatform->getDocument('rules', $held->getId());
                });

                if ($rule->isEmpty() || $rule->getAttribute('status') === RULE_STATUS_VERIFIED) {
                    return false;
                }
            }
        }

        return true;
    }

    /**
     * Whether another project tried to add the rule's domain while the rule had not proven it
     *
     * Reads the rule's records as loaded with it, before verifyRule() replaces them.
     */
    public function isContested(Document $rule): bool
    {
        if (empty($rule->getSequence())) {
            return false;
        }

        foreach ($rule->getAttribute('records', []) as $record) {
            if ($this->isContestMarker($record)) {
                return true;
            }
        }

        return false;
    }

    /**
     * Whether the owner of a contested rule's domain assigned the domain to the rule's project
     */
    protected function isOwnershipProven(Document $rule, Database $dbForPlatform, Authorization $authorization): bool
    {
        return $this->resolveOwnership($rule) === true;
    }

    /**
     * Whether a rule may not be promoted until its domain's ownership is proven
     *
     * A proof that cannot be resolved proves nothing.
     */
    protected function needsOwnershipProof(Document $rule, Database $dbForPlatform, Authorization $authorization): bool
    {
        if ($rule->getAttribute('status') === RULE_STATUS_VERIFIED || !$this->isContested($this->withRecords($rule, $dbForPlatform, $authorization))) {
            return false;
        }

        try {
            return !$this->isOwnershipProven($rule, $dbForPlatform, $authorization);
        } catch (Exception) {
            return true;
        }
    }

    /**
     * Promote a rule only as it was read, so a contest that landed meanwhile stops it
     *
     * A write in between, such as a deployment activation, is no contest: the rule is
     * read again and, still in its starting status and owing no proof, promoted once more.
     *
     * @param Document $rule Rule as read before it was verified
     * @param string $from Status the rule was read in
     * @param Document $changes Status, certificate and logs to write
     * @return Document|null The stored rule, or null when it was left unpromoted
     */
    protected function promoteRule(Document $rule, string $from, Document $changes, Database $dbForPlatform, Authorization $authorization): ?Document
    {
        try {
            return $dbForPlatform->withRequestTimestamp($this->readAt($rule), fn () => $dbForPlatform->updateDocument('rules', $rule->getId(), $changes));
        } catch (Conflict) {
            $dbForPlatform->purgeCachedDocument('rules', $rule->getId());
        }

        $fresh = $dbForPlatform->getDocument('rules', $rule->getId());
        if ($fresh->isEmpty() || $fresh->getAttribute('status') !== $from || $this->needsOwnershipProof($fresh, $dbForPlatform, $authorization)) {
            return null;
        }

        try {
            return $dbForPlatform->withRequestTimestamp($this->readAt($fresh), fn () => $dbForPlatform->updateDocument('rules', $fresh->getId(), $changes));
        } catch (Conflict) {
            return null;
        }
    }

    /**
     * Load a rule's records when it was read without them
     */
    protected function withRecords(Document $rule, Database $dbForPlatform, Authorization $authorization): Document
    {
        if ($rule->isSet('records') || empty($rule->getSequence())) {
            return $rule;
        }

        return $rule->setAttribute('records', $authorization->skip(fn () => $dbForPlatform->find('ruleRecords', [
            Query::equal('ruleInternalId', [$rule->getSequence()]),
            Query::limit(APP_LIMIT_SUBQUERY),
        ])));
    }

    /**
     * @param Document|array<string, mixed> $record
     */
    private function isContestMarker(Document|array $record): bool
    {
        $record = $record instanceof Document ? $record : new Document($record);

        return $record->getAttribute('type') === self::OWNERSHIP_TYPE && $record->getAttribute('required') === true;
    }

    private function contestMessage(string $domain, string $projectId): string
    {
        return 'Another project tried to add this domain. Add a TXT record ' . self::OWNERSHIP_PREFIX . $domain . ' with the value ' . $projectId . ', then verify the domain again.';
    }

    private function readAt(Document $rule): ?\DateTime
    {
        $updatedAt = $rule->getUpdatedAt();

        return $updatedAt === null ? null : new \DateTime($updatedAt);
    }

    /**
     * Ensures domain is not in the deny list and is a valid domain
     *
     * @param string $domain Domain to validate
     * @param array $platform Platform configuration which has internal domains
     * @throws Exception
     * @return void
     */
    protected function validateDomainRestrictions(string $domain, array $platform): void
    {
        $domains = $platform['hostnames'] ?? [];

        $deniedDomains = [...$domains];
        $restrictions = [];

        $sitesDomains = System::getEnv('_APP_DOMAIN_SITES', '');
        foreach (\explode(',', $sitesDomains) as $sitesDomain) {
            if (empty($sitesDomain)) {
                continue;
            }

            $deniedDomains[] = $sitesDomain;

            // Ensure site domains are exactly 1 subdomain, and dont start with reserved prefix
            $domainLevel = \count(\explode('.', $sitesDomain));
            $restrictions[] = ValidatorDomain::createRestriction($sitesDomain, $domainLevel + 1, ['commit-', 'branch-']);
        }

        $functionsDomains = System::getEnv('_APP_DOMAIN_FUNCTIONS', '') . ',' . System::getEnv('_APP_DOMAIN_FUNCTIONS_FALLBACK', '');
        foreach (\explode(',', $functionsDomains) as $functionsDomain) {
            if (empty($functionsDomain)) {
                continue;
            }

            $deniedDomains[] = $functionsDomain;

            // Ensure function domains are exactly 1 subdomain
            $domainLevel = \count(\explode('.', $functionsDomain));
            $restrictions[] = ValidatorDomain::createRestriction($functionsDomain, $domainLevel + 1);
        }

        $validator = new ValidatorDomain($restrictions);

        if (!$validator->isValid($domain)) {
            throw new Exception(Exception::GENERAL_ARGUMENT_INVALID, 'This domain name is not allowed. Please use a different domain.');
        }

        $denyListDomains = System::getEnv('_APP_CUSTOM_DOMAIN_DENY_LIST', '');
        $denyListDomains = \array_map('trim', explode(',', $denyListDomains));
        foreach ($denyListDomains as $denyListDomain) {
            if (empty($denyListDomain)) {
                continue;
            }
            $deniedDomains[] = $denyListDomain;
        }

        if (\in_array($domain, $deniedDomains)) {
            throw new Exception(Exception::GENERAL_ARGUMENT_INVALID, 'This domain name is not allowed. Please use a different domain.');
        }

        try {
            $domain = new Domain($domain);
        } catch (\Throwable) {
            throw new Exception(Exception::GENERAL_ARGUMENT_INVALID, 'Domain may not start with http:// or https://.');
        }
    }

    /**
     * Verify or re-verify a rule
     *
     * A rule another project contested verifies only once its domain's ownership is proven too.
     *
     * @param Document $rule Rule to verify
     * @return void
     */
    protected function verifyRule(Document $rule, Database $dbForPlatform, Authorization $authorization): void
    {
        $contested = $rule->getAttribute('status') !== RULE_STATUS_VERIFIED && $this->isContested($this->withRecords($rule, $dbForPlatform, $authorization));

        // A domain that cannot be checked keeps no record checks
        $rule->setAttribute('records', []);

        $domain = new Domain($rule->getAttribute('domain', ''));

        if (empty($domain->get())) {
            throw new Exception(Exception::RULE_VERIFICATION_FAILED, 'DNS verification failed as domain is not valid.');
        }

        if (!$domain->isKnown() || $domain->isTest()) {
            throw new Exception(Exception::RULE_VERIFICATION_FAILED, 'DNS verification failed as domain ' . $domain->get() . ' does not resolve to a known public apex domain.');
        }

        $validationStart = \microtime(true);
        $records = $this->checkRecords($rule);

        // Keep the latest checks on the rule before any failure, so updateRecords() persists them.
        // Current values and message are capped to the ruleRecords attribute sizes.
        $rule->setAttribute('records', \array_map(fn (array $record) => [
            'type' => $record['type'],
            'name' => $record['name'],
            'expected' => $record['expected'],
            'current' => \array_map(fn (string $value) => \mb_strcut($value, 0, 255), \array_slice($record['current'], 0, 10)),
            'regions' => \array_map(fn (array $region) => [
                'id' => $region['id'],
                'name' => $region['name'],
                'status' => $region['status'],
                'current' => \array_map(fn (string $value) => \mb_strcut($value, 0, 255), \array_slice($region['current'], 0, 10)),
            ], \array_slice($record['regions'], 0, 20)),
            'status' => $record['status'],
            'message' => \mb_strcut($record['message'], 0, 1000),
            'required' => $record['required'],
        ], $records));

        // The targets checked below are identical for every project on the instance,
        // so they only prove the domain reaches Appwrite, never whose domain it is.
        // Only its owner can say that, with the ownership proof resolved here.
        if ($this->resolveOwnership($rule) === false) {
            throw new Exception(Exception::RULE_VERIFICATION_FAILED, 'DNS verification failed as domain ' . $domain->get() . ' is assigned to another project. Point its ' . self::OWNERSHIP_PREFIX . $domain->get() . ' TXT record at project ' . $rule->getAttribute('projectId', '') . ' to use it here.');
        }

        // Ensure CAA won't block certificate issuance
        $targets = [];
        foreach ($records as $record) {
            if (!$record['required']) {
                $targets[] = $record;
                continue;
            }

            if (!\is_null($record['error'])) {
                throw $record['error'];
            }

            if ($record['status'] !== 'verified') {
                Span::add('dns.timing_caa', \microtime(true) - $validationStart);
                Span::add('dns.domain', $domain->get());
                throw new Exception(Exception::RULE_VERIFICATION_FAILED, $record['message']);
            }
        }

        if (empty($targets)) {
            throw new Exception(Exception::GENERAL_SERVER_ERROR, 'At least one of domain targets environment variable must be configured.');
        }

        if (!\in_array('verified', \array_column($targets, 'status'), true)) {
            $this->failTargets($targets, $domain, $validationStart);
        }

        if ($contested) {
            $this->proveOwnership($rule, $domain, $dbForPlatform, $authorization);
        }
    }

    /**
     * Require the ownership proof of a contested rule, apart from the records pointing it here
     *
     * @throws Exception When the proof does not name the rule's project
     */
    private function proveOwnership(Document $rule, Domain $domain, Database $dbForPlatform, Authorization $authorization): void
    {
        $projectId = $rule->getAttribute('projectId', '');
        $proven = $this->isOwnershipProven($rule, $dbForPlatform, $authorization);
        $message = $proven ? '' : $this->contestMessage($domain->get(), $projectId);

        $rule->setAttribute('records', [...$rule->getAttribute('records', []), [
            'type' => self::OWNERSHIP_TYPE,
            'name' => $domain->get(),
            'expected' => $projectId,
            'current' => [],
            'regions' => [],
            'status' => $proven ? 'verified' : 'missing',
            'message' => $message,
            'required' => !$proven,
        ]]);

        if (!$proven) {
            throw new Exception(Exception::RULE_VERIFICATION_FAILED, $message);
        }
    }

    /**
     * Explain why no target points the domain here
     *
     * @param array<array{type: string, name: string, expected: string, current: array<string>, regions: array<mixed>, status: string, message: string, required: bool, error: ?\Throwable}> $targets
     * @throws \Throwable Always
     */
    private function failTargets(array $targets, Domain $domain, float $validationStart): never
    {
        // A target that threw only decides the outcome when no other target passed
        foreach ($targets as $target) {
            if (!\is_null($target['error'])) {
                throw $target['error'];
            }
        }

        Span::add('dns.timing', \microtime(true) - $validationStart);
        Span::add('dns.domain', $domain->get());

        // A failure reports the last CNAME target, else the first A, else the AAAA
        $main = null;
        $apex = null; // First A, else AAAA check, to explain an apex
        foreach ($targets as $target) {
            if ($target['type'] === 'CNAME') {
                $main = $target;
                continue;
            }
            $apex ??= $target;
        }
        $main ??= $apex;

        // Explain the record the domain has, such as an A record with the wrong address or a CNAME at
        // the wrong name, rather than a CNAME it was never meant to have. An apex cannot hold a CNAME, so it is told about A or AAAA.
        $explained = $domain->get() === $domain->getApex() ? ($apex ?? $main) : $main;
        foreach ($targets as $target) {
            if ($target['status'] !== 'missing') {
                $explained = $target;
                break;
            }
        }

        throw new Exception(Exception::RULE_VERIFICATION_FAILED, $explained['message']);
    }

    /**
     * Look up every DNS record a rule's domain is checked against, without failing on any of them
     *
     * The CAA record is required. CNAME, A and AAAA records are alternatives: the domain
     * points to Appwrite when any one of them is verified. A missing CNAME of a subdomain is
     * 'misplaced' when it was found one zone too deep, at the domain followed by its zone.
     *
     * @param Document $rule Rule to check
     * @return array<array{type: string, name: string, expected: string, current: array<string>, regions: array<array{id: string, name: string, status: string, current: array<string>}>, status: string, message: string, required: bool, error: ?\Throwable}>
     */
    protected function checkRecords(Document $rule): array
    {
        $dnsValidatorClass = $this->dnsValidatorClass;
        $dnsServers = $this->dnsServers();

        $domain = new Domain($rule->getAttribute('domain', ''));

        $targetCNAMEs = [];
        $ruleType = $rule->getAttribute('type', '');
        $resourceType = $rule->getAttribute('deploymentResourceType', '');

        // Ensures different target based on rule's type, as configured by env variables
        if ($resourceType === 'site') {
            // For example: appwrite.network
            foreach (\explode(',', System::getEnv('_APP_DOMAIN_SITES', '')) as $targetCNAME) {
                if (empty($targetCNAME)) {
                    continue;
                }
                $targetCNAMEs[] = new Domain($targetCNAME);
            }
        } elseif ($resourceType === 'function') {
            // Regional target (fra.cloud.appwrite.io) and the sites target
            // (appwrite.network) the console and docs tell users to CNAME.
            $targetCNAMEs[] = new Domain(System::getEnv('_APP_DOMAIN_TARGET_CNAME', ''));
            foreach (\explode(',', System::getEnv('_APP_DOMAIN_SITES', '')) as $targetCNAME) {
                if (empty($targetCNAME)) {
                    continue;
                }
                $targetCNAMEs[] = new Domain($targetCNAME);
            }
        } elseif ($ruleType === 'api') {
            // For example: fra.cloud.appwrite.io
            $targetCNAMEs[] = new Domain(System::getEnv('_APP_DOMAIN_TARGET_CNAME', ''));
        } elseif ($ruleType === 'redirect') {
            // Shouldn't be needed, because redirect should always have resourceTyp too, but just in case we default to sites
            // For example: appwrite.network
            foreach (\explode(',', System::getEnv('_APP_DOMAIN_SITES', '')) as $targetCNAME) {
                if (empty($targetCNAME)) {
                    continue;
                }
                $targetCNAMEs[] = new Domain($targetCNAME);
            }
        }

        // Each check: record type, expected value, validator, and whether it must pass on its own
        $checks = [];

        // Ensure CAA won't block certificate issuance
        $caaTarget = System::getEnv('_APP_DOMAIN_TARGET_CAA', '');
        if (!empty($caaTarget)) {
            $checks[] = ['CAA', $caaTarget, new $dnsValidatorClass($caaTarget, Record::TYPE_CAA, $dnsServers), true];
        }

        // Ensure at least one of CNAME/A/AAAA record points to our servers properly
        foreach ($targetCNAMEs as $targetCNAME) {
            $checks[] = ['CNAME', $targetCNAME->get(), new $dnsValidatorClass($targetCNAME->get(), Record::TYPE_CNAME, $dnsServers), false];
        }

        foreach (\explode(',', System::getEnv('_APP_DOMAIN_TARGET_A', '')) as $targetA) {
            if (empty($targetA)) {
                continue;
            }
            if ((new IP(IP::V4))->isValid($targetA)) {
                $checks[] = ['A', $targetA, new $dnsValidatorClass($targetA, Record::TYPE_A, $dnsServers), false];
            }
        }

        $targetAAAA = System::getEnv('_APP_DOMAIN_TARGET_AAAA', '');
        if ((new IP(IP::V6))->isValid($targetAAAA)) {
            $checks[] = ['AAAA', $targetAAAA, new $dnsValidatorClass($targetAAAA, Record::TYPE_AAAA, $dnsServers), false];
        }

        // Query CAA and every target at once, so slow resolvers wait in parallel rather than add up
        $wg = new WaitGroup();
        $results = [];
        $errors = [];
        // Outside a coroutine (CLI, tests) go() would leave a reactor running, so check in turn
        $parallel = Coroutine::getCid() > 0;

        foreach ($checks as $key => [, , $validator]) {
            $check = function () use ($validator, $key, $domain, &$results, &$errors): void {
                try {
                    $results[$key] = $validator->isValid($domain->get());
                } catch (\Throwable $error) {
                    // Uncaught in a coroutine it would end the process, so the caller handles it instead
                    $errors[$key] = $error;
                }
            };

            if (!$parallel) {
                $check();
                continue;
            }

            $wg->add();
            \go(function () use ($check, $wg) {
                try {
                    $check();
                } finally {
                    $wg->done();
                }
            });
        }

        if ($parallel) {
            $wg->wait();
        }

        $records = [];
        foreach ($checks as $key => [$type, $expected, $validator, $required]) {
            $error = $errors[$key] ?? null;
            $verified = $results[$key] ?? false;

            // A passing lookup across several resolvers keeps no records, yet it found the expected value
            $current = $validator->records;
            if ($verified && empty($current) && $type !== 'CAA') {
                $current = [$expected];
            }

            $status = match (true) {
                $verified => 'verified',
                !\is_null($error), $validator->reason !== '' => 'failed',
                $validator->count === 0 => 'missing',
                default => 'mismatch',
            };

            $records[] = [
                'type' => $type,
                // A blocking CAA record can sit on a parent of the domain, so it names where it was found
                'name' => $type === 'CAA' && $status === 'mismatch' && $validator->value !== '' ? $validator->value : $domain->get(),
                'expected' => $expected,
                'current' => \array_values($current),
                // Set by a validator that checks from several regions
                'regions' => $validator->regions ?? [],
                'status' => $status,
                'message' => match (true) {
                    $verified => '',
                    // Only an Appwrite exception's text is meant for the caller
                    $error instanceof Exception => $error->getMessage(),
                    !\is_null($error) => 'DNS ' . $type . ' lookup failed.',
                    default => $validator->getDescription(),
                },
                'required' => $required,
                'error' => $error,
            ];
        }

        // A subdomain whose full name was entered as the host, which the DNS provider then extended with its zone.
        // Only looked up when no target already points the domain to Appwrite, as it could not change the outcome.
        $registerable = $domain->getRegisterable();
        $pointed = false;
        foreach ($records as $record) {
            if (!$record['required'] && $record['status'] === 'verified') {
                $pointed = true;
                break;
            }
        }
        $missing = \array_keys(\array_filter($records, fn (array $record) => $record['type'] === 'CNAME' && $record['status'] === 'missing'));
        if ($pointed || empty($missing) || $registerable === '' || $domain->get() === $registerable) {
            return $records;
        }

        $misplaced = $domain->get() . '.' . $registerable;
        $found = $this->findMisplaced($misplaced, $registerable, $records[$missing[0]]['expected']);
        if (empty($found)) {
            return $records;
        }

        foreach ($missing as $key) {
            $records[$key]['status'] = 'misplaced';
            $records[$key]['current'] = $found;
            $records[$key]['message'] = 'Domain ' . $domain->get() . ' has no CNAME record, but one was found at ' . $misplaced . '. Your DNS provider added the domain to the host you entered: enter only ' . $domain->getSub() . ' as the host.';
        }

        return $records;
    }

    /**
     * Find the CNAME of a subdomain whose full name was entered as the host at the DNS provider
     *
     * Providers append their zone to the host, so a host of shop.example.com lands at
     * shop.example.com.example.com. A wildcard in the zone answers that name too, even when it
     * does not answer the domain itself, such as when the domain only holds an ownership proof
     * below it. So a CNAME only counts when the wildcard would not give it.
     *
     * @param string $name Name the provider put the record at
     * @param string $registerable Zone holding the wildcard, if any
     * @param string $expected Value the record is expected to have
     * @return array<string> CNAME values found at the name, empty when none or when DNS cannot tell
     */
    private function findMisplaced(string $name, string $registerable, string $expected): array
    {
        $dnsValidatorClass = $this->dnsValidatorClass;
        $dnsServers = $this->dnsServers();

        // Values a name has, or null when the lookup failed
        $lookup = function (string $name) use ($dnsValidatorClass, $dnsServers, $expected): ?array {
            $validator = new $dnsValidatorClass($expected, Record::TYPE_CNAME, $dnsServers);

            try {
                if ($validator->isValid($name)) {
                    // A passing lookup across several resolvers keeps no records, yet it found the expected value
                    return empty($validator->records) ? [$expected] : \array_values($validator->records);
                }
            } catch (\Throwable) {
                return null;
            }

            return $validator->reason === '' ? \array_values($validator->records) : null;
        };

        $found = $lookup($name);
        if (empty($found)) {
            return [];
        }

        $wildcard = $lookup('*.' . $registerable);
        if (\is_null($wildcard) || \array_diff($found, $wildcard) === []) {
            return [];
        }

        return $found;
    }

    /**
     * Resolve which project the owner of a rule's domain assigned the domain to
     *
     * Ownership lives in a TXT record at `_appwrite.<domain>` holding a project ID.
     * It stays optional, so a domain pointed at Appwrite with nothing but a CNAME
     * still onboards, but it is authoritative wherever it is published.
     *
     * @param Document $rule Rule claiming the domain
     * @return bool|null True when the proof names the rule's own project, false when
     *  it names another one, and null when the owner published no proof at all
     * @throws Exception When the proof cannot be resolved, leaving no safe answer
     */
    protected function resolveOwnership(Document $rule): ?bool
    {
        $domain = $rule->getAttribute('domain', '');
        $projectId = $rule->getAttribute('projectId', '');

        if (empty($domain) || empty($projectId)) {
            return null;
        }

        $dnsValidatorClass = $this->dnsValidatorClass;
        $validator = new $dnsValidatorClass($projectId, Record::TYPE_TXT, $this->dnsServers());

        if ($validator->isValid(self::OWNERSHIP_PREFIX . $domain)) {
            return true;
        }

        // A query the resolvers cannot answer leaves no records behind, exactly like a
        // domain that genuinely has no proof, and says so only through its reason.
        // Reading one as the other would verify a rule over a published proof whenever
        // the resolvers hiccup, so an unresolved proof is no answer at all.
        if (!empty($validator->reason)) {
            throw new Exception(Exception::RULE_VERIFICATION_FAILED, 'DNS verification failed as the project assigned to domain ' . $domain . ' could not be resolved. ' . $validator->getDescription());
        }

        // A wildcard or CNAME can answer this name with unrelated TXT records, such as SPF.
        // Only a value that could be a project ID assigns the domain to another project.
        $customId = new CustomId();
        foreach ($validator->records as $record) {
            if ($customId->isValid($record)) {
                return false;
            }
        }

        return null;
    }

    /**
     * Whether the owner of a rule's domain assigned the domain to the rule's own project
     *
     * A proof that cannot be resolved counts as no proof: the domain stays with the
     * project holding it until its owner can be heard from again.
     */
    private function hasOwnershipProof(Document $rule): bool
    {
        try {
            return $this->resolveOwnership($rule) === true;
        } catch (Exception) {
            return false;
        }
    }

    /**
     * @return array<string> Resolvers every DNS check must agree on
     */
    private function dnsServers(): array
    {
        $servers = \array_map('trim', \explode(',', System::getEnv('_APP_DNS', '8.8.8.8')));

        return \array_values(\array_filter($servers, fn ($server) => !empty($server)));
    }

    protected function isAppwriteOwned(string $domain): bool
    {
        $appwriteDomains = [];
        $appwriteDomainEnvs = [
            System::getEnv('_APP_DOMAIN_FUNCTIONS_FALLBACK', ''),
            System::getEnv('_APP_DOMAIN_FUNCTIONS', ''),
            System::getEnv('_APP_DOMAIN_SITES', ''),
        ];
        foreach ($appwriteDomainEnvs as $appwriteDomainEnv) {
            foreach (\explode(',', $appwriteDomainEnv) as $appwriteDomain) {
                if (empty($appwriteDomain)) {
                    continue;
                }
                $appwriteDomains[] = $appwriteDomain;
            }
        }

        foreach ($appwriteDomains as $appwriteDomain) {
            // Match on a DNS label boundary: the platform domain itself, or a subdomain of it.
            // A bare suffix test would also claim sibling names like 'evil-appwrite.io'.
            if ($domain === $appwriteDomain || \str_ends_with($domain, '.' . $appwriteDomain)) {
                return true;
            }
        }

        return false;
    }
}
