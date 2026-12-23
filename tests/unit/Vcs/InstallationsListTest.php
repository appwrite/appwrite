<?php

namespace Tests\Unit\Vcs;

use Appwrite\Extend\Exception;
use Appwrite\Platform\Modules\VCS\Http\Installations\XList;
use Appwrite\Utopia\Database\Documents\User;
use Appwrite\Utopia\Response;
use Appwrite\Vcs\Factory;
use PHPUnit\Framework\TestCase;
use Utopia\Cache\Adapter\None;
use Utopia\Cache\Cache;
use Utopia\Database\Adapter\Memory;
use Utopia\Database\Attribute;
use Utopia\Database\Collection;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Validator\Authorization;

final class InstallationsListTest extends TestCase
{
    public function testASearchIsRefusedAsAnInvalidQuery(): void
    {
        $authorization = new Authorization();
        $database = new Database(new Memory(), new Cache(new None()));
        $database->setAuthorization($authorization);
        $database->setDatabase('platform')->setNamespace('console');
        $database->create();
        $database->createCollection(Collection::create(id: 'installations', attributes: [Attribute::string('projectInternalId', size: 255)]));

        try {
            (new XList())->action(
                [],
                'term',
                true,
                false,
                $this->createStub(Factory::class),
                $this->createStub(Response::class),
                new Document(['$id' => 'project', '$sequence' => '1']),
                $database,
                new User(),
                $authorization,
            );
            $this->fail('Expected the search to be refused');
        } catch (Exception $error) {
            $this->assertSame([Exception::GENERAL_QUERY_INVALID, 400], [$error->getType(), $error->getCode()]);
        }
    }
}
