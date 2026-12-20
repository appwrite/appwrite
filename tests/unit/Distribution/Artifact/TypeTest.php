<?php

declare(strict_types=1);

namespace Tests\Unit\Distribution\Artifact;

use Appwrite\Distribution\Artifact\Type;
use Appwrite\Distribution\Platform;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

final class TypeTest extends TestCase
{
    /**
     * @return \Iterator<string, array{Type, Platform}>
     */
    public static function platforms(): \Iterator
    {
        yield 'ipa' => [Type::Ipa, Platform::Ios];
        yield 'aab' => [Type::Aab, Platform::Android];
    }

    #[DataProvider('platforms')]
    public function testPlatformFollowsTheFileType(Type $type, Platform $platform): void
    {
        $this->assertSame($platform, $type->platform());
    }
}
