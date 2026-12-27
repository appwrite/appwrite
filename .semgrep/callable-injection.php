<?php

class Create extends Action
{
    public function action(
        string $name,
        // ruleid: php.appwrite.callable-injection
        callable $getProjectDB,
        Response $response,
    ): void {
    }
}

class Update extends Action
{
    public function action(
        // ruleid: php.appwrite.callable-injection
        \Closure $deploymentsFactory,
        // ruleid: php.appwrite.callable-injection
        ?callable $timelimit,
    ): void {
    }
}

Http::init()
    ->groups(['api'])
    ->inject('getProjectDB')
    // ruleid: php.appwrite.callable-injection
    ->action(function (callable $getProjectDB) {
    });

class Get extends Action
{
    // ok: php.appwrite.callable-injection
    public function action(string $name, VcsFactory $vcsFactory, Response $response): void
    {
        $this->each($name, fn (string $item) => $item);
    }

    // ok: php.appwrite.callable-injection
    private function each(string $name, callable $callback): void
    {
    }
}
