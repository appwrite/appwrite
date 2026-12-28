<?php

namespace Appwrite\Platform\Modules\Reviews\Http\Repositories\Usage;

use Appwrite\Abuse\Limit;
use Appwrite\Event\Publisher\Usage as UsagePublisher;
use Appwrite\Extend\Exception;
use Appwrite\Platform\Modules\Reviews\Base;
use Appwrite\Utopia\Request;
use Appwrite\Utopia\Response;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Exception\Duplicate;
use Utopia\Database\Id;
use Utopia\Database\Query;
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
            ->param('settled', false, new Boolean(true), 'Whether the answer resolved or dismissed a finding. Such a chat is not counted, so it costs no review credit.', true)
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
        bool $settled,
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
            // A chat is counted once, with its first usage: the service reports it only once a
            // model ran, so a comment it chose not to answer without asking one costs nothing.
            // An answer that resolved or dismissed a finding is not counted either: settling a
            // finding is part of the review it came from, and each settles only once. The first
            // report decides, so a retry that settles nothing does not count it later.
            // The chat row is locked so concurrent reports for it cannot both count it, and its
            // first usage has a fixed ID, so a second first usage is refused.
            $answered = $authorization->skip(fn () => $this->createUsage($dbForProject, $chat, $documents));

            $this->publishTokens($project, $chat, $documents, $publisherForUsage);

            if (!$answered && !$settled) {
                $this->publishUsage($project, $this->getRepositoryUsage($chat)->addMetric(METRIC_REVIEWS_CHATS, 1), $publisherForUsage);
            }
        }

        $response->noContent();
    }

    /**
     * Stores the usage of a chat, and returns whether the chat had usage before.
     *
     * @param array<Document> $documents
     */
    private function createUsage(Database $dbForProject, Document $chat, array $documents): bool
    {
        $first = 'first-' . \substr(\hash('sha256', (string) $chat->getSequence()), 0, 36 - \strlen('first-'));

        try {
            return $dbForProject->withTransaction(function () use ($dbForProject, $chat, $documents, $first) {
                $dbForProject->getDocument('reviewChats', $chat->getId(), forUpdate: true);

                $answered = !$dbForProject->findOne('reviewUsage', [
                    Query::equal('resourceType', ['reviewChats']),
                    Query::equal('resourceInternalId', [(string) $chat->getSequence()]),
                ])->isEmpty();

                if (!$answered) {
                    $documents[0]->setAttribute('$id', $first);
                }

                $dbForProject->createDocuments('reviewUsage', $documents);

                return $answered;
            });
        } catch (Duplicate $error) {
            // The check can read a view from before the lock, and miss the report that held it.
            if ($documents[0]->getId() !== $first || $dbForProject->getDocument('reviewUsage', $first)->isEmpty()) {
                throw $error;
            }

            $documents[0]->setAttribute('$id', Id::unique());
            $dbForProject->createDocuments('reviewUsage', $documents);

            return true;
        }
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
