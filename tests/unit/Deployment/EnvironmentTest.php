<?php

declare(strict_types=1);

namespace Tests\Unit\Deployment;

use Appwrite\Deployment\Environment;
use PHPUnit\Framework\TestCase;
use Utopia\Database\Document;

final class EnvironmentTest extends TestCase
{
    public function testEnvironmentOverridesVariables(): void
    {
        $variables = Environment::merge(
            ['DATABASE_URL' => 'user', 'KEPT' => 'user'],
            new Document(['environment' => ['DATABASE_URL' => 'preview', 'APPWRITE_DATABASE_HOST' => 'branch.internal']]),
        );

        $this->assertSame([
            'DATABASE_URL' => 'preview',
            'KEPT' => 'user',
            'APPWRITE_DATABASE_HOST' => 'branch.internal',
        ], $variables);
    }

    public function testPlatformKeysMergedAfterwardsOverrideEnvironment(): void
    {
        $variables = \array_merge(
            Environment::merge([], new Document(['environment' => ['APPWRITE_FUNCTION_API_KEY' => 'forged', 'DATABASE_URL' => 'preview']])),
            ['APPWRITE_FUNCTION_API_KEY' => 'platform'],
        );

        $this->assertSame('platform', $variables['APPWRITE_FUNCTION_API_KEY']);
        $this->assertSame('preview', $variables['DATABASE_URL']);
    }

    public function testInvalidNamesAreDropped(): void
    {
        $variables = Environment::merge(['KEPT' => 'user'], new Document(['environment' => [
            "TAB\tKEY" => 'value',
            '..HIDDEN' => 'value',
            '1START' => 'value',
            '' => 'value',
            'VALID-NAME.1' => 'value',
        ]]));

        $this->assertSame(['KEPT' => 'user', 'VALID-NAME.1' => 'value'], $variables);
    }

    public function testNonScalarValuesAreDropped(): void
    {
        $variables = Environment::merge([], new Document(['environment' => [
            'NESTED' => ['value'],
            'NUMBER' => 5432,
        ]]));

        $this->assertSame(['NUMBER' => '5432'], $variables);
    }

    public function testMissingEnvironmentLeavesVariablesUntouched(): void
    {
        $this->assertSame(['KEPT' => 'user'], Environment::merge(['KEPT' => 'user'], new Document()));
        $this->assertSame(['KEPT' => 'user'], Environment::merge(['KEPT' => 'user'], new Document(['environment' => null])));
    }
}
