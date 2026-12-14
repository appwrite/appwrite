<?php

/**
 * Web frameworks a function can run as an existing app. Kept apart from the Sites
 * frameworks (frameworks.php) so neither list offers the other's entries.
 */

use Utopia\Config\Config;

$templateRuntimes = Config::getParam('template-runtimes');

return [
    'express' => [
        'key' => 'express',
        'name' => 'Express',
        // Every Node.js version: the helper needs Node 18+, but older runtimes are
        // deprecated over time, so no version rule is kept here.
        'runtimes' => $templateRuntimes['NODE'],
        'entrypoint' => 'server.js',
        'installCommand' => 'npm install',
        'startCommand' => 'bash helpers/express/server.sh',
    ],
    'nestjs' => [
        'key' => 'nestjs',
        'name' => 'NestJS',
        'runtimes' => $templateRuntimes['NODE'],
        'entrypoint' => 'dist/main.js',
        'installCommand' => 'npm install && npm run build',
        // The Express helper starts any Node HTTP server.
        'startCommand' => 'bash helpers/express/server.sh',
    ],
    'flask' => [
        'key' => 'flask',
        'name' => 'Flask',
        'runtimes' => $templateRuntimes['PYTHON'],
        'entrypoint' => 'app.py',
        'installCommand' => 'pip install -r requirements.txt',
        'startCommand' => 'bash helpers/flask/server.sh',
    ],
    'django' => [
        'key' => 'django',
        'name' => 'Django',
        'runtimes' => $templateRuntimes['PYTHON'],
        'entrypoint' => 'manage.py',
        'installCommand' => 'pip install -r requirements.txt',
        'startCommand' => 'bash helpers/django/server.sh',
    ],
];
