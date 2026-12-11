<?php

namespace Appwrite\Platform\Modules\Console\Http\Changelog\Receipts;

use Appwrite\Console\ChangelogReceipts;
use Appwrite\Extend\Exception;
use Appwrite\Utopia\Response;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Validator\UID;
use Utopia\Platform\Action;
use Utopia\Platform\Scope\HTTP;
use Utopia\Validator\ArrayList;
use Utopia\Validator\Text;

class Update extends Action
{
    use HTTP;

    public static function getName(): string
    {
        return 'updateChangelogReceipts';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(self::HTTP_REQUEST_METHOD_PATCH)
            ->setHttpPath('/v1/account/changelog/receipts')
            ->desc('Update seen changelog entries')
            ->groups(['api', 'account'])
            ->label('scope', 'account')
            ->param('accountId', '', new UID(), 'Expected signed-in account. Prevents replay after switching accounts.')
            ->param('slugs', [], new ArrayList(new Text(128, 1), 100), 'Changelog entries seen during this visit.')
            ->inject('project')
            ->inject('user')
            ->inject('dbForPlatform')
            ->inject('response')
            ->callback($this->action(...));
    }

    /** @param list<string> $slugs */
    public function action(string $accountId, array $slugs, Document $project, Document $user, Database $dbForPlatform, Response $response): void
    {
        if ($project->getId() !== 'console' || $user->isEmpty() || $accountId !== $user->getId()) {
            throw new Exception(Exception::USER_UNAUTHORIZED);
        }

        $updated = ChangelogReceipts::record($dbForPlatform, $user->getId(), $slugs);
        $response->json(['slugs' => ChangelogReceipts::seen($updated)]);
    }
}
