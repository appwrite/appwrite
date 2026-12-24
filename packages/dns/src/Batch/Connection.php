<?php

declare(strict_types=1);

namespace Utopia\DNS\Batch;

use Utopia\DNS\Message;
use Utopia\DNS\Message\Question;

/**
 * One question on its way to a server over a non-blocking TCP connection.
 *
 * @internal
 */
final class Connection
{
    private readonly Message $query;

    private string $out;

    private string $in = '';

    /**
     * @param resource $socket
     */
    private function __construct(public readonly mixed $socket, public readonly string $server, Question $question, public readonly float $deadline, bool $recursionDesired)
    {
        stream_set_blocking($socket, false);
        $this->query = Message::query($question, recursionDesired: $recursionDesired);
        $packet = $this->query->encode();
        $this->out = pack('n', \strlen($packet)) . $packet;
    }

    /**
     * @throws \Exception When the server cannot be reached
     */
    public static function open(string $server, int $port, Question $question, float $timeout, bool $recursionDesired = false): self
    {
        $deadline = microtime(true) + $timeout;
        $host = str_contains($server, ':') ? "[{$server}]" : $server;
        $socket = @stream_socket_client("tcp://{$host}:{$port}", $code, $error, $timeout, STREAM_CLIENT_CONNECT | STREAM_CLIENT_ASYNC_CONNECT);
        if ($socket === false) {
            throw new \Exception("Failed to connect to {$server}.");
        }

        return new self($socket, $server, $question, $deadline, $recursionDesired);
    }

    public function sending(): bool
    {
        return $this->out !== '';
    }

    /**
     * Sends what the socket takes.
     *
     * @throws \Exception When the connection failed
     */
    public function send(): void
    {
        $sent = @fwrite($this->socket, $this->out);
        if ($sent === false) {
            throw new \Exception("Failed to connect to {$this->server}.");
        }
        $this->out = substr($this->out, $sent);
    }

    /**
     * Reads what has come: the answer once it is complete, or null until then.
     *
     * @throws \Throwable When the connection closed first, or the answer is not valid
     */
    public function receive(): ?Message
    {
        $this->in .= (string) @fread($this->socket, Message::MAX_SIZE);

        $length = \strlen($this->in) < 2 ? null : (\ord($this->in[0]) << 8) + \ord($this->in[1]);
        if ($length === null || \strlen($this->in) < $length + 2) {
            return feof($this->socket) ? throw new \Exception("{$this->server} closed the connection.") : null;
        }

        $message = Message::decode(substr($this->in, 2, $length));
        if ($message->header->id !== $this->query->header->id) {
            throw new \Exception('Mismatched DNS transaction ID.');
        }

        return $message;
    }

    public function close(): void
    {
        fclose($this->socket);
    }
}
