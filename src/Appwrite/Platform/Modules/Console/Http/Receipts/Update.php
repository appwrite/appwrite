<?php

namespace Appwrite\Platform\Modules\Console\Http\Receipts;

use Appwrite\Console\Receipts;
use Appwrite\Extend\Exception;
use Appwrite\Utopia\Response;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Validator\UID;
use Utopia\Platform\Action;
use Utopia\Platform\Scope\HTTP;
use Utopia\Validator\ArrayList;
use Utopia\Validator\Text;
use Utopia\Validator\WhiteList;

class Update extends Action
{
    use HTTP;

    public static function getName(): string
    {
        return 'updateReceipts';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(self::HTTP_REQUEST_METHOD_PATCH)
            ->setHttpPath('/v1/account/receipts/:type')
            ->desc('Record account receipts')
            ->groups(['api', 'account'])
            ->label('scope', 'account')
            ->param('type', '', new WhiteList(Receipts::TYPES, true), 'Receipt type.')
            ->param('accountId', '', new UID(), 'Expected signed-in account. Prevents replay after switching accounts.')
            ->param('ids', [], new ArrayList(new Text(128, 1), 100), 'Item IDs to record for this type.')
            ->inject('project')
            ->inject('user')
            ->inject('dbForPlatform')
            ->inject('response')
            ->callback($this->action(...));
    }

    /** @param list<string> $ids */
    public function action(string $type, string $accountId, array $ids, Document $project, Document $user, Database $dbForPlatform, Response $response): void
    {
        if ($project->getId() !== 'console' || $user->isEmpty() || $accountId !== $user->getId()) {
            throw new Exception(Exception::USER_UNAUTHORIZED);
        }

        $stored = Receipts::record($dbForPlatform, $user->getId(), $type, $ids);
        $response->json(['type' => $type, 'ids' => $stored]);
    }
}
