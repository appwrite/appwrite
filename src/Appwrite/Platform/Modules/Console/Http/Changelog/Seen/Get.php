<?php

namespace Appwrite\Platform\Modules\Console\Http\Changelog\Seen;

use Appwrite\Console\ChangelogReads;
use Appwrite\Extend\Exception;
use Appwrite\Utopia\Response;
use Utopia\Database\Document;
use Utopia\Database\Validator\UID;
use Utopia\Platform\Action;
use Utopia\Platform\Scope\HTTP;

class Get extends Action
{
    use HTTP;

    public static function getName(): string
    {
        return 'getChangelogSeen';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(self::HTTP_REQUEST_METHOD_GET)
            ->setHttpPath('/v1/account/changelog/seen')
            ->desc('Get seen changelog entries')
            ->groups(['api', 'account'])
            ->label('scope', 'account')
            ->param('accountId', '', new UID(), 'Expected signed-in account. Prevents replay after switching accounts.')
            ->inject('project')
            ->inject('user')
            ->inject('response')
            ->callback($this->action(...));
    }

    public function action(string $accountId, Document $project, Document $user, Response $response): void
    {
        if ($project->getId() !== 'console' || $user->isEmpty() || $accountId !== $user->getId()) {
            throw new Exception(Exception::USER_UNAUTHORIZED);
        }

        $response->json(['slugs' => ChangelogReads::seen($user)]);
    }
}
