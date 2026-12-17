<?php

namespace Appwrite\Platform;

use Appwrite\Platform\Modules\Account;
use Appwrite\Platform\Modules\Advisor;
use Appwrite\Platform\Modules\Alerts;
use Appwrite\Platform\Modules\Avatars;
use Appwrite\Platform\Modules\Console;
use Appwrite\Platform\Modules\Core;
use Appwrite\Platform\Modules\Databases;
use Appwrite\Platform\Modules\Functions;
use Appwrite\Platform\Modules\GraphQL;
use Appwrite\Platform\Modules\Health;
use Appwrite\Platform\Modules\Locale;
use Appwrite\Platform\Modules\Messaging;
use Appwrite\Platform\Modules\Migrations;
use Appwrite\Platform\Modules\Mock;
use Appwrite\Platform\Modules\Notifications;
use Appwrite\Platform\Modules\Organization;
use Appwrite\Platform\Modules\Presences;
use Appwrite\Platform\Modules\Project;
use Appwrite\Platform\Modules\Projects;
use Appwrite\Platform\Modules\Proxy;
use Appwrite\Platform\Modules\Reviews;
use Appwrite\Platform\Modules\S3;
use Appwrite\Platform\Modules\Sites;
use Appwrite\Platform\Modules\Storage;
use Appwrite\Platform\Modules\Teams;
use Appwrite\Platform\Modules\Tokens;
use Appwrite\Platform\Modules\Usage;
use Appwrite\Platform\Modules\Users;
use Appwrite\Platform\Modules\VCS;
use Appwrite\Platform\Modules\Videos;
use Appwrite\Platform\Modules\Webhooks;
use Utopia\Platform\Module;
use Utopia\Platform\Platform;

class Appwrite extends Platform
{
    public function __construct()
    {
        parent::__construct(new Core());
        $this->addModule(new Account\Module());
        $this->addModule(new Avatars\Module());
        $this->addModule(new Databases\Module());
        $this->addModule(new Projects\Module());
        $this->addModule(new Presences\Module());
        $this->addModule(new Functions\Module());
        $this->addModule(new GraphQL\Module());
        $this->addModule(new Health\Module());
        $this->addModule(new Locale\Module());
        $this->addModule(new Messaging\Module());
        $this->addModule(new Mock\Module());
        $this->addModule(new Notifications\Module());
        $this->addModule(new Sites\Module());
        $this->addModule(new Console\Module());
        $this->addModule(new Proxy\Module());
        $this->addModule(new S3\Module());
        $this->addModule($this->teamsModule());
        $this->addModule(new Tokens\Module());
        $this->addModule(new Users\Module());
        $this->addModule(new Usage\Module());
        $this->addModule(new Storage\Module());
        $this->addModule(new VCS\Module());
        $this->addModule(new Webhooks\Module());
        $this->addModule(new Migrations\Module());
        $this->addModule(new Organization\Module());
        $this->addModule(new Project\Module());
        $this->addModule(new Advisor\Module());
        $this->addModule(new Reviews\Module());
        $this->addModule(new Videos\Module());
        $this->addModule(new Alerts\Module());
    }

    protected function teamsModule(): Module
    {
        return new Teams\Module();
    }
}
