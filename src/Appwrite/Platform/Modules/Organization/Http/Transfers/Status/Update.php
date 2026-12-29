<?php

namespace Appwrite\Platform\Modules\Organization\Http\Transfers\Status;

use Appwrite\Abuse\Limit;
use Appwrite\Event\Context\Audit as AuditContext;
use Appwrite\Event\Message\Delete as DeleteMessage;
use Appwrite\Event\Publisher\Delete as DeletePublisher;
use Appwrite\Event\Realtime;
use Appwrite\Extend\Exception;
use Appwrite\Platform\Modules\Organization\Http\Transfers\Action;
use Appwrite\Platform\Modules\Projects\Move;
use Appwrite\Screenshots\Access;
use Appwrite\SDK\AuthType;
use Appwrite\SDK\Method;
use Appwrite\SDK\Response as SDKResponse;
use Appwrite\Utopia\Database\Documents\User;
use Appwrite\Utopia\Response;
use Utopia\Console\Console;
use Utopia\Database\Database;
use Utopia\Database\DateTime;
use Utopia\Database\Document;
use Utopia\Database\Query;
use Utopia\Database\Validator\Authorization;
use Utopia\Database\Validator\UID;
use Utopia\Platform\Scope\HTTP;
use Utopia\Span\Span;
use Utopia\Validator\Text;

class Update extends Action
{
    use HTTP;
    use Move;

