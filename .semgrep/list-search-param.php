<?php

class XList extends Action
{
    public function __construct()
    {
        // ruleid: php.appwrite.list-search-param
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_GET)
            ->setHttpPath('/v1/things')
            ->groups(['api', 'things'])
            ->label('scope', 'things.read')
            ->param('queries', [], new Things(), 'Array of query strings.', true)
            ->param('search', '', new Text(256), 'Search term.', true)
            ->callback($this->action(...));
    }
}

class Listing extends Action
{
    public function __construct()
    {
        // ok: php.appwrite.list-search-param
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_GET)
            ->setHttpPath('/v1/things')
            ->groups(['api', 'things'])
            ->label('scope', 'things.read')
            ->param('queries', [], new Things(), 'Array of query strings.', true)
            ->param('total', true, new Boolean(true), 'Count the total.', true)
            ->callback($this->action(...));
    }
}
