<?php

namespace Appwrite\Platform\Modules\Locale\Http\Locale\Currencies;

use Appwrite\Platform\Action;
use Appwrite\SDK\AuthType;
use Appwrite\SDK\Method;
use Appwrite\SDK\Response as SDKResponse;
use Appwrite\Utopia\Database\StaticList;
use Appwrite\Utopia\Database\Validator\Queries\Currencies;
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
        return 'listCurrencies';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_GET)
            ->setHttpPath('/v1/locale/currencies')
            ->desc('List currencies')
            ->groups(['api', 'locale'])
            ->label('scope', 'locale.read')
            ->label('sdk', new Method(
                namespace: 'locale',
                group: null,
                name: 'listCurrencies',
                description: '/docs/references/locale/list-currencies.md',
                auth: [AuthType::ADMIN, AuthType::SESSION, AuthType::KEY, AuthType::JWT],
                responses: [
                    new SDKResponse(
                        code: Response::STATUS_CODE_OK,
                        model: Response::MODEL_CURRENCY_LIST,
                    )
                ]
            ))
            ->param('total', true, new Boolean(true), 'When set to false, the total count returned will be 0 and will not be calculated.', true)
            ->param('queries', [], new Currencies(), 'Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of ' . APP_LIMIT_ARRAY_PARAMS_SIZE . ' queries are allowed, each ' . APP_LIMIT_ARRAY_ELEMENT_SIZE . ' characters long. You may filter on the following attributes: ' . \implode(', ', Currencies::ALLOWED_ATTRIBUTES), true)
            ->inject('response')
            ->callback($this->action(...));
    }

    public function action(bool $includeTotal, array $queries, Response $response): void
    {
        $currencies = [];
        foreach (Config::getParam('locale-currencies') as $currency) {
            $currencies[] = new Document([
                '$id' => $currency['code'],
                'symbol' => $currency['symbol'],
                'name' => $currency['name'],
                'symbolNative' => $currency['symbolNative'],
                'decimalDigits' => $currency['decimalDigits'],
                // Config mixes ints and floats here; the collection stores floats
                'rounding' => (float) $currency['rounding'],
                'code' => $currency['code'],
                'namePlural' => $currency['namePlural'],
            ]);
        }

        $list = new StaticList('currencies', Currencies::attributes(), $currencies);
        ['documents' => $documents, 'total' => $total] = $list->find($queries, $includeTotal);

        $response->dynamic(new Document(['currencies' => $documents, 'total' => $total]), Response::MODEL_CURRENCY_LIST);
    }
}
