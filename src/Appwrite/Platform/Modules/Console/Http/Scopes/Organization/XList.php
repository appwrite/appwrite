<?php

namespace Appwrite\Platform\Modules\Console\Http\Scopes\Organization;

use Appwrite\SDK\AuthType;
use Appwrite\SDK\ContentType;
use Appwrite\SDK\Method;
use Appwrite\SDK\Response as SDKResponse;
use Appwrite\Utopia\Database\StaticList;
use Appwrite\Utopia\Database\Validator\Queries\Scopes;
use Appwrite\Utopia\Response;
use Utopia\Config\Config;
use Utopia\Database\Document;
use Utopia\Platform\Action;
use Utopia\Platform\Scope\HTTP;
use Utopia\Validator\Boolean;

class XList extends Action
{
    use HTTP;

    public static function getName(): string
    {
        return 'listConsoleOrganizationScopes';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_GET)
            ->setHttpPath('/v1/console/scopes/organization')
            ->desc('List organization scopes')
            ->groups(['api'])
            ->label('scope', 'public')
            ->label('sdk', new Method(
                namespace: 'console',
                group: 'console',
                name: 'listOrganizationScopes',
                description: 'List all scopes available for organization API keys, along with a description for each scope.',
                auth: [AuthType::ADMIN],
                responses: [
                    new SDKResponse(
                        code: Response::STATUS_CODE_OK,
                        model: Response::MODEL_CONSOLE_KEY_SCOPE_LIST,
                    )
                ],
                contentType: ContentType::JSON
            ))
            ->param('total', true, new Boolean(true), 'When set to false, the total count returned will be 0 and will not be calculated.', true)
            ->param('queries', [], new Scopes(), 'Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of ' . APP_LIMIT_ARRAY_PARAMS_SIZE . ' queries are allowed, each ' . APP_LIMIT_ARRAY_ELEMENT_SIZE . ' characters long. You may filter on the following attributes: ' . \implode(', ', Scopes::ALLOWED_ATTRIBUTES), true)
            ->inject('response')
            ->callback($this->action(...));
    }

    public function action(bool $includeTotal, array $queries, Response $response): void
    {
        $scopes = [];
        foreach (Config::getParam('organizationScopes', []) as $scopeId => $scope) {
            $scopes[] = new Document([
                '$id' => $scopeId,
                'description' => $scope['description'] ?? '',
                'category' => $scope['category'] ?? '',
                'deprecated' => $scope['deprecated'] ?? false,
            ]);
        }

        $list = new StaticList('scopes', Scopes::attributes(), $scopes);
        ['documents' => $documents, 'total' => $total] = $list->find($queries, $includeTotal);

        $response->dynamic(new Document([
            'total' => $total,
            'scopes' => $documents,
        ]), Response::MODEL_CONSOLE_KEY_SCOPE_LIST);
    }
}
