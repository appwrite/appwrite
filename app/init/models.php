<?php

use Appwrite\Utopia\Response;
use Appwrite\Utopia\Response\Model\Account;
use Appwrite\Utopia\Response\Model\Alert;
use Appwrite\Utopia\Response\Model\Any;
use Appwrite\Utopia\Response\Model\AttributeBigInt;
use Appwrite\Utopia\Response\Model\AttributeRelationship;
use Appwrite\Utopia\Response\Model\BaseList;
use Appwrite\Utopia\Response\Model\ColumnBigInt;
use Appwrite\Utopia\Response\Model\ColumnIndex;
use Appwrite\Utopia\Response\Model\ColumnRelationship;
use Appwrite\Utopia\Response\Model\Document as ModelDocument;
use Appwrite\Utopia\Response\Model\Escalation;
use Appwrite\Utopia\Response\Model\Execution;
use Appwrite\Utopia\Response\Model\File;
use Appwrite\Utopia\Response\Model\Migration;
use Appwrite\Utopia\Response\Model\MockNumber;
use Appwrite\Utopia\Response\Model\Monitor;
use Appwrite\Utopia\Response\Model\Notification;
use Appwrite\Utopia\Response\Model\Passkey;
use Appwrite\Utopia\Response\Model\PlatformAndroid;
use Appwrite\Utopia\Response\Model\PlatformApple;
use Appwrite\Utopia\Response\Model\PlatformLinux;
use Appwrite\Utopia\Response\Model\PlatformWindows;
use Appwrite\Utopia\Response\Model\PolicyList;
use Appwrite\Utopia\Response\Model\Preferences;
use Appwrite\Utopia\Response\Model\Presence;
use Appwrite\Utopia\Response\Model\Project;
use Appwrite\Utopia\Response\Model\ProjectAuthMethod;
use Appwrite\Utopia\Response\Model\ProjectProtocol;
use Appwrite\Utopia\Response\Model\ProjectService;
use Appwrite\Utopia\Response\Model\Provider;
use Appwrite\Utopia\Response\Model\ResourceToken;
use Appwrite\Utopia\Response\Model\Row;
use Appwrite\Utopia\Response\Model\Rule;
use Appwrite\Utopia\Response\Model\Schedule;
use Appwrite\Utopia\Response\Model\SchemaModel;
use Appwrite\Utopia\Response\Model\Stage;
use Appwrite\Utopia\Response\Model\Table;
use Appwrite\Utopia\Response\Model\Team;
use Appwrite\Utopia\Response\Model\User;
use Appwrite\Utopia\Response\Model\Variable;
use Appwrite\Utopia\Response\Model\Video;
use Appwrite\Utopia\Response\Model\VideoCaption;
use Appwrite\Utopia\Response\Model\VideoProfile;
use Appwrite\Utopia\Response\Model\VideoRendition;
use Appwrite\Utopia\Response\Model\Webhook;

// Declarative response models from app/config/models/*.json
foreach (SchemaModel::allSchemas() as $type => $schema) {
    if ($schema['abstract'] ?? false) {
        continue;
    }

    Response::setModel(new SchemaModel($type));
}

// List wrapper models
foreach (\json_decode((string) \file_get_contents(__DIR__ . '/../config/models/lists.json'), true, 512, JSON_THROW_ON_ERROR) as $list) {
    Response::setModel(new BaseList(
        $list['name'],
        $list['type'],
        $list['key'],
        $list['model'],
        $list['paging'] ?? true,
        $list['public'] ?? true
    ));
}

// Models with custom filter(), matches(), getSampleData(), or dynamic Config enums
foreach ([
    new Account(),
    new Alert(),
    new Any(),
    new AttributeBigInt(),
    new AttributeRelationship(),
    new ColumnBigInt(),
    new ColumnIndex(),
    new ColumnRelationship(),
    new ModelDocument(),
    new Escalation(),
    new Execution(),
    new File(),
    new Migration(),
    new MockNumber(),
    new Monitor(),
    new Notification(),
    new Passkey(),
    new PlatformAndroid(),
    new PlatformApple(),
    new PlatformLinux(),
    new PlatformWindows(),
    new PolicyList(),
    new Preferences(),
    new Presence(),
    new Project(),
    new ProjectAuthMethod(),
    new ProjectProtocol(),
    new ProjectService(),
    new Provider(),
    new ResourceToken(),
    new Row(),
    new Rule(),
    new Schedule(),
    new Stage(),
    new Table(),
    new Team(),
    new User(),
    new Variable(),
    new Video(),
    new VideoCaption(),
    new VideoProfile(),
    new VideoRendition(),
    new Webhook(),
] as $model) {
    Response::setModel($model);
}
