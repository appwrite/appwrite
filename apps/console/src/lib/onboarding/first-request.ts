/**
 * One copy-paste first request per SDK for the onboarding's SDK path: the
 * client set up for the project, then a single call. Client SDKs ping the
 * project (the Console's add-app flow waits for the same ping); server SDKs
 * create a database, as the docs quick starts do.
 */

import type { CodeBlockLanguage } from '@/components/global/shared/CodeBlock'

export const ONBOARDING_API_KEY_PLACEHOLDER = '<YOUR_API_KEY>'

export type OnboardingFirstRequest = {
  /** Where to save it, shown on the code block. */
  file: string
  language: CodeBlockLanguage
  code: string
}

type Values = {
  endpoint: string
  projectId: string
  apiKey: string
  /** Deno only: `jsr` or `npm`. */
  packageManagerId: string
}

const DATABASE_NAME = 'My database'

function web(v: Values): OnboardingFirstRequest {
  return {
    file: 'appwrite.js',
    language: 'javascript',
    code: `import { Client } from 'appwrite'

const client = new Client()
  .setEndpoint('${v.endpoint}')
  .setProject('${v.projectId}')

await client.ping()`,
  }
}

function reactNative(v: Values): OnboardingFirstRequest {
  return {
    file: 'appwrite.js',
    language: 'javascript',
    code: `import { Client } from 'react-native-appwrite'

const client = new Client()
  .setEndpoint('${v.endpoint}')
  .setProject('${v.projectId}')
  .setPlatform('com.example.myapp') // your app's bundle ID

await client.ping()`,
  }
}

function flutter(v: Values): OnboardingFirstRequest {
  return {
    file: 'lib/appwrite.dart',
    language: 'dart',
    code: `import 'package:appwrite/appwrite.dart';

final client = Client()
    .setEndpoint('${v.endpoint}')
    .setProject('${v.projectId}');

Future<void> ping() async {
  await client.ping();
}`,
  }
}

function apple(v: Values): OnboardingFirstRequest {
  return {
    file: 'Appwrite.swift',
    language: 'swift',
    code: `import Appwrite

let client = Client()
    .setEndpoint("${v.endpoint}")
    .setProject("${v.projectId}")

let pong = try await client.ping()`,
  }
}

function android(v: Values): OnboardingFirstRequest {
  return {
    file: 'Appwrite.kt',
    language: 'kotlin',
    code: `import io.appwrite.Client

val client = Client(context)
    .setEndpoint("${v.endpoint}")
    .setProject("${v.projectId}")

val pong = client.ping()`,
  }
}

function node(v: Values, specifier = 'node-appwrite'): OnboardingFirstRequest {
  return {
    file: 'index.mjs',
    language: 'javascript',
    code: `import { Client, ID, TablesDB } from '${specifier}'

const client = new Client()
  .setEndpoint('${v.endpoint}')
  .setProject('${v.projectId}')
  .setKey('${v.apiKey}')

const tablesDB = new TablesDB(client)

const database = await tablesDB.create({
  databaseId: ID.unique(),
  name: '${DATABASE_NAME}',
})

console.log(database.$id)`,
  }
}

function deno(v: Values): OnboardingFirstRequest {
  const specifier =
    v.packageManagerId === 'npm' ? 'npm:node-appwrite' : 'jsr:@appwrite/sdk'
  return { ...node(v, specifier), file: 'main.ts', language: 'typescript' }
}

function python(v: Values): OnboardingFirstRequest {
  return {
    file: 'main.py',
    language: 'python',
    code: `from appwrite.client import Client
from appwrite.id import ID
from appwrite.services.tables_db import TablesDB

client = Client()
client.set_endpoint('${v.endpoint}')
client.set_project('${v.projectId}')
client.set_key('${v.apiKey}')

tables_db = TablesDB(client)

database = tables_db.create(
    database_id=ID.unique(),
    name='${DATABASE_NAME}',
)

print(database.id)`,
  }
}

function php(v: Values): OnboardingFirstRequest {
  return {
    file: 'index.php',
    language: 'php',
    code: `<?php

require_once 'vendor/autoload.php';

use Appwrite\\Client;
use Appwrite\\ID;
use Appwrite\\Services\\TablesDB;

$client = (new Client())
    ->setEndpoint('${v.endpoint}')
    ->setProject('${v.projectId}')
    ->setKey('${v.apiKey}');

$tablesDB = new TablesDB($client);

$database = $tablesDB->create(
    databaseId: ID::unique(),
    name: '${DATABASE_NAME}'
);

echo $database->id;`,
  }
}

function ruby(v: Values): OnboardingFirstRequest {
  return {
    file: 'main.rb',
    language: 'ruby',
    code: `require 'appwrite'

include Appwrite

client = Client.new
    .set_endpoint('${v.endpoint}')
    .set_project('${v.projectId}')
    .set_key('${v.apiKey}')

tables_db = TablesDB.new(client)

database = tables_db.create(
    database_id: ID.unique(),
    name: '${DATABASE_NAME}'
)

puts database.id`,
  }
}

function go(v: Values): OnboardingFirstRequest {
  return {
    file: 'main.go',
    language: 'go',
    code: `package main

import (
	"fmt"

	"github.com/appwrite/sdk-for-go/v7/appwrite"
	"github.com/appwrite/sdk-for-go/v7/id"
)

func main() {
	client := appwrite.NewClient(
		appwrite.WithEndpoint("${v.endpoint}"),
		appwrite.WithProject("${v.projectId}"),
		appwrite.WithKey("${v.apiKey}"),
	)

	tablesDB := appwrite.NewTablesDB(client)

	database, err := tablesDB.Create(id.Unique(), "${DATABASE_NAME}")
	if err != nil {
		panic(err)
	}

	fmt.Println(database.Id)
}`,
  }
}

