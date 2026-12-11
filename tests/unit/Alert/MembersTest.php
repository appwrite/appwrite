<?php

declare(strict_types=1);

namespace Tests\Unit\Alert;

use Appwrite\Platform\Modules\Alerts\Workers\Alerts;
use PHPUnit\Framework\TestCase;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Query;

final class MembersTest extends TestCase
{
    public function testAStepNamingAMemberLimitedToAnotherProjectDoesNotReachThem(): void
    {
        $recipients = $this->recipients([
            'owner' => ['owner'],
            'admin' => ['admin'],
            'here' => ['project-web-developer'],
            'elsewhere' => ['project-api-developer'],
        ], [], ['admin', 'here', 'elsewhere'], 'web');

        $this->assertSame(['admin' => '', 'here' => ''], $recipients);
    }

    public function testRolesStillReachOrganizationWideMembers(): void
    {
        $recipients = $this->recipients([
            'owner' => ['owner'],
            'developer' => ['developer'],
            'scoped' => ['project-web-owner'],
        ], ['owner', 'developer'], [], 'web');

        $this->assertSame(['owner' => 'owner', 'developer' => 'developer'], $recipients);
    }

    public function testAProjectRoleMustNameTheProjectExactly(): void
    {
        // A prefix match would let a grant on project 'web2' reach project 'web'.
        $recipients = $this->recipients([
            'prefix' => ['project-web2-developer'],
        ], [], ['prefix'], 'web');

        $this->assertSame([], $recipients);
    }

    public function testAnOrganizationAlertReachesOnlyOrganizationWideMembers(): void
    {
        $recipients = $this->recipients([
            'owner' => ['owner'],
            'scoped' => ['project-web-owner'],
        ], ['owner'], ['scoped']);

        $this->assertSame(['owner' => 'owner'], $recipients);
    }

    public function testAMemberWithBothKindsOfRoleIsReached(): void
    {
        $recipients = $this->recipients([
            'both' => ['project-api-developer', 'billing'],
        ], [], ['both'], 'web');

        $this->assertSame(['both' => ''], $recipients);
    }

    /**
     * The recipients members() picks from an organization whose confirmed members hold `$memberships`
     * (user ID => roles), keyed by user ID with the role they were picked for.
     *
     * @param array<string, list<string>> $memberships
     * @param list<string> $roles
     * @param list<string> $userIds
     * @return array<string, string>
     */
    private function recipients(array $memberships, array $roles, array $userIds, string $projectId = ''): array
    {
        $dbForPlatform = $this->createStub(Database::class);
        $dbForPlatform->method('find')->willReturnCallback(static function (string $collection, array $queries) use ($memberships): array {
            if ($collection === 'memberships') {
                return \array_map(
                    static fn (string $userId, array $roles) => new Document(['userId' => $userId, 'roles' => $roles, 'confirm' => true]),
                    \array_keys($memberships),
                    \array_values($memberships),
                );
            }

            $ids = [];
            foreach ($queries as $query) {
                if ($query instanceof Query && $query->getAttribute() === '$id') {
                    $ids = $query->getValues();
                }
            }

            return \array_map(static fn (string $id) => new Document(['$id' => $id]), $ids);
        });

        $worker = new class () extends Alerts {
            /**
             * @param list<string> $roles
             * @param list<string> $userIds
             * @return list<array{0: Document, 1: string}>
             */
            public function pick(Database $dbForPlatform, array $roles, array $userIds, string $projectId): array
            {
                return $this->members($dbForPlatform, '1', $roles, $userIds, $projectId);
            }
        };

        $recipients = [];
        foreach ($worker->pick($dbForPlatform, $roles, $userIds, $projectId) as [$user, $role]) {
            $recipients[$user->getId()] = $role;
        }

        return $recipients;
    }
}
