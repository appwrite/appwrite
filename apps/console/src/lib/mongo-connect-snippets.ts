import type { DedicatedDatabaseCredentials } from '@/lib/databases/dedicated-engine'
import type { CodeBlockLanguage } from '@/components/global/shared/CodeBlock'
import {
  maskMongoConnectionStringPassword as maskPassword,
  mongoConnectionStringAuthSource,
  mongoConnectionStringTls,
} from '@/lib/mongo/connection-string'

const MASKED_PASSWORD = '••••••••'

export type MongoConnectSnippetTab =
  | 'node'
  | 'mongoose'
  | 'python'
  | 'go'
  | 'java'
  | 'php'
  | 'mongosh'

export type MongoConnectTab = 'details' | 'uri' | MongoConnectSnippetTab

export const MONGO_CONNECT_TABS: { id: MongoConnectTab; label: string }[] = [
  { id: 'details', label: 'Details' },
  { id: 'uri', label: 'Connection string' },
  { id: 'node', label: 'Node.js' },
  { id: 'mongoose', label: 'Mongoose' },
  { id: 'python', label: 'Python' },
  { id: 'go', label: 'Go' },
  { id: 'java', label: 'Java' },
  { id: 'php', label: 'PHP' },
  { id: 'mongosh', label: 'mongosh' },
]

export const MONGO_CONNECT_SNIPPET_LANGUAGES: Record<
  MongoConnectSnippetTab,
  CodeBlockLanguage
> = {
  node: 'javascript',
  mongoose: 'javascript',
  python: 'python',
  go: 'go',
  java: 'java',
  php: 'php',
  mongosh: 'bash',
}

/**
 * The connection string Cloud returns, or one built from the parts. MongoDB
 * authenticates against the database the user was created in, so the URI
 * names it as `authSource`.
 */
export function getMongoConnectionString(
  credentials: DedicatedDatabaseCredentials,
): string {
  if (credentials.connectionString) return credentials.connectionString
  if (!credentials.host || !credentials.username) return ''
  const user = encodeURIComponent(credentials.username)
  const password = encodeURIComponent(credentials.password)
  const port = credentials.port ? `:${credentials.port}` : ''
  const database = encodeURIComponent(credentials.database)
  const params = new URLSearchParams({ authSource: credentials.database })
  if (credentials.ssl) params.set('tls', 'true')
  return `mongodb://${user}:${password}@${credentials.host}${port}/${database}?${params.toString()}`
}

/** The connection string with its password hidden, however it is encoded. */
export function maskMongoConnectionStringPassword(
  connectionString: string,
): string {
  return maskPassword(connectionString, MASKED_PASSWORD)
}

/** The database users authenticate against: the URI's `authSource`, else the database. */
export function getMongoAuthDatabase(
  credentials: DedicatedDatabaseCredentials,
): string {
  return (
    mongoConnectionStringAuthSource(getMongoConnectionString(credentials)) ??
    credentials.database
  )
}

/** Whether clients connect over TLS, read from the connection string. */
export function getMongoTlsEnabled(
  credentials: DedicatedDatabaseCredentials,
): boolean {
  const uri = getMongoConnectionString(credentials)
  return uri ? mongoConnectionStringTls(uri) : credentials.ssl
}

function quoteJs(value: string): string {
  return `'${value.replace(/\\/g, '\\\\').replace(/'/g, "\\'")}'`
}

function quoteDouble(value: string): string {
  return `"${value.replace(/\\/g, '\\\\').replace(/"/g, '\\"')}"`
}

/** POSIX shell single quotes: nothing inside expands, not even `!` or `$`. */
function quoteShell(value: string): string {
  return `'${value.split("'").join("'\\''")}'`
}

export type MongoConnectSnippetContext = {
  credentials: DedicatedDatabaseCredentials
  /** A collection to read in the examples. */
  collection: string
}

/** `.env` line; the snippets read the URI from the environment. */
export function buildMongoEnv(
  context: MongoConnectSnippetContext,
  masked: boolean,
): string {
  const uri = getMongoConnectionString(context.credentials)
  const shown = masked ? maskMongoConnectionStringPassword(uri) : uri
  return `MONGODB_URI=${quoteDouble(shown)}`
}