    public static function getName()
    {
        return 'updateProjectTransferStatus';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_PATCH)
            ->setHttpPath('/v1/organization/transfers/:transferId/status')
            ->desc('Update project transfer status')
            ->groups(['api', 'organization'])
            ->label('scope', 'projects.write')
            ->label('audits.event', 'transfer.update')
            ->label('audits.resource', 'project/{response.$id}')
            ->label('abuse', [Limit::attempts(['ip', 'url'], 10)])
            ->label('sdk', new Method(
                namespace: 'organization',
                group: 'transfers',
                name: 'updateProjectTransferStatus',
                description: <<<EOT
                Claim a project with the transfer ID and secret its owner shared with you. The project moves to your organization, and the transfer can't be used again. Pass a name to rename the project as you claim it.

                Once claimed, getting the transfer with its secret answers with the status `accepted` instead of an error.

                The project's API keys and integrity debug tokens are deleted, because the previous owner may still hold them. Create new ones for the project once you have claimed it.

                The project's Git connections are removed too, because they act with the previous owner's Git accounts. Its functions and sites keep their active deployments but are disconnected from their repositories. Connect your own Git account to deploy from a repository again.
                EOT,
                auth: [AuthType::ADMIN, AuthType::ORGANIZATION],
                responses: [
                    new SDKResponse(
                        code: Response::STATUS_CODE_OK,
                        model: Response::MODEL_PROJECT,
                    )
                ]
            ))
            ->param('transferId', '', new UID(), 'Transfer ID.')
            ->param('secret', '', new Text(256), 'Transfer secret.')
            ->param('name', '', new Text(128), 'New project name. Leave empty to keep the current name.', true)
            ->inject('response')
            ->inject('dbForPlatform')
            ->inject('team')
            ->inject('targetUser')
            ->inject('authorization')
            ->inject('auditContext')
            ->inject('queueForRealtime')
            ->inject('getProjectDB')
            ->inject('publisherForDeletes')
            ->callback($this->action(...));
    }

    public function action(
        string $transferId,
        string $secret,
        string $name,
        Response $response,
        Database $dbForPlatform,
        Document $team,
        User $targetUser,
        Authorization $authorization,
        AuditContext $auditContext,
        Realtime $queueForRealtime,
        callable $getProjectDB,
        DeletePublisher $publisherForDeletes,
    ) {
        [$transfer, $project] = $this->getClaimableTransfer($transferId, $secret, $team, $targetUser, $dbForPlatform, $authorization);

        $auditContext->project = $project;

        $permissions = $this->getPermissions($team->getId(), $project->getId());

        $name = \trim($name);
        $attributes = [];
        if ($name !== '') {
            $attributes = [
                'name' => $name,
                'search' => implode(' ', [$project->getId(), $name]),
            ];
        }

        // All or nothing: a failed claim leaves the project where it was and the transfer usable
        [$project, $installations] = $authorization->skip(fn () => $dbForPlatform->withTransaction(function () use ($dbForPlatform, $transfer, $project, $team, $permissions, $attributes) {
            $installations = $this->claim($dbForPlatform, $transfer, $project, $team);

            return [$this->moveProject($dbForPlatform, $project, $team, $permissions, $attributes), $installations];
        }));

        $authorization->skip(fn () => $this->announceMove($dbForPlatform, $project, $team, $queueForRealtime));

        $this->disconnectGit($project, $installations, $publisherForDeletes);

        // The claim has committed, so a screenshot failure is recorded rather than reported as a failed claim
        try {
            (new Access($dbForPlatform))->grant($getProjectDB($project), $project);
        } catch (\Throwable $th) {
            Span::add('screenshots.error', $th->getMessage());
        }

        $response->dynamic($project, Response::MODEL_PROJECT);
    }

    /**
     * Find the transfer and the project it moves, and check the organization may claim it now.
     *
     * @return array{0: Document, 1: Document} the transfer and its project
     */
    protected function getClaimableTransfer(string $transferId, string $secret, Document $team, User $targetUser, Database $dbForPlatform, Authorization $authorization): array
    {
        if ($team->isEmpty()) {
            throw new Exception(Exception::TEAM_NOT_FOUND);
        }

        // Taking a project in is the same move as giving one away, so the claiming
        // organization answers for it with an owner too. An organization key holds no membership, so it is refused
        if (!$targetUser->isOwner($dbForPlatform, $team->getSequence() ?? '')) {
            throw new Exception(Exception::USER_UNAUTHORIZED, 'Claiming a project requires the owner role on the organization claiming it.');
        }

        $transfer = $authorization->skip(fn () => $dbForPlatform->getDocument('transfers', $transferId));

        if ($transfer->isEmpty() || $transfer->getAttribute('resourceType') !== 'projects') {
            throw new Exception(Exception::TRANSFER_NOT_FOUND);
        }

        if (!\hash_equals($transfer->getAttribute('secret'), $secret)) {
            throw new Exception(Exception::TRANSFER_INVALID_SECRET);
        }

        $project = $authorization->skip(fn () => $this->getProject($transfer, $dbForPlatform));

        // Ahead of the expiry and recipient checks, which an accepted transfer fails for everyone
        if ($this->isAccepted($transfer, $project)) {
            throw new Exception(Exception::TRANSFER_ALREADY_ACCEPTED);
        }

        if (DateTime::formatTz($transfer->getAttribute('expire')) < DateTime::formatTz(DateTime::now())) {
            throw new Exception(Exception::TRANSFER_EXPIRED);
        }

        $recipientInternalId = $transfer->getAttribute('recipientInternalId', '');
        if ($recipientInternalId !== '' && $recipientInternalId !== $team->getSequence()) {
            throw new Exception(Exception::TRANSFER_RECIPIENT_MISMATCH);
        }

        // The project was deleted or moved some other way after the transfer was created
        if ($project->isEmpty() || $project->getAttribute('teamInternalId') !== $transfer->getAttribute('senderInternalId')) {
            throw new Exception(Exception::TRANSFER_NOT_FOUND);
        }

        if ($project->getAttribute('teamInternalId') === $team->getSequence()) {
            throw new Exception(Exception::TRANSFER_ALREADY_OWNED);
        }

        return [$transfer, $project];
    }

    /**
     * The claim's part of the move, run first in its transaction: take the transfer, and revoke what the
     * previous owner issued for the project, since they may still hold it.
     *
     * That includes the project's Git connections. An installation acts with the previous owner's Git
     * account, a GitHub App installed on it or a member's own OAuth token, and reaches every repository
     * that account does, not only the project's. Pass what this returns to disconnectGit() once the
     * transaction has committed, to unlink the functions and sites that used them.
     *
     * @param Document $team the organization claiming the project
     * @param array<string> $keepKeys IDs of the project's keys that go with it to the new owner
     * @return array<Document> the installations removed from the project
     */
    protected function claim(Database $dbForPlatform, Document $transfer, Document $project, Document $team, array $keepKeys = []): array
    {
        // Locked, so a concurrent claim waits here and then finds the transfer gone or the project moved,
        // and a key created for the project waits for the claim and then finds it gone (see Keys\Create)
        $locked = $dbForPlatform->getDocument('transfers', $transfer->getId(), forUpdate: true);
        $current = $this->getProject($transfer, $dbForPlatform, forUpdate: true);
        if ($locked->isEmpty() || $current->getAttribute('teamInternalId') !== $locked->getAttribute('senderInternalId')) {
            throw new Exception($this->isAccepted($locked, $current) ? Exception::TRANSFER_ALREADY_ACCEPTED : Exception::TRANSFER_NOT_FOUND);
        }

        $installations = $this->revoke($dbForPlatform, $project, $keepKeys);

        $dbForPlatform->deleteDocuments('integrityDebugTokens', [
            Query::equal('projectInternalId', [$project->getSequence()]),
        ]);

        // Every other link for the project, so none can be used again
        $dbForPlatform->deleteDocuments('transfers', [
            Query::equal('resourceType', ['projects']),
            Query::equal('resourceInternalId', [$project->getSequence()]),
            Query::notEqual('$id', $transfer->getId()),
        ]);

        // This one records who accepted it, so its link answers as accepted. It expires as it was created, which
        // no link can be made with, so nothing else reads as accepted and it can't move the project again
        $dbForPlatform->updateDocument('transfers', $transfer->getId(), new Document([
            'recipientType' => 'teams',
            'recipientId' => $team->getId(),
            'recipientInternalId' => $team->getSequence(),
            'expire' => $transfer->getCreatedAt(),
        ]));

        return $installations;
    }

    /**
     * Remove the keys and Git connections the previous owner issued for the project, in the claim's transaction.
     *
     * @param array<string> $keepKeys IDs of the project's keys that go with it to the new owner
     * @return array<Document> the installations removed from the project
     */
    protected function revoke(Database $dbForPlatform, Document $project, array $keepKeys = []): array
    {
        $dbForPlatform->deleteDocuments('keys', [
            Query::equal('resourceType', ['projects']),
            Query::equal('resourceInternalId', [$project->getSequence()]),
            ...\array_map(fn (string $id) => Query::notEqual('$id', $id), $keepKeys),
        ]);

        $installations = [];
        $dbForPlatform->deleteDocuments('installations', [
            Query::equal('projectInternalId', [$project->getSequence()]),
        ], onNext: function (Document $installation) use (&$installations) {
            $installations[] = $installation;
        });

        // The repositories and pull request comments the installations served, as deleting the project removes them
        foreach (['repositories', 'vcsComments'] as $collection) {
            $dbForPlatform->deleteDocuments($collection, [
                Query::equal('projectInternalId', [$project->getSequence()]),
            ]);
        }

        return $installations;
    }

    /**
     * Once the claim has committed: unlink the project's functions and sites from the installations claim()
     * removed, clearing their repository, branch and root directory, as deleting an installation does.
     * Their active deployments keep serving.
     *
     * @param array<Document> $installations
     */
    protected function disconnectGit(Document $project, array $installations, DeletePublisher $publisherForDeletes): void
    {
        foreach ($installations as $installation) {
            // Each installation gets its own attempt, so one failed publish leaves the rest queued
            try {
                $queued = $publisherForDeletes->enqueue(new DeleteMessage(
                    project: $project,
                    type: DELETE_TYPE_DOCUMENT,
                    document: $installation,
                ));
            } catch (\Throwable $th) {
                $queued = false;
                Span::add('transfer.vcs.disconnect.exception', $th->getMessage());
            }

            // The claim has committed and the installation is gone, so its credentials are already out of reach.
            // A job the queue refused leaves only stale Git settings on functions and sites, which their next
            // Git build clears when it finds the installation missing (see Builds::disconnectVcs()).
            if ($queued === false) {
                Span::add('transfer.vcs.disconnect.error', $installation->getId());
                Console::warning('Failed to queue the Git disconnect of installation ' . $installation->getId() . ' for claimed project ' . $project->getId());
            }
        }
    }
}