function dotnet(v: Values): OnboardingFirstRequest {
  return {
    file: 'Program.cs',
    language: 'csharp',
    code: `using Appwrite;
using Appwrite.Services;

var client = new Client()
    .SetEndpoint("${v.endpoint}")
    .SetProject("${v.projectId}")
    .SetKey("${v.apiKey}");

var tablesDB = new TablesDB(client);

var database = await tablesDB.Create(
    databaseId: ID.Unique(),
    name: "${DATABASE_NAME}"
);

Console.WriteLine(database.Id);`,
  }
}

function dart(v: Values): OnboardingFirstRequest {
  return {
    file: 'bin/main.dart',
    language: 'dart',
    code: `import 'package:dart_appwrite/dart_appwrite.dart';

Future<void> main() async {
  final client = Client()
      .setEndpoint('${v.endpoint}')
      .setProject('${v.projectId}')
      .setKey('${v.apiKey}');

  final tablesDB = TablesDB(client);

  final database = await tablesDB.create(
    databaseId: ID.unique(),
    name: '${DATABASE_NAME}',
  );

  print(database.$id);
}`,
  }
}

function kotlin(v: Values): OnboardingFirstRequest {
  return {
    file: 'Main.kt',
    language: 'kotlin',
    code: `import io.appwrite.Client
import io.appwrite.ID
import io.appwrite.services.TablesDB
import kotlinx.coroutines.runBlocking

fun main() = runBlocking {
    val client = Client()
        .setEndpoint("${v.endpoint}")
        .setProject("${v.projectId}")
        .setKey("${v.apiKey}")

    val tablesDB = TablesDB(client)

    val database = tablesDB.create(
        databaseId = ID.unique(),
        name = "${DATABASE_NAME}",
    )

    println(database.id)
}`,
  }
}

function java(v: Values): OnboardingFirstRequest {
  return {
    file: 'Main.java',
    language: 'java',
    code: `import io.appwrite.Client;
import io.appwrite.ID;
import io.appwrite.coroutines.CoroutineCallback;
import io.appwrite.services.TablesDB;
import java.util.concurrent.CountDownLatch;

public class Main {
  public static void main(String[] args) throws InterruptedException {
    Client client = new Client()
      .setEndpoint("${v.endpoint}")
      .setProject("${v.projectId}")
      .setKey("${v.apiKey}");

    TablesDB tablesDB = new TablesDB(client);
    CountDownLatch done = new CountDownLatch(1);

    tablesDB.create(
      ID.Companion.unique(7),
      "${DATABASE_NAME}",
      null, // enabled
      new CoroutineCallback<>((database, error) -> {
        System.out.println(error != null ? error : database.getId());
        done.countDown();
      })
    );

    done.await();
  }
}`,
  }
}

function swift(v: Values): OnboardingFirstRequest {
  return {
    file: 'main.swift',
    language: 'swift',
    code: `import Appwrite

let client = Client()
    .setEndpoint("${v.endpoint}")
    .setProject("${v.projectId}")
    .setKey("${v.apiKey}")

let tablesDB = TablesDB(client)

let database = try await tablesDB.create(
    databaseId: ID.unique(),
    name: "${DATABASE_NAME}"
)

print(database.id)`,
  }
}

function rust(v: Values): OnboardingFirstRequest {
  return {
    file: 'src/main.rs',
    language: 'rust',
    code: `use appwrite::id::ID;
use appwrite::services::tables_db::TablesDB;
use appwrite::Client;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client = Client::new()
        .set_endpoint("${v.endpoint}")
        .set_project("${v.projectId}")
        .set_key("${v.apiKey}");

    let tables_db = TablesDB::new(&client);

    let database = tables_db
        .create(ID::unique(), "${DATABASE_NAME}", None)
        .await?;

    println!("{}", database.id);
    Ok(())
}`,
  }
}

const REQUESTS: Record<string, (values: Values) => OnboardingFirstRequest> = {
  web,
  'react-native': reactNative,
  flutter,
  apple,
  android,
  node,
  bun: (values) => node(values),
  deno,
  python,
  php,
  ruby,
  go,
  dotnet,
  dart,
  kotlin,
  java,
  swift,
  rust,
}

/**
 * The first request for an SDK id (`web`, `flutter`, `node`, ...), with the
 * project's values in place. The API key falls back to a placeholder until
 * one is created; unknown SDKs get the Web SDK's.
 */
export function buildOnboardingFirstRequest(
  sdkId: string,
  options: {
    endpoint: string
    projectId: string
    apiKey?: string | null
    packageManagerId?: string
  },
): OnboardingFirstRequest {
  let endpoint = options.endpoint
  while (endpoint.endsWith('/')) endpoint = endpoint.slice(0, -1)
  const build = REQUESTS[sdkId] ?? web
  return build({
    endpoint,
    projectId: options.projectId,
    apiKey: options.apiKey || ONBOARDING_API_KEY_PLACEHOLDER,
    packageManagerId: options.packageManagerId ?? '',
  })
}

/**
 * Install steps the Connect dialog's list gets wrong for these snippets: its
 * Go line resolves to an old major, and its Dart line adds the Flutter
 * package instead of the server one. Null keeps the dialog's steps.
 */
export function getOnboardingInstallOverride(sdkId: string): string | null {
  if (sdkId === 'go') return 'go get github.com/appwrite/sdk-for-go/v7'
  if (sdkId === 'dart') return 'dart pub add dart_appwrite'
  return null
}
