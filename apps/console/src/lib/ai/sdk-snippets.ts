/**
 * How to create a text generation with each Appwrite server SDK: the client
 * with the endpoint, project and an API key, the AI service, then the call.
 * Names follow each SDK's generated docs (`Ai` service, `createTextGeneration`).
 * Pure data: no React, so the snippets can be tested.
 */

import type { CodeBlockLanguage } from '@/components/global/shared/CodeBlock'
import { AI_CONNECT_API_KEY_PLACEHOLDER } from '@/lib/ai/snippet-placeholders'

export type AISDKSnippetContext = {
  /** API endpoint of the project's region, such as `https://fra.cloud.appwrite.io/v1`. */
  endpoint: string
  projectId: string
  /** Model to call, as `<providerId>/<model>`. */
  model: string
}

export type AISDKSnippet = {
  /** ID of the server SDK, as the Connect dialog names it. */
  id: string
  /** Name of the SDK's language. A proper noun: not translated. */
  label: string
  language: CodeBlockLanguage
  code: string
}

/**
 * The optional parameters of `createTextGeneration`, in order. Rust has no
 * named or default arguments, so its sample passes `None` for each.
 */
export const AI_TEXT_GENERATION_OPTIONAL_PARAMS = [
  'format',
  'schema',
  'tools',
  'tool_choice',
  'tool_name',
  'max_output_tokens',
  'temperature',
  'top_p',
  'top_k',
  'min_p',
  'top_a',
  'frequency_penalty',
  'presence_penalty',
  'repetition_penalty',
  'seed',
  'stop',
  'verbosity',
  'reasoning_effort',
  'max_reasoning_tokens',
  'parallel_tool_calls',
  'logprobs',
  'top_logprobs',
  'max_repairs',
  'safety_identifier',
  'async',
] as const

/** A string as a single-quoted literal (JavaScript, Python, PHP, Ruby, Dart). */
function single(value: string): string {
  return `'${value.replace(/\\/g, '\\\\').replace(/'/g, "\\'")}'`
}

/** A string as a double-quoted literal (Go, C#, Kotlin, Java, Swift, Rust). */
function double(value: string): string {
  return JSON.stringify(value)
}

const KEY = AI_CONNECT_API_KEY_PLACEHOLDER

