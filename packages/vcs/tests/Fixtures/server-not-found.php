<?php

declare(strict_types=1);

// Router for `php -S`: every request names something the provider does not have.
http_response_code(404);
header('Content-Type: application/json');
echo '{"message":"Not Found"}';
