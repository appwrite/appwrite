<?php

namespace Appwrite\Platform\Modules\Proxy\Http\Rules;

use Appwrite\Database\Searches;
use Appwrite\Extend\Exception;
use Appwrite\Platform\Modules\Proxy\Action;
use Appwrite\SDK\AuthType;
use Appwrite\SDK\Method;
use Appwrite\SDK\Response as SDKResponse;
use Appwrite\Utopia\Database\Validator\Queries\Rules;
use Appwrite\Utopia\Response;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Exception\Query as QueryException;
use Utopia\Database\Query;
use Utopia\Database\Validator\Authorization;
use Utopia\Database\Validator\Query\Cursor;
use Utopia\Platform\Scope\HTTP;
use Utopia\Validator\Boolean;
use Utopia\Validator\Text;

class XList extends Action
{
    use HTTP;

    public static function getName()
    {
        return 'listRules';
    }

    public function __construct(...$params)
    {
        parent::__construct(...$params);

        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_GET)
            ->setHttpPath('/v1/proxy/rules')
            ->desc('List rules')
            ->groups(['api', 'proxy'])
            ->label('scope', 'rules.read')
            ->label('sdk', new Method(
                namespace: 'proxy',
                group: 'rules',
                name: 'listRules',
                description: <<<EOT
                Get a list of all the proxy rules. You can use the query params to filter your results.
                EOT,
                auth: [AuthType::ADMIN, AuthType::KEY],
                responses: [
                    new SDKResponse(
                        code: Response::STATUS_CODE_OK,
                        model: Response::MODEL_PROXY_RULE_LIST,
                    )
                ]
            ))
            ->param('queries', [], new Rules(), 'Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/databases#querying-documents). Maximum of ' . APP_LIMIT_ARRAY_PARAMS_SIZE . ' queries are allowed, each ' . APP_LIMIT_ARRAY_ELEMENT_SIZE . ' characters long. You may filter on the following attributes: ' . implode(', ', Rules::ALLOWED_ATTRIBUTES), true)
            ->param('total', true, new Boolean(true), 'When set to false, the total count returned will be 0 and will not be calculated.', true)
            ->param('search', '', new Text(256), 'Search term to filter your list results. Max length: 256 chars.', true, deprecated: true)
            ->inject('response')
            ->inject('project')
            ->inject('dbForPlatform')
            ->inject('authorization')
            ->inject('searches')
            ->callback($this->action(...));
    }

    public function action(
        array $queries,
        bool $total,
        string $search,
        Response $response,
        Document $project,
        Database $dbForPlatform,
        Authorization $authorization,
        Searches $searches,
    ) {
        try {
            $queries = Query::parseQueries($queries);
        } catch (QueryException $e) {
            throw new Exception(Exception::GENERAL_QUERY_INVALID, $e->getMessage());
        }

        if (!empty($search)) {
            $queries[] = Query::search('search', $search);
        }

        $queries[] = Query::equal('projectInternalId', [$project->getSequence()]);

        $cursor = Query::getCursorQueries($queries, false);
        $cursor = \reset($cursor);

        if ($cursor !== false) {
            $validator = new Cursor();
            if (!$validator->isValid($cursor)) {
                throw new Exception(Exception::GENERAL_QUERY_INVALID, $validator->getDescription());
            }

            $ruleId = $cursor->getValue();
            $cursorDocument = $authorization->skip(fn () => $dbForPlatform->getDocument('rules', $ruleId));

            if ($cursorDocument->isEmpty() || $cursorDocument->getAttribute('projectInternalId') !== $project->getSequence()) {
                throw new Exception(Exception::GENERAL_CURSOR_NOT_FOUND, "Rule '{$ruleId}' for the 'cursor' value not found.");
            }

            $cursor->setValue($cursorDocument);
        }

        $filterQueries = Query::groupByType($queries)->filters;

        try {
            [$rules, $total] = $searches->run(
                $dbForPlatform,
                $queries,
                fn (): array => $authorization->skip(fn () => $dbForPlatform->find('rules', $queries)),
                $total ? fn (): int => $authorization->skip(fn () => $dbForPlatform->count('rules', $filterQueries, APP_LIMIT_COUNT)) : null,
            );
        } catch (QueryException $e) {
            throw new Exception(Exception::GENERAL_QUERY_INVALID, $e->getMessage());
        }

        foreach ($rules as $rule) {
            $certificate = $authorization->skip(fn () => $dbForPlatform->getDocument('certificates', $rule->getAttribute('certificateId', '')));

            // Give priority to certificate generation logs if present
            if (!empty($certificate->getAttribute('logs', ''))) {
                $rule->setAttribute('logs', $certificate->getAttribute('logs', ''));
            }

            $rule->setAttribute('renewAt', $certificate->getAttribute('renewDate', ''));
            $rule->setAttribute('expireAt', $certificate->getAttribute('expireDate', ''));
            $rule->setAttribute('certificateStatus', $certificate->getAttribute('status', ''));

            // Rename 'created' status to 'unverified' for consistency.
            // 'verifying' and 'verified' statuses stay as is.
            // 'unverified' in the meaning of failed certificate generation stays as is.
            if ($rule->getAttribute('status') === 'created') {
                $rule->setAttribute('status', 'unverified');
            }
        }

        $response->dynamic(new Document([
            'rules' => $rules,
            'total' => $total,
        ]), Response::MODEL_PROXY_RULE_LIST);
    }
}
