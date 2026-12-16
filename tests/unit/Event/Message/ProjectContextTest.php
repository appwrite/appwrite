<?php

declare(strict_types=1);

namespace Tests\Unit\Event\Message;

use Appwrite\Event\Message\ProjectContext;
use PHPUnit\Framework\TestCase;
use Utopia\Database\Document;

final class ProjectContextTest extends TestCase
{
    public function testSerializesOnlyStableWorkerContext(): void
    {
        $context = ProjectContext::fromDocument(new Document([
            '$id' => 'project-id',
            '$sequence' => '42',
            '$createdAt' => '2026-09-03T10:00:00.000+00:00',
            'teamId' => 'team-id',
            'teamInternalId' => '84',
            'region' => 'fra',
            'database' => 'mysql://user:secret@database/project',
            'webhooks' => [['url' => 'https://example.test']],
        ]));

        $this->assertSame([
            '$id' => 'project-id',
            '$sequence' => '42',
            'teamId' => 'team-id',
            'teamInternalId' => '84',
            '$createdAt' => '2026-09-03T10:00:00.000+00:00',
            'region' => 'fra',
            'database' => 'mysql://user:secret@database/project',
        ], $context->toArray());
    }

    public function testParsesLegacyPartialContext(): void
    {
        $context = ProjectContext::fromArray([
            '$id' => 'project-id',
            '$sequence' => 42,
        ]);

        $this->assertSame('project-id', $context->id);
        $this->assertSame('42', $context->sequence);
        $this->assertSame('', $context->teamId);
        $this->assertSame('', $context->teamInternalId);
        $this->assertSame('', $context->createdAt);
        $this->assertSame('', $context->region);
        $this->assertSame('', $context->parentInternalId);
        $this->assertSame('', $context->parentId);
        $this->assertSame('', $context->environmentId);
        $this->assertSame([], $context->readPermissions);
    }

    public function testSerializesEnvironmentAndReadPermissions(): void
    {
        $context = ProjectContext::fromDocument(new Document([
            '$id' => 'env-project-id',
            '$sequence' => '99',
            '$permissions' => ['read("team:team-1")', 'write("team:team-1")'],
            'parentInternalId' => '12',
            'parentId' => 'parent-id',
            'environmentId' => 'staging',
        ]));

        $this->assertSame([
            '$id' => 'env-project-id',
            '$sequence' => '99',
            'parentInternalId' => '12',
            'parentId' => 'parent-id',
            'environmentId' => 'staging',
            'readPermissions' => ['team:team-1'],
        ], $context->toArray());

        $roundTripped = ProjectContext::fromArray($context->toArray());
        $this->assertSame(['team:team-1'], $roundTripped->readPermissions);
        $this->assertSame('12', $roundTripped->parentInternalId);
        $this->assertSame('parent-id', $roundTripped->parentId);
        $this->assertSame('staging', $roundTripped->environmentId);
    }
}