/** One sample per Appwrite server SDK, in the Connect dialog's order. */
export function getAITextGenerationSnippets({
  endpoint,
  projectId,
  model,
}: AISDKSnippetContext): AISDKSnippet[] {
  const rustNones = AI_TEXT_GENERATION_OPTIONAL_PARAMS.map(
    (name) => `            None, // ${name}`,
  ).join('\n')

  return [
    {
      id: 'node',
      label: 'Node.js',
      language: 'javascript',
      code: `import { Client, Ai } from 'node-appwrite';

const client = new Client()
  .setEndpoint(${single(endpoint)})
  .setProject(${single(projectId)})
  .setKey(${single(KEY)});

const ai = new Ai(client);

const generation = await ai.createTextGeneration({
  model: ${single(model)},
  messages: [{ role: 'user', content: 'Hello!' }],
});

console.log(generation.content);`,
    },
    {
      id: 'python',
      label: 'Python',
      language: 'python',
      code: `from appwrite.client import Client
from appwrite.services.ai import Ai

client = Client()
client.set_endpoint(${single(endpoint)})
client.set_project(${single(projectId)})
client.set_key(${single(KEY)})

ai = Ai(client)

generation = ai.create_text_generation(
    model=${single(model)},
    messages=[{'role': 'user', 'content': 'Hello!'}],
)

print(generation.content)`,
    },
    {
      id: 'php',
      label: 'PHP',
      language: 'php',
      code: `<?php

require_once __DIR__ . '/vendor/autoload.php';

use Appwrite\\Client;
use Appwrite\\Services\\Ai;

$client = (new Client())
    ->setEndpoint(${single(endpoint)})
    ->setProject(${single(projectId)})
    ->setKey(${single(KEY)});

$ai = new Ai($client);

$generation = $ai->createTextGeneration(
    model: ${single(model)},
    messages: [['role' => 'user', 'content' => 'Hello!']]
);

echo $generation->content;`,
    },
    {
      id: 'ruby',
      label: 'Ruby',
      language: 'ruby',
      code: `require 'appwrite'

include Appwrite

client = Client.new
    .set_endpoint(${single(endpoint)})
    .set_project(${single(projectId)})
    .set_key(${single(KEY)})

ai = Ai.new(client)

generation = ai.create_text_generation(
    model: ${single(model)},
    messages: [{ role: 'user', content: 'Hello!' }]
)

puts generation.content`,
    },
    {
      id: 'go',
      label: 'Go',
      language: 'go',
      code: `package main

import (
	"fmt"

	"github.com/appwrite/sdk-for-go/v7/ai"
	"github.com/appwrite/sdk-for-go/v7/appwrite"
)

func main() {
	client := appwrite.NewClient(
		appwrite.WithEndpoint(${double(endpoint)}),
		appwrite.WithProject(${double(projectId)}),
		appwrite.WithKey(${double(KEY)}),
	)

	service := ai.New(client)

	generation, err := service.CreateTextGeneration(
		${double(model)},
		[]interface{}{map[string]interface{}{"role": "user", "content": "Hello!"}},
	)
	if err != nil {
		panic(err)
	}

	fmt.Println(generation.Content)
}`,
    },
    {
      id: 'dart',
      label: 'Dart',
      language: 'dart',
      code: `import 'package:dart_appwrite/dart_appwrite.dart';

void main() async {
  Client client = Client()
      .setEndpoint(${single(endpoint)})
      .setProject(${single(projectId)})
      .setKey(${single(KEY)});

  Ai ai = Ai(client);

  final generation = await ai.createTextGeneration(
    model: ${single(model)},
    messages: [
      {'role': 'user', 'content': 'Hello!'},
    ],
  );

  print(generation.content);
}`,
    },
    {
      id: 'dotnet',
      label: '.NET',
      language: 'csharp',
      code: `using Appwrite;
using Appwrite.Services;

var client = new Client()
    .SetEndpoint(${double(endpoint)})
    .SetProject(${double(projectId)})
    .SetKey(${double(KEY)});

var ai = new Ai(client);

var generation = await ai.CreateTextGeneration(
    model: ${double(model)},
    messages: new List<object>
    {
        new Dictionary<string, object> { ["role"] = "user", ["content"] = "Hello!" },
    }
);

Console.WriteLine(generation.Content);`,
    },
    {
      id: 'kotlin',
      label: 'Kotlin',
      language: 'kotlin',
      code: `import io.appwrite.Client
import io.appwrite.services.Ai

suspend fun main() {
    val client = Client()
        .setEndpoint(${double(endpoint)})
        .setProject(${double(projectId)})
        .setKey(${double(KEY)})

    val ai = Ai(client)

    val generation = ai.createTextGeneration(
        model = ${double(model)},
        messages = listOf(mapOf("role" to "user", "content" to "Hello!")),
    )

    println(generation.content)
}`,
    },
    {
      id: 'java',
      label: 'Java',
      language: 'java',
      code: `import io.appwrite.Client;
import io.appwrite.coroutines.CoroutineCallback;
import io.appwrite.services.Ai;
import java.util.List;
import java.util.Map;

Client client = new Client()
    .setEndpoint(${double(endpoint)})
    .setProject(${double(projectId)})
    .setKey(${double(KEY)});

Ai ai = new Ai(client);

ai.createTextGeneration(
    ${double(model)},
    List.of(Map.of("role", "user", "content", "Hello!")),
    new CoroutineCallback<>((generation, error) -> {
        if (error != null) {
            error.printStackTrace();
            return;
        }

        System.out.println(generation.getContent());
    })
);`,
    },
    {
      id: 'swift',
      label: 'Swift',
      language: 'swift',
      code: `import Appwrite

let client = Client()
    .setEndpoint(${double(endpoint)})
    .setProject(${double(projectId)})
    .setKey(${double(KEY)})

let ai = Ai(client)

let generation = try await ai.createTextGeneration(
    model: ${double(model)},
    messages: [
        ["role": "user", "content": "Hello!"]
    ]
)

print(generation.content)`,
    },
    {
      id: 'rust',
      label: 'Rust',
      language: 'rust',
      code: `use appwrite::Client;
use appwrite::services::Ai;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client = Client::new();
    client.set_endpoint(${double(endpoint)});
    client.set_project(${double(projectId)});
    client.set_key(${double(KEY)});

    let ai = Ai::new(&client);

    let generation = ai
        .create_text_generation(
            ${double(model)},
            vec![serde_json::json!({ "role": "user", "content": "Hello!" })],
${rustNones}
        )
        .await?;

    println!("{}", generation.content);

    Ok(())
}`,
    },
  ]
}

/**
 * The optional parameters of `createTextGenerationStream`, in order: those of
 * `createTextGeneration` but `max_repairs` and `async`, which a stream leaves out.
 */
