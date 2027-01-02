/**
 * Brazilian Portuguese translations: sandboxes.
 * Keys are the exact English source strings (English is the source of truth).
 */
export const ptBrSandboxesDictionary: Record<string, string> = {
  Sandboxes: 'Sandboxes',
  sandboxes: 'sandboxes',
  'Back to sandboxes': 'Voltar para os sandboxes',
  'Sandbox ID': 'ID do sandbox',
  'Sandbox not found': 'Sandbox não encontrado',
  'This sandbox may have been deleted, or it was idle long enough to be deleted.':
    'Este sandbox pode ter sido excluído manualmente ou, após muito tempo inativo, de forma automática.',
  'Run code in a sandbox': 'Execute código em um sandbox',
  'A sandbox is a live workspace with a terminal and a file system. Create one to run commands, start processes and manage files, from the Console or the API.':
    'Um sandbox é um workspace ativo com terminal e sistema de arquivos. Crie um para executar comandos, iniciar processos e gerenciar arquivos pelo Console ou pela API.',
  Creating: 'Criando',
  "You don't have permission to create sandboxes.":
    'Você não tem permissão para criar sandboxes.',
  'Create sandbox': 'Criar sandbox',
  'A live workspace you can open a terminal in, run commands in and manage files in. It stops after it has been idle for 15 minutes and keeps its files.':
    'Um workspace ativo em que você abre um terminal, executa comandos e gerencia arquivos. Ele para após 15 minutos de inatividade e mantém os arquivos.',
  'One NAME=value per line. Every command, process and terminal in the sandbox inherits them. They are stored encrypted and never shown again.':
    'Uma variável NOME=valor por linha. Todos os comandos, processos e terminais do sandbox herdam essas variáveis, que são armazenadas com criptografia e nunca mais exibidas.',
  'Use NAME=value. Names use letters, digits and underscores, cannot start with a digit or SANDBOX_.':
    'Use NOME=valor. Os nomes aceitam letras, dígitos e sublinhados e não podem começar com dígito nem com SANDBOX_.',
  'A sandbox takes at most 100 variables.':
    'Um sandbox aceita no máximo 100 variáveis.',
  'Sandbox created': 'Sandbox criado',
  'Delete sandbox': 'Excluir sandbox',
  'The sandbox, its files and its processes are deleted. This cannot be undone.':
    'O sandbox, os arquivos e os processos dele são excluídos. Isso não pode ser desfeito.',
  'Sandbox deleted': 'Sandbox excluído',
  'Sandbox failed to start': 'Não foi possível iniciar o sandbox',
  'Delete it and create a new one.': 'Exclua-o e crie outro.',
  "You don't have permission to run commands in sandboxes.":
    'Você não tem permissão para executar comandos em sandboxes.',
  'Starting terminal...': 'Iniciando terminal...',
  'Restart terminal': 'Reiniciar terminal',
  'Process exited with code': 'Processo encerrado com o código',
  Workspace: 'Workspace',
  'This folder is empty.': 'Esta pasta está vazia.',
  'Files can be at most 5 MB.': 'Os arquivos podem ter no máximo 5 MB.',
  'Delete folder': 'Excluir pasta',
  'Folder deleted': 'Pasta excluída',
  'The folder and everything in it are deleted.':
    'A pasta e tudo o que há nela são excluídos.',
  'The file is deleted from the sandbox.': 'O arquivo é excluído do sandbox.',
  Ports: 'Portas',
  'Servers you start in the sandbox show up here. Ports are private until you make them public, which gives them a URL anyone can open.':
    'Os servidores que você inicia no sandbox aparecem aqui. As portas são privadas até você torná-las públicas, o que gera uma URL que qualquer pessoa pode abrir.',
  'Make public': 'Tornar pública',
  'Make private': 'Tornar privada',
  'Port is public': 'A porta é pública',
  'Port is private': 'A porta é privada',
  'Nothing listens on this port right now.':
    'Nada está escutando nesta porta no momento.',
  'Nothing listens on a port yet. Start a server in the terminal, for example npm run dev, and it appears here.':
    'Nenhuma porta em uso ainda. Inicie um servidor no terminal, por exemplo npm run dev, e ele aparece aqui.',
  Stopping: 'Parando',
  'Saved files': 'Arquivos salvos',
  'Sandbox stopped': 'Sandbox parado',
  'Sandbox started': 'Sandbox iniciado',
  'Stop sandbox': 'Parar sandbox',
  'Its files are saved and its compute is freed. Running processes and open terminals end. Start it again to pick up where you left off.':
    'Os arquivos são salvos e os recursos de computação são liberados. Os processos em execução e os terminais abertos são encerrados. Inicie-o novamente para continuar de onde parou.',
  'This sandbox is stopped': 'Este sandbox está parado',
  'Its files are saved and its compute is freed. Start it to get the same workspace back. Processes that were running do not come back.':
    'Os arquivos estão salvos e os recursos de computação foram liberados. Inicie-o para ter o mesmo workspace de volta. Os processos que estavam em execução não voltam.',
  'Start sandbox': 'Iniciar sandbox',
  'Creating sandbox': 'Criando sandbox',
  'This takes longer when no warm sandbox is free.':
    'Demora mais quando não há um sandbox pré-aquecido disponível.',
  'Starting sandbox': 'Iniciando sandbox',
  'Restoring saved files. Larger workspaces take longer.':
    'Restaurando os arquivos salvos. Workspaces maiores demoram mais.',
  'Saving files and stopping': 'Salvando arquivos e parando',
  'Larger workspaces take longer to save.':
    'Workspaces maiores demoram mais para salvar.',
  'Deleting sandbox': 'Excluindo sandbox',
  'Removing its files and processes.': 'Removendo os arquivos e os processos.',
  'You can leave this page, it keeps going.':
    'Você pode sair desta página, o processo continua.',
  'Close terminal': 'Fechar terminal',
  'Close a terminal to open another.': 'Feche um terminal para abrir outro.',
  'New preview available': 'Nova prévia disponível',
  'Stops when idle for': 'Para após inatividade de',
  'Search sizes': 'Buscar tamanhos',
  'No sizes found': 'Nenhum tamanho encontrado',
  'Environment variables and ID': 'Variáveis de ambiente e ID',
  'No sandboxes match this filter': 'Nenhum sandbox corresponde a este filtro',
  'Pick another status to see the rest.':
    'Escolha outro status para ver os demais.',
  Sandbox: 'Sandbox',
  Fork: 'Fazer fork',
  'Fork sandbox': 'Fazer fork do sandbox',
  'Sandbox forked': 'Fork do sandbox criado',
  'A new sandbox starts with every file this one has now, and the same size, timeouts and variables. From then on the two are independent. Running processes are not copied.':
    'Um novo sandbox começa com todos os arquivos que este tem agora e com o mesmo tamanho, tempos limite e variáveis. A partir daí, os dois são independentes. Os processos em execução não são copiados.',
  'Its files are saved first, which pauses new requests to it for a moment.':
    'Os arquivos são salvos primeiro, o que pausa por um instante as novas requisições a ele.',
}
