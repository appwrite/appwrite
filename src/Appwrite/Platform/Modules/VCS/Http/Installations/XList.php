<?php

namespace Appwrite\Platform\Modules\VCS\Http\Installations;

use Appwrite\Extend\Exception;
use Appwrite\Platform\Action;
use Appwrite\SDK\AuthType;
use Appwrite\SDK\Method;
use Appwrite\SDK\Response as SDKResponse;
use Appwrite\Utopia\Database\Documents\User;
use Appwrite\Utopia\Database\Validator\Queries\Installations;
use Appwrite\Utopia\Response;
use Appwrite\Vcs\Factory as VcsFactory;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Exception\Order as OrderException;
use Utopia\Database\Exception\Query as QueryException;
use Utopia\Database\PermissionType;
use Utopia\Database\Query;
use Utopia\Database\Validator\Authorization;
use Utopia\Database\Validator\Query\Cursor;
use Utopia\Platform\Scope\HTTP;
use Utopia\Query\Method as QueryMethod;
use Utopia\Validator\Boolean;
use Utopia\Validator\Text;

class XList extends Action
{
    use HTTP;

    public static function getName()
    {
        return 'listInstallations';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_GET)
            ->setHttpPath('/v1/vcs/installations')
            ->desc('List installations')
            ->groups(['api', 'vcs'])
            ->label('scope', 'vcs.read')
            ->label('resourceType', RESOURCE_TYPE_VCS)
            ->label('sdk', new Method(
                namespace: 'vcs',
                group: 'installations',
                name: 'listInstallations',
                description: '/docs/references/vcs/list-installations.md',
                auth: [AuthType::ADMIN],
                responses: [
                    new SDKResponse(
                        code: Response::STATUS_CODE_OK,
                        model: Response::MODEL_INSTALLATION_LIST,
                    )
                ]
            ))
            ->param('queries', [], new Installations(), 'Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of ' . APP_LIMIT_ARRAY_PARAMS_SIZE . ' queries are allowed, each ' . APP_LIMIT_ARRAY_ELEMENT_SIZE . ' characters long. You may filter on the following attributes: ' . implode(', ', Installations::ALLOWED_ATTRIBUTES), true)
            ->param('search', '', new Text(256), 'Search term to filter your list results. Max length: 256 chars.', true)
            ->param('total', true, new Boolean(true), 'When set to false, the total count returned will be 0 and will not be calculated.', true)
            ->param('shared', false, new Boolean(true), 'When set to true, lists GitHub organization installations of the other projects in this project\'s organization instead, which can be reused with the create installation endpoint.', true)
            ->inject('vcsFactory')
            ->inject('response')
            ->inject('project')
            ->inject('dbForPlatform')
            ->inject('user')
            ->inject('authorization')
            ->callback($this->action(...));
    }

    public function action(
        array $queries,
        string $search,
        bool $includeTotal,
        bool $shared,
        VcsFactory $vcsFactory,
        Response $response,
        Document $project,
        Database $dbForPlatform,
        User $user,
        Authorization $authorization
    ) {
        try {
            $queries = Query::parseQueries($queries);
        } catch (QueryException $e) {
            throw new Exception(Exception::GENERAL_QUERY_INVALID, $e->getMessage());
        }

        if ($shared) {
            // Admin requests run with authorization disabled, so keep only projects the caller can read
            $roles = $user->getRoles($authorization);
            $projectInternalIds = [];
            $cursor = null;

            do {
                $projects = $dbForPlatform->find('projects', \array_filter([
                    Query::equal('teamInternalId', [$project->getAttribute('teamInternalId')]),
                    Query::notEqual('$sequence', $project->getSequence()),
                    Query::orderAsc('$sequence'),
                    Query::limit(APP_LIMIT_SUBQUERY),
                    $cursor === null ? null : Query::cursorAfter($cursor),
                ]));

                foreach ($projects as $sibling) {
                    if (!empty(\array_intersect($sibling->getPermissionsByType(PermissionType::Read), $roles))) {
                        $projectInternalIds[] = $sibling->getSequence();
                    }
                }

                $cursor = \end($projects) ?: null;
            } while (\count($projects) === APP_LIMIT_SUBQUERY);

            $queries[] = Query::equal('provider', ['github']);
            $queries[] = Query::equal('personal', [false]);
            $queries[] = Query::equal('projectInternalId', $projectInternalIds ?: ['']);
        } else {
            $queries[] = Query::equal('projectInternalId', [$project->getSequence()]);
        }

        if (!empty($search)) {
            $queries[] = Query::search('search', $search);
        }

        /**
         * Get cursor document if there was a cursor query, we use array_filter and reset for reference $cursor to $queries
         */
        $cursor = \array_filter($queries, function ($query) {
            return \in_array($query->getMethod(), [QueryMethod::CursorAfter, QueryMethod::CursorBefore]);
        });
        $cursor = reset($cursor);
        if ($cursor) {
            /** @var Query $cursor */

            $validator = new Cursor();
            if (!$validator->isValid($cursor)) {
                throw new Exception(Exception::GENERAL_QUERY_INVALID, $validator->getDescription());
            }

            $installationId = $cursor->getValue();
            $cursorDocument = $dbForPlatform->getDocument('installations', $installationId);

            if ($cursorDocument->isEmpty()) {
                throw new Exception(Exception::GENERAL_CURSOR_NOT_FOUND, "Installation '{$installationId}' for the 'cursor' value not found.");
            }

            $cursor->setValue($cursorDocument);
        }

        $filterQueries = Query::groupByType($queries)->filters;
        try {
            $results = $dbForPlatform->find('installations', $queries);
            $total = $includeTotal ? $dbForPlatform->count('installations', $filterQueries, APP_LIMIT_COUNT) : 0;
        } catch (OrderException $e) {
            throw new Exception(Exception::DATABASE_QUERY_ORDER_NULL, "The order attribute '{$e->getAttribute()}' had a null value. Cursor pagination requires all documents order attribute values are non-null.");
        } catch (QueryException $e) {
            throw new Exception(Exception::GENERAL_QUERY_INVALID, $e->getMessage());
        }

        foreach ($results as $installation) {
            $provider = $installation->getAttribute('provider', '');
            if ($vcsFactory->isConfigured($provider)) {
                $installation->setAttribute('organizationUrl', $vcsFactory->fromProviderForBrowser($provider)->getOrganizationUrl($installation->getAttribute('organization', '')));
            }
        }

        $response->dynamic(new Document([
            'installations' => $results,
            'total' => $total,
        ]), Response::MODEL_INSTALLATION_LIST);
    }
}
