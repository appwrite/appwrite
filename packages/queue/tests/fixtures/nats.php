<?php

declare(strict_types=1);

/*
 * A NATS server for one connection. It answers each publish with the next of the JSON
 * acknowledgements given as arguments, the last one from then on. Prints the port it
 * listens on, then the message id of each publish.
 */

/** @var list<string> $argv */
$answers = \array_slice($argv, 1);
$server = stream_socket_server('tcp://127.0.0.1:0');
if ($server === false) {
    exit(1);
}
$address = (string) stream_socket_get_name($server, false);
echo substr($address, (int) strrpos($address, ':') + 1), "\n";

$peer = stream_socket_accept($server, 10.0);
if ($peer === false) {
    exit(1);
}
fwrite($peer, 'INFO {"server_id":"t","version":"2.12.0","proto":1,"headers":true,"max_payload":1048576}' . "\r\n");

$sid = '';
while (($line = fgets($peer)) !== false) {
    $words = explode(' ', trim($line));
    switch ($words[0]) {
        case 'PING':
            fwrite($peer, "PONG\r\n");
            break;
        case 'SUB':
            $sid = $words[\count($words) - 1];
            break;
        case 'PUB':
        case 'HPUB':
            $data = (string) stream_get_contents($peer, (int) $words[\count($words) - 1] + 2);
            if (str_starts_with($words[1], '$JS.API')) {
                $answer = '{"error":{"code":404,"err_code":10059,"description":"stream not found"}}';
            } else {
                foreach (explode("\r\n", $data) as $header) {
                    if (str_starts_with($header, 'Nats-Msg-Id:')) {
                        echo trim(substr($header, \strlen('Nats-Msg-Id:'))), "\n";
                    }
                }
                $answer = \count($answers) > 1 ? array_shift($answers) : $answers[0];
            }
            fwrite($peer, "MSG {$words[2]} {$sid} " . \strlen($answer) . "\r\n{$answer}\r\n");
            break;
    }
}
