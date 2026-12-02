<?php

namespace Appwrite\Platform\Modules\Reviews\Http\Repositories\Usage;

use Appwrite\Abuse\Limit;
use Appwrite\Event\Publisher\Usage as UsagePublisher;
use Appwrite\Extend\Exception;
use Appwrite\Platform\Modules\Reviews\Base;
use Appwrite\Utopia\Request;
use Appwrite\Utopia\Response;
use Utopia\Database\Database;
use Utopia\Database\Validator\Authorization;
use Utopia\Database\Validator\UID;
use Utopia\Platform\Scope\HTTP;
use Utopia\Validator\AnyOf;
use Utopia\Validator\ArrayList;
use Utopia\Validator\Assoc;
use Utopia\Validator\Boolean;
use Utopia\Validator\Range;
use Utopia\Validator\Text;

/**
 * Model calls behind the answer to a pull request comment. A chat has no review, so its usage
 * is keyed on the repository and the comment the answer was queued for.
 */
class Create extends Base
{
    use HTTP;

    public static function getName()
    {
        return 'createRepositoryUsage';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(Base::HTTP_REQUEST_METHOD_POST)
            ->setHttpPath('/v1/reviews/repositories/:repositoryId/usage')
            ->desc('Create repository usage')
            ->groups(['api'])
            ->label('scope', 'public')
            // Keyed on the caller's address: the limit runs before the secret is checked, so any
            // request param would let an unauthenticated caller pick a fresh bucket. {url} is the
            // route pattern, so the review service gets one bucket per route for every project.
            ->label('abuse', [Limit::attempts(['url', 'ip'], APP_LIMIT_WRITE_RATE_DEFAULT * 10, seconds: APP_LIMIT_WRITE_RATE_PERIOD_DEFAULT)])
            ->param('repositoryId', '', new UID(), 'Repository ID.')
            ->param('projectId', '', new UID(), 'Project ID.')
            ->param('pullNumber', 0, new Range(1, PHP_INT_MAX), 'Pull request number.')
            ->param('commentId', 0, new AnyOf([new Range(1, PHP_INT_MAX), new Text(64)]), 'Provider ID of the comment that was answered: a number, or a string on providers whose IDs are strings.')
            ->param('usage', [], new ArrayList(new Assoc(), APP_LIMIT_ARRAY_PARAMS_SIZE), 'Model calls, each with role, provider, model, inputTokens, outputTokens, durationMs and optional cachedInputTokens and reasoningTokens.')
            ->param('billable', true, new Boolean(), 'Whether the calls answered a question. False when they settled a finding or the answer failed: they are recorded, but the chat is not charged.', true)
            ->inject('request')
            ->inject('response')
            ->inject('dbForPlatform')
            ->inject('getProjectDB')
            ->inject('authorization')
            ->inject('publisherForUsage')
            ->callback($this->action(...));
    }

    public function action(
        string $repositoryId,
        string $projectId,
        int $pullNumber,
        int|string $commentId,
        array $usage,
        bool $billable,
        Request $request,
        Response $response,
        Database $dbForPlatform,
        callable $getProjectDB,
        Authorization $authorization,
        UsagePublisher $publisherForUsage,
    ): void {
        $this->authenticate($request);

        $project = $this->getProject($projectId, $dbForPlatform, $authorization);
        $dbForProject = $getProjectDB($project);

        $chat = $authorization->skip(fn () => $dbForProject->getDocument('reviewChats', $this->getChatId(\strval($commentId))));

        if (
            $chat->isEmpty()
            || $chat->getAttribute('repositoryId') !== $repositoryId
            || $chat->getAttribute('providerPullRequestId') !== (string) $pullNumber
        ) {
            throw new Exception(Exception::REVIEW_CHAT_NOT_FOUND);
        }

        $documents = $this->prepareUsage($usage, 'reviewChats', $chat);

        if (!empty($documents)) {
            // A chat is charged once, with its first billable report: the service marks a report
            // billable only when it posted an answer to a question, so a comment it chose not to
            // answer, a reply that settled a finding and an answer that failed cost nothing. The
            // report that charges the chat stores its first row under the chat's id, which no
            // other row can take, so a later report sees it was charged. The chat row is locked
            // so concurrent reports for it cannot both charge it.
            $charged = $authorization->skip(fn () => $dbForProject->withTransaction(function () use ($dbForProject, $chat, $documents, $billable) {
                $dbForProject->getDocument('reviewChats', $chat->getId(), forUpdate: true);

                $charged = $billable && $dbForProject->getDocument('reviewUsage', $chat->getId())->isEmpty();
                if ($charged) {
                    $documents[0]->setAttribute('$id', $chat->getId());
                }

                $dbForProject->createDocuments('reviewUsage', $documents);

                return $charged;
            }));

            $this->publishTokens($project, $chat, $documents, $publisherForUsage);

            if ($charged) {
                $this->publishUsage($project, $this->getRepositoryUsage($chat)->addMetric(METRIC_REVIEWS_CHATS, 1), $publisherForUsage);
            }
        }

        $response->noContent();
    }

    /**
     * The id of the chat row the webhook handler claimed the comment with (getClaimId() in
     * VCS/Http/GitHub/Reviews): chat-<comment id>, hashed when that is too long, as Origin's are.
     */
    private function getChatId(string $commentId): string
    {
        $id = 'chat-' . $commentId;
        if (\strlen($id) <= 36) {
            return $id;
        }

        return 'chat-' . \substr(\hash('sha256', $commentId), 0, 36 - \strlen('chat-'));
    }
}
