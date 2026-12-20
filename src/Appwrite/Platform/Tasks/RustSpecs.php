<?php

namespace Appwrite\Platform\Tasks;

use Appwrite\SDK\Specification\Specification;
use Appwrite\Utopia\Response;
use RuntimeException;
use Utopia\Console\Command;
use Utopia\Console\Console;
use Utopia\System\System;

/** CE uses Rust for the complete document. PHP still supplies Storage until its routes migrate. */
final class RustSpecs extends Specs
{
    protected function renderDocument(Specification $specs, Response $response, ?string $platform, bool $mocks): string
    {
        $preview = System::getEnv('_APP_SDK_PREVIEW', 'disabled') === 'enabled';
        $mode = $mocks ? 'mocks' : ($preview ? 'preview' : 'normal');
        $command = (new Command('/usr/local/bin/appwrite-rust'))->argument('specs')->argument("--mode=$mode");
        if ($platform !== null) {
            $command->argument("--platform=$platform");
        }

        $input = null;
        try {
            if (!$mocks) {
                $storage = [
                    'platform' => $platform,
                    'preview' => $preview,
                    'paths' => $specs->parse()['paths'],
                ];
                $models = $response->getModels();
                foreach (['file', 'bucket'] as $key) {
                    $storage[$key] = ['name' => $models[$key]->getName(), 'rules' => $models[$key]->getRules()];
                }

                $input = \tempnam(\sys_get_temp_dir(), 'spec-storage-');
                if ($input === false || \file_put_contents($input, \json_encode($storage, JSON_THROW_ON_ERROR)) === false) {
                    throw new RuntimeException('Failed to write Storage specification input');
                }
                $command->argument("--storage=$input");
            }

            $stdout = '';
            $stderr = '';
            if (Console::execute($command, '', $stdout, $stderr) !== 0 || !\str_starts_with($stdout, '{') || !\json_validate($stdout)) {
                throw new RuntimeException('Rust specification rendering failed');
            }

            return $stdout;
        } finally {
            if (\is_string($input)) {
                \unlink($input);
            }
        }
    }
}
