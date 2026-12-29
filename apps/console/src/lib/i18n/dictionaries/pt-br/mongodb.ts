/**
 * Brazilian Portuguese translations: mongodb.
 * Keys are the exact English source strings (English is the source of truth).
 */
export const ptBrMongoDictionary: Record<string, string> = {
  'Acknowledged by': 'Confirmada por',
  'Write concern': 'Write concern',
  'Fastest writes. Secondaries may lag briefly.':
    'Gravações mais rápidas. Os secundários podem ter um breve atraso.',
  'One secondary': 'Um secundário',
  'Each write reaches a secondary before it is acknowledged.':
    'Cada gravação chega a um secundário antes de ser confirmada.',
  Majority: 'Maioria',
  'A majority of members hold each write, so it survives a failover.':
    'A maioria dos membros guarda cada gravação, então ela sobrevive a um failover.',
  Secondary: 'Secundário',
  'Select a secondary to promote.': 'Selecione um secundário para promover.',
  'Only active secondaries can be promoted to primary.':
    'Somente secundários ativos podem ser promovidos a primário.',
  'Primary member': 'Membro primário',
  'Choose which member of the replica set accepts writes. Promoting a secondary steps the current primary down and elects the selected member.':
    'Escolha qual membro do replica set aceita gravações. Ao promover um secundário, o primário atual é rebaixado e o membro selecionado é eleito.',
  'Loading replica set members...': 'Carregando membros do replica set...',
  'No replica set members are available yet.':
    'Ainda não há membros do replica set disponíveis.',
  'This member has not joined the replica set yet.':
    'Este membro ainda não entrou no replica set.',
  'Connections go through the database endpoint, which follows the current primary. During an election, open connections are closed and drivers reconnect on the same connection string.':
    'As conexões passam pelo endpoint do banco de dados, que acompanha o primário atual. Durante uma eleição, as conexões abertas são encerradas e os drivers se reconectam com a mesma string de conexão.',
  'Promote {member} to primary? The current primary steps down and becomes a secondary. Writes wait until the election completes.':
    'Promover {member} a primário? O primário atual é rebaixado e passa a ser um secundário. As gravações aguardam até a eleição terminar.',
  'Promote the selected secondary to primary? The current primary steps down and becomes a secondary.':
    'Promover o secundário selecionado a primário? O primário atual é rebaixado e passa a ser um secundário.',
  '1 member (primary only)': '1 membro (somente o primário)',
  '1 primary, 1 secondary': '1 primário, 1 secundário',
  '1 primary, {count} secondaries': '1 primário, {count} secundários',
  'Enter a database name.': 'Digite um nome para o banco de dados.',
  'Replica set': 'Replica set',
  'Change the compute tier for every member of the replica set. Changes apply with zero downtime, and the connection string stays the same.':
    'Altere o nível de computação de todos os membros do replica set. As alterações são aplicadas sem tempo de inatividade, e a string de conexão continua a mesma.',
  'Loading compute tiers...': 'Carregando níveis de computação...',
  'Compute tiers are not available right now.':
    'Os níveis de computação não estão disponíveis no momento.',
  'Replica set updated': 'Replica set atualizado',
  'Failed to update the replica set':
    'Não foi possível atualizar o replica set',
  'Add secondaries to the replica set. Each secondary copies writes from the primary and can be elected primary if it fails. Your connection string stays the same.':
    'Adicione secundários ao replica set. Cada secundário copia as gravações do primário e pode ser eleito primário se ele falhar. A string de conexão continua a mesma.',
  Secondaries: 'Secundários',
  'Remove a secondary': 'Remover um secundário',
  'Add a secondary': 'Adicionar um secundário',
  'Removing every secondary also resets the write concern to Primary (w: 1), since no other member is left to acknowledge writes.':
    'Remover todos os secundários também redefine o write concern para Primário (w: 1), já que não resta outro membro para confirmar as gravações.',
  'Replica set topology': 'Topologia do replica set',
  'Write concern updated': 'Write concern atualizado',
  'Failed to update write concern':
    'Não foi possível atualizar o write concern',
  'Choose how many members must hold a write before the primary acknowledges it. This sets the default write concern for the replica set. Operations that pass their own write concern keep it.':
    'Escolha quantos membros precisam ter uma gravação antes que o primário a confirme. Isso define o write concern padrão do replica set. Operações que definem o próprio write concern continuam usando-o.',
  'This replica set has no secondaries, so the primary acknowledges every write on its own. Add a secondary in Replica set to use a stronger write concern.':
    'Este replica set não tem secundários, então o primário confirma todas as gravações sozinho. Adicione um secundário em Replica set para usar um write concern mais forte.',
  'Writes are currently acknowledged as {mode}, which is weaker than the selected write concern.':
    'No momento, as gravações são confirmadas como {mode}, mais fraco que o write concern selecionado.',
  'Idle connections are closed after this many seconds. Set maxIdleTimeMS in your driver below this value so the connection pool retires connections first.':
    'Conexões ociosas são encerradas depois desse número de segundos. No driver, defina maxIdleTimeMS abaixo desse valor para que o pool de conexões descarte as conexões antes.',
  'This address is already in the allowlist.':
    'Este endereço já está na lista de permitidos.',
  'Enter an IP address or CIDR range.':
    'Digite um endereço IP ou intervalo CIDR.',
  'Restore this database to any moment within the retention window. Recovery restores the closest earlier backup, then replays the oplog up to the moment you pick.':
    'Restaure este banco de dados para qualquer momento dentro da janela de retenção. A recuperação restaura o backup anterior mais próximo e depois reaplica o oplog até o momento escolhido.',
  'About storage used': 'Sobre o armazenamento usado',
  available: 'disponível',
  'Primary only. Suitable for development and workloads that can tolerate brief downtime.':
    'Somente o primário. Adequado para desenvolvimento e cargas de trabalho que toleram uma breve indisponibilidade.',
  '1 secondary': '1 secundário',
  'A second member keeps a live copy of your data and can be promoted to primary.':
    'Um segundo membro mantém uma cópia ativa dos seus dados e pode ser promovido a primário.',
  '2 secondaries': '2 secundários',
  'A three-member replica set keeps a voting majority and elects a new primary when one member fails.':
    'Um replica set de três membros mantém a maioria dos votos e elege um novo primário quando um membro falha.',
  '3 secondaries': '3 secundários',
  'A four-member replica set for extra copies of your data. Electing a primary needs three members.':
    'Um replica set de quatro membros para ter cópias extras dos seus dados. Eleger um primário exige três membros.',
  '4 secondaries': '4 secundários',
  'A five-member replica set keeps a voting majority when two members fail.':
    'Um replica set de cinco membros mantém a maioria dos votos quando dois membros falham.',
  '5 secondaries': '5 secundários',
  'A six-member replica set, the largest self-serve configuration. Electing a primary needs four members.':
    'Um replica set de seis membros, a maior configuração que você pode criar por conta própria. Eleger um primário exige quatro membros.',
  "You don't have permission to delete this database.":
    'Você não tem permissão para excluir este banco de dados.',
  'Type the database name to confirm.':
    'Digite o nome do banco de dados para confirmar.',
  'Time series': 'Série temporal',
  Capped: 'Limitada',
  Clustered: 'Clusterizada',
  Operation: 'Operação',
  'Client connections in use, against the limit of this compute tier. Connections the Console opens are not counted.':
    'Conexões de clientes em uso em relação ao limite deste nível de computação. As conexões abertas pelo Console não são contadas.',
  'Search connections...': 'Buscar conexões...',
  'This connection is idle, so there is no operation to kill. MongoDB has no command to close a client connection: the app or its driver closes it.':
    'Esta conexão está ociosa, então não há operação para encerrar. O MongoDB não tem um comando para fechar uma conexão de cliente: quem a fecha é o app ou o driver.',
  'Operation killed': 'Operação encerrada',
  'The operation finished before it could be killed.':
    'A operação terminou antes de ser encerrada.',
  'Failed to kill operation': 'Não foi possível encerrar a operação',
  'Show Console connections': 'Mostrar conexões do Console',
  'Connections the Console opens to run your commands and to read this list.':
    'Conexões que o Console abre para executar seus comandos e ler esta lista.',
  'Loading connections...': 'Carregando conexões...',
  'Open connection details for {connection}':
    'Abrir detalhes da conexão {connection}',
  'No app name': 'Sem nome de app',
  '{count} connection': '{count} conexão',
  '{count} connections': '{count} conexões',
  '{count} of {total} connections': '{count} de {total} conexões',
  'No connections': 'Nenhuma conexão',
  'Only the Console is connected to this database. Turn on Show Console connections to see its connections.':
    'Somente o Console está conectado a este banco de dados. Ative Mostrar conexões do Console para ver essas conexões.',
  'Client connections appear here when apps connect to this database.':
    'As conexões de clientes aparecem aqui quando os apps se conectam a este banco de dados.',
  'Kill operation?': 'Encerrar operação?',
  'Kill operation {operation}?': 'Encerrar a operação {operation}?',
  'Kill operation': 'Encerrar operação',
  'This operation runs on connection {connection}.':
    'Esta operação está em execução na conexão {connection}.',
  'MongoDB stops it at its next interrupt point and returns an error to the client. The connection stays open.':
    'O MongoDB a encerra no próximo ponto de interrupção e retorna um erro ao cliente. A conexão continua aberta.',
  'Unhide index': 'Reexibir índice',
  'Hide index': 'Ocultar índice',
  'Update time to live': 'Atualizar tempo de vida (TTL)',
  'Copy definition': 'Copiar definição',
  "You don't have permission to change indexes.":
    'Você não tem permissão para alterar índices.',
  'Index is visible again': 'O índice está visível novamente',
  'Index hidden': 'Índice ocultado',
  'Failed to update index': 'Não foi possível atualizar o índice',
  'Time to live updated': 'Tempo de vida (TTL) atualizado',
  'Indexes could not be loaded': 'Não foi possível carregar os índices',
  Keys: 'Chaves',
  Sparse: 'Esparso',
  TTL: 'TTL',
  Collation: 'Collation',
  Weights: 'Pesos',
  Projection: 'Projeção',
  'Hide an index before you delete it: queries stop using it, and unhiding brings it back at once without a rebuild.':
    'Oculte um índice antes de excluí-lo: as consultas deixam de usá-lo e, se você o reexibir, ele volta na hora, sem ser recriado.',
  'Queries that use it fall back to other indexes or a collection scan.':
    'As consultas que o usam recorrem a outros índices ou a uma varredura da coleção.',
  'Documents are deleted once the indexed date is older than this. The change applies without rebuilding the index.':
    'Os documentos são excluídos quando a data indexada ultrapassa esse prazo. A alteração é aplicada sem reconstruir o índice.',
  'Expire after': 'Expirar após',
  'Enter a whole number of seconds.': 'Digite um número inteiro de segundos.',
  Regular: 'Regular',
  Compound: 'Composto',
  Hashed: 'Hash',
  Wildcard: 'Curinga',
  '{count} documents': '{count} documentos',
  'Waiting for lock': 'Aguardando lock',
  'no app name': 'sem nome de app',
  '{size} on disk': '{size} em disco',
  'Based on the first {count} collections.':
    'Com base nas primeiras {count} coleções.',
  'Updated {time}': 'Atualizado {time}',
  'Client connections open to this database, not counting the Console.':
    'Conexões de clientes abertas neste banco de dados, sem contar o Console.',
  'Data and indexes this database stores on disk, from dbStats, compared to provisioned capacity.':
    'Dados e índices que este banco de dados armazena em disco, segundo o dbStats, em comparação com a capacidade provisionada.',
  '{used} of {limit} available': '{used} de {limit} disponíveis',
  '{size} average size': '{size} de tamanho médio',
  'Documents stored in this database and their average size, from dbStats. Time series collections count their buckets, not their measurements.':
    'Documentos armazenados neste banco de dados e o tamanho médio deles, segundo o dbStats. Coleções de séries temporais contam os buckets, não as medições.',
  'Time elapsed since the MongoDB server process last started.':
    'Tempo decorrido desde a última inicialização do processo do servidor MongoDB.',
  'When the MongoDB server process was last started.':
    'Quando o processo do servidor MongoDB foi iniciado pela última vez.',
  '{latency} average': '{latency} em média',
  'since server start': 'desde o início do servidor',
  "Reads on this database's collections since the server started, and their average latency.":
    'Leituras nas coleções deste banco de dados desde que o servidor foi iniciado e a latência média delas.',
  "Inserts, updates and deletes on this database's collections since the server started, and their average latency.":
    'Inserções, atualizações e exclusões nas coleções deste banco de dados desde que o servidor foi iniciado e a latência média delas.',
  'Client connections by state, from $currentOp. Connections the Console opens are left out.':
    'Conexões de clientes por estado, segundo o $currentOp. As conexões abertas pelo Console não entram na conta.',
  'No client connections.': 'Nenhuma conexão de cliente.',
  'Client connections grouped by the app name their driver sends, or by driver when there is none.':
    'Conexões de clientes agrupadas pelo nome de app que o driver envia ou, na falta dele, pelo driver.',
  'Long-running operations': 'Operações de longa duração',
  'active over {seconds}s': 'ativas há mais de {seconds} s',
  'Operations from client connections that have been running for more than 5 seconds.':
    'Operações de conexões de clientes em execução há mais de 5 segundos.',
  'Operations blocked until another operation releases a lock, such as an index build or a collection drop.':
    'Operações bloqueadas até que outra operação libere um lock, como a criação de um índice ou a remoção de uma coleção.',
  'Largest collections': 'Maiores coleções',
  'Top collections by size on disk, data and indexes together, from $collStats.':
    'Maiores coleções por tamanho em disco, somando dados e índices, segundo o $collStats.',
  'Loading collection stats...': 'Carregando estatísticas das coleções...',
  'No collections in this database yet.':
    'Ainda não há coleções neste banco de dados.',
  'Reusable space': 'Espaço reutilizável',
  'Space freed inside each collection by deletes and updates. New writes reuse it; run compact on a collection to return it to the disk.':
    'Espaço liberado em cada coleção por exclusões e atualizações. Novas gravações o reutilizam; execute compact em uma coleção para devolver esse espaço ao disco.',
  'No reusable space in this database.':
    'Não há espaço reutilizável neste banco de dados.',
  'Collection scans': 'Varreduras de coleção',
  'Queries that read every document of a collection since the server started. Many scans on a large collection usually mean a missing index.':
    'Consultas que leram todos os documentos de uma coleção desde que o servidor foi iniciado. Muitas varreduras em uma coleção grande costumam indicar que falta um índice.',
  'No collection scans since the server started.':
    'Nenhuma varredura de coleção desde que o servidor foi iniciado.',
  "You don't have permission to create collections.":
    'Você não tem permissão para criar coleções.',
  Shell: 'Shell',
  Scripts: 'Scripts',
  'Search collections...': 'Buscar coleções...',
  'Collections appear once the database is ready.':
    'As coleções aparecem quando o banco de dados estiver pronto.',
  'Collections could not be loaded.': 'Não foi possível carregar as coleções.',
  'No collections match your search.': 'Nenhuma coleção corresponde à busca.',
  'No collections yet. Create one, or insert a document from the shell.':
    'Ainda não há coleções. Crie uma ou insira um documento pelo shell.',
  'Database tools': 'Ferramentas do banco de dados',
  'Name (A to Z)': 'Nome (A a Z)',
  'Name (Z to A)': 'Nome (Z a A)',
  'Invalid stage': 'Estágio inválido',
  'each stage is an object with one operator, such as { $match: {} }.':
    'cada estágio é um objeto com um operador, como { $match: {} }.',
  'No documents come out of this stage.': 'Nenhum documento sai deste estágio.',
  sample: 'amostra',
  'another collection': 'outra coleção',
  'Add a stage to run the pipeline.':
    'Adicione um estágio para executar o pipeline.',
  'must be the last stage.': 'deve ser o último estágio.',
  'Pipeline ran. Results were written to':
    'Pipeline executado. Os resultados foram gravados em',
  'Failed to run the pipeline': 'Não foi possível executar o pipeline',
  'A view cannot include $out or $merge.':
    'Uma view não pode incluir $out nem $merge.',
  'Previews are off.': 'As prévias estão desativadas.',
  'This stage is off and is skipped.':
    'Este estágio está desativado e é ignorado.',
  'writes its input to a collection. It runs only when you run the pipeline.':
    'grava a entrada em uma coleção. Só roda quando você executa o pipeline.',
  'Fix the errors in this stage or the stages above to see a preview.':
    'Corrija os erros deste estágio ou dos estágios acima para ver uma prévia.',
  'Fix the pipeline to see a preview.':
    'Corrija o pipeline para ver uma prévia.',
  'Pipeline editor': 'Editor de pipeline',
  Stages: 'Estágios',
  'Add stage': 'Adicionar estágio',
  'Preview size': 'Tamanho da prévia',
  'Copy for mongosh': 'Copiar para o mongosh',
  'Copy as Extended JSON': 'Copiar como Extended JSON',
  'Save as view': 'Salvar como view',
  'Clear pipeline': 'Limpar pipeline',
  'Running…': 'Executando…',
  Pipeline: 'Pipeline',
  'Build an aggregation pipeline': 'Monte um pipeline de agregação',
  'Transform, group and join documents one stage at a time. Each stage shows a preview of its output, so you can see the result before you run it.':
    'Transforme, agrupe e una documentos, um estágio por vez. Cada estágio mostra uma prévia da saída, então você vê o resultado antes de executar.',
  'Stage operator': 'Operador do estágio',
  'Stage on': 'Estágio ativado',
  'Writes data': 'Grava dados',
  'Move up': 'Mover para cima',
  'Move down': 'Mover para baixo',
  'Delete stage': 'Excluir estágio',
  'Output after {stage}': 'Saída após {stage}',
  'first {count}': 'primeiros {count}',
  'Close results': 'Fechar resultados',
  'The pipeline wrote its output and returned no documents.':
    'O pipeline gravou a saída e não retornou documentos.',
  'The pipeline returned no documents.': 'O pipeline não retornou documentos.',
  'Run a pipeline that writes data': 'Executar um pipeline que grava dados',
  'This pipeline ends with': 'Este pipeline termina com',
  'and writes its results to': 'e grava os resultados em',
  '$out replaces every document in that collection.':
    '$out substitui todos os documentos dessa coleção.',
  '$merge inserts and updates documents in that collection.':
    '$merge insere e atualiza documentos nessa coleção.',
  'Authentication database': 'Banco de dados de autenticação',
  'A MongoDB connection string for drivers, Compass, mongosh and any client that accepts a URI.':
    'Uma string de conexão do MongoDB para drivers, Compass, mongosh e qualquer cliente que aceite uma URI.',
  'Credentials, connection strings and driver examples for external clients.':
    'Credenciais, strings de conexão e exemplos de drivers para clientes externos.',
  'Add at least one pipeline stage.':
    'Adicione pelo menos um estágio ao pipeline.',
  'Enter an update document or a pipeline.':
    'Digite um documento de atualização ou um pipeline.',
  'Add an update operator such as $set.':
    'Adicione um operador de atualização, como $set.',
  'An update needs operators such as $set. To replace one document, update it from its row.':
    'Uma atualização precisa de operadores como $set. Para substituir um único documento, atualize-o na própria linha.',
  inserted: 'inseridos',
  '1 document deleted': '1 documento excluído',
  'documents deleted': 'documentos excluídos',
  'Failed to update documents': 'Não foi possível atualizar os documentos',
  'Counting matching documents…': 'Contando os documentos correspondentes…',
  'The number of matching documents is unknown.':
    'O número de documentos correspondentes é desconhecido.',
  '1 document matches this filter.': '1 documento corresponde a este filtro.',
  'documents match this filter.': 'documentos correspondem a este filtro.',
  'Update documents': 'Atualizar documentos',
  'Apply an update to every document that matches the filter.':
    'Aplique uma atualização a todos os documentos que correspondem ao filtro.',
  'Delete every document that matches the filter. This action cannot be undone.':
    'Exclua todos os documentos que correspondem ao filtro. Esta ação não pode ser desfeita.',
  Filter: 'Filtro',
  'Use update operators such as $set, $inc and $unset, or an aggregation pipeline.':
    'Use operadores de atualização como $set, $inc e $unset, ou um pipeline de agregação.',
  Upsert: 'Upsert',
  'Insert a document when nothing matches the filter.':
    'Insere um documento quando nada corresponde ao filtro.',
  'Documents to update': 'Documentos a atualizar',
  'Documents to delete': 'Documentos a excluir',
  'No documents match this filter.':
    'Nenhum documento corresponde a este filtro.',
  'The filter is empty, so every document is deleted. Type the collection name to confirm.':
    'O filtro está vazio, então todos os documentos serão excluídos. Digite o nome da coleção para confirmar.',
  '1 document exported': '1 documento exportado',
  'documents exported': 'documentos exportados',
  'Failed to export documents': 'Não foi possível exportar os documentos',
  'Export documents': 'Exportar documentos',
  "The query's filter, projection, sort and collation apply to the export.":
    'O filtro, a projeção, a ordenação e a collation da consulta se aplicam à exportação.',
  'This page': 'Esta página',
  'Every result of the query': 'Todos os resultados da consulta',
  'up to': 'até',
  'An export reads at most 50,000 documents. Narrow the filter, or use mongoexport for more.':
    'Uma exportação lê no máximo 50.000 documentos. Restrinja o filtro ou use o mongoexport para exportar mais.',
  'Failed to read the file': 'Não foi possível ler o arquivo',
  '1 document imported': '1 documento importado',
  'documents imported': 'documentos importados',
  'Failed to import documents': 'Não foi possível importar os documentos',
  'Import documents': 'Importar documentos',
  'A JSON array, newline-delimited JSON (as mongoexport writes) or a CSV file with a header row.':
    'Um array JSON, JSON delimitado por quebras de linha (como o mongoexport gera) ou um arquivo CSV com linha de cabeçalho.',
  'Choose a file or drop it here': 'Escolha um arquivo ou solte-o aqui',
  '1 document ready to import.': '1 documento pronto para importar.',
  'documents ready to import.': 'documentos prontos para importar.',
  'Detect types': 'Detectar tipos',
  'Read numbers, booleans, dates, ObjectIds and JSON cells as their types. Off keeps every value a string.':
    'Lê números, booleanos, datas, ObjectIds e células JSON com os respectivos tipos. Se desativado, todos os valores continuam como string.',
  'Stop on the first error': 'Parar no primeiro erro',
  'Off inserts every document it can and reports the ones that failed.':
    'Se desativado, insere todos os documentos possíveis e informa os que falharam.',
  imported: 'importados',
  'Extended JSON': 'Extended JSON',
  'Keeps every BSON type, so the file imports back exactly.':
    'Mantém todos os tipos BSON, então o arquivo pode ser importado de volta sem perdas.',
  'Relaxed Extended JSON: easier to read, numbers lose their exact type.':
    'Extended JSON relaxado: mais fácil de ler, mas os números perdem o tipo exato.',
  CSV: 'CSV',
  'One column per field path. Arrays are written as JSON.':
    'Uma coluna por caminho de campo. Arrays são gravados como JSON.',
  'Connection ID': 'ID da conexão',
  'Copy connection ID': 'Copiar ID da conexão',
  'Copy command': 'Copiar comando',
  'Use a whole number of 0 or more.':
    'Use um número inteiro maior ou igual a 0.',
  'Use 60000 or less.': 'Use 60000 ou menos.',
  Options: 'Opções',
  'Show how MongoDB runs this query and which index it uses.':
    'Mostra como o MongoDB executa esta consulta e qual índice usa.',
  Sort: 'Ordenação',
  Hint: 'Hint',
  'Max time': 'Tempo máximo',
  'Copy document': 'Copiar documento',
  Clone: 'Clonar',
  'Select document': 'Selecionar documento',
  'Select all documents on this page':
    'Selecionar todos os documentos desta página',
  'Script deleted': 'Script excluído',
  'Search scripts...': 'Buscar scripts...',
  'No scripts match your search.': 'Nenhum script corresponde à busca.',
  'No team scripts yet.': 'Ainda não há scripts da equipe.',
  'No saved scripts yet. Save a script from the shell to see it here.':
    'Ainda não há scripts salvos. Salve um script no shell para vê-lo aqui.',
  'Saved script scope': 'Escopo dos scripts salvos',
  'No history yet. Run a script in the shell to see it here.':
    'Ainda não há histórico. Execute um script no shell para vê-lo aqui.',
  'Search history...': 'Buscar no histórico...',
  'Remove from history': 'Remover do histórico',
  'No runs match your search.': 'Nenhuma execução corresponde à busca.',
  'Add at least one document.': 'Adicione pelo menos um documento.',
  Item: 'Item',
  'Enter a document or an array of documents.':
    'Digite um documento ou um array de documentos.',
  'Document inserted': 'Documento inserido',
  'documents inserted': 'documentos inseridos',
  'The _id field cannot change. Insert a copy with the new _id instead.':
    'O campo _id não pode ser alterado. Insira uma cópia com o novo _id.',
  'Document updated': 'Documento atualizado',
  'Failed to insert documents': 'Não foi possível inserir os documentos',
  'Insert documents': 'Inserir documentos',
  'Enter one document, or an array of documents to insert together. Documents without an _id get a new ObjectId.':
    'Digite um documento ou um array de documentos para inserir juntos. Documentos sem _id recebem um novo ObjectId.',
  'The document is replaced with what you save here. Fields you remove are deleted.':
    'O documento é substituído pelo que você salvar aqui. Os campos que você remover serão excluídos.',
  'mongosh syntax and Extended JSON both work, for example ObjectId(), ISODate() and NumberDecimal().':
    'Tanto a sintaxe do mongosh quanto o Extended JSON funcionam, como ObjectId(), ISODate() e NumberDecimal().',
  Insert: 'Inserir',
  'No documents.': 'Nenhum documento.',
  'Full explain output': 'Saída completa do explain',
  'No collections yet.': 'Ainda não há coleções.',
  'Show in the editor': 'Mostrar no editor',
  'Copy result': 'Copiar resultado',
  'or type {command}': 'ou digite {command}',
  'Result view': 'Visualização do resultado',
  Tree: 'Árvore',
  JSON: 'JSON',
  'No results yet': 'Ainda não há resultados',
  'Write MongoDB shell commands in the editor above and run them. Results appear in this panel.':
    'Escreva comandos do shell do MongoDB no editor acima e execute-os. Os resultados aparecem neste painel.',
  'The script is running.': 'O script está em execução.',
  'The plan is loading.': 'O plano está carregando.',
  'Write a statement first.': 'Escreva uma instrução primeiro.',
  'Save script': 'Salvar script',
  'Format script': 'Formatar script',
  'Run selection': 'Executar seleção',
  'This connection has closed.': 'Esta conexão foi encerrada.',
  'Details for connection {connection}': 'Detalhes da conexão {connection}',
  'This connection has closed. These are its last known details.':
    'Esta conexão foi encerrada. Estes são os últimos detalhes conhecidos.',
  Driver: 'Driver',
  'Operation ID': 'ID da operação',
  Namespace: 'Namespace',
  Plan: 'Plano',
  Yields: 'Yields',
  'No operation running on this connection.':
    'Nenhuma operação em execução nesta conexão.',
  'Add at least one field.': 'Adicione pelo menos um campo.',
  'Each field can appear once in an index.':
    'Cada campo pode aparecer uma vez em um índice.',
  'A wildcard on every field ($**) cannot be combined with other keys.':
    'Um curinga em todos os campos ($**) não pode ser combinado com outras chaves.',
  'A TTL index needs exactly one ascending or descending field.':
    'Um índice TTL precisa de exatamente um campo crescente ou decrescente.',
  'Use either a partial filter or sparse, not both.':
    'Use um filtro parcial ou um índice esparso, não os dois.',
  'Expire after must be a whole number of seconds.':
    '"Expirar após" deve ser um número inteiro de segundos.',
  'Partial filter': 'Filtro parcial',
  'Wildcard projection': 'Projeção curinga',
  'Choose the fields to index and how. MongoDB builds the index without blocking reads and writes.':
    'Escolha os campos a indexar e como indexá-los. O MongoDB cria o índice sem bloquear leituras e gravações.',
  'Fields in index order. Put equality fields first, then sort fields, then range fields.':
    'Campos na ordem do índice. Coloque primeiro os campos de igualdade, depois os de ordenação e, por fim, os de intervalo.',
  'All fields': 'Todos os campos',
  'Field path': 'Caminho do campo',
  'Field {number}': 'Campo {number}',
  'Index type': 'Tipo de índice',
  'Remove field': 'Remover campo',
  'Add field': 'Adicionar campo',
  'Text, hashed and wildcard indexes cannot be unique.':
    'Índices de texto, hash e curinga não podem ser únicos.',
  'Reject documents that repeat a value already in the index.':
    'Rejeita documentos que repetem um valor já presente no índice.',
  'Leave out documents that do not have the indexed fields.':
    'Ignora documentos que não têm os campos indexados.',
  'Build the index but keep the query planner from using it, to test dropping it safely.':
    'Cria o índice, mas impede que o planejador de consultas o use, para testar a remoção com segurança.',
  'Time to live': 'Tempo de vida',
  'Delete documents automatically once the date in the field is older than this.':
    'Exclui documentos automaticamente quando a data do campo ultrapassa esse prazo.',
  'Index only the documents that match this filter. Smaller index, and queries must include the filter to use it.':
    'Indexa apenas os documentos que correspondem a este filtro. O índice fica menor, e as consultas precisam incluir o filtro para usá-lo.',
  'Collation locale': 'Localidade da collation',
  'Collation strength': 'Força da collation',
  '1: base letters only': '1: apenas letras base',
  '2: ignore case': '2: ignora maiúsculas e minúsculas',
  '3: case and accents': '3: diferencia maiúsculas e acentos',
  'Default language': 'Idioma padrão',
  'Include or exclude paths from a wildcard index on every field.':
    'Inclua ou exclua caminhos de um índice curinga que abrange todos os campos.',
  'Failed to delete collection': 'Não foi possível excluir a coleção',
  'Namespace copied to clipboard':
    'Namespace copiado para a área de transferência',
  'Copy namespace': 'Copiar namespace',
  'Open in shell': 'Abrir no shell',
  'Delete view': 'Excluir view',
  'Delete collection': 'Excluir coleção',
  'All documents and indexes will be permanently removed. This action cannot be undone.':
    'Todos os documentos e índices serão removidos permanentemente. Esta ação não pode ser desfeita.',
  Aggregations: 'Agregações',
  Validation: 'Validação',
  'Collection name is required': 'O nome da coleção é obrigatório',
  'Collection names cannot contain "$".':
    'Nomes de coleção não podem conter "$".',
  'Collection names cannot contain null characters.':
    'Nomes de coleção não podem conter caracteres nulos.',
  'Collection names cannot start with "system.".':
    'Nomes de coleção não podem começar com "system.".',
  'Collection names cannot start or end with a period.':
    'Nomes de coleção não podem começar nem terminar com ponto.',
  'Collection names must be 200 bytes or shorter.':
    'Nomes de coleção devem ter no máximo 200 bytes.',
  'Time field is required': 'O campo de tempo é obrigatório',
  'Maximum size must be a positive number of bytes.':
    'O tamanho máximo deve ser um número positivo de bytes.',
  'Maximum documents must be a positive whole number.':
    'O máximo de documentos deve ser um número inteiro positivo.',
  'Choose the collection the view reads from.':
    'Escolha a coleção que a view lê.',
  'The pipeline is not valid.': 'O pipeline não é válido.',
  'A collection with this name already exists.':
    'Já existe uma coleção com este nome.',
  'View created': 'View criada',
  'Collection created': 'Coleção criada',
  'Create view': 'Criar view',
  'Collections hold documents. MongoDB also creates one on the first insert.':
    'Coleções armazenam documentos. O MongoDB também cria uma na primeira inserção.',
  'Time field': 'Campo de tempo',
  'Meta field': 'Campo de metadados',
  Granularity: 'Granularidade',
  'Maximum size (bytes)': 'Tamanho máximo (bytes)',
  'Maximum documents': 'Máximo de documentos',
  'No limit': 'Sem limite',
  'Source collection': 'Coleção de origem',
  'Choose a collection': 'Escolha uma coleção',
  'Sets how strings compare and sort by default. Leave empty for binary comparison.':
    'Define como as strings são comparadas e ordenadas por padrão. Deixe vazio para usar a comparação binária.',
  'Sets how strings compare and sort by default. Choose none for binary comparison.':
    'Define como as strings são comparadas e ordenadas por padrão. Escolha nenhuma para usar a comparação binária.',
  'None (binary comparison)': 'Nenhuma (comparação binária)',
  'Search locales...': 'Buscar localidades...',
  'No locales found': 'Nenhuma localidade encontrada',
  'Case insensitive': 'Sem diferenciar maiúsculas de minúsculas',
  'Compare strings without regard to case (strength 2).':
    'Compara strings sem diferenciar maiúsculas de minúsculas (força 2).',
  'Expire after (seconds)': 'Expirar após (segundos)',
  Standard: 'Padrão',
  'Documents of any shape, indexed by _id.':
    'Documentos de qualquer formato, indexados por _id.',
  'Measurements over time, stored in compressed buckets.':
    'Medições ao longo do tempo, armazenadas em buckets compactados.',
  'A fixed-size collection that drops its oldest documents when full.':
    'Uma coleção de tamanho fixo que descarta os documentos mais antigos quando fica cheia.',
  'Documents stored in _id order, for fast range reads and TTL.':
    'Documentos armazenados na ordem do _id, para leituras rápidas por intervalo e TTL.',
  'A read-only result of an aggregation pipeline over another collection.':
    'Um resultado somente leitura de um pipeline de agregação sobre outra coleção.',
  'Script saved for your team': 'Script salvo para a equipe',
  'Script saved': 'Script salvo',
  'Save this script to open it again from the Scripts panel.':
    'Salve este script para abri-lo novamente no painel Scripts.',
  'Only owners and developers can save team scripts.':
    'Só proprietários e desenvolvedores podem salvar scripts da equipe.',
  'Script name': 'Nome do script',
  'Rename script tab': 'Renomear aba do script',
  'Copy script': 'Copiar script',
  'New script tab': 'Nova aba de script',
  Returned: 'Retornados',
  'Keys examined': 'Chaves examinadas',
  'Documents examined': 'Documentos examinados',
  'Results are sorted in memory. An index whose keys match the sort returns them already in order.':
    'Os resultados são ordenados em memória. Um índice cujas chaves correspondem à ordenação já os retorna em ordem.',
  'per document returned': 'por documento retornado',
  'Execution time': 'Tempo de execução',
  'Index used': 'Índice usado',
  'plan rejected': 'plano rejeitado',
  'plans rejected': 'planos rejeitados',
  'Slot-based engine': 'Mecanismo baseado em slots',
  'Classic engine': 'Mecanismo clássico',
  'Winning plan': 'Plano vencedor',
  'Pipeline stages': 'Estágios do pipeline',
  'Explain plan': 'Plano de execução',
  'How MongoDB runs the query: the plan it chose, the indexes it used and how much it read.':
    'Como o MongoDB executa a consulta: o plano escolhido, os índices usados e quanto foi lido.',
  'Raw output': 'Saída bruta',
  'Running explain…': 'Executando o explain…',
  'All plans': 'Todos os planos',
  'Query planner only': 'Apenas o planejador de consultas',
  Object: 'Objeto',
  'Show more fields': 'Mostrar mais campos',
  "You don't have permission to change documents.":
    'Você não tem permissão para alterar documentos.',
  'Views are read-only. Change the documents in the source collection.':
    'Views são somente leitura. Altere os documentos na coleção de origem.',
  'Document copied': 'Documento copiado',
  'Insert document': 'Inserir documento',
  'Document deleted': 'Documento excluído',
  'Failed to delete document': 'Não foi possível excluir o documento',
  'Count unavailable': 'Contagem indisponível',
  '1 document': '1 documento',
  'No documents to export.': 'Nenhum documento para exportar.',
  'Document view': 'Visualização dos documentos',
  'The query could not be read': 'Não foi possível ler a consulta',
  'The query failed': 'A consulta falhou',
  'This view returns no documents': 'Esta view não retorna documentos',
  'Its pipeline matches nothing in the source collection right now.':
    'O pipeline não encontra nada na coleção de origem no momento.',
  'Insert a document, or import a JSON or CSV file.':
    'Insira um documento ou importe um arquivo JSON ou CSV.',
  'Import file': 'Importar arquivo',
  'No documents match this query':
    'Nenhum documento corresponde a esta consulta',
  'Change the filter, or reset the query to see every document.':
    'Altere o filtro ou redefina a consulta para ver todos os documentos.',
  'Reset query': 'Redefinir consulta',
  'Some documents on this page were too large to show in full. Use a projection to read fewer fields.':
    'Alguns documentos desta página são grandes demais para aparecer por completo. Use uma projeção para ler menos campos.',
  'Delete document': 'Excluir documento',
  'Are you sure you want to delete this document?':
    'Tem certeza de que deseja excluir este documento?',
  'Are you sure you want to delete {count} documents?':
    'Tem certeza de que deseja excluir {count} documentos?',
  'Are you sure you want to delete the document with _id':
    'Tem certeza de que deseja excluir o documento com _id',
  List: 'Lista',
  'distinct value': 'valor distinto',
  'distinct values': 'valores distintos',
  'of documents': 'dos documentos',
  'Array items': 'Itens do array',
  'Sample size': 'Tamanho da amostra',
  'Generate validation rules': 'Gerar regras de validação',
  'Sampling documents…': 'Coletando amostra de documentos…',
  'No documents to analyze': 'Nenhum documento para analisar',
  'Insert documents, or change the filter, to see the shape of this collection.':
    'Insira documentos ou altere o filtro para ver a estrutura desta coleção.',
  'Analyzed {count} sampled documents':
    '{count} documentos da amostra analisados',
  'Sample {count} documents': 'Amostra de {count} documentos',
  'Analyze schema': 'Analisar schema',
  '{count} top-level fields': '{count} campos de primeiro nível',
  '{value} average': '{value} em média',
  'Collection scan': 'Varredura de coleção',
  'The threshold must be a whole number of milliseconds.':
    'O limite deve ser um número inteiro de milissegundos.',
  'The sample rate must be between 1% and 100%.':
    'A taxa de amostragem deve ficar entre 1% e 100%.',
  'Profiler updated': 'Profiler atualizado',
  Profiler: 'Profiler',
  'Slower than {duration}': 'Mais lentas que {duration}',
  'All operations': 'Todas as operações',
  'Settings last until the database restarts.':
    'As configurações valem até o banco de dados ser reiniciado.',
  'Failed to read the profiler': 'Não foi possível ler o profiler',
  'The profiler records operations in system.profile, a 1 MB capped collection that keeps the newest entries. Slow operations and index suggestions below come from it.':
    'O profiler registra operações em system.profile, uma coleção limitada de 1 MB que mantém as entradas mais recentes. As operações lentas e as sugestões de índices abaixo vêm dela.',
  Record: 'Registrar',
  'Slow operation threshold': 'Limite de operação lenta',
  'Recording every operation adds load to the database. Turn it back to slow operations when you are done.':
    'Registrar todas as operações aumenta a carga no banco de dados. Volte para operações lentas quando terminar.',
  'A profile filter is set on this database, so it decides which operations are recorded:':
    'Há um filtro de profile definido neste banco de dados, e é ele que decide quais operações são registradas:',
  'Reads {ratio} documents per result': 'Lê {ratio} documentos por resultado',
  'Seen once': 'Ocorreu uma vez',
  'Seen {count} times': 'Ocorreu {count} vezes',
  Slowest: 'Mais lenta',
  '{examined} documents read for {returned} returned':
    '{examined} documentos lidos para {returned} retornados',
  'Index suggestions': 'Sugestões de índices',
  'Indexes for recorded operations that scanned a whole collection or read far more documents than they returned. Fields matched exactly come first, then the sort, then ranges.':
    'Índices para operações registradas que varreram uma coleção inteira ou leram muito mais documentos do que retornaram. Primeiro vêm os campos com correspondência exata, depois a ordenação e, por fim, os intervalos.',
  'Failed to analyze operations': 'Não foi possível analisar as operações',
  'Analyzing recorded operations...': 'Analisando as operações registradas...',
  'Based on the last {count} recorded operations.':
    'Com base nas últimas {count} operações registradas.',
  'No operations recorded yet': 'Ainda não há operações registradas',
  'No index suggestions': 'Nenhuma sugestão de índice',
  'Turn on the profiler for slow operations. Suggestions appear when one reads far more documents than it returns.':
    'Ative o profiler para operações lentas. As sugestões aparecem quando uma operação lê muito mais documentos do que retorna.',
  'No slow operations recorded yet. Suggestions appear when one reads far more documents than it returns.':
    'Ainda não há operações lentas registradas. As sugestões aparecem quando uma operação lê muito mais documentos do que retorna.',
  'The last {count} recorded operations use indexes well.':
    'As últimas {count} operações registradas usam bem os índices.',
  'Command that opened the cursor': 'Comando que abriu o cursor',
  'Command copied': 'Comando copiado',
  'Slow operations': 'Operações lentas',
  'The newest operations the profiler recorded. Open one to see its command and plan.':
    'As operações mais recentes registradas pelo profiler. Abra uma para ver o comando e o plano.',
  'All collections': 'Todas as coleções',
  'Any duration': 'Qualquer duração',
  'Failed to load recorded operations':
    'Não foi possível carregar as operações registradas',
  'The profiler is off': 'O profiler está desativado',
  'No operations recorded': 'Nenhuma operação registrada',
  'Turn it on to record operations slower than the threshold, then come back to see them here.':
    'Ative-o para registrar operações mais lentas que o limite e volte para vê-las aqui.',
  'No recorded operations match these filters.':
    'Nenhuma operação registrada corresponde a estes filtros.',
  'Operations slower than {ms} ms appear here.':
    'Operações mais lentas que {ms} ms aparecem aqui.',
  'Record slow operations': 'Registrar operações lentas',
  Examined: 'Examinados',
  'Runs on a custom schedule': 'Segue um agendamento personalizado',
  'Runs weekly on {day} at {time} UTC': 'Toda semana ({day}) às {time} UTC',
  'Runs monthly on day {day} at {time} UTC':
    'Todo mês, no dia {day}, às {time} UTC',
  'Runs daily at {time} UTC': 'Todos os dias às {time} UTC',
  "You don't have permission to manage backups.":
    'Você não tem permissão para gerenciar backups.',
  'Backup policy updated': 'Política de backup atualizada',
  'Failed to update backup policy':
    'Não foi possível atualizar a política de backup',
  'Backup policy resumed': 'Política de backup retomada',
  'Backup policy paused': 'Política de backup pausada',
  'Restore started on a new database':
    'Restauração iniciada em um novo banco de dados',
  'Select all backups': 'Selecionar todos os backups',
  'Select backup': 'Selecionar backup',
  'Time (UTC)': 'Horário (UTC)',
  'Runs every day at 02:00 UTC, retained for 7 days':
    'Todos os dias às 02:00 UTC, com retenção de 7 dias',
  'Remove custom policy': 'Remover política personalizada',
  'Select a preset or add a custom policy.':
    'Selecione uma política predefinida ou adicione uma personalizada.',
  'Change when this policy runs and how long its backups are kept. Backups it already took keep their current retention.':
    'Altere quando esta política é executada e por quanto tempo os backups são mantidos. Os backups já feitos mantêm a retenção atual.',
  'A paused policy stops taking new backups. Its existing backups are kept until their retention expires.':
    'Uma política pausada deixa de fazer novos backups. Os backups existentes são mantidos até o fim da retenção.',
  '(UTC). This schedule was set through the API and can only be changed there.':
    '(UTC). Este agendamento foi definido pela API e só pode ser alterado por ela.',
  'Incremental backups can only be restored into this database.':
    'Backups incrementais só podem ser restaurados neste banco de dados.',
  'No other ready MongoDB database on the same version is available.':
    'Não há outro banco de dados MongoDB pronto e na mesma versão.',
  'Select a target database.': 'Selecione um banco de dados de destino.',
  'Confirm the restore to continue.': 'Confirme a restauração para continuar.',
  'This database': 'Este banco de dados',
  'Replace all data in this database with the backup.':
    'Substitui todos os dados deste banco de dados pelo backup.',
  'Provision a separate database from the backup. This database keeps running unchanged.':
    'Provisiona um banco de dados separado a partir do backup. Este banco de dados continua em execução, sem alterações.',
  'Replace the data in another ready MongoDB database on the same version.':
    'Substitui os dados de outro banco de dados MongoDB pronto e na mesma versão.',
  'I understand that a new database will be created from this backup and billed separately.':
    'Entendo que um novo banco de dados será criado a partir deste backup e cobrado separadamente.',
  'I understand that all data in the selected database will be permanently replaced by this backup.':
    'Entendo que todos os dados do banco de dados selecionado serão substituídos permanentemente por este backup.',
  'Restore this backup into this database, a new database, or another MongoDB database in this project.':
    'Restaure este backup neste banco de dados, em um novo ou em outro banco de dados MongoDB deste projeto.',
  'The new database uses the same version, compute tier and replica set size as this one, and is billed as a separate database.':
    'O novo banco de dados usa a mesma versão, o mesmo nível de computação e o mesmo tamanho de replica set que este, e é cobrado como um banco de dados separado.',
  operation: 'operação',
  average: 'em média',
  'Capped collection': 'Coleção limitada',
  'Clustered collection': 'Coleção clusterizada',
  'No problems found': 'Nenhum problema encontrado',
  'Problems found': 'Problemas encontrados',
  'indexes checked': 'índices verificados',
  "You don't have permission to change this collection.":
    'Você não tem permissão para alterar esta coleção.',
  'Failed to update collection': 'Não foi possível atualizar a coleção',
  'Views cannot be renamed. Create a view with the new name and delete this one.':
    'Views não podem ser renomeadas. Crie uma view com o novo nome e exclua esta.',
  'Time series collections cannot be renamed.':
    'Coleções de séries temporais não podem ser renomeadas.',
  'Collection renamed': 'Coleção renomeada',
  'Failed to rename collection': 'Não foi possível renomear a coleção',
  'Failed to check collection': 'Não foi possível verificar a coleção',
  'View deleted': 'View excluída',
  'Collection deleted': 'Coleção excluída',
  'Loading collection…': 'Carregando coleção…',
  'Collection details': 'Detalhes da coleção',
  'Data size': 'Tamanho dos dados',
  'Storage size': 'Tamanho em disco',
  'Average document size': 'Tamanho médio dos documentos',
  'Index size': 'Tamanho dos índices',
  'Operations on this collection since the database server last started.':
    'Operações nesta coleção desde a última inicialização do servidor do banco de dados.',
  'View definition': 'Definição da view',
  'The source collection and the pipeline the view runs on every read.':
    'A coleção de origem e o pipeline que a view executa a cada leitura.',
  'Fix the pipeline before saving.': 'Corrija o pipeline antes de salvar.',
  'View updated': 'View atualizada',
  'Granularity can only move to a coarser unit. Documents older than the expiry are deleted automatically.':
    'A granularidade só pode mudar para uma unidade maior. Documentos mais antigos que o prazo de expiração são excluídos automaticamente.',
  'Time series settings updated':
    'Configurações de séries temporais atualizadas',
  'Expire documents': 'Expirar documentos',
  'Delete documents whose clustered _id date is older than this. Leave empty to keep documents.':
    'Exclui os documentos cuja data no _id clusterizado ultrapassa esse prazo. Deixe vazio para manter os documentos.',
  'Expiry updated': 'Expiração atualizada',
  'Capped size': 'Limites da coleção limitada',
  'When the collection reaches either limit, the oldest documents are removed to make room.':
    'Quando a coleção atinge um dos limites, os documentos mais antigos são removidos para abrir espaço.',
  'Enter whole numbers; the size must be above zero.':
    'Digite números inteiros; o tamanho deve ser maior que zero.',
  'Capped size updated': 'Limites da coleção atualizados',
  'Maximum size': 'Tamanho máximo',
  'View name': 'Nome da view',
  'Rename collection': 'Renomear coleção',
  'Applications that use the old name stop finding the collection after a rename.':
    'Aplicações que usam o nome antigo deixam de encontrar a coleção depois que ela é renomeada.',
  'Check collection': 'Verificar coleção',
  'Scan the collection and its indexes for corruption and inconsistencies. A full check is slower and blocks writes while it runs.':
    'Varre a coleção e os índices em busca de corrupção e inconsistências. A verificação completa é mais lenta e bloqueia gravações durante a execução.',
  'Full check': 'Verificação completa',
  'Run a check to see the result here.':
    'Execute uma verificação para ver o resultado aqui.',
  'Delete the view. The documents in its source collection stay.':
    'Exclua a view. Os documentos da coleção de origem são mantidos.',
  'Permanently delete the collection, its documents and its indexes. This action cannot be undone.':
    'Exclua permanentemente a coleção, os documentos e os índices. Esta ação não pode ser desfeita.',
  'The documents in its source collection stay.':
    'Os documentos da coleção de origem são mantidos.',
  'All of its documents and indexes are permanently removed.':
    'Todos os documentos e índices são removidos permanentemente.',
  'There is nothing more to show. Run a find() or aggregate() first.':
    'Não há mais nada para mostrar. Execute find() ou aggregate() primeiro.',
  'Only database commands can be explained.':
    'Só é possível usar o explain em comandos do banco de dados.',
  'Explain works with find, aggregate, count, distinct, update, delete and findOneAnd… statements.':
    'O explain funciona com instruções find, aggregate, count, distinct, update, delete e findOneAnd….',
  'Script updated': 'Script atualizado',
  'Shell script': 'Script do shell',
  "You don't have permission to change validation rules.":
    'Você não tem permissão para alterar regras de validação.',
  'The collection has no documents to learn rules from.':
    'A coleção não tem documentos para inferir regras.',
  'Rules generated from {count} documents':
    'Regras geradas a partir de {count} documentos',
  'Failed to sample documents':
    'Não foi possível coletar a amostra de documentos',
  'Validation rules removed': 'Regras de validação removidas',
  'Validation rules updated': 'Regras de validação atualizadas',
  'Failed to update validation rules':
    'Não foi possível atualizar as regras de validação',
  'Add rules to see which documents pass.':
    'Adicione regras para ver quais documentos são válidos.',
  'Checking existing documents…': 'Verificando os documentos existentes…',
  'Every existing document passes these rules.':
    'Todos os documentos existentes atendem a estas regras.',
  'existing document fails these rules.':
    'documento existente não atende a estas regras.',
  'existing documents fail these rules.':
    'documentos existentes não atendem a estas regras.',
  'Fix the rules before saving.': 'Corrija as regras antes de salvar.',
  'Validation rules': 'Regras de validação',
  'A query filter, usually a $jsonSchema, that every inserted or updated document must match.':
    'Um filtro de consulta, geralmente um $jsonSchema, ao qual todo documento inserido ou atualizado deve corresponder.',
  'Generate from documents': 'Gerar a partir dos documentos',
  'Validation level': 'Nível de validação',
  'Validation action': 'Ação de validação',
  'Save empty rules ({}) to remove validation.':
    'Salve regras vazias ({}) para remover a validação.',
  'Check existing documents': 'Verificar documentos existentes',
  'A document that passes': 'Um documento válido',
  'No document passes these rules.': 'Nenhum documento atende a estas regras.',
  'No rules to check.': 'Nenhuma regra para verificar.',
  'A document that fails': 'Um documento inválido',
  'No document fails these rules.': 'Nenhum documento viola estas regras.',
  Strict: 'Estrito',
  'Check every insert and update.':
    'Verifica todas as inserções e atualizações.',
  Moderate: 'Moderado',
  'Check inserts, and updates to documents that already pass. Existing invalid documents can still be updated.':
    'Verifica inserções, além de atualizações em documentos que já são válidos. Documentos inválidos existentes ainda podem ser atualizados.',
  'Keep the rules but check nothing.':
    'Mantém as regras, mas não verifica nada.',
  'Reject writes that break the rules.':
    'Rejeita gravações que violam as regras.',
  Warn: 'Avisar',
  'Allow the write and record a warning in the server log.':
    'Permite a gravação e registra um aviso no log do servidor.',
  'Error and log': 'Erro e log',
  'Reject the write and also record it in the server log.':
    'Rejeita a gravação e também a registra no log do servidor.',
  Double: 'Double',
  Binary: 'Binary',
  UUID: 'UUID',
  Undefined: 'Undefined',
  ObjectId: 'ObjectId',
  Regex: 'Regex',
  DBPointer: 'DBPointer',
  Symbol: 'Symbol',
  'Code with scope': 'Code with scope',
  Int32: 'Int32',
  Int64: 'Int64',
  Decimal128: 'Decimal128',
  MinKey: 'MinKey',
  MaxKey: 'MaxKey',
  'Add a secondary to use this write concern.':
    'Adicione um secundário para usar este write concern.',
  'Keeps a live copy of your data. A two-member replica set cannot elect a new primary on its own, so add another secondary for automatic failover.':
    'Mantém uma cópia ativa dos dados. Um replica set com dois membros não consegue eleger um novo primário sozinho, então adicione outro secundário para ter failover automático.',
  'Add secondaries to the replica set. Each secondary copies writes from the primary, and one is elected primary if the primary fails while a voting majority of members remains. Your connection string stays the same.':
    'Adicione secundários ao replica set. Cada secundário copia as gravações do primário, e um deles é eleito primário se o atual falhar, desde que reste a maioria dos membros votantes. A string de conexão continua a mesma.',
  'Enter a value between {min} and {max}.':
    'Digite um valor entre {min} e {max}.',
  'Enabling PITR will incur an additional charge of {amount} per month ({percent}% of your database price).':
    'Ativar o PITR gera uma cobrança adicional de {amount} por mês ({percent}% do preço do banco de dados).',
  '/ {size} available': '/ {size} disponíveis',
  'Storage usage is unavailable right now.':
    'O uso de armazenamento não está disponível no momento.',
  'Change the compute tier for every member of the replica set. Members are resized one at a time. The primary steps down once, so open connections close and drivers reconnect and retry eligible operations. The connection string stays the same.':
    'Altere o nível de computação de todos os membros do replica set. Os membros são redimensionados um de cada vez. O primário é substituído uma vez, então as conexões abertas são encerradas e os drivers se reconectam e repetem as operações elegíveis. A string de conexão continua a mesma.',
  'At cutover, open connections are closed. MongoDB drivers reconnect on their own and retry eligible reads and writes.':
    'Na virada, as conexões abertas são encerradas. Os drivers do MongoDB se reconectam sozinhos e repetem as leituras e gravações elegíveis.',
  'The feature compatibility version is raised to the new version once the upgrade completes.':
    'A versão de compatibilidade de recursos (FCV) passa para a nova versão quando o upgrade termina.',
  'Check that your MongoDB drivers support the target version.':
    'Verifique se os seus drivers do MongoDB são compatíveis com a versão de destino.',
  'Secondary {number}': 'Secundário {number}',
  'Retained for {count} days': 'Retenção de {count} dias',
  '{count} backups selected': '{count} backups selecionados',
  '1 backup selected': '1 backup selecionado',
  'Custom policy {number}': 'Política personalizada {number}',
  'Preset policies': 'Políticas predefinidas',
  'Custom policies': 'Políticas personalizadas',
  'Policy name': 'Nome da política',
  'Day of week': 'Dia da semana',
  'Day of month': 'Dia do mês',
  'Unnamed policy': 'Política sem nome',
  'Hourly backup': 'Backup a cada hora',
  'Daily backup': 'Backup diário',
  'Weekly backup': 'Backup semanal',
  'Monthly backup': 'Backup mensal',
  'Backup policies could not be loaded':
    'Não foi possível carregar as políticas de backup',
  'Backups could not be loaded': 'Não foi possível carregar os backups',
  'Database settings could not be loaded':
    'Não foi possível carregar as configurações do banco de dados',
  'The plan MongoDB picks for the query and the indexes it uses. The query itself does not run.':
    'O plano que o MongoDB escolhe para a consulta e os índices que ele usa. A consulta em si não é executada.',
  'Connections open to this database at the latest metrics sample.':
    'Conexões abertas neste banco de dados na amostra de métricas mais recente.',
  'Data and indexes this database stores on disk, from the storage stats of its collections, compared to provisioned capacity.':
    'Dados e índices que este banco de dados armazena em disco, segundo as estatísticas de armazenamento das coleções, em comparação com a capacidade provisionada.',
  'Documents stored in this database and their average size, from the storage stats of its collections. Time series collections count their buckets, not their measurements.':
    'Documentos armazenados neste banco de dados e o tamanho médio deles, segundo as estatísticas de armazenamento das coleções. Coleções de séries temporais contam os buckets, não as medições.',
  'Connections are not available in the Console':
    'As conexões não estão disponíveis no Console',
  'Listing and ending connections needs $currentOp and killOp, which the Console cannot run on this database. Connect with mongosh and run db.currentOp() to see them. The Monitor tab charts how many connections are open.':
    'Listar e encerrar conexões depende de $currentOp e killOp, que o Console não pode executar neste banco de dados. Conecte-se com o mongosh e execute db.currentOp() para vê-las. A aba Monitor mostra um gráfico com o número de conexões abertas.',
  'The Console cannot read or change the profiler on this database, because it cannot run the profile command. To record slow operations, connect with mongosh and run db.setProfilingLevel(1, { slowms: 100 }). Operations it records appear below.':
    'O Console não pode ler nem alterar o profiler neste banco de dados, porque não pode executar o comando profile. Para registrar operações lentas, conecte-se com o mongosh e execute db.setProfilingLevel(1, { slowms: 100 }). As operações registradas aparecem abaixo.',
  'Operations the profiler records appear here. It records nothing until it is turned on.':
    'As operações registradas pelo profiler aparecem aqui. Ele não registra nada até ser ativado.',
  'Renaming needs the renameCollection command, which the Console cannot run on this database. Connect with mongosh to rename the collection.':
    'Renomear depende do comando renameCollection, que o Console não pode executar neste banco de dados. Conecte-se com o mongosh para renomear a coleção.',
  'Checking needs the validate command, which the Console cannot run on this database. Connect with mongosh and run db.collection.validate().':
    'A verificação depende do comando validate, que o Console não pode executar neste banco de dados. Conecte-se com o mongosh e execute db.collection.validate().',
  'Custom field': 'Campo personalizado',
  'This filter uses operators the filter list cannot show. Edit it in Advanced.':
    'Este filtro usa operadores que a lista de filtros não consegue mostrar. Edite-o em Avançado.',
  'Hide the query editor': 'Ocultar o editor de consultas',
  'Write the query as text, with projection, sort and other options':
    'Escreva a consulta em texto, com projeção, ordenação e outras opções',
  "The Console can't run {name}. Connect to the database directly to run it.":
    'O Console não consegue executar {name}. Conecte-se diretamente ao banco de dados para executar esse comando.',
  "Commands run against this database only, so {name} can't be set.":
    'Os comandos são executados apenas neste banco de dados, então não é possível definir {name}.',
  "The Console can't run the {name} stage. Connect to the database directly to run it.":
    'O Console não consegue executar o estágio {name}. Conecte-se diretamente ao banco de dados para executá-lo.',
  'Only find, aggregate, count and distinct can be explained from the Console, not {name}.':
    'O Console só mostra o plano de find, aggregate, count e distinct, não de {name}.',
  'Write failed': 'Falha na gravação',
  'A hint is an index name or a key pattern such as { field: 1 }.':
    'Um hint é o nome de um índice ou um padrão de chave, como { field: 1 }.',
  'Each item must be a document.': 'Cada item deve ser um documento.',
  'A quoted field is not closed.': 'Um campo entre aspas não foi fechado.',
  'Every column needs a name.': 'Toda coluna precisa de um nome.',
  'The row has more values than there are columns.':
    'A linha tem mais valores do que colunas.',
  'The document no longer exists. Refresh and try again.':
    'O documento não existe mais. Atualize a página e tente novamente.',
  'Name the script': 'Dê um nome ao script',
  'The script is empty': 'O script está vazio',
  'The script is too large to save': 'O script é grande demais para salvar',
  'This project has no team to share scripts with':
    'Este projeto não tem uma equipe com quem compartilhar scripts',
  'You can save up to 30 scripts': 'Você pode salvar até 30 scripts',
  'Loading metrics...': 'Carregando métricas...',
  'Regular expression': 'Expressão regular',
}
