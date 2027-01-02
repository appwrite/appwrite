<?php

declare(strict_types=1);

namespace Tests\Unit\General;

use Appwrite\Database\Changelog;
use Appwrite\Utopia\Database\Validator\Queries\Executions;
use Appwrite\Utopia\Database\Validator\Queries\Logs;
use PHPUnit\Framework\TestCase;
use Utopia\Database\Query;

final class CollectionsTest extends TestCase
{
    protected array $collections;

    public function setUp(): void
    {
        $this->collections = require('app/config/collections.php');
    }

    public function testDuplicateRules(): void
    {
        foreach ($this->collections as $key => $sections) {
            foreach ($sections as $key => $collection) {
                if (array_key_exists('attributes', $collection)) {
                    foreach ($collection['attributes'] as $check) {
                        $occurrences = 0;
                        foreach ($collection['attributes'] as $attribute) {
                            if ($attribute->key == $check->key) {
                                $occurrences++;
                            }
                        }
                        $this->assertSame(1, $occurrences);
                    }
                }
            }
        }
    }

    public function testPlatformChangelogHasTheProjectLogsAttributesAndItsProject(): void
    {
        $attributes = [];
        foreach ($this->collections['console'][Changelog::COLLECTION]['attributes'] as $attribute) {
            $attributes[$attribute->key] = $attribute;
        }

        $this->assertTrue($attributes['projectInternalId']->required);
        unset($attributes['projectInternalId']);
        $this->assertEquals(Changelog::attributes(), \array_values($attributes));
    }

    public function testExecutionQueryValidatorsDoNotNeedCollectionSchema(): void
    {
        $this->assertTrue((new Executions())->isValid([
            Query::equal('status', ['completed']),
        ]));
        $this->assertTrue((new Logs())->isValid([
            Query::equal('status', ['completed']),
        ]));
    }
}
