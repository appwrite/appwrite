/**
 * How to create a text generation with each Appwrite server SDK: the client
 * with the endpoint, project and an API key, the AI service, then the call.
 * Names follow each SDK's generated docs (`Ai` service, `createTextGeneration`).
 * Pure data: no React, so the snippets can be tested.
 */

import type { CodeBlockLanguage } from '@/components/global/shared/CodeBlock'
import { AI_CONNECT_API_KEY_PLACEHOLDER } from '@/lib/ai/connect-snippets'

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
