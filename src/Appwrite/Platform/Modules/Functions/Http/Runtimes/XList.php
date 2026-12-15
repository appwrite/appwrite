<?php

namespace Appwrite\Platform\Modules\Functions\Http\Runtimes;

use Appwrite\Platform\Modules\Compute\Base;
use Appwrite\SDK\AuthType;
use Appwrite\SDK\Method;
use Appwrite\SDK\Response as SDKResponse;
use Appwrite\Utopia\Database\StaticList;
use Appwrite\Utopia\Database\Validator\Queries\FunctionRuntimes;
use Appwrite\Utopia\Response;
use Utopia\Config\Config;
use Utopia\Database\Document;
use Utopia\Platform\Action;
use Utopia\Platform\Scope\HTTP;
use Utopia\System\System;
use Utopia\Validator\Boolean;

class XList extends Base
{
    use HTTP;

    public static function getName()
    {
        return 'listRuntimes';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_GET)
            ->setHttpPath('/v1/functions/runtimes')
            ->groups(['api'])
            ->desc('List runtimes')
            ->label('scope', 'public')
            ->label('resourceType', RESOURCE_TYPE_FUNCTIONS)
            ->label('sdk', new Method(
                namespace: 'functions',
                group: 'runtimes',
                name: 'listRuntimes',
                description: <<<EOT
                Get a list of all runtimes that are currently active on your instance.
                EOT,
                auth: [AuthType::ADMIN, AuthType::KEY],
                responses: [
                    new SDKResponse(
                        code: Response::STATUS_CODE_OK,
                        model: Response::MODEL_RUNTIME_LIST,
                    )
                ]
            ))
            ->param('total', true, new Boolean(true), 'When set to false, the total count returned will be 0 and will not be calculated.', true)
            ->param('queries', [], new FunctionRuntimes(), 'Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of ' . APP_LIMIT_ARRAY_PARAMS_SIZE . ' queries are allowed, each ' . APP_LIMIT_ARRAY_ELEMENT_SIZE . ' characters long. You may filter on the following attributes: ' . \implode(', ', FunctionRuntimes::ALLOWED_ATTRIBUTES), true)
            ->inject('response')
            ->callback($this->action(...));
    }

    public function action(bool $includeTotal, array $queries, Response $response)
    {
        $allowList = \array_filter(\explode(',', System::getEnv('_APP_FUNCTIONS_RUNTIMES', '')));

        $runtimes = [];
        foreach (Config::getParam('runtimes') as $id => $runtime) {
            if (!empty($allowList) && !\in_array($id, $allowList)) {
                continue;
            }

            $runtimes[] = new Document([
                '$id' => $id,
                'key' => $runtime['key'],
                'name' => $runtime['name'],
                'version' => $runtime['version'],
                'base' => $runtime['base'],
                'image' => $runtime['image'],
                'logo' => $runtime['logo'],
                'supports' => $runtime['supports'],
            ]);
        }

        $list = new StaticList('runtimes', FunctionRuntimes::attributes(), $runtimes);
        ['documents' => $documents, 'total' => $total] = $list->find($queries, $includeTotal);

        $response->dynamic(new Document([
            'total' => $total,
            'runtimes' => $documents,
        ]), Response::MODEL_RUNTIME_LIST);
    }
}
