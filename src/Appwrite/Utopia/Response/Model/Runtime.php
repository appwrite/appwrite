<?php

namespace Appwrite\Utopia\Response\Model;

use Appwrite\Utopia\Response;
use Appwrite\Utopia\Response\Model;

class Runtime extends Model
{
    public function __construct()
    {
        $this
            ->addRule('$id', [
                'type' => self::TYPE_STRING,
                'description' => 'Runtime ID.',
                'default' => '',
                'example' => 'python-3.8',
            ])
            ->addRule('key', [
                'type' => self::TYPE_STRING,
                'description' => 'Parent runtime key.',
                'default' => '',
                'example' => 'python',
            ])
            ->addRule('name', [
                'type' => self::TYPE_STRING,
                'description' => 'Runtime Name.',
                'default' => '',
                'example' => 'Python'
            ])
            ->addRule('version', [
                'type' => self::TYPE_STRING,
                'description' => 'Runtime version.',
                'default' => '',
                'example' => '3.8',
            ])
            ->addRule('base', [
                'type' => self::TYPE_STRING,
                'description' => 'Base Docker image used to build the runtime.',
                'default' => '',
                'example' => 'python:3.8-alpine',
            ])
            ->addRule('image', [
                'type' => self::TYPE_STRING,
                'description' => 'Image name of Docker Hub.',
                'default' => '',
                'example' => 'appwrite\/runtime-for-python:3.8',
            ])
            ->addRule('logo', [
                'type' => self::TYPE_STRING,
                'description' => 'Name of the logo image.',
                'default' => '',
                'example' => 'python.png',
            ])
            ->addRule('supports', [
                'type' => self::TYPE_STRING,
                'description' => 'List of supported architectures.',
                'default' => '',
                'example' => 'amd64',
                'array' => true,
            ])
            ->addRule('stage', [
                'type' => self::TYPE_STRING,
                'description' => 'Lifecycle stage of the runtime version: supported, deprecated, frozen, migrated or removed. More stages may be added.',
                'default' => 'supported',
                'example' => 'supported',
            ])
            ->addRule('deprecatedAt', [
                'type' => self::TYPE_DATETIME,
                'description' => 'Date the runtime version is deprecated: it can no longer be picked for new functions and sites, or switched to, in ISO 8601 format. Null when not scheduled.',
                'default' => null,
                'required' => false,
                'example' => self::TYPE_DATETIME_EXAMPLE,
            ])
            ->addRule('frozenAt', [
                'type' => self::TYPE_DATETIME,
                'description' => 'Date the runtime version is frozen: new builds on it are refused, in ISO 8601 format. Null when not scheduled.',
                'default' => null,
                'required' => false,
                'example' => self::TYPE_DATETIME_EXAMPLE,
            ])
            ->addRule('migratedAt', [
                'type' => self::TYPE_DATETIME,
                'description' => 'Date the runtime version is migrated: Appwrite moves the functions and sites still on it to its replacement, in ISO 8601 format. Null when not scheduled.',
                'default' => null,
                'required' => false,
                'example' => self::TYPE_DATETIME_EXAMPLE,
            ])
            ->addRule('removedAt', [
                'type' => self::TYPE_DATETIME,
                'description' => 'Date the runtime version is removed from this server, in ISO 8601 format. Null when not scheduled.',
                'default' => null,
                'required' => false,
                'example' => self::TYPE_DATETIME_EXAMPLE,
            ])
            ->addRule('replacement', [
                'type' => self::TYPE_STRING,
                'description' => 'Runtime version that functions and sites on this version are migrated to. Null when not scheduled.',
                'default' => null,
                'required' => false,
                'example' => 'node-26',
            ])
        ;
    }

    /**
     * Get Name
     *
     * @return string
     */
    public function getName(): string
    {
        return 'Runtime';
    }

    /**
     * Get Type
     *
     * @return string
     */
    public function getType(): string
    {
        return Response::MODEL_RUNTIME;
    }
}
