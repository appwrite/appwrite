<?php

declare(strict_types=1);

namespace Tests\Unit\Platform\Modules\Console;

use Appwrite\Console\ChangelogReads;
use Appwrite\Extend\Exception;
use Appwrite\Platform\Modules\Console\Http\Changelog\Seen\Get;
use Appwrite\Platform\Modules\Console\Http\Changelog\Seen\Update;
use Appwrite\Utopia\Response;
use PHPUnit\Framework\TestCase;
use Utopia\Cache\Adapter\None;
use Utopia\Cache\Cache;
use Utopia\Database\Adapter\Memory;
use Utopia\Database\Attribute;
use Utopia\Database\Collection;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Filter;

final class ChangelogSeenTest extends TestCase
{
    public function testTwoClientsMergeReceiptsAndRejectAnAccountSwitch(): void
    {
        $db = new Database(new Memory(), new Cache(new None()));
        $db->getAuthorization()->disable();
        $db->setDatabase('platform')->setNamespace('seen');
        $db->create();
        $db->createCollection(Collection::create(id: 'users', attributes: [
            Attribute::string(key: 'prefs', size: 65535, filters: [Filter::Json]),
        ]));
        $project = new Document(['$id' => 'console']);
        $ada = $db->createDocument('users', new Document(['$id' => 'ada']));
        $ben = $db->createDocument('users', new Document(['$id' => 'ben']));
        $response = $this->createStub(Response::class);
        $reply = [];
        $response->method('json')->willReturnCallback(static function (array $body) use (&$reply): void {
            $reply = $body;
        });

        $update = new Update();
        $update->action('ada', ['first'], $project, $ada, $db, $response);
        // Console loaded before Beep read "first". Replaying its batch must retain both reads.
        $update->action('ada', ['second', 'second'], $project, $ada, $db, $response);
        $update->action('ada', ['first'], $project, $ada, $db, $response);
        (new Get())->action('ada', $project, $db->getDocument('users', 'ada'), $response);
        $this->assertSame(['slugs' => ['first', 'second']], $reply);

        // A settings save near the column limit evicts the oldest receipt first.
        $settings = ['note' => str_repeat('x', 65488)];
        $saved = ChangelogReads::replacePrefs($db, 'ada', $settings);
        $this->assertSame($settings['note'], $saved->getAttribute('prefs')['note']);
        $this->assertSame(['second'], ChangelogReads::seen($saved));
        $saved = ChangelogReads::record($db, 'ada', ['third']);
        $this->assertSame(['third'], ChangelogReads::seen($saved));
        $saved = ChangelogReads::replacePrefs($db, 'ada', ['note' => str_repeat('x', 65520)]);
        $this->assertSame([], ChangelogReads::seen($saved));

        try {
            $update->action('ada', ['queued-on-phone'], $project, $ben, $db, $response);
            self::fail('A pending read crossed accounts.');
        } catch (Exception $error) {
            $this->assertSame(Exception::USER_UNAUTHORIZED, $error->getType());
        }
        (new Get())->action('ben', $project, $db->getDocument('users', 'ben'), $response);
        $this->assertSame(['slugs' => []], $reply);
    }
}
