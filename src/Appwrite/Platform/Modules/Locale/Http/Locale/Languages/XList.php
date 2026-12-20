<?php

namespace Appwrite\Platform\Modules\Locale\Http\Locale\Languages;

use Appwrite\Platform\Action;
use Appwrite\SDK\AuthType;
use Appwrite\SDK\Method;
use Appwrite\SDK\Response as SDKResponse;
use Appwrite\Utopia\Database\StaticList;
use Appwrite\Utopia\Database\Validator\Queries\Languages;
use Appwrite\Utopia\Response;
use Utopia\Config\Config;
use Utopia\Database\Document;
use Utopia\Platform\Scope\HTTP;
use Utopia\Validator\Boolean;

class XList extends Action
{
    use HTTP;

    public static function getName(): string
    {
        return 'listLanguages';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_GET)
            ->setHttpPath('/v1/locale/languages')
            ->desc('List languages')
            ->groups(['api', 'locale'])
            ->label('scope', 'locale.read')
            ->label('sdk', new Method(
                namespace: 'locale',
                group: null,
                name: 'listLanguages',
                description: '/docs/references/locale/list-languages.md',
                auth: [AuthType::ADMIN, AuthType::SESSION, AuthType::KEY, AuthType::JWT],
                responses: [
                    new SDKResponse(
                        code: Response::STATUS_CODE_OK,
                        model: Response::MODEL_LANGUAGE_LIST,
                    )
                ]
            ))
            ->param('total', true, new Boolean(true), 'When set to false, the total count returned will be 0 and will not be calculated.', true)
            ->param('queries', [], new Languages(), 'Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of ' . APP_LIMIT_ARRAY_PARAMS_SIZE . ' queries are allowed, each ' . APP_LIMIT_ARRAY_ELEMENT_SIZE . ' characters long. You may filter on the following attributes: ' . \implode(', ', Languages::ALLOWED_ATTRIBUTES), true)
            ->inject('response')
            ->callback($this->action(...));
    }

    public function action(bool $includeTotal, array $queries, Response $response): void
    {
        $languages = [];
        foreach (Config::getParam('locale-languages') as $language) {
            $languages[] = new Document([
                '$id' => $language['code'],
                'name' => $language['name'],
                'code' => $language['code'],
                'nativeName' => $language['nativeName'],
            ]);
        }

        $list = new StaticList('languages', Languages::attributes(), $languages);
        ['documents' => $documents, 'total' => $total] = $list->find($queries, $includeTotal);

        $response->dynamic(new Document(['languages' => $documents, 'total' => $total]), Response::MODEL_LANGUAGE_LIST);
    }
}
