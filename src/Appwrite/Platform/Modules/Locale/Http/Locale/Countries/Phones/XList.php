<?php

namespace Appwrite\Platform\Modules\Locale\Http\Locale\Countries\Phones;

use Appwrite\Platform\Action;
use Appwrite\SDK\AuthType;
use Appwrite\SDK\Method;
use Appwrite\SDK\Response as SDKResponse;
use Appwrite\Utopia\Database\StaticList;
use Appwrite\Utopia\Database\Validator\Queries\Phones;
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
        return 'listCountriesPhones';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_GET)
            ->setHttpPath('/v1/locale/countries/phones')
            ->desc('List countries phone codes')
            ->groups(['api', 'locale'])
            ->label('scope', 'locale.read')
            ->label('sdk', new Method(
                namespace: 'locale',
                group: null,
                name: 'listCountriesPhones',
                description: '/docs/references/locale/list-countries-phones.md',
                auth: [AuthType::ADMIN, AuthType::SESSION, AuthType::KEY, AuthType::JWT],
                responses: [
                    new SDKResponse(
                        code: Response::STATUS_CODE_OK,
                        model: Response::MODEL_PHONE_LIST,
                    )
                ]
            ))
            ->param('total', true, new Boolean(true), 'When set to false, the total count returned will be 0 and will not be calculated.', true)
            ->param('queries', [], new Phones(), 'Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of ' . APP_LIMIT_ARRAY_PARAMS_SIZE . ' queries are allowed, each ' . APP_LIMIT_ARRAY_ELEMENT_SIZE . ' characters long. You may filter on the following attributes: ' . \implode(', ', Phones::ALLOWED_ATTRIBUTES), true)
            ->inject('response')
            ->inject('locale')
            ->callback($this->action(...));
    }

    public function action(bool $includeTotal, array $queries, Response $response, Locale $locale): void
    {
        $codes = Config::getParam('locale-phones');
        \asort($codes);

        $phones = [];
        foreach ($codes as $countryCode => $code) {
            if ($locale->getText('countries.' . \strtolower($countryCode), false) === false) {
                continue;
            }

            $phones[] = new Document([
                '$id' => $countryCode,
                'code' => '+' . $code,
                'countryCode' => $countryCode,
                'countryName' => $locale->getText('countries.' . \strtolower($countryCode)),
            ]);
        }

        $list = new StaticList('phones', Phones::attributes(), $phones);
        ['documents' => $documents, 'total' => $total] = $list->find($queries, $includeTotal);

        $response->dynamic(new Document(['phones' => $documents, 'total' => $total]), Response::MODEL_PHONE_LIST);
    }
}