export const AI_TEXT_GENERATION_STREAM_OPTIONAL_PARAMS =
  AI_TEXT_GENERATION_OPTIONAL_PARAMS.filter(
    (name) => name !== 'max_repairs' && name !== 'async',
  )

/**
 * One streaming sample per Appwrite server SDK, in the order of
 * `getAITextGenerationSnippets`: each prints the text of the answer as the
 * model writes it, from the `delta` events of `createTextGenerationStream`.
 */
export function getAITextGenerationStreamSnippets({
  endpoint,
  projectId,
  model,
}: AISDKSnippetContext): AISDKSnippet[] {
  const rustNones = AI_TEXT_GENERATION_STREAM_OPTIONAL_PARAMS.map(
    (name) => `            None, // ${name}`,
  ).join('\n')

  return [
    {
      id: 'node',
      label: 'Node.js',
      language: 'javascript',
      code: `import { Client, Ai } from 'node-appwrite';

const client = new Client()
  .setEndpoint(${single(endpoint)})
  .setProject(${single(projectId)})
  .setKey(${single(KEY)});

const ai = new Ai(client);

const stream = ai.createTextGenerationStream({
  model: ${single(model)},
  messages: [{ role: 'user', content: 'Hello!' }],
});

for await (const event of stream) {
  if (event.name === 'delta') {
    process.stdout.write(event.data.content);
  }
}`,
    },
    {
      id: 'python',
      label: 'Python',
      language: 'python',
      code: `from appwrite.client import Client
from appwrite.services.ai import Ai

client = Client()
client.set_endpoint(${single(endpoint)})
client.set_project(${single(projectId)})
client.set_key(${single(KEY)})

ai = Ai(client)

stream = ai.create_text_generation_stream(
    model=${single(model)},
    messages=[{'role': 'user', 'content': 'Hello!'}],
)

for event in stream:
    if event.name == 'delta':
        print(event.data['content'], end='', flush=True)`,
    },
    {
      id: 'php',
      label: 'PHP',
      language: 'php',
      code: `<?php

require_once __DIR__ . '/vendor/autoload.php';

use Appwrite\\Client;
use Appwrite\\Services\\Ai;

$client = (new Client())
    ->setEndpoint(${single(endpoint)})
    ->setProject(${single(projectId)})
    ->setKey(${single(KEY)});

$ai = new Ai($client);

$stream = $ai->createTextGenerationStream(
    model: ${single(model)},
    messages: [['role' => 'user', 'content' => 'Hello!']]
);

foreach ($stream as $event) {
    if ($event->name === 'delta') {
        echo $event->data['content'];
    }
}`,
    },
    {
      id: 'ruby',
      label: 'Ruby',
      language: 'ruby',
      code: `require 'appwrite'

include Appwrite

client = Client.new
    .set_endpoint(${single(endpoint)})
    .set_project(${single(projectId)})
    .set_key(${single(KEY)})

ai = Ai.new(client)

ai.create_text_generation_stream(
    model: ${single(model)},
    messages: [{ role: 'user', content: 'Hello!' }]
) do |event|
    print event.data['content'] if event.name == 'delta'
end`,
    },
    {
      id: 'go',
      label: 'Go',
      language: 'go',
      code: `package main

import (
	"fmt"

	"github.com/appwrite/sdk-for-go/v7/ai"
	"github.com/appwrite/sdk-for-go/v7/appwrite"
)

func main() {
	client := appwrite.NewClient(
		appwrite.WithEndpoint(${double(endpoint)}),
		appwrite.WithProject(${double(projectId)}),
		appwrite.WithKey(${double(KEY)}),
	)

	service := ai.New(client)

	stream, err := service.CreateTextGenerationStream(
		${double(model)},
		[]interface{}{map[string]interface{}{"role": "user", "content": "Hello!"}},
	)
	if err != nil {
		panic(err)
	}
	defer stream.Close()

	for stream.Next() {
		event := stream.Event()
		if event.Name == "delta" {
			var delta struct{ Content string }
			if err := event.Decode(&delta); err != nil {
				panic(err)
			}
			fmt.Print(delta.Content)
		}
	}
	if err := stream.Err(); err != nil {
		panic(err)
	}
}`,
    },
    {
      id: 'dart',
      label: 'Dart',
      language: 'dart',
      code: `import 'dart:io';

import 'package:dart_appwrite/dart_appwrite.dart';

void main() async {
  Client client = Client()
      .setEndpoint(${single(endpoint)})
      .setProject(${single(projectId)})
      .setKey(${single(KEY)});

  Ai ai = Ai(client);

  final stream = ai.createTextGenerationStream(
    model: ${single(model)},
    messages: [
      {'role': 'user', 'content': 'Hello!'},
    ],
  );

  await for (final event in stream) {
    if (event.name == 'delta') {
      stdout.write(event.data['content']);
    }
  }
}`,
    },
    {
      id: 'dotnet',
      label: '.NET',
      language: 'csharp',
      code: `using Appwrite;
using Appwrite.Services;

var client = new Client()
    .SetEndpoint(${double(endpoint)})
    .SetProject(${double(projectId)})
    .SetKey(${double(KEY)});

var ai = new Ai(client);

var stream = ai.CreateTextGenerationStream(
    model: ${double(model)},
    messages: new List<object>
    {
        new Dictionary<string, object> { ["role"] = "user", ["content"] = "Hello!" },
    }
);

await foreach (var streamEvent in stream)
{
    if (streamEvent.Name == "delta")
    {
        Console.Write(streamEvent.Data["content"]);
    }
}`,
    },
    {
      id: 'kotlin',
      label: 'Kotlin',
      language: 'kotlin',
      code: `import io.appwrite.Client
import io.appwrite.services.Ai

suspend fun main() {
    val client = Client()
        .setEndpoint(${double(endpoint)})
        .setProject(${double(projectId)})
        .setKey(${double(KEY)})

    val ai = Ai(client)

    val stream = ai.createTextGenerationStream(
        model = ${double(model)},
        messages = listOf(mapOf("role" to "user", "content" to "Hello!")),
    )

    stream.collect { event ->
        if (event.name == "delta") {
            print(event.data["content"])
        }
    }
}`,
    },
    {
      id: 'java',
      label: 'Java',
      language: 'java',
      code: `import io.appwrite.Client;
import io.appwrite.coroutines.CoroutineCallback;
import io.appwrite.services.Ai;
import java.util.List;
import java.util.Map;
import kotlin.Unit;

Client client = new Client()
    .setEndpoint(${double(endpoint)})
    .setProject(${double(projectId)})
    .setKey(${double(KEY)});

Ai ai = new Ai(client);

ai.createTextGenerationStream(
    ${double(model)},
    List.of(Map.of("role", "user", "content", "Hello!"))
).collect(
    (event, continuation) -> {
        if (event.getName().equals("delta")) {
            System.out.print(event.getData().get("content"));
        }
        return Unit.INSTANCE;
    },
    new CoroutineCallback<>((result, error) -> {
        if (error != null) {
            error.printStackTrace();
        }
    })
);`,
    },
    {
      id: 'swift',
      label: 'Swift',
      language: 'swift',
      code: `import Appwrite

let client = Client()
    .setEndpoint(${double(endpoint)})
    .setProject(${double(projectId)})
    .setKey(${double(KEY)})

let ai = Ai(client)

let stream = ai.createTextGenerationStream(
    model: ${double(model)},
    messages: [
        ["role": "user", "content": "Hello!"]
    ]
)

for try await event in stream {
    if event.name == "delta", let content = event.data["content"] as? String {
        print(content, terminator: "")
    }
}`,
    },
    {
      id: 'rust',
      label: 'Rust',
      language: 'rust',
      code: `use appwrite::Client;
use appwrite::services::Ai;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client = Client::new();
    client.set_endpoint(${double(endpoint)});
    client.set_project(${double(projectId)});
    client.set_key(${double(KEY)});

    let ai = Ai::new(&client);

    let mut stream = ai
        .create_text_generation_stream(
            ${double(model)},
            vec![serde_json::json!({ "role": "user", "content": "Hello!" })],
${rustNones}
        )
        .await?;

    while let Some(event) = stream.next().await? {
        if event.name == "delta" {
            print!("{}", event.data["content"].as_str().unwrap_or_default());
        }
    }

    Ok(())
}`,
    },
  ]
}

/** Both samples of one server SDK: streaming and not. */
export type AISDKSample = {
  /** ID of the server SDK, as the Connect dialog names it. */
  id: string
  /** Name of the SDK's language. A proper noun: not translated. */
  label: string
  streaming: AISDKSnippet
  nonStreaming: AISDKSnippet
}

/** Both samples of each server SDK, in the Connect dialog's order. */
export function getAITextGenerationSamples(
  ctx: AISDKSnippetContext,
): AISDKSample[] {
  const streaming = getAITextGenerationStreamSnippets(ctx)
  return getAITextGenerationSnippets(ctx).map((nonStreaming, index) => ({
    id: nonStreaming.id,
    label: nonStreaming.label,
    streaming: streaming[index],
    nonStreaming,
  }))
}
