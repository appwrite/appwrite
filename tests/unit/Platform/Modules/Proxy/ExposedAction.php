<?php

declare(strict_types=1);

namespace Tests\Unit\Platform\Modules\Proxy;

use Appwrite\Platform\Modules\Proxy\Action;
use Utopia\Bus\Bus;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Validator\Authorization;

final class ExposedAction extends Action
{
    public function exposeVerifyRule(Document $rule, Database $dbForPlatform, Authorization $authorization): void
    {
        $this->verifyRule($rule, $dbForPlatform, $authorization);
    }

    public function exposeCreateRule(Document $rule, Database $dbForPlatform, Authorization $authorization, Bus $bus): Document
    {
        return $this->createRule($rule, $dbForPlatform, $authorization, $bus);
    }

    public function exposeUpdateRecords(Document $rule, Database $dbForPlatform): Document
    {
        return $this->updateRecords($rule, $dbForPlatform);
    }

    public function exposeMarkContested(Document $held, Database $dbForPlatform, Authorization $authorization): void
    {
        $this->markContested($held, $dbForPlatform, $authorization);
    }

    public function exposeTransitionRule(Document $rule, string $from, Document $changes, Database $dbForPlatform, Authorization $authorization): ?Document
    {
        return $this->transitionRule($rule, $from, $changes, $dbForPlatform, $authorization);
    }
}
