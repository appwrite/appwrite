<?php

namespace Appwrite\Platform\Modules\Locale\Http\Locale\Continents;

use Appwrite\Platform\Action;
use Appwrite\SDK\AuthType;
use Appwrite\SDK\Method;
use Appwrite\SDK\Response as SDKResponse;
use Appwrite\Utopia\Database\StaticList;
use Appwrite\Utopia\Database\Validator\Queries\Continents;
use Appwrite\Utopia\Response;
use Utopia\Config\Config;
use Utopia\Database\Document;
use Utopia\Locale\Locale;
use Utopia\Platform\Scope\HTTP;
use Utopia\Validator\Boolean;

class XList extends Action
{
    use HTTP;

    public static function getName(): string
    {
        return 'listContinents';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_GET)
            ->setHttpPath('/v1/locale/continents')
            ->desc('List continents')
            ->groups(['api', 'locale'])
            ->label('scope', 'locale.read')
            ->label('sdk', new Method(
                namespace: 'locale',
                group: null,
                name: 'listContinents',
                description: '/docs/references/locale/list-continents.md',
                auth: [AuthType::ADMIN, AuthType::SESSION, AuthType::KEY, AuthType::JWT],
                responses: [
                    new SDKResponse(
                        code: Response::STATUS_CODE_OK,
                        model: Response::MODEL_CONTINENT_LIST,
                    )
                ]
            ))
            ->param('total', true, new Boolean(true), 'When set to false, the total count returned will be 0 and will not be calculated.', true)
            ->param('queries', [], new Continents(), 'Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of ' . APP_LIMIT_ARRAY_PARAMS_SIZE . ' queries are allowed, each ' . APP_LIMIT_ARRAY_ELEMENT_SIZE . ' characters long. You may filter on the following attributes: ' . \implode(', ', Continents::ALLOWED_ATTRIBUTES), true)
            ->inject('response')
            ->inject('locale')
            ->callback($this->action(...));
    }

    public function action(bool $includeTotal, array $queries, Response $response, Locale $locale): void
    {
        $continents = [];
        foreach (\array_keys(Config::getParam('locale-continents')) as $code) {
            $continents[] = new Document([
                '$id' => $code,
                'name' => $locale->getText('continents.' . \strtolower($code)),
                'code' => $code,
            ]);
        }

        \usort($continents, fn (Document $a, Document $b) => \strcmp($a->getAttribute('name'), $b->getAttribute('name')));

        $list = new StaticList('continents', Continents::attributes(), $continents);
        ['documents' => $documents, 'total' => $total] = $list->find($queries, $includeTotal);

        $response->dynamic(new Document(['continents' => $documents, 'total' => $total]), Response::MODEL_CONTINENT_LIST);
    }
}
