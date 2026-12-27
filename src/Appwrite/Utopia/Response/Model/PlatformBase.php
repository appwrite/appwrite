<?php

namespace Appwrite\Utopia\Response\Model;

use Appwrite\Network\Platform;
use Appwrite\Utopia\Response\Model;

abstract class PlatformBase extends Model
{
    public function getSupportedTypes(): array
    {
        return [
            Platform::TYPE_WINDOWS,
            Platform::TYPE_APPLE,
            Platform::TYPE_ANDROID,
            Platform::TYPE_LINUX,
            Platform::TYPE_WEB,
        ];
    }
}
