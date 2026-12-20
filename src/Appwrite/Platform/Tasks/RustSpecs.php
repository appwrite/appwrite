<?php

namespace Appwrite\Platform\Tasks;

use RuntimeException;
use Utopia\Console\Command;
use Utopia\Console\Console;
use Utopia\System\System;

/** CE uses Rust for the complete document. */
final class RustSpecs extends Specs
{
    protected function renderDocuments(bool $mocks): \Generator
    {
        foreach ([...static::getPlatforms(), null] as $platform) {
            yield [$platform, $this->renderDocument($platform, $mocks)];
        }
    }

    private function renderDocument(?string $platform, bool $mocks): string
    {
        $preview = System::getEnv('_APP_SDK_PREVIEW', 'disabled') === 'enabled';
        $mode = $mocks ? 'mocks' : ($preview ? 'preview' : 'normal');
        $command = (new Command('/usr/local/bin/appwrite-rust'))->argument('specs')->argument("--mode=$mode");
        if ($platform !== null) {
            $command->argument("--platform=$platform");
        }

        $stdout = '';
        $stderr = '';
        if (Console::execute($command, '', $stdout, $stderr) !== 0 || !\str_starts_with($stdout, '{') || !\json_validate($stdout)) {
            throw new RuntimeException('Rust specification rendering failed');
        }
        return $stdout;
    }
}
