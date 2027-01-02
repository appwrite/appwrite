/**
 * Brazilian Portuguese translations: sites.
 * Keys are the exact English source strings (English is the source of truth).
 */
export const ptBrSitesDictionary: Record<string, string> = {
  'Add Domain': 'Adicionar domínio',
  'Add a custom domain to your site':
    'Adicione um domínio personalizado ao seu site',
  'Verify Domain': 'Verificar domínio',
  'Search sites...': 'Buscar sites...',
  'Create site': 'Criar site',
  "You don't have permission to create sites.":
    'Você não tem permissão para criar sites.',
  'Loading sites...': 'Carregando sites...',
  'Last deployed': 'Último deploy',
  'Unnamed Site': 'Site sem nome',
  'No sites yet': 'Nenhum site ainda',
  'Preview not available': 'Prévia indisponível',
  'Delete Sites': 'Excluir sites',
  'Delete log': 'Excluir log',
  'Delete logs': 'Excluir logs',
  'Are you sure you want to delete this log? This action cannot be undone.':
    'Tem certeza de que deseja excluir este log? Esta ação não pode ser desfeita.',
  'Site deleted successfully': 'Site excluído',
  'Log deleted': 'Log excluído',
  'Failed to delete log': 'Não foi possível excluir o log',
  'Failed to delete logs': 'Não foi possível excluir os logs',
  'Failed to delete sites': 'Não foi possível excluir os sites',
  'Loading deployments...': 'Carregando deploys...',
  'Download started': 'Download iniciado',
  'Failed to download source code': 'Não foi possível baixar o código-fonte',
  'Failed to download build output':
    'Não foi possível baixar o resultado do build',
  'Deployment rebuild started': 'Novo build do deploy iniciado',
  'Failed to redeploy': 'Não foi possível refazer o deploy',
  'Settings changes are not live yet':
    'As alterações nas configurações ainda não estão no ar',
  "You've updated site settings, but they won't take effect until you redeploy. The current deployment is still running with the previous settings.":
    'Você atualizou as configurações do site, mas elas só terão efeito depois de um novo deploy. O deploy atual continua em execução com as configurações anteriores.',
  'Deployment activated successfully': 'Deploy ativado',
  'Failed to activate deployment': 'Não foi possível ativar o deploy',
  'Build cancelled': 'Build cancelado',
  'Failed to cancel build': 'Não foi possível cancelar o build',
  'Deployment deleted successfully': 'Deploy excluído',
  'Failed to delete deployment': 'Não foi possível excluir o deploy',
  'Failed to delete deployments': 'Não foi possível excluir os deploys',
  'Active deployment': 'Deploy ativo',
  'Cancel build': 'Cancelar build',
  'Deployment screenshot': 'Captura de tela do deploy',
  'Light screenshot': 'Captura no modo claro',
  'Dark screenshot': 'Captura no modo escuro',
  'Build duration': 'Duração do build',
  'Global CDN': 'CDN global',
  'Content Delivery Network': 'Rede de distribuição de conteúdo',
  'Learn more →': 'Saiba mais →',
  'DDoS protection': 'Proteção contra DDoS',
  'DDoS Mitigation': 'Mitigação de DDoS',
  'View all domains': 'Ver todos os domínios',
  'Add domain': 'Adicionar domínio',
  'View all': 'Ver tudo',
  'Source code': 'Código-fonte',
  'Build output': 'Resultado do build',
  'Build logs': 'Logs do build',
  'There is no active deployment': 'Não há deploy ativo',
  'Deployment ID': 'ID do deploy',
  'Total Size': 'Tamanho total',
  'Build must be ready before activating':
    'O build precisa estar pronto antes da ativação',
  'No deployments yet': 'Nenhum deploy ainda',
  'Delete Deployments': 'Excluir deploys',
  'Delete deployment': 'Excluir deploy',
  'Keep building': 'Continuar build',
  'Redeploy deployment': 'Refazer deploy',
  'Activate deployment': 'Ativar deploy',
  'No logs yet': 'Nenhum log ainda',
  'No executions yet': 'Nenhuma execução ainda',
  'No domains yet': 'Nenhum domínio ainda',
  'Redirect to': 'Redireciona para',
  'Deployed from': 'Deploy a partir de',
  'View logs': 'Ver logs',
  'Update domain': 'Atualizar domínio',
  'Its DNS records and certificate stay the same.':
    'Os registros DNS e o certificado dele continuam os mesmos.',
  'Domain has been updated': 'Domínio atualizado',
  'Failed to update domain': 'Não foi possível atualizar o domínio',
  'A domain cannot switch between serving a deployment and redirecting. Delete it and add it again.':
    'Um domínio não pode alternar entre servir um deploy e redirecionar. Exclua-o e adicione-o novamente.',
  'Domain has been deleted': 'Domínio excluído',
  'Loading domains...': 'Carregando domínios...',
  'Generating certificate': 'Gerando certificado',
  'Verification failed': 'Falha na verificação',
  'Certificate generation failed': 'Falha ao gerar o certificado',
  'A DNS record has the wrong value or name. Open Records to see which one and what to change it to.':
    'Um registro DNS está com o valor ou o nome errado. Abra Registros para ver qual é e como corrigir.',
  Propagating: 'Propagando',
  "Some regions don't see your new record yet. Appwrite keeps checking, and you don't need to change anything.":
    'Algumas regiões ainda não veem o novo registro. O Appwrite continua verificando, e você não precisa alterar nada.',
  'Waiting for DNS': 'Aguardando o DNS',
  'Appwrite checks the DNS records every few minutes for 3 days after the domain is added. Use Check now to look again right away.':
    'O Appwrite verifica os registros DNS a cada poucos minutos por 3 dias depois que o domínio é adicionado. Use Verificar agora para conferir de novo na hora.',
  'Appwrite stopped checking 3 days after the domain was added. Fix the DNS records, then Retry.':
    'O Appwrite parou de verificar 3 dias depois que o domínio foi adicionado. Corrija os registros DNS e use Tentar novamente.',
  'Last check:': 'Última verificação:',
  'Check now': 'Verificar agora',
  'Not verified yet. Appwrite keeps checking.':
    'Ainda não verificado. O Appwrite continua verificando.',
  'Not needed. Your {type} record is set.':
    'Não é necessário. O registro {type} já está configurado.',
  'Called CNAME flattening on Cloudflare (set it to DNS only) and Alias on Route 53. Some providers name it ANAME.':
    'Na Cloudflare, chama-se CNAME flattening (defina como DNS only); no Route 53, Alias. Alguns provedores usam o nome ANAME.',
  'It points to {found}. Change it to {value}.':
    'Ele aponta para {found}. Altere para {value}.',
  'It was added as {found}. In your DNS provider, enter only {name} as the host.':
    'Ele foi adicionado como {found}. No seu provedor de DNS, insira apenas {name} como host.',
  "Enter only {name} in your DNS provider's Host or Name field. Most providers add {apex} for you.":
    'Insira apenas {name} no campo Host ou Name do provedor de DNS. A maioria dos provedores adiciona {apex} para você.',
  'Your domain points somewhere else. Set this record to {value}.':
    'Seu domínio aponta para outro lugar. Defina este registro como {value}.',
  'and {n} more': 'e mais {n}',
  'DNS is set up': 'O DNS está configurado',
  'Certificate expired': 'Certificado expirado',
  'Renewal failed': 'Falha na renovação',
  'Certificate blocked': 'Certificado bloqueado',
  'The certificate is waiting on a DNS record. Add the record shown in View logs, then Retry.':
    'O certificado está aguardando um registro DNS. Adicione o registro mostrado em Ver logs e use Tentar novamente.',
  'The certificate is waiting on a DNS record. Add the record shown in View logs.':
    'O certificado está aguardando um registro DNS. Adicione o registro mostrado em Ver logs.',
  'The SSL certificate could not be issued. Check View logs, then Retry.':
    'Não foi possível emitir o certificado SSL. Confira o motivo em Ver logs e use Tentar novamente.',
  'Renewal blocked': 'Renovação bloqueada',
  'Certificate renewal started': 'Renovação do certificado iniciada',
  'Certificate expires on {date}.': 'O certificado expira em {date}.',
  "This certificate has expired. Check that the domain's DNS still points to Appwrite.":
    'Este certificado expirou. Verifique se o DNS do domínio ainda aponta para o Appwrite.',
  "View logs for details. Check that the domain's DNS still points to Appwrite.":
    'Veja os logs para mais detalhes. Verifique se o DNS do domínio ainda aponta para o Appwrite.',
  'Renewal is waiting on a DNS record. View logs to see which record to add.':
    'A renovação está aguardando um registro DNS. Veja os logs para saber qual registro adicionar.',
  'Back to sites': 'Voltar para os sites',
  'Your site is currently being deployed.':
    'O deploy do site está em andamento.',
  'Filters coming soon': 'Filtros em breve',
  'Loading settings...': 'Carregando configurações...',
  'Site name used for identification': 'Nome usado para identificar o site',
  'Enter site name': 'Digite o nome do site',
  'Site name updated successfully': 'Nome do site atualizado',
  'Failed to update site name': 'Não foi possível atualizar o nome do site',
  'Site name is required': 'O nome do site é obrigatório',
  'Enable or disable this site without deleting it.':
    'Ative ou desative este site sem excluí-lo.',
  'Site has been enabled': 'Site ativado',
  'Site has been disabled': 'Site desativado',
  'Site is disabled': 'O site está desativado',
  'This site is disabled and not accessible to visitors. Console actions remain available.':
    'Este site está desativado e não pode ser acessado por visitantes. As ações no Console continuam disponíveis.',
  'Enable this site in the Settings tab':
    'Ative este site na aba Configurações',
  'to make it available to visitors.': 'para liberar o acesso aos visitantes.',
  'Delete site': 'Excluir site',
  'this site': 'este site',
  'Failed to delete site': 'Não foi possível excluir o site',
  'No repository connected': 'Nenhum repositório conectado',
  'Connect repository': 'Conectar repositório',
  'Last updated': 'Última atualização',
  'Open repository in new tab': 'Abrir repositório em nova aba',
  'Disconnect repository': 'Desconectar repositório',
  'Are you sure you want to disconnect':
    'Tem certeza de que deseja desconectar',
  'Production branch': 'Branch de produção',
  'Root directory': 'Diretório raiz',
  'Repository settings updated successfully':
    'Configurações do repositório atualizadas',
  'Failed to update repository settings':
    'Não foi possível atualizar as configurações do repositório',
  'Repository connected successfully': 'Repositório conectado',
  'Failed to connect repository': 'Não foi possível conectar o repositório',
  'Repository disconnected successfully': 'Repositório desconectado',
  'Failed to disconnect repository':
    'Não foi possível desconectar o repositório',
  'No changes to save': 'Nenhuma alteração para salvar',
  'Please select an installation and repository':
    'Selecione uma instalação e um repositório',
  'Server side rendering': 'Renderização no servidor (SSR)',
  'Static site': 'Site estático',
  'Select framework': 'Selecione o framework',
  'Output directory': 'Diretório de saída',
  'Enter output directory': 'Digite o diretório de saída',
  'Fallback file': 'Arquivo de fallback',
  'Select a framework to configure the fallback file':
    'Selecione um framework para configurar o arquivo de fallback',
  'Framework settings updated successfully':
    'Configurações do framework atualizadas',
  'Failed to update framework settings':
    'Não foi possível atualizar as configurações do framework',
  'Framework is required': 'O framework é obrigatório',
  'Install command': 'Comando de instalação',
  'Enter install command': 'Digite o comando de instalação',
  'Build command': 'Comando de build',
  'Enter build command': 'Digite o comando de build',
  'Build commands updated successfully': 'Comandos de build atualizados',
  'Failed to update build commands':
    'Não foi possível atualizar os comandos de build',
  'Specification updated successfully': 'Especificação atualizada',
  'Failed to update specification':
    'Não foi possível atualizar a especificação',
  'Select an image': 'Selecione uma imagem',
  'Runtime settings updated successfully':
    'Configurações do runtime atualizadas',
  'Failed to update runtime settings':
    'Não foi possível atualizar as configurações do runtime',
  'Start command': 'Comando de inicialização',
  'Enter start command': 'Digite o comando de inicialização',
  'Start command updated successfully': 'Comando de inicialização atualizado',
  'Failed to update start command':
    'Não foi possível atualizar o comando de inicialização',
  'Seconds per request': 'Segundos por requisição',
  'Request timeout updated successfully':
    'Tempo limite da requisição atualizado',
  'Failed to update request timeout':
    'Não foi possível atualizar o tempo limite da requisição',
  'Full request logging': 'Registro completo de requisições',
  'Logging updated successfully': 'Registro de logs atualizado',
  'Failed to update logging': 'Não foi possível atualizar o registro de logs',
  'Identifiers and timestamps for this site.':
    'Identificadores e datas deste site.',
  'Site ID:': 'ID do site:',
  'Created:': 'Criado em:',
  'Last updated:': 'Última atualização:',
  'Retention has been updated': 'Retenção atualizada',
  'Failed to update retention': 'Não foi possível atualizar a retenção',
  'Triggers updated.': 'Triggers atualizados.',
  'Failed to update triggers': 'Não foi possível atualizar os triggers',
  'Silent mode': 'Modo silencioso',
  'Skip pull request comments, checks and deployment reports':
    'Não publicar comentários, checks nem relatórios de deploy nos pull requests',
  'Environment variables': 'Variáveis de ambiente',
  'Loading site...': 'Carregando site...',
  'Recent deployments': 'Deploys recentes',
  'Deployments will appear here when available':
    'Os deploys aparecem aqui quando estiverem disponíveis',
  'About start command (optional)':
    'Sobre o comando de inicialização (opcional)',
  'Site deleted': 'Site excluído',
  'Verify domain': 'Verificar domínio',
  'Domain name': 'Nome de domínio',
  'Domain verified': 'Domínio verificado',
  'Verifying...': 'Verificando...',
  'Verification in progress': 'Verificação em andamento',
  'Failed to verify domain': 'Não foi possível verificar o domínio',
  'Failed to remove domain': 'Não foi possível remover o domínio',
  'Failed to add domain': 'Não foi possível adicionar o domínio',
  'Failed to register domain': 'Não foi possível registrar o domínio',
  'Verify domain ownership': 'Verificar a propriedade do domínio',
  'This domain already points to Appwrite. Add this TXT record to prove it is yours, then verify.':
    'Este domínio já aponta para o Appwrite. Adicione este registro TXT para comprovar que ele é seu e depois verifique.',
  'This domain is used by another project. Add this TXT record to prove it is yours, then verify to move it here.':
    'Este domínio é usado por outro projeto. Adicione este registro TXT para comprovar que ele é seu e depois verifique para movê-lo para cá.',
  "This domain's DNS is managed by another organization. Add this TXT record to that domain's DNS, or ask that organization's owners to add it, then verify. The domain stays in that organization.":
    'O DNS deste domínio é gerenciado por outra organização. Adicione este registro TXT ao DNS do domínio, ou peça aos proprietários dessa organização que o adicionem, e depois verifique. O domínio continua nessa organização.',
  'Invalid URL': 'URL inválida',
  'Enter URL': 'Digite a URL',
  'Select branch': 'Selecione a branch',
  'Connect repository first': 'Conecte o repositório primeiro',
  'Search templates...': 'Buscar templates...',
  'No templates found': 'Nenhum template encontrado',
  'No templates available': 'Nenhum template disponível',
  'Search use cases...': 'Buscar casos de uso...',
  'No use case found.': 'Nenhum caso de uso encontrado.',
  'Search frameworks...': 'Buscar frameworks...',
  'No framework found.': 'Nenhum framework encontrado.',
  'All frameworks': 'Todos os frameworks',
  'All use cases': 'Todos os casos de uso',
  'Dev tools': 'Ferramentas de desenvolvimento',
  'Import repository': 'Importar repositório',
  'Connect Git provider': 'Conectar provedor Git',
  'Connect GitHub': 'Conectar GitHub',
  'Connect GitLab': 'Conectar GitLab',
  'Connect Bitbucket': 'Conectar Bitbucket',
  'Connect Gitea': 'Conectar Gitea',
  'Connect Origin': 'Conectar Origin',
  'Select organization': 'Selecione a organização',
  'Add account': 'Adicionar conta',
  'Search...': 'Buscar...',
  'No repositories found': 'Nenhum repositório encontrado',
  'No repositories available': 'Nenhum repositório disponível',
  "Can't find a repository?": 'Não encontrou um repositório?',
  'Update GitHub permissions': 'Atualizar permissões do GitHub',
  'Update GitLab permissions': 'Atualizar permissões do GitLab',
  'Clone template': 'Clonar template',
  'Upload your website manually': 'Envie seu site manualmente',
  'Only .tar and .tar.gz files are supported':
    'Somente arquivos .tar e .tar.gz são aceitos',
  'Please enter a valid domain': 'Digite um domínio válido',
  'Failed to create site': 'Não foi possível criar o site',
  'Other options': 'Outras opções',
  'Import from Git': 'Importar do Git',
  'Browse templates': 'Explorar templates',
  'Only .tar and .tar.gz files up to': 'Somente arquivos .tar e .tar.gz de até',
  'File is too large. Maximum size:':
    'O arquivo é muito grande. Tamanho máximo:',
  'Site name': 'Nome do site',
  'Site ID': 'ID do site',
  'My awesome site': 'Meu site incrível',
  'Please fill in all required fields': 'Preencha todos os campos obrigatórios',
  'GitHub Repository': 'Repositório do GitHub',
  'GitLab Repository': 'Repositório do GitLab',
  'View on GitHub': 'Ver no GitHub',
  'View repository': 'Ver repositório',
  'Detecting framework...': 'Detectando o framework...',
  'Git configuration': 'Configuração do Git',
  'Ready to deploy': 'Pronto para o deploy',
  'Template not found': 'Template não encontrado',
  'Please select a repository': 'Selecione um repositório',
  'Template is missing repository information':
    'Faltam as informações do repositório no template',
  'View source': 'Ver código-fonte',
  'Live demo': 'Demo ao vivo',
  'Connect your repository': 'Conecte seu repositório',
  'Connect later': 'Conectar depois',
  'Connect Git repository': 'Conectar repositório Git',
  'Template variables': 'Variáveis do template',
  'Optional variables': 'Variáveis opcionais',
  'Deployment cancelled': 'Deploy cancelado',
  'Failed to cancel deployment': 'Não foi possível cancelar o deploy',
  'Cancel deployment': 'Cancelar deploy',
  'Go to dashboard': 'Ir para o painel',
  'Loading preview…': 'Carregando prévia…',
  'Generating preview…': 'Gerando prévia…',
  'Visit site': 'Visitar site',
  'Next steps': 'Próximas etapas',
  'Add repository': 'Adicionar repositório',
  'Connect Git for automatic deployments':
    'Conecte o Git para ter deploys automáticos',
  'Add custom domain': 'Adicionar domínio personalizado',
  'Use your own domain name': 'Use seu próprio nome de domínio',
  'Configure your own domain name': 'Configure seu próprio nome de domínio',
  'Copy site URL': 'Copiar URL do site',
  'Copy URL to clipboard': 'Copiar URL para a área de transferência',
  'Copy the site URL to clipboard':
    'Copiar a URL do site para a área de transferência',
  'URL copied to clipboard': 'URL copiada para a área de transferência',
  'Open on mobile': 'Abrir no celular',
  'Scan QR code': 'Escanear QR code',
  'Scan QR code to view on your phone':
    'Escaneie o QR code para ver no celular',
  'View on mobile': 'Ver no celular',
  'QR code to open site on mobile': 'QR code para abrir o site no celular',
  'Site URL is not available yet': 'A URL do site ainda não está disponível',
  'Deployment successful!': 'Deploy concluído!',
  'Your site is now live': 'Seu site está no ar',
  'Configure DNS settings to verify your domain':
    'Configure o DNS para verificar seu domínio',
  'Cannot delete the active deployment. Please activate another deployment first.':
    'Não é possível excluir o deploy ativo. Ative outro deploy primeiro.',
  "Appwrite's CDN provides global coverage with 120+ points of presence worldwide, reducing latency through edge caching and content optimization. All content is delivered over TLS for secure, encrypted connections.":
    'A CDN do Appwrite tem cobertura global, com mais de 120 pontos de presença no mundo, e reduz a latência com cache na edge e otimização de conteúdo. Todo o conteúdo é entregue por TLS, em conexões seguras e criptografadas.',
  "Appwrite's network includes built-in DDoS mitigation to protect against distributed denial-of-service attacks, ensuring uninterrupted access to your sites and maintaining high availability even during high traffic loads.":
    'A rede do Appwrite já inclui mitigação de DDoS para proteger contra ataques distribuídos de negação de serviço, manter o acesso aos seus sites sem interrupções e garantir alta disponibilidade mesmo em picos de tráfego.',
  'Build output is only available for ready deployments.':
    'O resultado do build só está disponível em deploys prontos.',
  'Create your first deployment to activate this site.':
    'Crie seu primeiro deploy para ativar este site.',
  'The active deployment cannot be deleted from the list':
    'O deploy ativo não pode ser excluído da lista',
  'Wait for the build to finish or cancel it first':
    'Aguarde o fim do build ou cancele-o primeiro',
  'Create your first deployment to get started':
    'Crie seu primeiro deploy para começar',
  'Are you sure you want to delete this deployment? This action cannot be undone.':
    'Tem certeza de que deseja excluir este deploy? Esta ação não pode ser desfeita.',
  'Stop the current deployment? You can deploy again later.':
    'Interromper o deploy atual? Você pode fazer o deploy de novo depois.',
  "This will create a new build for this deployment using the current site configuration. The original deployment's code will be preserved and used for the new build.":
    'Um novo build será criado para este deploy com a configuração atual do site. O código do deploy original será mantido e usado no novo build.',
  'This will switch the active deployment to this one. All traffic will be routed to this deployment once activated.':
    'Este passará a ser o deploy ativo. Depois da ativação, todo o tráfego será direcionado para ele.',
  'Logs will appear here when your site runs.':
    'Os logs aparecem aqui quando o site estiver em execução.',
  'Executions will appear here when your site runs.':
    'As execuções aparecem aqui quando o site estiver em execução.',
  'Connect a custom domain to your site for a branded experience':
    'Conecte um domínio personalizado ao site e use a sua própria marca',
  'SSL certificate is being issued. This usually takes a couple of minutes.':
    'O certificado SSL está sendo emitido. Isso costuma levar alguns minutos.',
  'Permanently delete this site and all its data. This action cannot be undone.':
    'Exclua permanentemente este site e todos os dados dele. Esta ação não pode ser desfeita.',
  'and all its data? This action cannot be undone.':
    'e todos os dados relacionados? Esta ação não pode ser desfeita.',
  'Connect your site to a Git repository for automatic deployments':
    'Conecte o site a um repositório Git para ter deploys automáticos',
  'Connect a repository to enable automatic deployments':
    'Conecte um repositório para ativar os deploys automáticos',
  'Select a Git installation and repository to connect to this site. You can connect an existing repository or create a new site from a template.':
    'Selecione uma instalação do Git e um repositório para conectar a este site. Você pode conectar um repositório existente ou criar um novo site a partir de um template.',
  "from this site? This will remove the Git integration but won't affect your deployments.":
    'deste site? A integração com o Git será removida, mas os deploys não serão afetados.',
  'Choose the directory containing your site code':
    'Escolha o diretório que contém o código do site',
  'Choose how your site is rendered at runtime.':
    'Escolha como o site é renderizado em tempo de execução.',
  'Choose your stack, adapter mode, and where build output is written.':
    'Escolha a stack, o modo do adaptador e onde o resultado do build é gravado.',
  "File to serve for routes that don't match any static files":
    'Arquivo a servir para rotas que não correspondem a nenhum arquivo estático',
  'Shell commands run on the build worker (defaults follow your framework).':
    'Comandos de shell executados no worker de build (os valores padrão seguem o framework).',
  'CPU and memory allocated on the build worker for dependency install and compile steps.':
    'CPU e memória alocadas ao worker de build para a instalação de dependências e a compilação.',
  'CPU and memory allocated when your site handles requests, including server-side rendering (SSR).':
    'CPU e memória alocadas quando o site atende requisições, incluindo a renderização no servidor (SSR).',
  'Base image used when your site runs in production (SSR, API routes, and dynamic handlers). Pick an image that matches your stack. Changes take effect after the next successful deploy.':
    'Imagem base usada quando o site é executado em produção (SSR, rotas de API e handlers dinâmicos). Escolha uma imagem compatível com a sua stack. As alterações valem a partir do próximo deploy concluído.',
  'No images are available for this framework yet.':
    'Ainda não há imagens disponíveis para este framework.',
  'Choose a framework in build settings to see compatible images.':
    'Escolha um framework nas configurações de build para ver as imagens compatíveis.',
  'Command used to start your SSR server after a successful deploy. Leave it empty to use the framework default.':
    'Comando usado para iniciar o servidor SSR depois de um deploy concluído. Deixe em branco para usar o padrão do framework.',
  'Upper bound on how long a single request may run before the platform stops it. Use a higher value for slow SSR or data-heavy pages; use a lower value to fail fast when something hangs. Allowed range is 1–30 seconds.':
    'Tempo máximo que uma única requisição pode levar antes de a plataforma interrompê-la. Use um valor maior para SSR lento ou páginas com muitos dados e um valor menor para falhar rápido quando algo travar. O intervalo permitido é de 1 a 30 segundos.',
  'Timeout must be between 1 and 30 seconds':
    'O tempo limite deve ficar entre 1 e 30 segundos',
  'Controls how much detail is captured for each request. Full logging helps you debug production issues with stdout, stderr, and stack traces in the console. Turning logging off reduces overhead and can slightly improve response time when you do not need that detail.':
    'Controla o nível de detalhe registrado em cada requisição. O registro completo ajuda a depurar problemas em produção com stdout, stderr e stack traces no Console. Desativar o registro de logs reduz a sobrecarga e pode melhorar um pouco o tempo de resposta quando você não precisa desses detalhes.',
  'Enabled - logs and errors from your site are recorded.':
    'Ativado: os logs e erros do site são registrados.',
  'Disabled - lighter request records; responses may be slightly faster.':
    'Desativado: registros de requisição mais leves; as respostas podem ser um pouco mais rápidas.',
  "When on, Appwrite doesn't comment on pull requests or report checks and deployments to your Git provider. Builds and deployments run as usual.":
    'Quando ativado, o Appwrite não comenta nos pull requests nem envia checks e deploys ao provedor Git. Os builds e deploys continuam normalmente.',
  'Configure environment variables for your site deployments. Site-specific variables override global project variables. Set the environment variables or secret keys that will be passed to this site during deployment.':
    'Configure as variáveis de ambiente dos deploys do site. As variáveis específicas do site substituem as variáveis globais do projeto. Defina as variáveis de ambiente ou as chaves secretas que serão passadas a este site durante o deploy.',
  'Shell command that starts your SSR app after deploy (for example, npm run start). If left empty, your framework default is used. This field is optional.':
    'Comando de shell que inicia o app SSR depois do deploy (por exemplo, npm run start). Se ficar em branco, o padrão do framework é usado. Este campo é opcional.',
  'Are you sure you want to delete this site? This action cannot be undone.':
    'Tem certeza de que deseja excluir este site? Esta ação não pode ser desfeita.',
  'Verification failed. Check DNS and retry.':
    'Falha na verificação. Confira o DNS e tente novamente.',
  'Import repositories for automatic deployments':
    'Importe repositórios para ter deploys automáticos',
  'If you selected specific repositories during setup, you may need to update your permissions to include additional ones.':
    'Se você selecionou repositórios específicos na configuração, talvez precise atualizar as permissões para incluir outros.',
  'Want to deploy without connecting a repository or using a template?':
    'Quer fazer deploy sem conectar um repositório nem usar um template?',
  'Please fill in all required fields and upload a file':
    'Preencha todos os campos obrigatórios e envie um arquivo',
  'Upload a .tar or .tar.gz file containing your site source code':
    'Envie um arquivo .tar ou .tar.gz com o código-fonte do site',
  'Drop your file here or click to browse':
    'Solte o arquivo aqui ou clique para procurar',
  'Your site will be accessible at this URL':
    'O site ficará acessível nesta URL',
  'Want to use your own domain? After deployment, you can connect a custom domain via CNAME record or let Appwrite manage your DNS.':
    'Quer usar seu próprio domínio? Depois do deploy, você pode conectar um domínio personalizado com um registro CNAME ou deixar o Appwrite gerenciar o DNS.',
  'Could not detect framework. Select one manually.':
    'Não foi possível detectar o framework. Selecione um manualmente.',
  'Repository not connected. Go back and select a repository.':
    'Repositório não conectado. Volte e selecione um repositório.',
  'Repository information is missing from the URL.':
    'Faltam as informações do repositório na URL.',
  'Production branch for the repo linked to the site. Successful deployments from this branch get activated automatically.':
    'Branch de produção do repositório conectado ao site. Os deploys concluídos a partir dela são ativados automaticamente.',
  'Path to site code in the linked repo. Use the repository root (./) or a subdirectory that contains your app (e.g. ./apps/web).':
    'Caminho do código do site no repositório conectado. Use a raiz do repositório (./) ou um subdiretório que contenha o app (por exemplo, ./apps/web).',
  'Clone this template into a new Git repository or link it to an existing one.':
    'Clone este template em um novo repositório Git ou vincule-o a um existente.',
  'Deploy now and connect your version control later via CLI or Git integration in your settings.':
    'Faça o deploy agora e conecte o controle de versão depois, pela CLI ou pela integração com Git nas configurações.',
  'Create and deploy a Site with a connected git repository.':
    'Crie um site com um repositório Git conectado e faça o deploy.',
  'Configure the environment variables for this template':
    'Configure as variáveis de ambiente deste template',
  'This template grants these scopes to the ephemeral key generated for every site build and SSR execution. You can change them in the site settings.':
    'Este template concede estes escopos à chave efêmera gerada para cada build do site e cada execução de SSR. Você pode alterá-los nas configurações do site.',
  'Screenshot may take a few moments after build completes':
    'A captura de tela pode levar alguns instantes depois do fim do build',
  'Configure your site or share it with others':
    'Configure o site ou compartilhe-o com outras pessoas',
  'Connect a Git repository for automatic deployments':
    'Conecte um repositório Git para ter deploys automáticos',
  'Scan this QR code to open your site on a mobile device':
    'Escaneie este QR code para abrir o site em um dispositivo móvel',
  'QR code could not be generated. Try again in a moment.':
    'Não foi possível gerar o QR code. Tente novamente em instantes.',
  Usage: 'Uso',
  Sites: 'Sites',
  Preview: 'Prévia',
  Site: 'Site',
  Never: 'Nunca',
  Deployed: 'Deploy feito',
  preview: '(prévia)',
  sites: 'sites',
  site: 'site',
  Building: 'Em build',
  Connected: 'Conectado',
  Active: 'Ativo',
  Domains: 'Domínios',
  more: 'mais',
  domains: 'domínios',
  Redeploy: 'Refazer deploy',
  Visit: 'Visitar',
  by: 'por',
  Activate: 'Ativar',
  deployments: 'deploys',
  deployment: 'deploy',
  Canceled: 'Cancelado',
  Timeout: 'Tempo limite',
  log: 'log',
  logs: 'logs',
  Domain: 'Domínio',
  Logs: 'Logs',
  Records: 'Registros',
  Verified: 'Verificado',
  Deployments: 'Deploys',
  Variables: 'Variáveis',
  Repository: 'Repositório',
  Connect: 'Conectar',
  Disconnect: 'Desconectar',
  Adapter: 'Adaptador',
  Framework: 'Framework',
  Image: 'Imagem',
  Logging: 'Registro de logs',
  Details: 'Detalhes',
  Global: 'Global',
  Verify: 'Verificar',
  Change: 'Alterar',
  Add: 'Adicionar',
  Invalid: 'Inválido',
  Starter: 'Starter',
  AI: 'IA',
  Messaging: 'Mensagens',
  Utilities: 'Utilitários',
  Deploy: 'Deploy',
  Back: 'Voltar',
  Detect: 'Detectar',
  Branch: 'Branch',
  configured: 'configuradas',
  Build: 'Build',
  Version: 'Versão',
  required: 'obrigatórias',
  Secret: 'Segredo',
  'Opening preview…': 'Abrindo o preview…',
  'Checking your access to this preview deployment.':
    'Verificando seu acesso a este deploy de preview.',
  'Preview is private': 'O preview é privado',
  "Your account isn't in the organization that owns this site. Ask an organization member to invite you.":
    'Sua conta não faz parte da organização dona deste site. Peça um convite a um membro da organização.',
  'Invalid preview link': 'Link de preview inválido',
  'This link is missing or has a malformed preview address. Open the preview URL again to start over.':
    'O endereço do preview está ausente ou malformado neste link. Abra a URL de preview de novo para recomeçar.',
  "Couldn't open preview": 'Não foi possível abrir o preview',
  'Something went wrong while checking your access to this preview. Try again in a moment.':
    'Algo deu errado ao verificar seu acesso a este preview. Tente novamente em instantes.',
  'Create your first site': 'Crie seu primeiro site',
  'Deploy web apps from Git or a template. Every push gets a build, a preview URL, and fast global delivery.':
    'Faça deploy de apps web pelo Git ou a partir de um template. Cada push gera um build, uma URL de preview e uma entrega rápida no mundo todo.',
  'Connect a Git provider to deploy on every push.':
    'Conecte um provedor Git para fazer deploy a cada push.',
  'Deploy a working site in a few clicks, then make it yours.':
    'Coloque um site funcional no ar em poucos cliques e depois deixe-o com a sua cara.',
  "This site's Git installation can no longer reach its repository, so pushes can't deploy. If the repository was removed from the installation's repository access, add it back with Update repository access. If it was deleted or moved to another installation, disconnect it and connect it again.":
    'A instalação do Git deste site não consegue mais acessar o repositório, então os pushes não geram deploys. Se o repositório foi removido do acesso da instalação, adicione-o de volta com Atualizar acesso ao repositório. Se ele foi excluído ou movido para outra instalação, desconecte e conecte novamente.',
  'Action needed': 'Ação necessária',
  'Found:': 'Encontrado:',
  'Wrong value': 'Valor errado',
  'Wrong name': 'Nome errado',
  'Found at:': 'Encontrado em:',
  'Wrong type': 'Tipo errado',
  'Found {type}:': '{type} encontrado:',
  'Your domain has an {type} record ({found}) instead of a CNAME, often a URL redirect or parking record at your DNS provider. Delete it, then add the CNAME below.':
    'Seu domínio tem um registro {type} ({found}) em vez de um CNAME, geralmente um redirecionamento de URL ou um registro de domínio estacionado no provedor de DNS. Exclua-o e adicione o CNAME abaixo.',
  'Blocks certificate': 'Bloqueia o certificado',
  "Couldn't check": 'Não foi possível verificar',
  Alternative: 'Alternativa',
  'CAA record': 'Registro CAA',
  '{type} record': 'Registro {type}',
  'ALIAS or ANAME': 'ALIAS ou ANAME',
  'DNS lookup': 'Consulta DNS',
  'Domain verification': 'Verificação do domínio',
  'Point your domain': 'Aponte seu domínio',
  'Allow the SSL certificate': 'Permita o certificado SSL',
  'Required · any one': 'Obrigatório · qualquer um deles',
  "We couldn't check DNS. This is on our side; Appwrite will try again.":
    'Não foi possível verificar o DNS. O problema é do nosso lado; o Appwrite vai tentar novamente.',
  'A CAA record on your domain blocks the certificate. Add the CAA record below next to it (recommended), or delete your existing CAA records.':
    'Um registro CAA no seu domínio bloqueia o certificado. Adicione o registro CAA abaixo junto com ele (recomendado) ou exclua os registros CAA existentes.',
  'Add the records below at your DNS provider. Appwrite checks again automatically for 3 days.':
    'Adicione os registros abaixo no seu provedor de DNS. O Appwrite verifica de novo automaticamente por 3 dias.',
  'Automatic checks have stopped. Fix the records below, then verify again.':
    'As verificações automáticas foram encerradas. Corrija os registros abaixo e verifique novamente.',
  "We couldn't check the CAA record. This is on our side; Appwrite will try again.":
    'Não foi possível verificar o registro CAA. O problema é do nosso lado; o Appwrite vai tentar novamente.',
  'Your {type} record is set. Add the CAA record below to finish.':
    'O registro {type} já está configurado. Adicione o registro CAA abaixo para concluir.',
  'All records are verified.': 'Todos os registros foram verificados.',
  'Appwrite will issue the SSL certificate next.':
    'Em seguida, o Appwrite vai emitir o certificado SSL.',
  'Not detected yet': 'Ainda não detectado',
  'Not detected': 'Não detectado',
  '{n} of {total} regions see your record':
    'Registro visível em {n} de {total} regiões',
  'Sees your record': 'Registro visível',
  'Not there yet': 'Ainda não visível',
  'Lookup failed': 'Falha na consulta',
  'lookup failed': 'falha na consulta',
  'sees it': 'registro visível',
  'not visible yet': 'ainda não visível',
  'still sees {value}': 'ainda retorna {value}',
  'DNS is still propagating': 'O DNS ainda está se propagando',
  '{n} of {total} regions see your new record.':
    'Novo registro visível em {n} de {total} regiões.',
  "This usually finishes within an hour, and Appwrite keeps checking. You don't need to change anything.":
    'Isso costuma terminar em até uma hora, e o Appwrite continua verificando. Você não precisa alterar nada.',
  'Checked from {n} regions': 'Verificado em {n} regiões',
  'Tracked pageviews and events are billed as analytics usage, which adds up quickly on a high-traffic site.':
    'As visualizações de página e os eventos rastreados são cobrados como uso do Analytics, o que aumenta rápido em um site com muito tráfego.',
  'Enable analytics': 'Ativar Analytics',
  'Production domains only. Preview deployments are not tracked.':
    'Somente domínios de produção. Deploys de preview não são rastreados.',
  'Failed to enable analytics': 'Não foi possível ativar o Analytics',
  'Creates a property for this site and adds the tracker to its production pages.':
    'Cria uma propriedade para este site e adiciona o rastreador às páginas de produção.',
  'Pageviews and events are billed as analytics usage.':
    'As visualizações de página e os eventos são cobrados como uso do Analytics.',
  "You don't have permission to enable analytics on this site.":
    'Você não tem permissão para ativar o Analytics neste site.',
  'Analytics enabled': 'Analytics ativado',
  'Preview domain': 'Domínio de preview',
  'Deployment and branch previews get a generated URL on a shared Appwrite domain.':
    'Os previews de deploy e de branch recebem uma URL gerada em um domínio compartilhado do Appwrite.',
  'Current preview domain:': 'Domínio de preview atual:',
  'Serve previews from a domain you own so every preview link matches your brand. Custom preview domains are available on Enterprise plans.':
    'Sirva os previews em um domínio seu, para que todo link de preview combine com a sua marca. Domínios de preview personalizados estão disponíveis nos planos Enterprise.',
  'Use an account already connected in another project of this organization, or install the app on a new one.':
    'Use uma conta já conectada em outro projeto desta organização ou instale o app em uma nova.',
  Personal: 'Pessoal',
  Use: 'Usar',
  'Connecting...': 'Conectando...',
  'Install on another account': 'Instalar em outra conta',
  'Failed to connect GitHub account':
    'Não foi possível conectar a conta do GitHub',
  'Deploy on push': 'Fazer deploy a cada push',
  'Build every push that matches your branch and path rules. When off, deploy from Create deployment.':
    'Faz o build de cada push que corresponde às regras de branch e caminho. Quando desativado, faça o deploy em Criar deploy.',
  'Post build summaries': 'Publicar resumos do build',
  'One summary per pull request with the build status and preview link, kept up to date.':
    'Um resumo por pull request com o status do build e o link do preview, sempre atualizado.',
  'Needs deploy on push. Manual deployments have no pull request.':
    'Exige o deploy a cada push. Deploys manuais não têm pull request.',
  'Report commit status': 'Informar o status do commit',
  'Show building, passed or failed on each commit. Can be required in branch protection.':
    'Mostra em cada commit se o build está em andamento, passou ou falhou. Pode ser exigido na proteção da branch.',
  'Needs deploy on push. Manual deployments choose whether to go live.':
    'Exige o deploy a cada push. Em deploys manuais, você escolhe se eles entram no ar.',
  'Pushes to this branch go live. Other branches get preview deployments.':
    'Pushes para esta branch entram no ar. As outras branches recebem deploys de preview.',
  'Git automation': 'Automação do Git',
  'Choose what happens when you push to the connected repository.':
    'Escolha o que acontece quando você faz push para o repositório conectado.',
  'Scopes updated successfully': 'Escopos atualizados',
  'Failed to update scopes': 'Não foi possível atualizar os escopos',
  'Select scopes to grant the ephemeral key generated for every site build and SSR execution. It is best practice to allow only necessary permissions.':
    'Selecione os escopos da chave efêmera gerada para cada build do site e cada execução de SSR. A prática recomendada é permitir somente as permissões necessárias.',
  'Connected repository': 'Repositório conectado',
  'Repository details unavailable': 'Detalhes do repositório indisponíveis',
  "This site's repository details could not be loaded. Its Git connection is unchanged, but branch and root directory options are unavailable until access is restored.":
    'Não foi possível carregar os detalhes do repositório deste site. A conexão com o Git não mudou, mas as opções de branch e diretório raiz ficam indisponíveis até o acesso ser restaurado.',
  'Analytics disabled': 'Analytics desativado',
  'Failed to update analytics': 'Não foi possível atualizar o Analytics',
  'Track pageviews and visitors without adding a script. Appwrite adds the analytics tracker to pages served on your production domains, and reports them on an analytics property named after the site. Preview deployments are not tracked.':
    'Acompanhe visualizações de página e visitantes sem adicionar um script. O Appwrite adiciona o rastreador do Analytics às páginas servidas nos seus domínios de produção e reúne os dados em uma propriedade do Analytics com o nome do site. Deploys de preview não são rastreados.',
  'Web analytics': 'Analytics web',
  'Enabled - production pages include the tracker.':
    'Ativado: as páginas de produção incluem o rastreador.',
  'Disabled - no tracker is added. Existing analytics data is kept.':
    'Desativado: nenhum rastreador é adicionado. Os dados existentes do Analytics são mantidos.',
  'View analytics': 'Ver Analytics',
  'View analytics for this source': 'Ver o Analytics desta origem',
  'Not tracking this site yet': 'Este site ainda não é rastreado',
  'None yet': 'Nenhuma ainda',
  'See who visits {site}': 'Veja quem visita {site}',
  'Waiting for the first visitor': 'Aguardando o primeiro visitante',
  'Load a page on the site’s production domain.':
    'Carregue uma página no domínio de produção do site.',
  'Install tracking and load a page on the site.':
    'Instale o rastreamento e carregue uma página do site.',
  'Reconnect the Git installation before you can deploy this repository.':
    'Reconecte a instalação do Git para poder fazer deploy deste repositório.',
  'Enter a site name to continue.': 'Dê um nome ao site para continuar.',
  'Select a framework to continue.': 'Selecione um framework para continuar.',
  'Enter a valid domain to continue.':
    'Digite um domínio válido para continuar.',
  'Repository unavailable': 'Repositório indisponível',
  'Configuration incomplete': 'Configuração incompleta',
  'This repository could not be read, so its branches, directories and framework are unavailable and the site cannot be deployed yet.':
    'Não foi possível ler este repositório, então as branches, os diretórios e o framework estão indisponíveis e ainda não é possível fazer o deploy do site.',
  'Filter organizations...': 'Filtrar organizações...',
  'No matches': 'Nenhum resultado',
}
