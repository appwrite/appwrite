<?php

declare(strict_types=1);

// Router for `php -S`: GitHub answers 422 for a commit SHA its repository does not have.
http_response_code(422);
header('Content-Type: application/json');
echo '{"message":"No commit found for SHA"}';
