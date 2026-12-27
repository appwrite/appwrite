<?php

return \json_decode((string) \file_get_contents(__DIR__ . '/events.json'), true, 512, JSON_THROW_ON_ERROR);