export function buildMongoConnectSnippet(
  tab: MongoConnectSnippetTab,
  context: MongoConnectSnippetContext,
  masked: boolean,
): string {
  const { credentials, collection } = context
  const database = credentials.database
  const uri = getMongoConnectionString(credentials)
  const shownUri = masked ? maskMongoConnectionStringPassword(uri) : uri

  switch (tab) {
    case 'node':
      return `// npm install mongodb
// Save as index.mjs, an ES module, so top-level await works.
import { MongoClient } from 'mongodb'

const client = new MongoClient(process.env.MONGODB_URI)

try {
  const documents = await client
    .db(${quoteJs(database)})
    .collection(${quoteJs(collection)})
    .find()
    .limit(10)
    .toArray()
  console.log(documents)
} finally {
  await client.close()
}
`
    case 'mongoose':
      return `// npm install mongoose
// Save as index.mjs, an ES module, so top-level await works.
import mongoose from 'mongoose'

await mongoose.connect(process.env.MONGODB_URI)

const Item = mongoose.model(
  'Item',
  new mongoose.Schema({}, { strict: false }),
  ${quoteJs(collection)},
)
console.log(await Item.find().limit(10).lean())

await mongoose.disconnect()
`
    case 'python':
      return `# pip install pymongo
import os

from pymongo import MongoClient

client = MongoClient(os.environ["MONGODB_URI"])
db = client[${quoteDouble(database)}]

for document in db[${quoteDouble(collection)}].find().limit(10):
    print(document)

client.close()
`
    case 'go':
      return `// go get go.mongodb.org/mongo-driver/v2/mongo
package main

import (
	"context"
	"fmt"
	"os"

	"go.mongodb.org/mongo-driver/v2/bson"
	"go.mongodb.org/mongo-driver/v2/mongo"
	"go.mongodb.org/mongo-driver/v2/mongo/options"
)

func main() {
	ctx := context.Background()
	client, err := mongo.Connect(options.Client().ApplyURI(os.Getenv("MONGODB_URI")))
	if err != nil {
		panic(err)
	}
	defer client.Disconnect(ctx)

	collection := client.Database(${quoteDouble(database)}).Collection(${quoteDouble(collection)})
	cursor, err := collection.Find(ctx, bson.D{}, options.Find().SetLimit(10))
	if err != nil {
		panic(err)
	}

	var documents []bson.M
	if err := cursor.All(ctx, &documents); err != nil {
		panic(err)
	}
	fmt.Println(documents)
}
`
    case 'java':
      return `// Gradle: implementation("org.mongodb:mongodb-driver-sync:5.17.0")
import com.mongodb.client.MongoClient;
import com.mongodb.client.MongoClients;
import org.bson.Document;

public class Main {
    public static void main(String[] args) {
        try (MongoClient client = MongoClients.create(System.getenv("MONGODB_URI"))) {
            var collection = client
                .getDatabase(${quoteDouble(database)})
                .getCollection(${quoteDouble(collection)});

            for (Document document : collection.find().limit(10)) {
                System.out.println(document.toJson());
            }
        }
    }
}
`
    case 'php':
      return `<?php
// pecl install mongodb (enable extension=mongodb in php.ini)
// composer require mongodb/mongodb
require 'vendor/autoload.php';

$client = new MongoDB\\Client(getenv('MONGODB_URI'));
$collection = $client->selectCollection(${quoteJs(database)}, ${quoteJs(collection)});

foreach ($collection->find([], ['limit' => 10]) as $document) {
    echo json_encode($document), PHP_EOL;
}
`
    case 'mongosh':
      return `mongosh ${quoteShell(shownUri)}

# Then, at the prompt:
show collections
db.getCollection(${quoteJs(collection)}).find().limit(10)
`
  }
}

/** Every field on one line each, for "Copy all". */
export function buildMongoCopyAllText(
  credentials: DedicatedDatabaseCredentials,
): string {
  return [
    `Host: ${credentials.host}`,
    credentials.port ? `Port: ${credentials.port}` : null,
    `Username: ${credentials.username}`,
    `Password: ${credentials.password}`,
    `Database: ${credentials.database}`,
    `Authentication database: ${getMongoAuthDatabase(credentials)}`,
    `TLS: ${getMongoTlsEnabled(credentials) ? 'required' : 'off'}`,
    `Connection string: ${getMongoConnectionString(credentials)}`,
  ]
    .filter(Boolean)
    .join('\n')
}
