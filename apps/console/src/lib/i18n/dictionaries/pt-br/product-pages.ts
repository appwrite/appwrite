/**
 * Brazilian Portuguese translations: product pages.
 * Keys are the exact English source strings (English is the source of truth).
 */
export const ptBrProductPagesDictionary: Record<string, string> = {
  iPhone: 'iPhone',
  iPad: 'iPad',
  '13+ runtimes, your stack': 'Mais de 13 runtimes, a sua stack',
  'Appwrite DNS docs': 'Documentação do Appwrite DNS',
  'Appwrite Domains docs': 'Documentação do Appwrite Domains',
  'Appwrite Network': 'Appwrite Network',
  'Appwrite Sites': 'Appwrite Sites',
  'Are database backups included?':
    'Os backups do banco de dados estão inclusos?',
  'Are files private by default?': 'Os arquivos são privados por padrão?',
  'At-rest protection': 'Proteção em repouso',
  'Auth overview': 'Visão geral de Autenticação',
  'Auth user delivery': 'Envio para usuários da Autenticação',
  'It asks AutoGravity to pick a crop focus. YuNet runs first and uses a face bounding box when confidence is high enough. Otherwise U²-Net saliency finds the strongest connected region and returns its weighted centroid as a normalized (x, y) point. The preview endpoint crops around that point. Fixed gravity values still work as before.':
    'Pede ao AutoGravity que escolha o foco do recorte. O YuNet roda primeiro e usa a caixa delimitadora de um rosto quando a confiança é alta o bastante. Caso contrário, a saliência do U²-Net encontra a região conectada mais forte e retorna o centroide ponderado dela como um ponto (x, y) normalizado. O endpoint de preview recorta em torno desse ponto. Valores fixos de gravity continuam funcionando como antes.',
  'Pass gravity=auto on file preview and Appwrite picks a focal point from the image. YuNet looks for a face first. If none is confident enough, U²-Net saliency finds the strongest subject. The service returns a normalized (x, y) coordinate. Existing values like center and top-right stay unchanged.':
    'Passe gravity=auto no preview do arquivo e o Appwrite escolhe um ponto focal da imagem. O YuNet procura primeiro um rosto. Se nenhum tiver confiança suficiente, a saliência do U²-Net encontra o elemento principal. O serviço retorna uma coordenada (x, y) normalizada. Valores existentes, como center e top-right, não mudam.',
  'Square crop using gravity=auto, subject kept in view':
    'Recorte quadrado com gravity=auto, com o elemento principal visível',
  'Square crop using gravity=center, mostly empty field':
    'Recorte quadrado com gravity=center, quase só campo vazio',
  'Keeps the subject.': 'Mantém o elemento principal.',
  'Misses the subject.': 'Perde o elemento principal.',
  'What does gravity=auto do on image previews?':
    'O que gravity=auto faz nos previews de imagem?',
  'Wide source photograph with the subject on the left':
    'Fotografia original panorâmica com o elemento principal à esquerda',
  'YuNet, then U²-Net. File is not cropped.':
    'YuNet, depois U²-Net. O arquivo não é recortado.',
  'Branch URLs': 'URLs de branch',
  'Bring your own providers': 'Use os seus próprios provedores',
  'Broadcast messaging': 'Mensagens em massa',
  'Bucket encryption': 'Criptografia do bucket',
  'Bucket settings docs': 'Documentação de configurações do bucket',
  'Bucket-based file management at scale':
    'Gerenciamento de arquivos em buckets, em escala',
  'Build and deploy faster': 'Builds e deploys mais rápidos',
  'Buy domains and manage DNS': 'Compre domínios e gerencie o DNS',
  'CDN + TLS': 'CDN + TLS',
  'CDN delivery built in': 'Entrega por CDN integrada',
  'CDN docs': 'Documentação da CDN',
  'CDN overview': 'Visão geral da CDN',
  Caching: 'Cache',
  'Can Functions access other Appwrite services?':
    'As funções podem acessar outros serviços do Appwrite?',
  'Can Functions respond to HTTP requests?':
    'As funções podem responder a requisições HTTP?',
  'Can I buy a domain and manage DNS in Appwrite?':
    'Posso comprar um domínio e gerenciar o DNS no Appwrite?',
  'Can I deploy without connecting Git?':
    'Posso fazer deploy sem conectar o Git?',
  'Can I develop Functions locally?': 'Posso desenvolver funções localmente?',
  'Can I encrypt files in Storage?':
    'Posso criptografar arquivos no Armazenamento?',
  'Can I inspect site traffic and debug SSR output?':
    'Posso inspecionar o tráfego do site e depurar a saída do SSR?',
  'Can I migrate users from another auth provider?':
    'Posso migrar usuários de outro provedor de autenticação?',
  'Can I schedule messages and track delivery?':
    'Posso agendar mensagens e acompanhar a entrega?',
  'Can I send messages from Functions or my backend?':
    'Posso enviar mensagens a partir de funções ou do meu backend?',
  'Can I start from templates or quick-starts?':
    'Posso começar com templates ou guias de início rápido?',
  'Can I transform images without storing multiple copies?':
    'Posso transformar imagens sem armazenar várias cópias?',
  'Can I upload large files?': 'Posso enviar arquivos grandes?',
  'Can I use Auth without building a custom login UI?':
    'Posso usar a Autenticação sem criar uma tela de login própria?',
  'Can I use separate domains for staging and production?':
    'Posso usar domínios separados para staging e produção?',
  'Can Sites connect to my Appwrite backend?':
    'O Sites pode se conectar ao meu backend Appwrite?',
  'Channels in one API': 'Canais em uma só API',
  'Checking auth status': 'Verificar o status da autenticação',
  'Choosing a message type': 'Escolher um tipo de mensagem',
  'Compatible object access': 'Acesso compatível a objetos',
  'Compose and delivery logs': 'Composição e logs de entrega',
  'Compose and schedule messages': 'Escreva e agende mensagens',
  'Compression and image format optimization':
    'Compressão e otimização do formato de imagens',
  'Connect hostnames to your site': 'Conecte hostnames ao seu site',
  'Database engines': 'Mecanismos de banco de dados',
  'Databases overview': 'Visão geral de Bancos de dados',
  'Delivered on Appwrite Network': 'Entrega pela Appwrite Network',
  'Delivery providers': 'Provedores de envio',
  'Deploy from CLI': 'Deploy pela CLI',
  'Deploy from Git': 'Deploy pelo Git',
  'Deploy from Git docs': 'Documentação de deploy pelo Git',
  'Deploy from Git with auto-build on push':
    'Deploy pelo Git com build automático a cada push',
  'Deploy from Git with preview URLs': 'Deploy pelo Git com URLs de preview',
  'Deploy manually': 'Deploy manual',
  'Deploy the way your team works':
    'Faça deploy do jeito que a sua equipe trabalha',
  'Deployment retention': 'Retenção de deploys',
  'Deployments docs': 'Documentação de deploys',
  'Develop and run functions locally':
    'Desenvolva e execute funções localmente',
  'Develop functions': 'Desenvolver funções',
  'Develop locally': 'Desenvolver localmente',
  'Do I need separate vendor integrations for email, SMS, and push?':
    'Preciso de integrações separadas com fornecedores de e-mail, SMS e push?',
  'Does Auth support social login and linked identities?':
    'A Autenticação aceita login com OAuth e identidades vinculadas?',
  'Does Storage support file compression?':
    'O Armazenamento oferece compressão de arquivos?',
  'Does Storage support the S3 API?':
    'O Armazenamento é compatível com a API S3?',
  'Domains docs': 'Documentação de domínios',
  'Email and password login': 'Login com e-mail e senha',
  'Encryption at rest': 'Criptografia em repouso',
  'Event triggers and scheduled executions':
    'Triggers de eventos e execuções agendadas',
  'Execute functions': 'Executar funções',
  'Execute functions docs': 'Documentação de execução de funções',
  'Executions and observability': 'Execuções e observabilidade',
  'Executions docs': 'Documentação de execuções',
  'Fast builds with built-in dependency cache':
    'Builds rápidos com cache de dependências integrado',
  'File tokens docs': 'Documentação de tokens de arquivo',
  'File tokens for expiring public links':
    'Tokens de arquivo para links públicos com validade',
  'Framework presets': 'Predefinições de framework',
  'Framework quick-starts and templates':
    'Guias de início rápido e templates de frameworks',
  Frameworks: 'Frameworks',
  'Function domains': 'Domínios de funções',
  'Function domains docs': 'Documentação de domínios de funções',
  'Function templates catalog': 'Catálogo de templates de funções',
  'Granular permissions at bucket and file level':
    'Permissões granulares por bucket e por arquivo',
  'HTTP endpoints via domains': 'Endpoints HTTP por domínio',
  'How are passwords, sessions, and security policies configured?':
    'Como configuro senhas, sessões e políticas de segurança?',
  'How are targets linked to Auth users?':
    'Como os destinos são vinculados aos usuários da Autenticação?',
  'How do I add multi-factor authentication?':
    'Como adiciono autenticação multifator?',
  'How do I debug function executions?':
    'Como depuro as execuções das funções?',
  'How do I deploy from Git?': 'Como faço deploy pelo Git?',
  'How do file tokens work for public sharing?':
    'Como funcionam os tokens de arquivo no compartilhamento público?',
  'How do instant rollbacks work?': 'Como funcionam os rollbacks instantâneos?',
  'How do preview deployments work?': 'Como funcionam os deploys de preview?',
  'How do teams and multi-tenancy work?':
    'Como funcionam as equipes e a multi-tenancy?',
  'How do topics and targets work together?':
    'Como tópicos e destinos funcionam juntos?',
  'How does Appwrite Sites keep builds and deployments efficient?':
    'Como o Appwrite Sites mantém builds e deploys eficientes?',
  'How does Auth work with self-hosted Appwrite?':
    'Como a autenticação funciona no Appwrite self-hosted?',
  'How does passwordless sign-in work?': 'Como funciona o login sem senha?',
  'How does the build cache work?': 'Como funciona o cache de build?',
  'How is Storage different from Databases?':
    'Qual é a diferença entre Armazenamento e Bancos de dados?',
  'Image transform wizard and presets':
    'Assistente e predefinições de transformação de imagens',
  'Image transforms docs': 'Documentação de transformação de imagens',
  'Instant rollbacks': 'Rollbacks instantâneos',
  'Instant rollbacks docs': 'Documentação de rollbacks instantâneos',
  'Is CDN delivery included with Storage?':
    'A entrega por CDN está inclusa no Armazenamento?',
  'Language runtimes': 'Runtimes de linguagens',
  'Local development docs': 'Documentação de desenvolvimento local',
  'Local-first development': 'Desenvolvimento local',
  'Logs docs': 'Documentação de logs',
  'Logs, traffic, and usage insights': 'Logs, tráfego e dados de uso',
  'MFA docs': 'Documentação de MFA',
  'Magic URL docs': 'Documentação de Magic URL',
  'Memberships & roles': 'Associações e papéis',
  'Messages docs': 'Documentação de mensagens',
  'Messaging overview': 'Visão geral de Mensagens',
  'Multi-tenancy': 'Multi-tenancy',
  'Multi-tenancy docs': 'Documentação de multi-tenancy',
  'Multi-tenancy with teams and roles': 'Multi-tenancy com equipes e papéis',
  'OAuth 2 and social login': 'Login com provedores OAuth 2',
  'OAuth providers': 'Provedores OAuth',
  OAuth2: 'OAuth2',
  'OAuth2 docs': 'Documentação de OAuth2',
  'On-the-fly delivery': 'Entrega sob demanda',
  'On-the-fly image transformations': 'Transformação de imagens sob demanda',
  'Password hashing': 'Hash de senhas',
  'Passwordless login': 'Login sem senha',
  'Permissions docs': 'Documentação de permissões',
  'Platform event hooks': 'Hooks da plataforma',
  'Presence for team collaboration': 'Presença para colaboração em equipe',
  Presences: 'Presences',
  'Providers docs': 'Documentação de provedores',
  'Push to deploy': 'Deploy a cada push',
  'Quick start': 'Início rápido',
  Rendering: 'Renderização',
  'Rendering docs': 'Documentação de renderização',
  'Repository deploys': 'Deploys do repositório',
  Runtimes: 'Runtimes',
  'Runtimes docs': 'Documentação de runtimes',
  'S3-compatible object access': 'Acesso a objetos compatível com S3',
  'SSR authentication': 'Autenticação com SSR',
  'SSR docs': 'Documentação de SSR',
  'SSR hosting': 'Hospedagem com SSR',
  'Schedule triggers': 'Triggers agendados',
  'Security policies you control': 'Políticas de segurança sob seu controle',
  'Self-hosting': 'Self-hosting',
  'Send SMS messages': 'Enviar mensagens SMS',
  'Send email messages': 'Enviar mensagens de e-mail',
  'Send push notifications': 'Enviar notificações push',
  'Sign-in methods': 'Métodos de login',
  'Site domains': 'Domínios de sites',
  'Site logs': 'Logs de sites',
  'Sites overview': 'Visão geral de Sites',
  'Static hosting': 'Hospedagem estática',
  'Storage docs': 'Documentação de armazenamento',
  'Storage overview': 'Visão geral de Armazenamento',
  'Storage permissions': 'Permissões de armazenamento',
  'Targets docs': 'Documentação de destinos',
  'Targets linked to Auth users': 'Destinos vinculados aos usuários',
  'Team collaboration': 'Colaboração em equipe',
  'Team invites': 'Convites de equipe',
  'Templates docs': 'Documentação de templates',
  'Topics docs': 'Documentação de tópicos',
  'Topics for group and broadcast messaging':
    'Tópicos para mensagens em grupo e em massa',
  'Two-factor auth': 'Autenticação em dois fatores',
  'Unified email, SMS, and push API': 'Uma única API para e-mail, SMS e push',
  'Upload and download': 'Upload e download',
  'Upload and download docs': 'Documentação de upload e download',
  'What edge network and security features are included?':
    'Quais recursos de rede edge e de segurança estão inclusos?',
  'What is the difference between static and SSR hosting?':
    'Qual é a diferença entre hospedagem estática e com SSR?',
  'What is the difference between sync and async execution?':
    'Qual é a diferença entre execução síncrona e assíncrona?',
  'What team collaboration features can presences power?':
    'Que recursos de colaboração em equipe posso criar com Presences?',
  'When should I use email, SMS, or push?': 'Quando usar e-mail, SMS ou push?',
  'Which delivery providers are supported?':
    'Quais provedores de envio posso usar?',
  'Which frameworks does Sites support?':
    'Quais frameworks funcionam com o Sites?',
  'Which languages do Functions support?':
    'Em quais linguagens posso escrever funções?',
  'gzip and zstd buckets': 'gzip e zstd por bucket',
  'Add TOTP authenticator apps and recovery codes for sensitive accounts. Require MFA when users update credentials or access protected actions.':
    'Adicione apps autenticadores TOTP e códigos de recuperação às contas sensíveis. Exija MFA quando alguém atualizar credenciais ou acessar ações protegidas.',
  'Add secure authentication to your app with email, OAuth, SMS, magic URLs, MFA, teams, presences, and session management.':
    'Adicione autenticação segura ao seu app com e-mail, OAuth, SMS, Magic URL, MFA, equipes, presença e gerenciamento de sessões.',
  'Appwrite caches your package manager store between deployments, keyed automatically per function. pnpm, bun, npm, and yarn installs are faster on the next build with no extra configuration. If a cache restore fails, the build continues normally.':
    'O Appwrite mantém em cache o store do gerenciador de pacotes entre deploys, com uma chave automática por função. As instalações com pnpm, bun, npm e yarn ficam mais rápidas no próximo build, sem configuração extra. Se a restauração do cache falhar, o build continua normalmente.',
  'Appwrite hashes passwords with Argon2, including salting and adjustable work factors. From Auth Policies and Settings, set minimum length, character requirements, password history, dictionary checks, and rules that block personal data in passwords. Email policies can block disposable, aliased, or free-provider addresses at sign-up. Session settings control duration, limits per user, and cookie behavior for web apps.':
    'O Appwrite gera o hash das senhas com Argon2, com salt e fatores de custo ajustáveis. Nas abas Políticas e Configurações da Autenticação, defina tamanho mínimo, caracteres exigidos, histórico de senhas, verificação em dicionário e regras que bloqueiam dados pessoais nas senhas. As políticas de e-mail podem bloquear endereços descartáveis, com alias ou de provedores gratuitos no cadastro. As configurações de sessão controlam a duração, os limites por usuário e o comportamento dos cookies em apps web.',
  'Appwrite supports 13+ runtimes including Node.js, Bun, Python, Go, Dart, PHP, Ruby, Rust, and Deno. Each runtime has multiple version tags so you can pin the environment that matches production.':
    'O Appwrite oferece mais de 13 runtimes, incluindo Node.js, Bun, Python, Go, Dart, PHP, Ruby, Rust e Deno. Cada runtime tem várias tags de versão, para você fixar o mesmo ambiente da produção.',
  'Appwrite supports both TablesDB and legacy Collections APIs. Docs cover migration paths and compatibility notes.':
    'O Appwrite oferece suporte às APIs do TablesDB e às APIs legadas de Collections. A documentação cobre caminhos de migração e notas de compatibilidade.',
  'Auth is included in every Appwrite deployment. Self-hosted installations use the same Auth APIs, SDKs, OAuth providers, policies, and session behavior as Appwrite Cloud. Configure auth methods, password rules, and security policies from the Console the same way.':
    'A autenticação está inclusa em toda instalação do Appwrite. Instalações self-hosted usam as mesmas APIs de autenticação, SDKs, provedores OAuth, políticas e comportamento de sessão do Appwrite Cloud. No Console, a configuração de métodos de autenticação, regras de senha e políticas de segurança também é a mesma.',
  'Backup features depend on your plan and database engine. Cloud plans include backup options for supported engines.':
    'Os recursos de backup dependem do plano e do mecanismo de banco de dados. Os planos do Cloud incluem opções de backup para os mecanismos compatíveis.',
  'Build transforms visually in the Console, preview results live, and save presets for reuse across your team. Ship optimized images without writing transformation code.':
    'Monte transformações visualmente no Console, veja o resultado ao vivo e salve predefinições para reutilizar com a equipe. Entregue imagens otimizadas sem escrever código de transformação.',
  'Build workers restore a dependency cache at the start of each deployment, so package installs on unchanged lockfiles finish in seconds instead of minutes. Path filters and root directory settings let Turborepo monorepos skip builds when unrelated packages change. Deployment retention automatically deletes inactive deployments after a period you choose, so preview builds do not pile up and consume storage. You can also tune build and runtime CPU and memory in site settings when compilation or SSR needs more headroom.':
    'Os workers de build restauram um cache de dependências no início de cada deploy, então a instalação de pacotes com lockfile inalterado termina em segundos, não em minutos. Com filtros de caminho e a configuração de diretório raiz, monorepos Turborepo pulam builds quando só mudam pacotes não relacionados. A retenção de deploys exclui automaticamente os deploys inativos após o período que você escolher, para que builds de preview não se acumulem nem ocupem armazenamento. Você também pode ajustar CPU e memória de build e de runtime nas configurações do site quando a compilação ou o SSR precisar de mais folga.',
  'Code in Node, Bun, Python, Go, Rust, Dart, and more. Pin the version you ship with and deploy without relearning the platform.':
    'Programe em Node, Bun, Python, Go, Rust, Dart e mais. Fixe a versão que você usa em produção e faça deploy sem reaprender a plataforma.',
  'Connect Appwrite Storage to rclone, Terraform, and custom pipelines with a project-scoped HTTPS endpoint and SigV4-compatible signing. Copy credentials from the Console Connect tab and keep your existing S3 workflows.':
    'Conecte o Appwrite Storage ao rclone, ao Terraform e a pipelines próprios com um endpoint HTTPS por projeto e assinatura compatível com SigV4. Copie as credenciais na aba Conectar do Console e mantenha os fluxos S3 que você já tem.',
  'Connect GitHub or Origin and ship on every push. Commits to your production branch build and auto-activate on your primary domain; other branches get preview links for org members to review before merge.':
    'Conecte o GitHub ou o Origin e publique a cada push. Commits na branch de produção passam pelo build e são ativados automaticamente no domínio principal; as outras branches ganham links de preview para os membros da organização revisarem antes do merge.',
  'Connect a repository and deploy on every push, the same workflow as Sites. Set a production branch that auto-activates successful builds, filter by branch or path with glob patterns, and review preview deployments from pull requests.':
    'Conecte um repositório e faça deploy a cada push, com o mesmo fluxo do Sites. Defina uma branch de produção que ativa automaticamente os builds concluídos, filtre por branch ou caminho com padrões glob e revise deploys de preview a partir dos pull requests.',
  'Connect a repository in the Console, set a production branch and root directory, then deploy on every push. Branch and path filters use glob patterns, matching the Sites Git workflow.':
    'Conecte um repositório no Console, defina a branch de produção e o diretório raiz e faça deploy a cada push. Os filtros de branch e de caminho usam padrões glob, como no fluxo Git do Sites.',
  'Connect the email, SMS, and push providers you already use. Add credentials once in the Console, pick a vendor per channel, and route every message through the stack you operate.':
    'Conecte os provedores de e-mail, SMS e push que você já usa. Adicione as credenciais uma vez no Console, escolha um fornecedor por canal e envie todas as mensagens pela stack que você opera.',
  'Create a team for each customer, organization, or workspace in your app. Invite members by email, assign roles, and scope databases, storage buckets, functions, and other resources with team-based permissions. Teams give you tenant isolation without building custom RBAC, and membership privacy settings let you control whether member lists are visible to other users.':
    'Crie uma equipe para cada cliente, organização ou workspace do seu app. Convide membros por e-mail, atribua papéis e restrinja bancos de dados, buckets, funções e outros recursos com permissões por equipe. As equipes oferecem isolamento entre clientes sem um RBAC próprio, e as configurações de privacidade das associações definem se a lista de membros fica visível para outros usuários.',
  'Create topics from the Console Topics tab and subscribe targets for newsletters, product announcements, and security alerts. Broadcast to every subscriber in a topic or combine topics with direct targets when you need finer control.':
    'Crie tópicos na aba Tópicos do Console e inscreva destinos para newsletters, novidades de produto e alertas de segurança. Envie para todos os inscritos de um tópico ou combine tópicos com destinos diretos quando precisar de mais controle.',
  'Deploy serverless Functions with isolated runtimes, schedules, and event triggers. Build backends without managing servers.':
    'Faça deploy de funções serverless com runtimes isolados, agendamentos e triggers de eventos. Crie backends sem gerenciar servidores.',
  'Deploy static, SSR, and CSR web apps with Appwrite Sites. Git-based deploys, preview URLs, instant rollbacks, custom domains, and Appwrite backends.':
    'Faça deploy de apps web estáticos, SSR e CSR com o Appwrite Sites. Deploys pelo Git, URLs de preview, rollbacks instantâneos, domínios personalizados e backends Appwrite.',
  'Draft email, SMS, and push from the Console Messages tab with channel-specific fields, topic and target selection, and delivery logs. Schedule sends for later or fire transactional flows such as OTP verification and account alerts from Functions or your backend.':
    'Escreva e-mails, SMS e notificações push na aba Mensagens do Console, com campos próprios de cada canal, seleção de tópicos e destinos e logs de entrega. Agende envios para depois ou dispare fluxos transacionais, como verificação por OTP e alertas de conta, a partir de funções ou do seu backend.',
  'Each Auth user can have multiple targets registered to your project. Verified emails from email/password, magic URL, and email OTP sign-up create email targets automatically. Verified phone numbers from SMS OTP sign-up create SMS targets. Push targets are added from your client app after the user grants notification permission. Inspect and manage targets from the Targets tab on user detail in Auth.':
    'Cada usuário pode ter vários destinos registrados no projeto. E-mails verificados em cadastros com e-mail e senha, Magic URL e Email OTP criam destinos de e-mail automaticamente. Telefones verificados em cadastros com OTP por SMS criam destinos de SMS. Os destinos de push são adicionados pelo app cliente depois que o usuário permite notificações. Veja e gerencie os destinos na aba Destinos da página do usuário, em Autenticação.',
  'Each user can have email, phone, and push device targets registered to your project. Inspect and manage them from the Targets tab on user detail in Auth, then subscribe those targets to topics or address them directly in a message.':
    'Cada usuário pode ter destinos de e-mail, telefone e dispositivo push registrados no projeto. Veja e gerencie esses destinos na aba Destinos da página do usuário, em Autenticação, e depois inscreva-os em tópicos ou envie uma mensagem direto para eles.',
  'Email: Resend, SendGrid, Mailgun, Amazon SES, and SMTP. SMS: Twilio, Vonage, MSG91, Telesign, and Textmagic. Push: APNS and FCM. Configure multiple providers per channel and choose which one to use when sending. Discord and Slack chat integrations are coming soon.':
    'E-mail: Resend, SendGrid, Mailgun, Amazon SES e SMTP. SMS: Twilio, Vonage, MSG91, Telesign e Textmagic. Push: APNS e FCM. Configure vários provedores por canal e escolha qual usar em cada envio. Integrações de chat com Discord e Slack chegam em breve.',
  'Enable 30+ social providers from the Console Social providers tab. Users sign up in one click with GitHub, Google, Apple, and the identity providers your audience already uses.':
    'Ative mais de 30 provedores na aba Provedores OAuth do Console. Os usuários criam a conta com um clique usando GitHub, Google, Apple e os provedores de identidade que seu público já usa.',
  'Enable MFA in Auth settings, then let users enroll an authenticator app (TOTP) and download recovery codes. MFA adds a second step after the primary sign-in method. Require it for sensitive actions such as updating credentials or accessing protected resources. Users who lose their device can sign in with a recovery code instead of the TOTP.':
    'Ative a MFA nas configurações da Autenticação e deixe os usuários cadastrarem um app autenticador (TOTP) e baixarem códigos de recuperação. A MFA adiciona uma segunda etapa depois do método de login principal. Exija a MFA em ações sensíveis, como atualizar credenciais ou acessar recursos protegidos. Quem perder o dispositivo pode entrar com um código de recuperação no lugar do TOTP.',
  "Enable Magic URL, Email OTP, and Phone SMS from Auth settings in the Console. Magic URL sends a one-click sign-in link to the user's email. Email OTP delivers a time-limited code they enter in your app. Phone SMS verifies users through text messages without a password. You can offer passwordless methods alongside email and password, or disable password login entirely for a password-free experience.":
    'Ative Magic URL, Email OTP e SMS nas configurações da Autenticação no Console. A Magic URL envia ao e-mail do usuário um link para entrar com um clique. O Email OTP envia um código com validade limitada, que o usuário digita no app. O SMS verifica os usuários por mensagem de texto, sem senha. Você pode oferecer métodos sem senha ao lado de e-mail e senha, ou desativar o login com senha e adotar uma experiência totalmente sem senhas.',
  'Every function gets a generated URL and optional custom domain for sync HTTP APIs and webhooks. Pass user sessions with the x-appwrite-user-jwt header so your function respects Auth permissions inside Server SDKs.':
    'Cada função ganha uma URL gerada e, se você quiser, um domínio personalizado para APIs HTTP síncronas e webhooks. Envie a sessão do usuário no cabeçalho x-appwrite-user-jwt para que a função respeite as permissões da autenticação nos SDKs de servidor.',
  'Every run creates an execution you can inspect in the Console. Review status, trigger, method, path, and duration in the executions table, then open details for logs, errors, and headers. Request and response bodies are not stored by default. Use log() and error() for the audit trail you need.':
    'Cada chamada cria uma execução que você pode inspecionar no Console. Confira status, trigger, método, caminho e duração na tabela de execuções e abra os detalhes para ver logs, erros e cabeçalhos. Os corpos de requisição e resposta não são armazenados por padrão. Use log() e error() para manter a trilha de auditoria de que você precisa.',
  'Every site runs on Appwrite Network. Auth, Databases, and Storage stay in your project region while pages and assets reach users from the edge.':
    'Todo site roda na Appwrite Network. Autenticação, Bancos de dados e Armazenamento ficam na região do projeto, enquanto páginas e assets chegam aos usuários pela edge.',
  'Every storage file and transformed preview is served through Appwrite CDN with 120+ edge locations worldwide. Transformed images are cached in your project region first, so repeat requests skip re-processing and reach users faster.':
    'Todos os arquivos do Armazenamento e todos os previews transformados são servidos pela CDN do Appwrite, com mais de 120 pontos de presença no mundo. As imagens transformadas ficam primeiro em cache na região do projeto, então requisições repetidas dispensam novo processamento e chegam mais rápido aos usuários.',
  'File tokens are secrets attached to a file that authorize preview, view, or download without session cookies. Create tokens from the Console or Server SDK, set an optional expiry, and share the URL with anyone. This avoids third-party cookie issues in embedded or cross-domain apps.':
    'Tokens de arquivo são segredos associados a um arquivo que autorizam preview, visualização ou download sem cookies de sessão. Crie tokens pelo Console ou por um SDK de servidor, defina uma validade opcional e compartilhe a URL com qualquer pessoa. Isso evita problemas com cookies de terceiros em apps incorporados ou entre domínios.',
  'Fine-tune Auth from the Console Policies and Settings tabs. Set session length and limits, password strength and history, email signup rules, membership privacy, and which auth methods are enabled for your project.':
    'Ajuste a Autenticação nas abas Políticas e Configurações do Console. Defina duração e limites de sessão, força e histórico de senhas, regras de cadastro por e-mail, privacidade das associações e quais métodos de autenticação ficam ativos no projeto.',
  'Host static sites, SPAs, and PWAs alongside server-rendered apps. Choose the rendering mode that fits your framework, from Vite and Astro to Next.js 16, Nuxt, SvelteKit, and TanStack Start.':
    'Hospede sites estáticos, SPAs e PWAs ao lado de apps renderizados no servidor. Escolha o modo de renderização que combina com o seu framework, de Vite e Astro a Next.js 16, Nuxt, SvelteKit e TanStack Start.',
  'Instant rollbacks change which ready deployment is served to visitors. They do not delete, modify, or rebuild your code, so recovery is near-instant with zero downtime. Open your site Overview in the Console, click Instant Rollback, and promote a previous deployment.':
    'O rollback instantâneo muda qual deploy pronto é servido aos visitantes. Ele não exclui, não modifica e não refaz o build do seu código, então a recuperação é quase instantânea e sem indisponibilidade. Abra a Visão geral do site no Console, clique em Rollback instantâneo e promova um deploy anterior.',
  'Integrate Storage with Auth users, teams, and roles. Set bucket-wide defaults and per-file rules from the Console Security tab so the right people can read, create, update, or delete files.':
    'Integre o Armazenamento com os usuários, equipes e papéis da autenticação. Defina padrões para o bucket inteiro e regras por arquivo na aba Segurança do Console, para que as pessoas certas possam ler, criar, atualizar ou excluir arquivos.',
  'Lower storage costs, cut bandwidth, and speed up page loads without a separate media pipeline. Enable gzip or zstd per bucket to compress uploads automatically, then serve WebP, AVIF, and other modern formats from the preview endpoint. Keep one original upload and optimize file size every time you deliver it.':
    'Reduza o custo de armazenamento, economize largura de banda e acelere o carregamento das páginas sem um pipeline de mídia à parte. Ative gzip ou zstd por bucket para comprimir os uploads automaticamente e sirva WebP, AVIF e outros formatos modernos pelo endpoint de preview. Guarde um único upload original e otimize o tamanho do arquivo a cada entrega.',
  'Model each customer or workspace as a team with memberships, invites, and roles. Scope databases, storage, and other resources to the right tenant from the Console Users and Teams tabs, without building custom RBAC.':
    'Modele cada cliente ou workspace como uma equipe com associações, convites e papéis. Nas abas Usuários e Equipes do Console, restrinja bancos de dados, armazenamento e outros recursos ao cliente certo, sem criar um RBAC próprio.',
  'No. You connect your own provider credentials once in the Console, then send on every channel through one Messaging API and SDK. Pick a vendor per channel (Resend for email, Twilio for SMS, FCM for push, and so on) without maintaining three separate integrations or delivery logs.':
    'Não. Você conecta as credenciais dos seus provedores uma vez no Console e envia por todos os canais com uma única API e um único SDK de mensagens. Escolha um fornecedor por canal (Resend para e-mail, Twilio para SMS, FCM para push e assim por diante) sem manter três integrações ou três logs de entrega separados.',
  'Open the Executions tab in the Console to review status, trigger, method, path, and duration for each run. Execution details include logs, errors, and headers. Request and response bodies are not logged by default for privacy. Use log() and error() in your handler for the output you want to retain.':
    'Abra a aba Execuções no Console para conferir status, trigger, método, caminho e duração de cada execução. Os detalhes incluem logs, erros e cabeçalhos. Por privacidade, os corpos de requisição e resposta não são registrados por padrão. Use log() e error() no handler para a saída que você quer manter.',
  'Organize uploads in isolated buckets with upload, download, list, and delete APIs. Browse files in the Console with search, pagination, and bulk operations.':
    'Organize uploads em buckets isolados com APIs de upload, download, listagem e exclusão. Navegue pelos arquivos no Console com busca, paginação e operações em massa.',
  'Point production at your live deployment, give staging branches their own domain, or configure redirects. Every site also gets a generated .appwrite.network URL for instant sharing.':
    'Aponte a produção para o deploy ativo, dê um domínio próprio às branches de staging ou configure redirecionamentos. Cada site também ganha uma URL .appwrite.network gerada, para compartilhar na hora.',
  'Presences show who is active right now: online, away, typing, or viewing a page or channel. Upsert records with status and metadata, then subscribe over Realtime for live updates. Use them for team rosters, shared doc viewers, chat typing indicators, and support queue availability.':
    'Presences mostra quem está ativo agora: online, ausente, digitando ou vendo uma página ou um canal. Faça upsert de registros com status e metadados e inscreva-se pelo Realtime para receber atualizações ao vivo. Use em listas de equipe, em documentos compartilhados para mostrar quem está vendo, em indicadores de digitação no chat e na disponibilidade da fila de suporte.',
  'Purchase domains in Appwrite and manage records with Appwrite DNS from the Console. TLS is issued automatically when you connect a hostname.':
    'Compre domínios no Appwrite e gerencie os registros com o Appwrite DNS pelo Console. O certificado TLS é emitido automaticamente quando você conecta um hostname.',
  'Push and SMS work well for time-sensitive alerts users see within minutes. Email suits rich HTML content like receipts, newsletters, and promotions. SMS reaches phones even without internet. Push drives re-engagement with deep links back into your app. Most production apps combine all three depending on urgency and content.':
    'Push e SMS funcionam bem para alertas urgentes, que os usuários veem em minutos. O e-mail combina com conteúdo HTML rico, como recibos, newsletters e promoções. O SMS chega ao celular mesmo sem internet. O push traz o usuário de volta com deep links para o app. A maioria dos apps em produção combina os três, conforme a urgência e o conteúdo.',
  'Run functions asynchronously on platform events or on a cron schedule. Sync HTTP calls and SDK executions with async disabled return responses immediately but cap at 30 seconds. Events, cron jobs, and queued executions run in the background with your configured timeout, up to 15 minutes.':
    'Execute funções de forma assíncrona em eventos da plataforma ou em um agendamento cron. Chamadas HTTP síncronas e execuções pelo SDK com async desativado retornam a resposta imediatamente, mas têm limite de 30 segundos. Eventos, cron jobs e execuções na fila rodam em segundo plano com o tempo limite que você configurar, até 15 minutos.',
  'Send email, SMS, and push notifications with Appwrite Messaging. Topics, targets, providers, and scheduling in one API.':
    'Envie e-mails, SMS e notificações push com o Appwrite Messaging. Tópicos, destinos, provedores e agendamento em uma única API.',
  'Send on every channel from one Messaging service and SDK. Use createEmail, createSms, and createPush for transactional mail, OTP codes, and mobile alerts without wiring three separate vendor integrations.':
    'Envie por todos os canais com um único serviço de mensagens e um único SDK. Use createEmail, createSms e createPush para e-mails transacionais, códigos OTP e alertas no celular, sem integrar três fornecedores separados.',
  'Share files with token-based preview, view, and download URLs that work without session cookies. Set an expiry date or keep links open-ended for external viewers.':
    'Compartilhe arquivos com URLs de preview, visualização e download baseadas em token, que funcionam sem cookies de sessão. Defina uma data de validade ou mantenha os links sem prazo para quem acessa de fora.',
  'Show who is online, on the same page, or typing in team chat. Presences sync status and metadata over Realtime so you can add collaboration cues to shared docs, dashboards, and support tools without building sockets.':
    'Mostre quem está online, na mesma página ou digitando no chat da equipe. Presences sincroniza status e metadados pelo Realtime, para você adicionar sinais de colaboração a documentos compartilhados, painéis e ferramentas de suporte sem criar sockets.',
  'Sites run on Appwrite Network with global CDN delivery, DDoS protection, Firewall, and TLS encryption. SSR workloads can execute closer to users at the edge while Auth, Databases, Storage, and other project services stay in your selected region.':
    'Os sites rodam na Appwrite Network, com entrega por CDN global, proteção contra DDoS, Firewall e criptografia TLS. As cargas de SSR podem ser executadas mais perto dos usuários, na edge, enquanto Autenticação, Bancos de dados, Armazenamento e outros serviços do projeto ficam na região que você escolheu.',
  'Sites supports popular frameworks including Next.js, Nuxt, SvelteKit, Astro, Vue, TanStack Start, Remix, Angular, React, and more. Static hosting works with any framework that outputs HTML assets; SSR is available for supported server-rendered stacks. See the frameworks page for build settings per preset.':
    'O Sites funciona com frameworks populares, como Next.js, Nuxt, SvelteKit, Astro, Vue, TanStack Start, Remix, Angular, React e outros. A hospedagem estática funciona com qualquer framework que gere HTML e assets; o SSR está disponível nas stacks compatíveis com renderização no servidor. Veja as configurações de build de cada predefinição na página de frameworks.',
  'Spend less time waiting on builds and more time shipping updates. Cached dependencies speed up repeat deploys, path filters help monorepos skip unnecessary rebuilds, and deployment retention automatically removes old inactive deployments to save storage. Tune build and runtime CPU and memory when compilation or SSR needs more headroom.':
    'Passe menos tempo esperando builds e mais tempo lançando atualizações. Dependências em cache aceleram deploys repetidos, filtros de caminho ajudam monorepos a pular rebuilds desnecessários e a retenção de deploys remove automaticamente os deploys inativos antigos para economizar armazenamento. Ajuste CPU e memória de build e de runtime quando a compilação ou o SSR precisar de mais folga.',
  'Start from official quick-starts or pick a template in the create wizard. Filter by framework and use case, connect GitHub or Origin, and deploy with build settings already tuned for Appwrite.':
    'Comece pelos guias oficiais de início rápido ou escolha um template no assistente de criação. Filtre por framework e caso de uso, conecte o GitHub ou o Origin e faça deploy com as configurações de build já ajustadas para o Appwrite.',
  'Start from the Console Templates tab with pre-built integrations for Stripe payments, OpenAI prompts, search sync, Discord bots, and more. Filter by use case or runtime and skip boilerplate when wiring new backend jobs.':
    'Comece pela aba Templates do Console, com integrações prontas para pagamentos com Stripe, prompts da OpenAI, sincronização de busca, bots do Discord e mais. Filtre por caso de uso ou runtime e pule o boilerplate ao criar novos jobs de backend.',
  'Static and SPA hosting serves pre-built assets at the edge with fast cold starts. SSR runs your framework on each request, which suits dynamic or user-specific pages and gives you runtime access to environment variables. Many frameworks support both modes in the same app.':
    'A hospedagem estática e de SPA serve assets já compilados na edge, com cold starts rápidos. O SSR executa o framework a cada requisição, o que combina com páginas dinâmicas ou específicas de cada usuário e dá acesso às variáveis de ambiente em tempo de execução. Muitos frameworks oferecem os dois modos no mesmo app.',
  'Storage is for binary files like images, videos, and PDFs. Databases store structured rows and fields. Most apps use both together: Storage for assets and Databases for metadata and relationships.':
    'O Armazenamento é para arquivos binários, como imagens, vídeos e PDFs. Os bancos de dados guardam linhas e campos estruturados. A maioria dos apps usa os dois juntos: armazenamento para os assets e bancos de dados para metadados e relacionamentos.',
  'Store and query structured data with TablesDB, native PostgreSQL, and MySQL. Permissions, relationships, vector search, and backups included.':
    'Armazene e consulte dados estruturados com TablesDB, PostgreSQL nativo e MySQL. Permissões, relacionamentos, busca vetorial e backups inclusos.',
  'Store, manage, and deliver files with Appwrite Storage. Built-in CDN, regional caching, S3-compatible access, compression, encryption, on-the-fly transforms, file tokens, and secure downloads.':
    'Armazene, gerencie e entregue arquivos com o Appwrite Storage. CDN integrada, cache regional, acesso compatível com S3, compressão, criptografia, transformações sob demanda, tokens de arquivo e downloads seguros.',
  'Switch the active deployment with zero downtime and no rebuild. Pick any previous ready deployment from Overview in the Console and promote it in one click when you need to recover fast.':
    'Troque o deploy ativo sem indisponibilidade e sem refazer o build. Escolha qualquer deploy pronto anterior na Visão geral do Console e promova-o com um clique quando precisar se recuperar rápido.',
  'Sync executions run over HTTP domains or the SDK with async set to false. Appwrite waits for your function and returns the response, with a 30 second hard limit. Async executions are queued for events, cron schedules, and SDK calls with async set to true. They run in the background and use your function timeout, up to 15 minutes.':
    'Execuções síncronas rodam por domínios HTTP ou pelo SDK com async definido como false. O Appwrite espera a função terminar e retorna a resposta, com limite fixo de 30 segundos. Execuções assíncronas entram na fila a partir de eventos, agendamentos cron e chamadas do SDK com async definido como true. Elas rodam em segundo plano e usam o tempo limite da função, até 15 minutos.',
  'TablesDB is fastest to integrate with Appwrite SDKs and permissions. Choose PostgreSQL when you need advanced SQL, extensions like pgvector, or an existing SQL toolchain.':
    'O TablesDB é o mais rápido de integrar com os SDKs e as permissões do Appwrite. Escolha PostgreSQL quando precisar de SQL avançado, de extensões como pgvector ou de um conjunto de ferramentas SQL que você já usa.',
  'Targets are the ways a user can be reached: email addresses, phone numbers, and push device tokens. Subscribe targets to a topic to broadcast the same message to every subscriber, or address specific users and targets when you need private, one-to-one delivery. Topics fit newsletters and announcements; sensitive content like chat should go to individual targets.':
    'Destinos são as formas de alcançar um usuário: endereços de e-mail, números de telefone e tokens de dispositivos push. Inscreva destinos em um tópico para enviar a mesma mensagem a todos os inscritos, ou envie para usuários e destinos específicos quando precisar de uma entrega privada, de um para um. Tópicos servem para newsletters e comunicados; conteúdo sensível, como chat, deve ir para destinos individuais.',
  'Track requests, bandwidth, builds, and compute over time with breakdowns by path, asset type, or region. Inspect individual requests with status, headers, and SSR console output in the same view.':
    'Acompanhe requisições, largura de banda, builds e computação ao longo do tempo, com detalhamento por caminho, tipo de asset ou região. Inspecione requisições individuais com status, cabeçalhos e saída de console do SSR na mesma tela.',
  'Turn on Magic URL, Email OTP, and Phone SMS from Auth settings. Ship secure sign-in without storing or resetting passwords.':
    'Ative Magic URL, Email OTP e SMS nas configurações da Autenticação. Ofereça login seguro sem armazenar nem redefinir senhas.',
  'Turn on bucket encryption from Settings so new uploads are stored encrypted at rest. If files are exposed, encrypted objects stay unreadable without your project keys.':
    'Ative a criptografia do bucket em Configurações para que os novos uploads sejam armazenados com criptografia em repouso. Se os arquivos forem expostos, os objetos criptografados continuam ilegíveis sem as chaves do projeto.',
  'Use Git for automatic builds on push, the Appwrite CLI in CI, or a manual tarball upload from the Console. Every path runs through the same build pipeline, logs, domains, and rollbacks.':
    'Use o Git para builds automáticos a cada push, a CLI do Appwrite no CI ou um upload manual de tarball pelo Console. Todos os caminhos usam o mesmo pipeline de build, os mesmos logs, domínios e rollbacks.',
  'Use the Appwrite CLI and Docker to run functions on localhost with hot reload. Test with production-style headers, impersonate users, and deploy when you are ready.':
    'Use a CLI do Appwrite e o Docker para executar funções em localhost com hot reload. Teste com cabeçalhos no padrão de produção, personifique usuários e faça deploy quando estiver tudo pronto.',
  'Use the preview endpoint to resize, crop, convert format, set quality, add borders, and rotate from a single upload. Pass gravity=auto and YuNet looks for a face first. If none is confident enough, U²-Net saliency returns a normalized (x, y) crop focus. Fixed gravity values still work.':
    'Use o endpoint de preview para redimensionar, recortar, converter o formato, definir a qualidade, adicionar bordas e girar a partir de um único upload. Passe gravity=auto e o YuNet procura primeiro um rosto. Se nenhum tiver confiança suficiente, a saliência do U²-Net retorna um foco de recorte (x, y) normalizado. Os valores fixos de gravity continuam funcionando.',
  'Use the preview endpoint to resize, crop, convert format, set quality, add borders, and rotate images on demand. No pre-processing pipeline or duplicate files.':
    'Use o endpoint de preview para redimensionar, recortar, converter o formato, definir a qualidade, adicionar bordas e girar imagens sob demanda. Sem pipeline de pré-processamento nem arquivos duplicados.',
  'Verify sessions from Next.js, Nuxt, SvelteKit, and other server-rendered apps. Issue session cookies from your backend with dedicated guides and tutorials.':
    'Verifique sessões em Next.js, Nuxt, SvelteKit e outros apps renderizados no servidor. Emita cookies de sessão no seu backend com guias e tutoriais dedicados.',
  'When you push to a branch other than your production branch, Appwrite builds a deployment but does not activate it on your primary domain. Instead, a preview URL is generated for org members to review. Pull requests can also receive preview links and optional PR comments unless silent mode is enabled.':
    'Quando você faz push para uma branch que não é a de produção, o Appwrite cria um deploy, mas não o ativa no domínio principal. Em vez disso, gera uma URL de preview para os membros da organização revisarem. Os pull requests também podem receber links de preview e comentários opcionais, a menos que o modo silencioso esteja ativado.',
  'Yes. Add multiple domain rules on a site: point one hostname to the active production deployment, map another to a specific Git branch for staging, or configure redirects. Branch and commit preview URLs are also generated automatically for Git deployments.':
    'Sim. Adicione várias regras de domínio a um site: aponte um hostname para o deploy de produção ativo, associe outro a uma branch específica do Git para staging ou configure redirecionamentos. As URLs de preview de branch e de commit também são geradas automaticamente nos deploys pelo Git.',
  'Yes. Appwrite Auth is API-first, so you keep full control of the UI in your app and call the Account SDK for sign-up, login, sessions, and MFA. Quick starts cover React, Next.js, Vue, SvelteKit, Flutter, and other platforms. For server-rendered apps, verify sessions on your backend and issue HTTP-only cookies using the SSR guides.':
    'Sim. O Appwrite Auth é API-first: você mantém o controle total da interface do seu app e chama o serviço Account do SDK para cadastro, login, sessões e MFA. Os guias de início rápido cobrem React, Next.js, Vue, SvelteKit, Flutter e outras plataformas. Em apps renderizados no servidor, verifique as sessões no backend e emita cookies HTTP-only seguindo os guias de SSR.',
  'Yes. Appwrite Storage exposes a project-scoped HTTPS endpoint with SigV4-compatible signing. Copy the endpoint, access key, and secret from the Connect tab in your project to attach buckets to rclone, Terraform, or other S3 tooling without rebuilding upload pipelines.':
    'Sim. O Appwrite Storage expõe um endpoint HTTPS por projeto com assinatura compatível com SigV4. Copie o endpoint, a access key e o secret na aba Conectar do projeto para usar os buckets com rclone, Terraform ou outras ferramentas S3 sem refazer os pipelines de upload.',
  'Yes. Appwrite supports OAuth 2.0 with 30+ providers, including GitHub, Google, Apple, Discord, and Microsoft. Enable providers in the Console under Auth > Social providers, add your OAuth credentials and redirect URI, then start the flow from the Account SDK. Each OAuth sign-in creates an identity linked to the user account, so one person can connect multiple providers without duplicate accounts.':
    'Sim. O Appwrite oferece OAuth 2.0 com mais de 30 provedores, incluindo GitHub, Google, Apple, Discord e Microsoft. Ative os provedores no Console em Autenticação > Provedores OAuth, adicione as credenciais OAuth e a URI de redirecionamento e inicie o fluxo pelo serviço Account do SDK. Cada login com OAuth cria uma identidade vinculada à conta do usuário, então a mesma pessoa pode conectar vários provedores sem contas duplicadas.',
  'Yes. Browse templates from Sites > Templates in the Console and filter by framework or use case. The create wizard walks you through GitHub or Origin setup, production branch, environment variables, and domain configuration. Official quick-starts cover Next.js, Nuxt, SvelteKit, Astro, Vue, TanStack Start, and more.':
    'Sim. Veja os templates em Sites > Templates no Console e filtre por framework ou caso de uso. O assistente de criação guia você pela configuração do GitHub ou do Origin, da branch de produção, das variáveis de ambiente e do domínio. Os guias oficiais de início rápido cobrem Next.js, Nuxt, SvelteKit, Astro, Vue, TanStack Start e outros.',
  'Yes. Buckets and files have no permissions by default, so access is denied until you grant read, create, update, or delete to users, teams, or roles. Enable file security on a bucket to set per-file permissions on top of bucket defaults.':
    'Sim. Buckets e arquivos não têm permissões por padrão, então o acesso é negado até você conceder leitura, criação, atualização ou exclusão a usuários, equipes ou papéis. Ative a segurança de arquivos em um bucket para definir permissões por arquivo além dos padrões do bucket.',
  'Yes. Compose email, SMS, and push from the Console Messages tab or call createEmail, createSms, and createPush from the Server SDK. Send immediately, save as a draft, or pass scheduledAt for later delivery. Every message appears in the Messages tab with status (draft, scheduled, processing, failed, or success) and delivery timestamps.':
    'Sim. Escreva e-mails, SMS e notificações push na aba Mensagens do Console ou chame createEmail, createSms e createPush pelo SDK de servidor. Envie na hora, salve como rascunho ou passe scheduledAt para entregar depois. Cada mensagem aparece na aba Mensagens com o status (rascunho, agendada, em processamento, com falha ou concluída) e os horários de entrega.',
  'Yes. Enable gzip or zstd compression per bucket from Settings. Compression applies to new uploads and helps reduce storage and bandwidth costs. Files larger than 20 MB skip compression even when enabled.':
    'Sim. Ative a compressão gzip ou zstd por bucket em Configurações. A compressão vale para novos uploads e ajuda a reduzir os custos de armazenamento e largura de banda. Arquivos com mais de 20 MB não são comprimidos, mesmo com a opção ativada.',
  'Yes. Every function gets a generated domain and you can add custom domains on Appwrite Cloud. Pass x-appwrite-user-jwt to authenticate users and respect Auth permissions inside your function.':
    'Sim. Cada função ganha um domínio gerado, e você pode adicionar domínios personalizados no Appwrite Cloud. Envie x-appwrite-user-jwt para autenticar usuários e respeitar as permissões da autenticação dentro da função.',
  'Yes. Functions receive an ephemeral API key and run with project context. Configure scopes in Settings, then call Databases, Storage, Messaging, Auth, and other APIs from server SDKs inside your handler.':
    'Sim. As funções recebem uma chave de API efêmera e rodam com o contexto do projeto. Configure os escopos em Configurações e chame Bancos de dados, Armazenamento, Mensagens, Autenticação e outras APIs pelos SDKs de servidor no seu handler.',
  "Yes. Import users through the Console or the Users API with the Server SDK. For email and password accounts, create users with plain-text passwords or import existing password hashes when your provider uses a supported algorithm: Argon2, bcrypt, scrypt, scrypt-modified (Firebase), SHA, MD5, or PHPass. New passwords are stored with Argon2. Hashes imported from other algorithms are upgraded to Argon2 after the user's first successful sign-in.":
    'Sim. Importe usuários pelo Console ou pela API de usuários com o SDK de servidor. Para contas com e-mail e senha, crie os usuários com senhas em texto puro ou importe os hashes de senha existentes quando o seu provedor usar um algoritmo compatível: Argon2, bcrypt, scrypt, scrypt-modified (Firebase), SHA, MD5 ou PHPass. Senhas novas são armazenadas com Argon2. Hashes importados de outros algoritmos passam para Argon2 depois do primeiro login bem-sucedido do usuário.',
  'Yes. Purchase domains from your organization Domains tab and manage records with Appwrite DNS in the same Console. Connect the domain to a site for automatic TLS, or use the generated .appwrite.network URL while you set up DNS. Apex domains can delegate to Appwrite nameservers; subdomains use CNAME records. Sites traffic is delivered through Appwrite Network with CDN, DDoS protection, and Firewall.':
    'Sim. Compre domínios na aba Domínios da organização e gerencie os registros com o Appwrite DNS no mesmo Console. Conecte o domínio a um site para ter TLS automático ou use a URL .appwrite.network gerada enquanto configura o DNS. Domínios apex podem ser delegados aos nameservers do Appwrite; subdomínios usam registros CNAME. O tráfego dos sites passa pela Appwrite Network, com CDN, proteção contra DDoS e Firewall.',
  'Yes. Push deployments with the Appwrite CLI from CI or your machine, or upload a .tar.gz archive from the Console for manual deploys. Git remains the recommended path for automatic builds on push and branch previews, but every deploy method uses the same build pipeline and settings.':
    'Sim. Envie deploys com a CLI do Appwrite pelo CI ou da sua máquina, ou faça upload de um arquivo .tar.gz pelo Console para deploys manuais. O Git continua sendo o caminho recomendado para builds automáticos a cada push e previews de branch, mas todos os métodos de deploy usam o mesmo pipeline de build e as mesmas configurações.',
  'Yes. Request transformations through the preview endpoint to resize, crop, convert format, and adjust quality on the fly. Keep one original upload and let Appwrite generate variants on demand.':
    'Sim. Use o endpoint de preview para redimensionar, recortar, converter o formato e ajustar a qualidade no momento da requisição. Guarde um único upload original e deixe o Appwrite gerar as variantes sob demanda.',
  'Yes. Row and table permissions can reference users, teams, and roles from Appwrite Auth.':
    'Sim. As permissões de linhas e tabelas podem referenciar usuários, equipes e papéis do Appwrite Auth.',
  'Yes. Sites deploy in the same project as Auth, Databases, Storage, Functions, and Messaging. Use environment variables for API keys and endpoints, then call Appwrite SDKs from your frontend or SSR routes without managing separate infrastructure.':
    'Sim. Os sites ficam no mesmo projeto que Autenticação, Bancos de dados, Armazenamento, Funções e Mensagens. Use variáveis de ambiente para chaves de API e endpoints e chame os SDKs do Appwrite no frontend ou nas rotas SSR, sem gerenciar uma infraestrutura separada.',
  'Yes. Storage files and transformed previews are served through Appwrite CDN with 120+ edge locations. Transformed images are cached in your project region, so repeat requests skip re-processing before reaching the edge.':
    'Sim. Os arquivos e os previews transformados são servidos pela CDN do Appwrite, com mais de 120 pontos de presença. As imagens transformadas ficam em cache na região do projeto, então requisições repetidas dispensam novo processamento antes de chegar à edge.',
  'Yes. Storage supports chunked uploads for large files through the SDKs and Console. Configure maximum file size per bucket and use resumable uploads when transferring big assets.':
    'Sim. O Armazenamento aceita uploads em partes para arquivos grandes pelos SDKs e pelo Console. Configure o tamanho máximo de arquivo por bucket e use uploads retomáveis ao transferir assets pesados.',
  'Yes. The Appwrite CLI runs your function in Docker on localhost with hot reload, the same runtime image as production, and optional user impersonation for Auth-aware testing.':
    'Sim. A CLI do Appwrite executa sua função no Docker em localhost com hot reload, a mesma imagem de runtime da produção e personificação de usuário opcional para testes com autenticação.',
  'Yes. Turn on encryption per bucket from Settings so new files are stored encrypted at rest. If files are leaked, encrypted objects cannot be read without your keys.':
    'Sim. Ative a criptografia por bucket em Configurações para que os novos arquivos sejam armazenados com criptografia em repouso. Se os arquivos vazarem, os objetos criptografados não podem ser lidos sem as suas chaves.',
  'Yes. Usage charts show requests, bandwidth, builds, and compute over selectable ranges, with breakdowns to see where traffic comes from. The Logs tab records every request with status code, method, path, and duration. Open a log entry for request and response headers. For SSR sites, console.log and console.error output appears in response logs.':
    'Sim. Os gráficos de uso mostram requisições, largura de banda, builds e computação no período que você escolher, com detalhamentos para ver de onde vem o tráfego. A aba Logs registra cada requisição com código de status, método, caminho e duração. Abra um registro para ver os cabeçalhos de requisição e resposta. Em sites SSR, a saída de console.log e console.error aparece nos logs de resposta.',
  'Yes. Use the Server SDK from Functions, your API server, or any trusted backend with a project API key. This is the standard pattern for transactional flows such as OTP verification, password reset, order receipts, and inventory alerts triggered by platform events or custom logic.':
    'Sim. Use o SDK de servidor em funções, no seu servidor de API ou em qualquer backend confiável com uma chave de API do projeto. Esse é o padrão para fluxos transacionais, como verificação por OTP, redefinição de senha, recibos de pedidos e alertas de estoque disparados por eventos da plataforma ou por lógica própria.',
  '2 filters': '2 filtros',
  '3 rules': '3 regras',
  'Add read replicas on dedicated databases to absorb query load and improve failover resilience. Enable high availability when replica count is greater than zero, then tune sync mode and failover from Replication settings.':
    'Adicione réplicas de leitura aos bancos de dados dedicados para absorver a carga de consultas e melhorar a resiliência em caso de falha. Ative a alta disponibilidade com pelo menos uma réplica e ajuste o modo de sincronização e o failover nas configurações de Replicação.',
  'Appwrite Databases include five engines in two categories. Appwrite DBs are TablesDB for relational-style tables and columns, DocumentsDB for flexible JSON documents, and VectorsDB for embeddings and similarity search. Native DBs are managed PostgreSQL and MySQL for teams that need full SQL compatibility, extensions, and portable schemas.':
    'O Appwrite Databases inclui cinco mecanismos em duas categorias. Os bancos do Appwrite são o TablesDB, para tabelas e colunas no estilo relacional, o DocumentsDB, para documentos JSON flexíveis, e o VectorsDB, para embeddings e busca por similaridade. Os bancos nativos são PostgreSQL e MySQL gerenciados, para equipes que precisam de compatibilidade total com SQL, extensões e schemas portáveis.',
  'Appwrite DBs': 'Bancos do Appwrite',
  'Appwrite DBs cover tables, documents, and vectors. Native DBs bring managed PostgreSQL and MySQL when you need full SQL control. Pick the model that matches your data, then operate every engine from the same Console and project.':
    'Os bancos do Appwrite cobrem tabelas, documentos e vetores. Os bancos nativos trazem PostgreSQL e MySQL gerenciados para quando você precisa de controle total do SQL. Escolha o modelo que combina com seus dados e opere todos os mecanismos no mesmo Console e no mesmo projeto.',
  'Appwrite still supports legacy Collections APIs alongside TablesDB and DocumentsDB. Docs cover migration paths, compatibility notes, and how to move schemas and documents without disrupting clients.':
    'O Appwrite ainda oferece suporte às APIs legadas de Collections, ao lado do TablesDB e do DocumentsDB. A documentação cobre caminhos de migração, notas de compatibilidade e como mover schemas e documentos sem interromper os apps clientes.',
  'Are backups and PITR included?': 'Backups e PITR estão inclusos?',
  'Auth linked': 'Vinculado à autenticação',
  'Automate encrypted hot backups with policies, or create a manual backup when you need a snapshot now. Enable PITR on dedicated databases to restore to a specific moment after accidental deletes, failed migrations, or bad writes.':
    'Automatize hot backups criptografados com políticas ou faça um backup manual quando precisar de um snapshot na hora. Ative o PITR em bancos de dados dedicados para restaurar os dados para um momento específico depois de exclusões acidentais, migrações com falha ou gravações incorretas.',
  'Backups and point-in-time recovery': 'Backups e recuperação pontual (PITR)',
  'Backups docs': 'Documentação de backups',
  'Can I query, relate, and bulk-update data from the SDKs?':
    'Posso consultar, relacionar e atualizar dados em massa pelos SDKs?',
  'Choose how this database is provisioned.':
    'Escolha como este banco de dados é provisionado.',
  'Choose TablesDB, DocumentsDB, or VectorsDB when you want Appwrite SDKs, Console workflows, and Auth-aware permissions out of the box. Choose PostgreSQL or MySQL when you need advanced SQL, existing ORM tooling, extensions such as pgvector, or to run schemas you already operate elsewhere.':
    'Escolha TablesDB, DocumentsDB ou VectorsDB quando quiser SDKs do Appwrite, fluxos no Console e permissões integradas à autenticação, tudo pronto para usar. Escolha PostgreSQL ou MySQL quando precisar de SQL avançado, das ferramentas de ORM que já usa, de extensões como pgvector ou de rodar schemas que você já opera em outro lugar.',
  'Commit multi-step writes atomically.':
    'Faça commit de gravações em várias etapas de forma atômica.',
  'Connect with standard SQL clients, ORMs, and the in-console query editor. Keep portable schemas, use the extensions your stack needs, and manage roles, connections, and backups alongside your Appwrite project.':
    'Conecte-se com clientes SQL padrão, ORMs e o editor de consultas do Console. Mantenha schemas portáveis, use as extensões de que sua stack precisa e gerencie papéis, conexões e backups junto com o projeto do Appwrite.',
  'Connections, schemas, and backups': 'Conexão, schema e backup',
  'Create a database, choose your engine and compute model, and query your first data in minutes.':
    'Crie um banco de dados, escolha o mecanismo e o modelo de computação e consulte seus primeiros dados em minutos.',
  'Databases docs': 'Documentação de bancos de dados',
  'Does Appwrite offer managed PostgreSQL?':
    'O Appwrite oferece PostgreSQL gerenciado?',
  'Managed PostgreSQL and databases for every model':
    'PostgreSQL gerenciado e um banco para cada modelo de dados',
  'Managed PostgreSQL and MySQL': 'PostgreSQL e MySQL gerenciados',
  'App databases: PostgreSQL, MySQL, tables, and vectors':
    'Bancos de dados para apps: PostgreSQL, MySQL, tabelas e vetores',
  'Five database models in one project: TablesDB, DocumentsDB, and VectorsDB, plus managed PostgreSQL and MySQL. Serverless or dedicated compute, backups, replicas, and PITR.':
    'Cinco modelos de banco de dados em um projeto: TablesDB, DocumentsDB e VectorsDB, mais PostgreSQL e MySQL gerenciados. Computação serverless ou dedicada, backups, réplicas e PITR.',
  'PostgreSQL docs': 'Documentação de PostgreSQL',
  'PostgreSQL quick start': 'Início rápido do PostgreSQL',
  'Hosted PostgreSQL and MySQL with standard clients and the in-console SQL editor. Use pgvector, PostGIS, portable schemas, and the ORMs you already run.':
    'PostgreSQL e MySQL hospedados, com clientes padrão e o editor SQL do Console. Use pgvector, PostGIS, schemas portáveis e os ORMs com que você já trabalha.',
  'Run managed PostgreSQL next to tables, documents, and vectors. Connect with Prisma or psql, install pgvector, and scale dedicated compute with backups, replicas, and PITR.':
    'Rode PostgreSQL gerenciado ao lado de tabelas, documentos e vetores. Conecte-se com Prisma ou psql, instale o pgvector e escale a computação dedicada com backups, réplicas e PITR.',
  'Yes. Native PostgreSQL databases are dedicated, managed PostgreSQL instances in your project region. You connect with psql, Prisma, Drizzle, or any PostgreSQL driver over TLS. Appwrite provisions compute, backups, replicas, a connection pooler, and point-in-time recovery. PostgreSQL 19 is the default, with 17 and 18 also supported.':
    'Sim. Os bancos de dados PostgreSQL nativos são instâncias dedicadas e gerenciadas de PostgreSQL na região do projeto. Você se conecta com psql, Prisma, Drizzle ou qualquer driver PostgreSQL via TLS. O Appwrite provisiona computação, backups, réplicas, um pooler de conexões e recuperação pontual (PITR). O PostgreSQL 19 é o padrão, e as versões 17 e 18 também estão disponíveis.',
  'Do Appwrite DBs integrate with Auth permissions?':
    'Os bancos do Appwrite se integram às permissões da autenticação?',
  'Embeddings and similarity search for semantic retrieval and AI features.':
    'Embeddings e busca por similaridade para recuperação semântica e recursos de IA.',
  'Extensions, roles, SQL editor': 'Extensões e SQL',
  'Familiar MySQL compatibility for common relational apps and migrations.':
    'A compatibilidade com MySQL que você já conhece, para apps relacionais comuns e migrações.',
  'Filter, order, and paginate from the SDKs and Console. Model related data with relationships, run multi-step writes in transactions, and use bulk operations when you need to update many rows or documents at once.':
    'Filtre, ordene e pagine pelos SDKs e pelo Console. Modele dados relacionados com relacionamentos, execute gravações em várias etapas dentro de transações e use operações em massa quando precisar atualizar muitas linhas ou documentos de uma vez.',
  'Five engines, two categories': 'Cinco mecanismos, duas categorias',
  'Five engines for tables, documents, vectors, and native SQL':
    'Cinco mecanismos para tabelas, documentos, vetores e SQL nativo',
  'Flexible JSON documents with filters and full-text search for evolving schemas.':
    'Documentos JSON flexíveis com filtros e busca full-text para schemas em evolução.',
  'Full SQL, extensions, and portable schemas for relational workloads and existing tooling.':
    'SQL completo, extensões e schemas portáveis para cargas relacionais e as ferramentas que você já usa.',
  'HA enabled': 'HA ativada',
  'Hot backups with zero downtime and fast recovery.':
    'Hot backups sem indisponibilidade e com recuperação rápida.',
  'How do replication and high availability work?':
    'Como funcionam a replicação e a alta disponibilidade?',
  'Ideal for prototypes': 'Ideal para protótipos',
  'Instant provisioning': 'Provisionamento instantâneo',
  'Isolated compute with replicas, HA, and PITR.':
    'Computação isolada com réplicas, HA e PITR.',
  'Isolated resources': 'Recursos isolados',
  'Legacy documents': 'Documentos legados',
  'Link related tables without custom joins.':
    'Vincule tabelas relacionadas sem escrever joins.',
  'Native DBs': 'Bancos nativos',
  'Native SQL for PostgreSQL and MySQL': 'SQL nativo para PostgreSQL e MySQL',
  'On dedicated databases you can add read replicas to scale query traffic and improve failover resilience. High availability is enabled when replica count is greater than zero. Configure sync mode and failover from the Console Replication settings for supported engines.':
    'Em bancos de dados dedicados, você pode adicionar réplicas de leitura para escalar o tráfego de consultas e melhorar a resiliência em caso de falha. A alta disponibilidade fica ativa quando há pelo menos uma réplica. Configure o modo de sincronização e o failover nas configurações de Replicação do Console, nos mecanismos compatíveis.',
  'Permissions wired to Auth': 'Permissões integradas à autenticação',
  'Pick the engine that fits your workload, then scale it the same way. Appwrite Databases cover structured tables, documents, vectors, and native SQL, with serverless or dedicated compute, replication, backups, and point-in-time recovery.':
    'Escolha o mecanismo certo para a sua carga de trabalho e escale sempre do mesmo jeito. O Appwrite Databases cobre tabelas estruturadas, documentos, vetores e SQL nativo, com computação serverless ou dedicada, replicação, backups e recuperação pontual (PITR).',
  'Queries docs': 'Documentação de consultas',
  'Queries, relationships, and transactions':
    'Consultas, relacionamentos e transações',
  'Read replicas & HA': 'Réplicas de leitura e HA',
  'Relational-style tables, columns, and indexes for structured data and complex queries.':
    'Tabelas, colunas e índices no estilo relacional para dados estruturados e consultas complexas.',
  Relationships: 'Relacionamentos',
  'Replication and high availability': 'Replicação e alta disponibilidade',
  'Restore to a specific moment beyond the latest backup.':
    'Restaure para um momento específico posterior ao último backup.',
  'Row-level permissions': 'Permissões por linha',
  'Scale query traffic and improve failover resilience.':
    'Escale o tráfego de consultas e melhore a resiliência em caso de falha.',
  'Scope access with Auth users, teams, and roles.':
    'Restrinja o acesso com usuários, equipes e papéis da autenticação.',
  'Scope TablesDB and DocumentsDB access with users, teams, and roles from Appwrite Auth. Set rules at the table, collection, row, or document level so each tenant only sees their data.':
    'Restrinja o acesso ao TablesDB e ao DocumentsDB com usuários, equipes e papéis do Appwrite Auth. Defina regras por tabela, coleção, linha ou documento para que cada cliente veja apenas os próprios dados.',
  'Serverless databases run on a shared pool and are the fastest way to start. Billing is usage-based: there is no fixed compute fee, and you pay for storage plus reads and writes against your plan quota (then overage). Dedicated databases provision isolated compute for predictable performance, higher connection limits, and production options such as read replicas, high availability, and point-in-time recovery. Billing is a fixed monthly compute tier per database (from {price}/mo), with reads and writes included in the tier. HA replicas and PITR are optional add-ons, and extra storage or bandwidth is billed as overage. You pick a specification when you create the database and can upgrade later.':
    'Os bancos de dados serverless rodam em um pool compartilhado e são o jeito mais rápido de começar. A cobrança é por uso: não há taxa fixa de computação, e você paga pelo armazenamento e pelas leituras e gravações, que consomem a cota do plano e, acima dela, são cobradas como excedente. Os bancos de dados dedicados provisionam computação isolada para ter desempenho previsível, limites de conexões mais altos e opções de produção, como réplicas de leitura, alta disponibilidade e recuperação pontual (PITR). A cobrança é um valor mensal fixo por banco de dados, conforme o nível de computação (a partir de {price}/mês), com leituras e gravações inclusas no nível. Réplicas de HA e PITR são complementos opcionais, e armazenamento ou largura de banda extra é cobrado como excedente. Você escolhe uma especificação ao criar o banco de dados e pode fazer upgrade depois.',
  'Serverless or dedicated compute': 'Computação serverless ou dedicada',
  'Shared compute pool': 'Pool de computação compartilhado',
  'Shared pool. Fast to create, no capacity planning.':
    'Pool compartilhado. Rápido de criar, sem planejamento de capacidade.',
  'Start on a shared serverless pool when you want speed and simplicity. Move to dedicated specifications when you need isolated resources, higher connection limits, and production options like replicas and PITR. Choose at create time or upgrade later.':
    'Comece em um pool serverless compartilhado quando quiser velocidade e simplicidade. Passe para especificações dedicadas quando precisar de recursos isolados, limites de conexões mais altos e opções de produção, como réplicas e PITR. Escolha na criação ou faça upgrade depois.',
  'Store and query data with TablesDB, DocumentsDB, VectorsDB, PostgreSQL, and MySQL. Choose serverless or dedicated, with replication, backups, and PITR.':
    'Armazene e consulte dados com TablesDB, DocumentsDB, VectorsDB, PostgreSQL e MySQL. Escolha serverless ou dedicado, com replicação, backups e PITR.',
  Transactions: 'Transações',
  'What database engines does Appwrite offer?':
    'Quais mecanismos de banco de dados o Appwrite oferece?',
  'What is the difference between serverless and dedicated databases?':
    'Qual é a diferença entre bancos de dados serverless e dedicados?',
  'When should I use Appwrite DBs vs native PostgreSQL or MySQL?':
    'Quando usar os bancos do Appwrite e quando usar PostgreSQL ou MySQL nativo?',
  'Yes on Appwrite Cloud for supported plans and engines. Create automated backup policies or run manual backups from the Backups tab. Point-in-time recovery (PITR) on dedicated databases lets you restore to a specific moment beyond the latest scheduled backup, which helps after accidental deletes, failed migrations, or bad writes.':
    'Sim, no Appwrite Cloud, nos planos e nos mecanismos compatíveis. Crie políticas de backup automático ou faça backups manuais na aba Backups. A recuperação pontual (PITR) em bancos de dados dedicados permite restaurar para um momento específico posterior ao último backup agendado, o que ajuda depois de exclusões acidentais, migrações com falha ou gravações incorretas.',
  'Yes. Appwrite DBs support filters, ordering, pagination, relationships, transactions, bulk operations, and geo queries through the SDKs and Console. Native PostgreSQL and MySQL databases support full SQL from the in-console editor and your existing SQL clients.':
    'Sim. Os bancos do Appwrite oferecem filtros, ordenação, paginação, relacionamentos, transações, operações em massa e consultas geográficas pelos SDKs e pelo Console. Os bancos de dados PostgreSQL e MySQL nativos aceitam SQL completo no editor do Console e nos clientes SQL que você já usa.',
  'Yes. TablesDB and DocumentsDB permissions can reference users, teams, and roles from Appwrite Auth at the table, collection, row, and document level. Scope data per customer or workspace without building custom access control.':
    'Sim. As permissões do TablesDB e do DocumentsDB podem referenciar usuários, equipes e papéis do Appwrite Auth por tabela, coleção, linha e documento. Restrinja os dados por cliente ou workspace sem criar um controle de acesso próprio.',
  'Accepts writes and serves as the source of truth for replicas.':
    'Recebe as gravações e é a fonte da verdade para as réplicas.',
  'Active Record and Data Mapper patterns for TypeScript.':
    'Padrões Active Record e Data Mapper para TypeScript.',
  'Connect with standard SQL clients and the in-console query editor. Keep portable schemas, use the extensions your stack needs, and manage roles, connections, and backups alongside your Appwrite project.':
    'Conecte-se com clientes SQL padrão e o editor de consultas do Console. Mantenha schemas portáveis, use as extensões de que sua stack precisa e gerencie papéis, conexões e backups junto com o projeto do Appwrite.',
  'Dedicated databases run behind a connection pooler with a primary for writes and read replicas for query scale and failover. Choose asynchronous, synchronous, or quorum sync mode, then promote a replica when you need to move write traffic.':
    'Os bancos de dados dedicados rodam atrás de um pooler de conexões, com uma instância primária para gravações e réplicas de leitura para escalar consultas e fazer failover. Escolha o modo de sincronização assíncrono, síncrono ou por quórum e promova uma réplica quando precisar mover o tráfego de gravação.',
  'Lightweight TypeScript ORM with SQL-like query builder.':
    'ORM leve para TypeScript com query builder no estilo SQL.',
  'Official PostgreSQL CLI for ad-hoc SQL and schema exploration.':
    'CLI oficial do PostgreSQL para SQL ad hoc e exploração de schemas.',
  'On serverless databases, replication and high availability are abstracted and managed by the platform, so you do not configure replicas or sync mode yourself. On dedicated databases, traffic can enter through a connection pooler such as PgDog or ProxySQL. A primary instance accepts reads and writes, and read replicas scale query traffic and improve failover resilience. High availability is enabled when replica count is greater than zero. Choose asynchronous, synchronous, or quorum sync mode, and promote a replica from the Console when you need to move write traffic.':
    'Nos bancos de dados serverless, a replicação e a alta disponibilidade são abstraídas e gerenciadas pela plataforma, então você não configura réplicas nem modo de sincronização. Nos dedicados, o tráfego pode entrar por um pooler de conexões, como PgDog ou ProxySQL. Uma instância primária recebe leituras e gravações, e as réplicas de leitura escalam o tráfego de consultas e melhoram a resiliência em caso de falha. A alta disponibilidade fica ativa quando há pelo menos uma réplica. Escolha o modo de sincronização assíncrono, síncrono ou por quórum e promova uma réplica pelo Console quando precisar mover o tráfego de gravação.',
  'Promise-based ORM for Node.js with multi-dialect support.':
    'ORM baseado em promises para Node.js, compatível com vários dialetos.',
  'Proxy, primary, and read replicas for high availability.':
    'Proxy, instância primária e réplicas de leitura para alta disponibilidade.',
  'Python SQL toolkit and ORM for expressive queries.':
    'Toolkit SQL e ORM para Python, com consultas expressivas.',
  'Routes client connections and pools traffic to the cluster.':
    'Roteia as conexões dos clientes e agrupa o tráfego para o cluster.',
  'Scale query traffic and stand ready for failover promotion.':
    'Escalam o tráfego de consultas e ficam prontas para promoção em um failover.',
  'Type-safe schema and client for Node.js and TypeScript.':
    'Schema e cliente com segurança de tipos para Node.js e TypeScript.',
  'Use the same connection strings with Prisma, Drizzle, Sequelize, TypeORM, SQLAlchemy, psql, and the rest of your SQL toolchain. Copy ready-made snippets from the Console Connect tab and keep shipping with the stack your team already knows.':
    'Use as mesmas strings de conexão com Prisma, Drizzle, Sequelize, TypeORM, SQLAlchemy, psql e o restante das suas ferramentas SQL. Copie snippets prontos na aba Conectar do Console e siga entregando com a stack que sua equipe já conhece.',
  'Works with your ORM and toolstack':
    'Funciona com seu ORM e suas ferramentas',
  '24h ago': 'há 24 h',
  'A specific Function execution endpoint.':
    'O endpoint de execução de uma função específica.',
  'A specific Site deployment hostname.':
    'O hostname de deploy de um site específico.',
  'Actions docs': 'Documentação de ações',
  'All conditions must match (AND).':
    'Todas as condições devem ser atendidas (AND).',
  'Allow the request and skip later Firewall rules.':
    'Permite a requisição e pula as próximas regras do Firewall.',
  'Apply policies to the project API, a specific Function, or a specific Site. Keep production APIs locked down while preview sites and health checks stay reachable.':
    'Aplique políticas à API do projeto, a uma função específica ou a um site específico. Mantenha as APIs de produção protegidas enquanto sites de preview e health checks continuam acessíveis.',
  'Can I preview impact before enabling a rule?':
    'Posso ver o impacto antes de ativar uma regra?',
  'Choose where the rule evaluates matching traffic.':
    'Escolha onde a regra avalia o tráfego correspondente.',
  'Conditions docs': 'Documentação de condições',
  'Control traffic before it reaches your app':
    'Controle o tráfego antes que ele chegue ao seu app',
  'Create your first deny, bypass, rate limit, or redirect rule from the Console and preview impact before you enable it.':
    'Crie no Console sua primeira regra para negar, liberar, limitar ou redirecionar tráfego e veja o impacto antes de ativá-la.',
  'Define project rules that match requests by IP, path, method, country, or user agent, then deny, bypass, rate limit, or redirect them before they hit your API, Functions, or Sites.':
    'Defina regras do projeto que identificam requisições por IP, caminho, método, país ou user agent e negue, libere, limite ou redirecione o tráfego antes que ele chegue à sua API, às funções ou aos sites.',
  'Deny account mutations': 'Negar alterações de conta',
  'Each matching rule applies one action: Deny returns 403, Bypass allows the request and skips later rules, Rate limit throttles per client IP with a 429 when over quota, and Redirect sends clients to another location with a 3xx status. There is no separate Allow action. Use Bypass to allowlist traffic that should skip later deny or rate limit rules.':
    'Cada regra correspondente aplica uma ação: Negar retorna 403, Liberar permite a requisição e pula as próximas regras, Limite de requisições restringe por IP do cliente e responde 429 quando a cota é excedida, e Redirecionar envia os clientes a outro endereço com um status 3xx. Não existe uma ação Permitir separada. Use Liberar para o tráfego confiável que deve pular as próximas regras de negação ou de limite.',
  'Every rule applies one action when conditions match. Deny abusive traffic with 403, bypass trusted clients past later rules, throttle per IP with rate limits, or redirect to maintenance and migration URLs.':
    'Cada regra aplica uma ação quando as condições são atendidas. Negue tráfego abusivo com 403, libere clientes confiáveis das próximas regras, limite as requisições por IP ou redirecione para URLs de manutenção e migração.',
  'Every rule needs at least one condition. All conditions on a rule must match (AND). Conditions can filter on IP, request path, HTTP method, country, or user agent. Rules evaluate by priority (lower numbers first). The first matching enabled rule decides the outcome and stops evaluation.':
    'Toda regra precisa de pelo menos uma condição. Todas as condições de uma regra devem ser atendidas (AND). As condições podem filtrar por IP, caminho da requisição, método HTTP, país ou user agent. As regras são avaliadas por prioridade (números menores primeiro). A primeira regra ativa correspondente decide o resultado e encerra a avaliação.',
  'Filter by IP address, request path, HTTP method, country, or user agent. Combine conditions with AND so a rule only fires when every filter matches.':
    'Filtre por endereço IP, caminho da requisição, método HTTP, país ou user agent. Combine condições com AND para que a regra só dispare quando todos os filtros corresponderem.',
  'First match': 'Correspondeu',
  'Firewall is available on Appwrite Cloud. Rule limits depend on your organization plan. Disabled rules still count toward plan limits but are not evaluated.':
    'O Firewall está disponível no Appwrite Cloud. O limite de regras depende do plano da organização. Regras desativadas ainda contam para o limite do plano, mas não são avaliadas.',
  'Firewall overview': 'Visão geral do Firewall',
  'Firewall rules run on Appwrite Cloud before traffic reaches your project resources. Scope a rule to the project API, a specific Function, or a specific Site. Console traffic is never blocked, so you can keep managing rules even when deny or rate limit policies are active.':
    'As regras do Firewall são executadas no Appwrite Cloud antes que o tráfego chegue aos recursos do projeto. Defina o escopo da regra: a API do projeto, uma função específica ou um site específico. O tráfego do Console nunca é bloqueado, então você continua gerenciando as regras mesmo com políticas de negação ou de limite ativas.',
  'Functions and Sites scopes': 'Escopos de funções e sites',
  'How do conditions and priority work together?':
    'Como condições e prioridade funcionam juntas?',
  'Impact preview docs': 'Documentação da prévia de impacto',
  'Is Firewall available on every plan?':
    'O Firewall está disponível em todos os planos?',
  'Lower numbers evaluate first. The first match stops the chain.':
    'Números menores são avaliados primeiro. A primeira correspondência encerra a cadeia.',
  Matched: 'Correspondentes',
  'Matched requests over time': 'Requisições correspondentes ao longo do tempo',
  'Monitor denied, limited, and redirected traffic':
    'Monitore o tráfego negado, limitado e redirecionado',
  'Monitor docs': 'Documentação de monitoramento',
  Now: 'Agora',
  'Office IP allowlist': 'IPs permitidos do escritório',
  'One action per matching rule. Evaluation stops at the first match.':
    'Uma ação por regra correspondente. A avaliação para na primeira correspondência.',
  'Path starts with /v1/account': 'Caminho começa com /v1/account',
  'Plan limits': 'Limites do plano',
  'Preview impact before you enable': 'Veja o impacto antes de ativar',
  'Priority decides the first match':
    'A prioridade define a primeira correspondência',
  'Priority docs': 'Documentação de prioridade',
  'Project REST and GraphQL endpoints.': 'Endpoints REST e GraphQL do projeto.',
  'Protect project APIs, Functions, and Sites with Appwrite Firewall. Create rules to deny, bypass, rate limit, or redirect matching traffic from the Console.':
    'Proteja APIs, funções e sites do projeto com o Appwrite Firewall. Crie no Console regras para negar, liberar, limitar ou redirecionar o tráfego correspondente.',
  'Rate limit public API': 'Limitar API pública',
  'Resource scope': 'Escopo do recurso',
  'Resource scopes': 'Escopos de recursos',
  'Rule actions': 'Ações de regras',
  'Rule priority': 'Prioridade das regras',
  'Scope rules to API, Functions, or Sites':
    'Aplique regras à API, às funções ou aos sites',
  'Scopes docs': 'Documentação de escopos',
  'Send matching clients to another location with a 3xx status.':
    'Envia os clientes correspondentes a outro endereço com um status 3xx.',
  'Start protecting with Firewall': 'Comece a se proteger com o Firewall',
  'The Firewall page chart summarizes Passed request volume alongside Denied, Rate limited, Redirected, and Challenged series for the selected date range. Bypass matches and under-quota rate limit matches allow traffic without publishing a Firewall outcome metric. Use the overview with your rules list to verify policies after enablement.':
    'O gráfico da página do Firewall resume o volume de requisições Permitidas ao lado das séries Negadas, Limitadas, Redirecionadas e Com desafio no período selecionado. Correspondências de Liberar e de Limite de requisições abaixo da cota deixam o tráfego passar sem publicar uma métrica de resultado do Firewall. Use a visão geral junto com a lista de regras para verificar as políticas depois de ativá-las.',
  'Throttle matching requests that exceed a per-IP quota.':
    'Limita as requisições correspondentes que excedem uma cota por IP.',
  'Track request volume alongside denied, rate-limited, redirected, and challenged outcomes on the Firewall page. Confirm policies after enablement without leaving the Console.':
    'Acompanhe na página do Firewall o volume de requisições e quantas foram negadas, limitadas, redirecionadas ou desafiadas. Confirme as políticas depois de ativá-las sem sair do Console.',
  'What can Firewall protect?': 'O que o Firewall pode proteger?',
  'What does traffic overview show?': 'O que a visão geral do tráfego mostra?',
  'Which actions can a rule take?': 'Quais ações uma regra pode aplicar?',
  'While creating a rule, estimate how many recent requests would match your conditions for the selected scope and date range. Tighten filters before traffic is affected.':
    'Ao criar uma regra, estime quantas requisições recentes corresponderiam às suas condições no escopo e no período selecionados. Ajuste os filtros antes que o tráfego seja afetado.',
  'Yes. While creating a rule, the Console estimates how many recent usage events would match your current conditions for the selected resource scope and date range. Use that preview to tighten filters before you enable the rule, then confirm outcomes in traffic overview.':
    'Sim. Enquanto você cria uma regra, o Console estima quantos eventos de uso recentes corresponderiam às condições atuais no escopo de recurso e no período selecionados. Use essa prévia para refinar os filtros antes de ativar a regra e depois confirme os resultados na visão geral do tráfego.',
  '10+': '10+',
  'Bot score': 'Pontuação de bot',
  'Create your first deny, bypass, rate limit, redirect, or challenge rule from the Console and preview impact before you enable it.':
    'Crie no Console sua primeira regra para negar, liberar, limitar, redirecionar ou desafiar tráfego e veja o impacto antes de ativá-la.',
  'Define project rules that match rich request attributes, then deny, bypass, rate limit, redirect, or challenge traffic before it hits your API, Functions, or Sites.':
    'Defina regras do projeto que avaliam atributos detalhados da requisição e negue, libere, limite, redirecione ou desafie o tráfego antes que ele chegue à sua API, às funções ou aos sites.',
  'Deny, bypass, rate limit, redirect, or challenge':
    'Negue, libere, limite, redirecione ou desafie',
  'Each matching rule applies one action: Deny returns 403, Bypass allows the request and skips later rules, Rate limit throttles per client IP with a 429 when over quota, Redirect sends clients to another location with a 3xx status, and Challenge verifies suspicious clients before allowing them through. There is no separate Allow action. Use Bypass to allowlist traffic that should skip later deny, rate limit, or challenge rules.':
    'Cada regra correspondente aplica uma ação: Negar retorna 403, Liberar permite a requisição e pula as próximas regras, Limite de requisições restringe por IP do cliente e responde 429 quando a cota é excedida, Redirecionar envia os clientes a outro endereço com um status 3xx, e Desafiar verifica clientes suspeitos antes de deixá-los passar. Não existe uma ação Permitir separada. Use Liberar para o tráfego confiável que deve pular as próximas regras de negação, limite ou desafio.',
  'Every rule applies one action when conditions match. Deny abusive traffic, bypass trusted clients, throttle per IP, redirect to maintenance URLs, or challenge suspicious requests before they continue.':
    'Cada regra aplica uma ação quando as condições são atendidas. Negue tráfego abusivo, libere clientes confiáveis, limite as requisições por IP, redirecione para URLs de manutenção ou desafie requisições suspeitas antes que elas continuem.',
  'Every rule needs at least one condition. All conditions on a rule must match (AND). Conditions can filter on IP, request path, HTTP method, country, user agent, ASN, headers, query parameters, TLS fingerprints, bot score, and more. Rules evaluate by priority (lower numbers first). The first matching enabled rule decides the outcome and stops evaluation.':
    'Toda regra precisa de pelo menos uma condição. Todas as condições de uma regra devem ser atendidas (AND). As condições podem filtrar por IP, caminho da requisição, método HTTP, país, user agent, ASN, cabeçalhos, parâmetros de consulta, fingerprints TLS, pontuação de bot e mais. As regras são avaliadas por prioridade (números menores primeiro). A primeira regra ativa correspondente decide o resultado e encerra a avaliação.',
  'Filter by IP, path, method, country, user agent, ASN, headers, query parameters, TLS fingerprints, bot score, and more. Combine conditions with AND so a rule only fires when every filter matches.':
    'Filtre por IP, caminho, método, país, user agent, ASN, cabeçalhos, parâmetros de consulta, fingerprints TLS, pontuação de bot e mais. Combine condições com AND para que a regra só dispare quando todos os filtros corresponderem.',
  'Filter on query keys and values without changing path rules.':
    'Filtre por chaves e valores dos parâmetros de consulta sem mudar as regras de caminho.',
  Header: 'Cabeçalho',
  'JA4 fingerprint': 'Fingerprint JA4',
  'Lower priority numbers evaluate first. Place bypass allowlists ahead of broader deny, rate limit, or challenge rules so trusted traffic skips the rest of the chain.':
    'Números de prioridade menores são avaliados primeiro. Coloque as regras de liberação antes das regras mais amplas de negação, limite ou desafio, para que o tráfego confiável pule o restante da cadeia.',
  'Match exact client IPs for allowlists and denylists.':
    'Identifique IPs exatos de clientes para listas de permissão e de bloqueio.',
  'Match on rich request attributes':
    'Filtre por atributos detalhados da requisição',
  'Match traffic by autonomous system for hosting and ISP ranges.':
    'Identifique o tráfego por sistema autônomo, para faixas de hospedagem e de provedores de internet.',
  'Monitor denied, limited, redirected, and challenged traffic':
    'Monitore o tráfego negado, limitado, redirecionado e desafiado',
  'Present a challenge before allowing suspicious clients through.':
    'Apresenta um desafio antes de deixar passar clientes suspeitos.',
  'Protect project APIs, Functions, and Sites with Appwrite Firewall. Create rules to deny, bypass, rate limit, redirect, or challenge matching traffic from the Console.':
    'Proteja APIs, funções e sites do projeto com o Appwrite Firewall. Crie no Console regras para negar, liberar, limitar, redirecionar ou desafiar o tráfego correspondente.',
  'Query parameter': 'Parâmetro de consulta',
  'Restrict mutating methods such as POST, PUT, and DELETE.':
    'Restrinja métodos que alteram dados, como POST, PUT e DELETE.',
  'Filter bots, scripts, monitors, and known clients.':
    'Filtre bots, scripts, monitores e clientes conhecidos.',
  'Build rules from the request properties that matter to your app. Combine conditions so a rule only fires when every filter matches.':
    'Crie regras com as propriedades da requisição que importam para o seu app. Combine condições para que a regra só dispare quando todos os filtros corresponderem.',
  'Define project rules that match the request properties you care about, then deny, bypass, rate limit, redirect, or challenge traffic before it hits your API, Functions, or Sites.':
    'Defina regras do projeto com as propriedades da requisição que importam para você e negue, libere, limite, redirecione ou desafie o tráfego antes que ele chegue à sua API, às funções ou aos sites.',
  'Every condition on a rule must match before the action runs.':
    'Todas as condições da regra devem ser atendidas para a ação ser executada.',
  'Every rule needs at least one condition. All conditions on a rule must match (AND). Rules evaluate by priority (lower numbers first). The first matching enabled rule decides the outcome and stops evaluation.':
    'Toda regra precisa de pelo menos uma condição. Todas as condições de uma regra devem ser atendidas (AND). As regras são avaliadas por prioridade (números menores primeiro). A primeira regra ativa correspondente decide o resultado e encerra a avaliação.',
  'Match on request properties such as identity, location, path, and client signals.':
    'Filtre por propriedades da requisição, como identidade, localização, caminho e sinais do cliente.',
  'Estimate how much recent traffic a draft rule would affect, then refine conditions before you turn it on.':
    'Estime quanto do tráfego recente um rascunho de regra afetaria e refine as condições antes de ativá-la.',
  Incoming: 'Requisição',
  'Your app': 'Seu app',
  '3 online': '3 online',
  'Your order has shipped': 'Seu pedido foi enviado',
  'Track your delivery in the app.': 'Acompanhe a entrega no app.',
  'Welcome to Acme': 'Boas-vindas à Acme',
  'Cloning repository': 'Clonando repositório',
  Deploying: 'Fazendo deploy',
  'Edge SSR': 'SSR na edge',
  'US East': 'Leste dos EUA',
  'EU West': 'Europa Ocidental',
  'AP South': 'Ásia-Pacífico Sul',
  'Deploy from CI or your terminal with the Appwrite CLI and appwrite.config.json.':
    'Faça deploy pelo CI ou pelo terminal com a CLI do Appwrite e o appwrite.config.json.',
  'Managed PostgreSQL hosting, Postgres as a service':
    'Hospedagem gerenciada de PostgreSQL, Postgres como serviço',
  'Postgres as a service on Appwrite. Every database is provisioned for your project with a TLS hostname, connection pooling, extensions like pgvector, backups, PITR, replicas, and branches.':
    'Postgres como serviço no Appwrite. Cada banco de dados é provisionado para o seu projeto com hostname TLS, pool de conexões, extensões como pgvector, backups, PITR, réplicas e branches.',
  'Raw Postgres, fully managed': 'Postgres puro, totalmente gerenciado',
  'Appwrite runs the engine and you keep the SQL: connect with psql or any driver, bring your own ORM and migrations, and use the full PostgreSQL feature set with no Appwrite layer in between. Each database is provisioned in your project region with its own hostname, credentials, and TLS.':
    'O Appwrite opera o banco de dados e o SQL continua seu: conecte-se com psql ou qualquer driver, traga seu ORM e suas migrações e use todos os recursos do PostgreSQL, sem nenhuma camada do Appwrite no meio. Cada banco de dados é provisionado na região do projeto com hostname, credenciais e TLS próprios.',
  'Appwrite runs the engine and you keep the SQL. Connect with psql or any driver, bring your own ORM and migrations, and get the full PostgreSQL feature set with nothing in between.':
    'O Appwrite opera o banco de dados e o SQL continua seu. Conecte-se com psql ou qualquer driver, traga seu ORM e suas migrações e use todos os recursos do PostgreSQL, sem nada no meio.',
  'PostgreSQL 18 by default': 'PostgreSQL 18 por padrão',
  '6 regions': '6 regiões',
  'Every Appwrite Cloud region': 'Todas as regiões do Appwrite Cloud',
  'High availability maximum': 'Máximo na alta disponibilidade',
  'Restore to any moment': 'Restaure para qualquer momento',
  'Start building on managed PostgreSQL':
    'Comece a desenvolver com PostgreSQL gerenciado',
  'Create a database in your project region, copy the connection string, and run your first query in minutes.':
    'Crie um banco de dados na região do projeto, copie a string de conexão e execute sua primeira consulta em minutos.',
  'Create a database in your project region, copy the connection string, and run your first query.':
    'Crie um banco de dados na região do projeto, copie a string de conexão e execute sua primeira consulta.',
  'How is managed PostgreSQL different from TablesDB, DocumentsDB, and VectorsDB?':
    'Qual é a diferença entre o PostgreSQL gerenciado e TablesDB, DocumentsDB e VectorsDB?',
  'A managed PostgreSQL database is the raw engine, provisioned for your project with its own compute, storage, networking, and credentials. You talk to it over the PostgreSQL wire protocol instead of an Appwrite SDK, so your schema, migrations, roles, and queries are standard PostgreSQL. Use TablesDB, DocumentsDB, or VectorsDB when you want Appwrite SDKs, platform permissions, and serverless scaling for app data instead.':
    'Um banco de dados PostgreSQL gerenciado é o PostgreSQL puro, provisionado para o seu projeto com computação, armazenamento, rede e credenciais próprios. Você se comunica com ele pelo protocolo nativo do PostgreSQL, e não por um SDK do Appwrite, então schema, migrações, papéis e consultas são PostgreSQL padrão. Use TablesDB, DocumentsDB ou VectorsDB quando quiser SDKs do Appwrite, permissões da plataforma e escala serverless para os dados do app.',
  'A managed PostgreSQL database is the raw engine with its own compute, storage, and credentials. You talk to it over the PostgreSQL wire protocol instead of an Appwrite SDK, so schema, migrations, roles, and queries are standard PostgreSQL. Use TablesDB, DocumentsDB, or VectorsDB when you want Appwrite SDKs and platform permissions for app data instead.':
    'Um banco de dados PostgreSQL gerenciado é o PostgreSQL puro, com computação, armazenamento e credenciais próprios. Você se comunica com ele pelo protocolo nativo do PostgreSQL, e não por um SDK do Appwrite, então schema, migrações, papéis e consultas são PostgreSQL padrão. Use TablesDB, DocumentsDB ou VectorsDB quando quiser SDKs do Appwrite e permissões da plataforma para os dados do app.',
  'Which PostgreSQL versions can I run, and can I upgrade later?':
    'Quais versões do PostgreSQL posso rodar, e é possível atualizar depois?',
  'New databases run PostgreSQL 18 by default, and you can create one on PostgreSQL 17 by passing a version at create time. The version can be upgraded later and upgrades run online: a second instance is provisioned on the new version, data streams over with logical replication, and traffic cuts over once replication catches up. Reads continue throughout, but the old instance is fenced read-only at the cutover and client connections are closed, so your application has to reconnect. Check that your installed extensions support the target version first.':
    'Novos bancos de dados rodam PostgreSQL 18 por padrão, e você pode criar um com PostgreSQL 17 informando a versão na criação. A versão pode ser atualizada depois, e as atualizações são online: uma segunda instância é provisionada na nova versão, os dados são copiados por replicação lógica e o tráfego passa para ela assim que a replicação fica em dia. As leituras continuam durante todo o processo, mas a instância antiga fica somente leitura na virada e as conexões dos clientes são encerradas, então sua aplicação precisa se reconectar. Antes de começar, verifique se as extensões instaladas são compatíveis com a versão de destino.',
  'New databases run PostgreSQL 19 by default, and you can pick PostgreSQL 17 or 18 at create time. Upgrades run online: a second instance is provisioned on the new version, data streams over with logical replication, and traffic cuts over once it catches up. Connections are closed at the cutover, so your application has to reconnect.':
    'Novos bancos de dados rodam PostgreSQL 19 por padrão, e você pode escolher PostgreSQL 17 ou 18 na criação. As atualizações são online: uma segunda instância é provisionada na nova versão, os dados são copiados por replicação lógica e o tráfego passa para ela assim que a replicação fica em dia. As conexões são encerradas na virada, então sua aplicação precisa se reconectar.',
  'Which regions can I run a database in?':
    'Em quais regiões posso rodar um banco de dados?',
  'Managed PostgreSQL is available in every Appwrite Cloud region: Frankfurt, New York, San Francisco, Singapore, Sydney, and Toronto. A database takes the region of the project that owns it, so there is no per-database region selector. Create your project close to your users first, then create the database. Each database gets a hostname in the form db-<hash>.<region>.appwrite.center and the data does not leave the region.':
    'O PostgreSQL gerenciado está disponível em todas as regiões do Appwrite Cloud: Frankfurt, Nova York, São Francisco, Singapura, Sydney e Toronto. O banco de dados usa a região do projeto ao qual pertence, então não há seletor de região por banco de dados. Primeiro crie o projeto na região mais próxima dos seus usuários e depois crie o banco de dados. Cada banco de dados recebe um hostname no formato db-<hash>.<region>.appwrite.center, e os dados não saem da região.',
  'Every Appwrite Cloud region: Frankfurt, New York, San Francisco, Singapore, Sydney, and Toronto. A database takes the region of the project that owns it, so create your project close to your users first. Each database gets a hostname in the form db-<hash>.<region>.appwrite.center and the data does not leave the region.':
    'Em todas as regiões do Appwrite Cloud: Frankfurt, Nova York, São Francisco, Singapura, Sydney e Toronto. O banco de dados usa a região do projeto ao qual pertence, então primeiro crie o projeto na região mais próxima dos seus usuários. Cada banco de dados recebe um hostname no formato db-<hash>.<region>.appwrite.center, e os dados não saem da região.',
  'How do specifications and pricing work?':
    'Como funcionam as especificações e os preços?',
  'Each database runs against one compute specification that sets its CPU, memory, included storage, bandwidth, and connection limit. There are twelve tiers, from 1 core and 1 GB at $10 per month up to 32 cores and 256 GB, billed monthly and pro-rated by the hour the database is running. Storage and bandwidth beyond the tier allowance are billed as overage, and optional features are add-ons: each high availability replica costs the tier price again, and point-in-time recovery adds 20%. Managed databases need a paid plan with a payment method on the organization, and your plan decides which tiers you can pick.':
    'Cada banco de dados roda em uma especificação de computação que define CPU, memória, armazenamento incluso, largura de banda e limite de conexões. São doze níveis, de 1 núcleo e 1 GB por US$ 10 por mês até 32 núcleos e 256 GB, com cobrança mensal proporcional às horas em que o banco de dados fica em execução. Armazenamento e largura de banda acima da franquia do nível são cobrados como excedente, e os recursos opcionais são complementos: cada réplica de alta disponibilidade custa mais uma vez o preço do nível, e a recuperação pontual (PITR) acrescenta 20%. Bancos de dados gerenciados exigem um plano pago com uma forma de pagamento na organização, e o plano define quais níveis você pode escolher.',
  'PostgreSQL uses the same dedicated compute tiers as pricing: reserved CPU, memory, and connections, from {price}/mo per database. Reads and writes are included in the tier. High availability replicas are billed at the full compute tier price per replica, and point-in-time recovery is +20% of base. Extra storage and bandwidth are usage-based overage. Managed databases need a paid plan.':
    'O PostgreSQL usa os mesmos níveis de computação dedicada da página de preços: CPU, memória e conexões reservadas, a partir de {price}/mês por banco de dados. Leituras e gravações estão inclusas no nível. Cada réplica de alta disponibilidade é cobrada pelo preço integral do nível de computação, e a recuperação pontual (PITR) acrescenta 20% ao valor base. Armazenamento e largura de banda extras são cobrados por uso, como excedente. Bancos de dados gerenciados exigem um plano pago.',
  'How many connections can I open, and when do I need the pooler?':
    'Quantas conexões posso abrir, e quando preciso do pooler?',
  'The connection limit comes from your specification, from 100 on the smallest tier up to a platform cap of 10,000. PostgreSQL spends a backend process per connection, so serverless functions and horizontally scaled app servers can exhaust that limit quickly. Point runtime traffic at the pooler on port 6432, same hostname and credentials, and many short-lived clients share a small pool of server connections. Keep migrations, schema changes, and long administrative sessions on the direct port 5432.':
    'O limite de conexões vem da especificação: de 100 no menor nível até o teto de 10.000 da plataforma. O PostgreSQL usa um processo de backend por conexão, então funções serverless e servidores de aplicação escalados horizontalmente podem esgotar esse limite rapidamente. Aponte o tráfego de runtime para o pooler na porta 6432, com o mesmo hostname e as mesmas credenciais, e muitos clientes de curta duração compartilham um pequeno pool de conexões com o servidor. Mantenha migrações, alterações de schema e sessões administrativas longas na porta direta 5432.',
  'The limit comes from your specification, from 100 on the smallest tier up to a platform cap of 10,000. Since PostgreSQL spends a backend process per connection, point runtime traffic at the pooler on port 6432, where many short-lived clients share a small pool. Keep migrations and long administrative sessions on the direct port 5432.':
    'O limite vem da especificação: de 100 no menor nível até o teto de 10.000 da plataforma. Como o PostgreSQL usa um processo de backend por conexão, aponte o tráfego de runtime para o pooler na porta 6432, onde muitos clientes de curta duração compartilham um pequeno pool. Mantenha migrações e sessões administrativas longas na porta direta 5432.',
  'Which extensions can I install?': 'Quais extensões posso instalar?',
  'The available list comes from what the engine reports for your PostgreSQL version, minus extensions Appwrite does not offer, so it reflects what this database can actually install. Common picks include pgvector for embeddings, PostGIS for geospatial data, pg_trgm for fuzzy search, pgcrypto, hstore, citext, and ltree. Installs and uninstalls are free, up to 50 extensions per database, and they are managed from the Console or with a Server SDK and an API key. Uninstalling always cascades, so anything that depends on the extension is dropped with it.':
    'A lista disponível vem do que o mecanismo informa para a sua versão do PostgreSQL, menos as extensões que o Appwrite não oferece, então ela reflete o que este banco de dados realmente pode instalar. As escolhas mais comuns incluem pgvector para embeddings, PostGIS para dados geoespaciais, pg_trgm para busca aproximada, pgcrypto, hstore, citext e ltree. Instalar e desinstalar é grátis, até 50 extensões por banco de dados, e você gerencia tudo pelo Console ou com um SDK de servidor e uma chave de API. A desinstalação é sempre em cascata, então tudo o que depende da extensão é removido junto.',
  'The list comes from what the engine reports for your PostgreSQL version, so it reflects what this database can actually install: pgvector for embeddings, PostGIS for geospatial data, pg_trgm for fuzzy search, pgcrypto, hstore, citext, and ltree. Installs are free, up to 50 per database. Uninstalling always cascades, so anything depending on the extension is dropped with it.':
    'A lista vem do que o mecanismo informa para a sua versão do PostgreSQL, então ela reflete o que este banco de dados realmente pode instalar: pgvector para embeddings, PostGIS para dados geoespaciais, pg_trgm para busca aproximada, pgcrypto, hstore, citext e ltree. A instalação é grátis, até 50 por banco de dados. A desinstalação é sempre em cascata, então tudo o que depende da extensão é removido junto.',
  'What is the difference between backups and point-in-time recovery?':
    'Qual é a diferença entre backups e recuperação pontual (PITR)?',
  'Backups are snapshots on a schedule. Every database is provisioned with a default policy, backups are stored off the instance, and you can add policies with their own cron schedule and retention or take a manual backup before a risky change. Point-in-time recovery is an add-on that continuously archives the write-ahead log, so you can restore to any moment inside a window of 1 to 35 days, for example the second before a bad migration. Both restores are in place: the database is unavailable while it restores and anything written after the target is discarded.':
    'Backups são snapshots feitos em um agendamento. Todo banco de dados é provisionado com uma política padrão, os backups ficam armazenados fora da instância e você pode adicionar políticas com agendamento cron e retenção próprios ou fazer um backup manual antes de uma mudança arriscada. A recuperação pontual (PITR) é um complemento que arquiva continuamente o write-ahead log, para você restaurar para qualquer momento dentro de uma janela de 1 a 35 dias, como o segundo anterior a uma migração que deu errado. As duas restaurações acontecem no próprio banco de dados: ele fica indisponível enquanto restaura, e tudo o que foi gravado depois do momento escolhido é descartado.',
  'Backups are snapshots on a schedule, stored off the instance, with your own cron and retention on top of the default policy. Point-in-time recovery is an add-on that archives the write-ahead log continuously, so you can restore to any moment in a window of 1 to 35 days. Both restore in place, so anything written after the target is discarded.':
    'Backups são snapshots feitos em um agendamento e armazenados fora da instância, com cron e retenção próprios além da política padrão. A recuperação pontual (PITR) é um complemento que arquiva o write-ahead log continuamente, para você restaurar para qualquer momento em uma janela de 1 a 35 dias. As duas restaurações acontecem no próprio banco de dados, então tudo o que foi gravado depois do momento escolhido é descartado.',
  'How does high availability and failover work?':
    'Como funcionam a alta disponibilidade e o failover?',
  'High availability adds up to five streaming replicas next to the primary, each a full copy on its own compute. Pick asynchronous replication for the fastest writes, or synchronous or quorum when you cannot lose acknowledged writes. Appwrite health-checks the primary continuously, and when it stops responding the most caught-up replica is promoted, the hostname is repointed, and the old primary is rebuilt as a replica. Your application reconnects to the same host and port, and a driver pool with retries usually recovers on its own.':
    'A alta disponibilidade adiciona até cinco réplicas de streaming ao lado da instância primária, cada uma com uma cópia completa em computação própria. Escolha a replicação assíncrona para ter as gravações mais rápidas; prefira a síncrona ou por quórum quando não puder perder gravações confirmadas. O Appwrite verifica a saúde da instância primária o tempo todo. Quando ela para de responder, a réplica mais atualizada é promovida, o hostname passa a apontar para ela e a antiga primária é recriada como réplica. Sua aplicação se reconecta ao mesmo host e à mesma porta, e um pool no driver com novas tentativas costuma se recuperar sozinho.',
  'High availability adds up to five streaming replicas, each a full copy on its own compute. Pick asynchronous replication for the fastest writes, or synchronous or quorum when you cannot lose acknowledged writes. When the primary stops responding, the most caught-up replica is promoted and the hostname repointed, so a driver pool with retries usually recovers on its own.':
    'A alta disponibilidade adiciona até cinco réplicas de streaming, cada uma com uma cópia completa em computação própria. Escolha a replicação assíncrona para ter as gravações mais rápidas; prefira a síncrona ou por quórum quando não puder perder gravações confirmadas. Quando a instância primária para de responder, a réplica mais atualizada é promovida e o hostname passa a apontar para ela, então um pool no driver com novas tentativas costuma se recuperar sozinho.',
  'What are branches good for?': 'Para que servem as branches?',
  'A branch is a short-lived, isolated copy of your database created from a storage snapshot, with its own endpoint and the parent credentials. The parent is never frozen and takes no write pause. Use a branch to rehearse a destructive migration, reproduce a bug, run heavy analytical queries, or give every pull request its own database. Branches diverge from the parent and never merge back, and every branch has a TTL: 24 hours by default and 7 days at most.':
    'Uma branch é uma cópia isolada e de curta duração do banco de dados, criada a partir de um snapshot de armazenamento, com endpoint próprio e as credenciais do banco de origem. O banco de origem nunca é congelado nem tem as gravações pausadas. Use uma branch para ensaiar uma migração destrutiva, reproduzir um bug, rodar consultas analíticas pesadas ou dar um banco de dados próprio a cada pull request. As branches divergem da origem e nunca são mescladas de volta, e toda branch tem um TTL: 24 horas por padrão e 7 dias no máximo.',
  'A branch is a short-lived copy created from a storage snapshot, with its own endpoint and the parent credentials. The parent is never frozen and takes no write pause. Rehearse a destructive migration, reproduce a bug, or give every pull request its own database. Branches never merge back and expire after 24 hours by default, 7 days at most.':
    'Uma branch é uma cópia de curta duração criada a partir de um snapshot de armazenamento, com endpoint próprio e as credenciais do banco de origem. O banco de origem nunca é congelado nem tem as gravações pausadas. Ensaie uma migração destrutiva, reproduza um bug ou dê um banco de dados próprio a cada pull request. As branches nunca são mescladas de volta e expiram em 24 horas por padrão, 7 dias no máximo.',
  'What does Appwrite manage, and what do I still own?':
    'O que o Appwrite gerencia e o que continua comigo?',
  'Appwrite manages the database container, storage, networking, TLS, backups, replication, security patches, and engine upgrades, and gives you a weekly maintenance window, pause and resume, and live metrics. You own everything above the wire protocol: schema, migrations, indexes, roles and grants, queries, which extensions to install, and the IP allowlist. There is nothing Appwrite-specific in your application code.':
    'O Appwrite gerencia o contêiner do banco de dados, o armazenamento, a rede, o TLS, os backups, a replicação, os patches de segurança e as atualizações do mecanismo, e oferece uma janela de manutenção semanal, pausa e retomada e métricas ao vivo. Tudo o que está acima do protocolo do PostgreSQL é seu: schema, migrações, índices, papéis e grants, consultas, quais extensões instalar e a lista de IPs permitidos. Não há nada específico do Appwrite no código da sua aplicação.',
  'Appwrite manages the container, storage, networking, TLS, backups, replication, security patches, and engine upgrades. You own everything above the wire protocol: schema, migrations, indexes, roles and grants, queries, extensions, and the IP allowlist. There is nothing Appwrite-specific in your application code.':
    'O Appwrite gerencia o contêiner, o armazenamento, a rede, o TLS, os backups, a replicação, os patches de segurança e as atualizações do mecanismo. Tudo o que está acima do protocolo do PostgreSQL é seu: schema, migrações, índices, papéis e grants, consultas, extensões e a lista de IPs permitidos. Não há nada específico do Appwrite no código da sua aplicação.',
  'Can I migrate an existing PostgreSQL database in?':
    'Posso migrar um banco de dados PostgreSQL existente?',
  'Yes, with the standard PostgreSQL tooling you already use. Create the database, copy its connection string, and run your dump and restore against the direct port 5432, because tools like pg_dump expect one session for the whole run and can misbehave in transaction mode. Then point your application runtime at the pooler on port 6432. Any client that speaks the PostgreSQL wire protocol works, including pgAdmin, DataGrip, and your migration tool of choice.':
    'Sim, com as ferramentas padrão do PostgreSQL que você já usa. Crie o banco de dados, copie a string de conexão e faça o dump e o restore pela porta direta 5432, porque ferramentas como pg_dump esperam uma única sessão durante toda a execução e podem ter problemas no modo de transação. Depois, aponte o runtime da aplicação para o pooler na porta 6432. Qualquer cliente que use o protocolo nativo do PostgreSQL funciona, incluindo pgAdmin, DataGrip e a ferramenta de migração que você preferir.',
  'Yes, with the standard PostgreSQL tooling you already use. Run your dump and restore against the direct port 5432, because tools like pg_dump expect one session for the whole run, then point your application runtime at the pooler on port 6432. Any client that speaks the wire protocol works, including pgAdmin and DataGrip.':
    'Sim, com as ferramentas padrão do PostgreSQL que você já usa. Faça o dump e o restore pela porta direta 5432, porque ferramentas como pg_dump esperam uma única sessão durante toda a execução, e depois aponte o runtime da aplicação para o pooler na porta 6432. Qualquer cliente que use o protocolo nativo do PostgreSQL funciona, incluindo pgAdmin e DataGrip.',
  'A PostgreSQL endpoint, nothing else in the way':
    'Um endpoint PostgreSQL, sem nada no caminho',
  'Every database gets its own hostname on port 5432, TLS by default, and an admin role that owns it. Connect with psql, any driver, or any ORM: Prisma, Drizzle, Kysely, Laravel, Django, Rails. The Console credentials dialog hands you a ready-made DSN, .env, Prisma, Drizzle, or psql snippet, and you can rotate the primary password whenever your policy says so.':
    'Cada banco de dados tem hostname próprio na porta 5432, TLS por padrão e um papel de administrador que é dono dele. Conecte-se com psql, qualquer driver ou qualquer ORM: Prisma, Drizzle, Kysely, Laravel, Django, Rails. A janela de credenciais do Console traz um snippet pronto de DSN, .env, Prisma, Drizzle ou psql, e você pode rotacionar a senha principal sempre que a sua política exigir.',
  'Every database gets its own hostname on port 5432, TLS, and an admin role that owns it. Connect with psql, any driver, or any ORM, and copy a ready-made DSN, .env, or Prisma snippet from the Console.':
    'Cada banco de dados tem hostname próprio na porta 5432, TLS e um papel de administrador que é dono dele. Conecte-se com psql, qualquer driver ou qualquer ORM e copie do Console um snippet pronto de DSN, .env ou Prisma.',
  'PostgreSQL spends a backend process per connection, so serverless functions and horizontally scaled app servers exhaust a specification fast. The pooler runs next to your database on the same hostname with the same credentials and TLS: switch the port to 6432 and many short-lived clients share a small pool of server connections. Transaction mode is the default, session mode keeps prepared statements and LISTEN/NOTIFY, and reads route to replicas automatically once high availability is on.':
    'O PostgreSQL usa um processo de backend por conexão, então funções serverless e servidores de aplicação escalados horizontalmente esgotam uma especificação rapidamente. O pooler roda ao lado do banco de dados no mesmo hostname, com as mesmas credenciais e TLS: troque a porta para 6432 e muitos clientes de curta duração compartilham um pequeno pool de conexões com o servidor. O modo de transação é o padrão, o modo de sessão preserva prepared statements e LISTEN/NOTIFY, e as leituras vão para as réplicas automaticamente quando a alta disponibilidade está ativa.',
  'PostgreSQL spends a backend process per connection, so serverless functions exhaust a specification fast. Switch to port 6432, same hostname and credentials, and short-lived clients share a small pool.':
    'O PostgreSQL usa um processo de backend por conexão, então funções serverless esgotam uma especificação rapidamente. Troque para a porta 6432, com o mesmo hostname e as mesmas credenciais, e clientes de curta duração compartilham um pequeno pool.',
  'pgvector, PostGIS, and the rest at no extra cost':
    'pgvector, PostGIS e todas as outras, sem custo extra',
  'The extension catalog follows your PostgreSQL version, so you install embeddings, geospatial types, fuzzy search, and crypto helpers the same way you would on your own server. Installs and uninstalls are free, up to 50 extensions per database, managed from the Console or with a Server SDK and an API key.':
    'O catálogo de extensões acompanha a sua versão do PostgreSQL, então você instala embeddings, tipos geoespaciais, busca aproximada e funções de criptografia como faria no seu próprio servidor. Instalar e desinstalar é grátis, até 50 extensões por banco de dados, com gerenciamento pelo Console ou com um SDK de servidor e uma chave de API.',
  'The catalog follows your PostgreSQL version, so you install embeddings, geospatial types, and fuzzy search the same way you would on your own server. Free to install, up to 50 per database.':
    'O catálogo acompanha a sua versão do PostgreSQL, então você instala embeddings, tipos geoespaciais e busca aproximada como faria no seu próprio servidor. Instalação grátis, até 50 por banco de dados.',
  'Snapshot branches in minutes': 'Branches a partir de snapshots em minutos',
  'A branch is an isolated copy of your database taken from a storage snapshot, with its own endpoint and the parent credentials. The parent is never frozen and takes no write pause. Rehearse a destructive migration, reproduce a bug, or give every pull request its own database. Branches diverge from the parent and never merge back, so they expire: 24 hours by default, 7 days at most.':
    'Uma branch é uma cópia isolada do banco de dados, feita a partir de um snapshot de armazenamento, com endpoint próprio e as credenciais do banco de origem. O banco de origem nunca é congelado nem tem as gravações pausadas. Ensaie uma migração destrutiva, reproduza um bug ou dê um banco de dados próprio a cada pull request. As branches divergem da origem e nunca são mescladas de volta, então expiram: em 24 horas por padrão, em 7 dias no máximo.',
  'A branch is an isolated copy taken from a storage snapshot, with its own endpoint and the parent credentials. The parent never pauses writes. Rehearse a migration or give every pull request a database.':
    'Uma branch é uma cópia isolada feita a partir de um snapshot de armazenamento, com endpoint próprio e as credenciais do banco de origem. O banco de origem nunca pausa as gravações. Ensaie uma migração ou dê um banco de dados a cada pull request.',
  'Backups off the instance, restores on demand':
    'Backups fora da instância, restauração sob demanda',
  'Every database is provisioned with a backup policy, and backups are stored off the database instance. Add policies with their own cron schedule and retention, take a manual backup before a risky change, and restore when something goes wrong. Enable point-in-time recovery as an add-on to archive the write-ahead log continuously and restore to any moment in a window of up to 35 days.':
    'Todo banco de dados é provisionado com uma política de backup, e os backups ficam armazenados fora da instância. Adicione políticas com agendamento cron e retenção próprios, faça um backup manual antes de uma mudança arriscada e restaure quando algo der errado. Ative a recuperação pontual (PITR) como complemento para arquivar o write-ahead log continuamente e restaurar para qualquer momento em uma janela de até 35 dias.',
  'Every database ships with a backup policy and backups are stored off the instance. Add your own schedule and retention, or enable point-in-time recovery to restore to any moment in the last 35 days.':
    'Todo banco de dados já vem com uma política de backup, e os backups ficam armazenados fora da instância. Adicione seu próprio agendamento e retenção ou ative a recuperação pontual (PITR) para restaurar para qualquer momento dos últimos 35 dias.',
  'Replicas with automatic failover': 'Réplicas com failover automático',
  'Add up to five streaming replicas and pick how safe writes should be: asynchronous, synchronous, or quorum. If the primary stops responding, the most caught-up replica is promoted and the hostname repointed.':
    'Adicione até cinco réplicas de streaming e escolha o grau de segurança das gravações, com replicação assíncrona, síncrona ou por quórum. Se a instância primária parar de responder, a réplica mais atualizada é promovida e o hostname passa a apontar para ela.',
  'Add up to five streaming replicas next to the primary and pick how safe your writes should be: asynchronous for the fastest commits, synchronous or quorum when you cannot lose an acknowledged write. When the primary stops responding, Appwrite promotes the most caught-up replica and repoints the hostname, so your application reconnects to the same host. With read/write splitting on the pooler, those replicas serve your read traffic too.':
    'Adicione até cinco réplicas de streaming ao lado da instância primária e escolha o grau de segurança das gravações: replicação assíncrona para os commits mais rápidos, síncrona ou por quórum quando não puder perder uma gravação confirmada. Quando a primária para de responder, o Appwrite promove a réplica mais atualizada e aponta o hostname para ela, então sua aplicação se reconecta ao mesmo host. Com a separação de leitura e gravação no pooler, essas réplicas também atendem o tráfego de leitura.',
  'Live metrics and online resizing':
    'Métricas ao vivo e redimensionamento online',
  'The Monitor tab tracks CPU, memory, queries per second, cache hit ratio, and disk growth with nothing to install. Inspect live sessions, cancel a query, then resize compute online when it is time.':
    'A aba Monitor acompanha CPU, memória, consultas por segundo, taxa de acerto do cache e crescimento do disco, sem nada para instalar. Inspecione as sessões ativas, cancele uma consulta e redimensione a computação online quando chegar a hora.',
  'The Monitor tab tracks compute, connections, storage, and workload without anything to install: CPU, memory, queries per second, cache hit ratio, disk growth, and the largest tables. Inspect live sessions from the connections list, then cancel a query or terminate an idle-in-transaction session that is holding locks. When the metrics say it is time, resize compute online and let storage grow on its own.':
    'A aba Monitor acompanha computação, conexões, armazenamento e carga de trabalho sem nada para instalar: CPU, memória, consultas por segundo, taxa de acerto do cache, crescimento do disco e as maiores tabelas. Inspecione as sessões ativas na lista de conexões e cancele uma consulta ou encerre uma sessão ociosa em transação que esteja segurando locks. Quando as métricas mostrarem que é a hora, redimensione a computação online e deixe o armazenamento crescer sozinho.',
  'TablesDB docs': 'Documentação do TablesDB',
  'DocumentsDB docs': 'Documentação do DocumentsDB',
  'VectorsDB docs': 'Documentação do VectorsDB',
  'Maintenance docs': 'Documentação de manutenção',
  'Cloud regions': 'Regiões do Cloud',
  Pricing: 'Preços',
  'Scaling docs': 'Documentação de escalabilidade',
  'Connection pooling docs': 'Documentação de pool de conexões',
  'Connections docs': 'Documentação de conexões',
  'Extensions docs': 'Documentação de extensões',
  'High availability docs': 'Documentação de alta disponibilidade',
  'Branches docs': 'Documentação de branches',
  'Network security docs': 'Documentação de segurança de rede',
  'Quick start docs': 'Guia de início rápido',
  'Monitoring docs': 'Documentação de monitoramento',
  'Managed PostgreSQL': 'PostgreSQL gerenciado',
  Pooler: 'Pooler',
  Pool: 'Pool',
  'Console or API': 'Console ou API',
  'TLS by default': 'TLS por padrão',
  'Same credentials and TLS': 'Mesmas credenciais e TLS',
  'Writes and locked reads': 'Gravações e leituras com lock',
  'Search and AI': 'Busca e IA',
  Geospatial: 'Geoespacial',
  'Security and data types': 'Segurança e tipos de dados',
  'Vector data type and similarity search for embeddings, next to your relational data.':
    'Tipo de dado vetorial e busca por similaridade para embeddings, ao lado dos seus dados relacionais.',
  'Trigram matching for fuzzy string search, typo tolerance, and similarity ranking.':
    'Comparação por trigramas para busca aproximada de texto, tolerância a erros de digitação e classificação por similaridade.',
  'Spatial types, indexes, and functions for geographic objects and radius queries.':
    'Tipos, índices e funções espaciais para objetos geográficos e consultas por raio.',
  'Represent and query hierarchical, tree-like data such as categories and org charts.':
    'Represente e consulte dados hierárquicos, em forma de árvore, como categorias e organogramas.',
  'Cryptographic functions for hashing and encrypting values inside the database.':
    'Funções criptográficas para gerar hashes e criptografar valores dentro do banco de dados.',
  'Case-insensitive text, plus hstore for key/value columns and uuid-ossp for UUIDs.':
    'Texto sem distinção entre maiúsculas e minúsculas, além de hstore para colunas de chave/valor e uuid-ossp para UUIDs.',
  'Free to install and uninstall': 'Instalação e desinstalação grátis',
  'Up to 50 extensions per database': 'Até 50 extensões por banco de dados',
  'Server SDK and API key, or the Console':
    'SDK de servidor e chave de API, ou o Console',
  'Install from a Server SDK': 'Instale com um SDK de servidor',
  'Parent database': 'Banco de dados de origem',
  'Preview environment': 'Ambiente de preview',
  'Snapshot copy': 'Cópia do snapshot',
  'Branches diverge and never merge back':
    'As branches divergem e nunca são mescladas de volta',
  'Own schedule and retention per policy':
    'Agendamento e retenção próprios em cada política',
  'Window up to 35 days': 'Janela de até 35 dias',
  'Next to promote': 'Próxima a promover',
  'Streaming to 3 replicas': 'Streaming para 3 réplicas',
  'Automatic failover': 'Failover automático',
  'Same hostname, same port': 'Mesmo hostname, mesma porta',
  'Replication mode': 'Modo de replicação',
  'Queries / sec': 'Consultas/s',
  'Active connections': 'Conexões ativas',
  idle: 'ociosa',
  'idle in transaction': 'ociosa em transação',
  'Resize compute': 'Redimensionar computação',
  'Online, no dump and restore': 'Online, sem dump e restore',
  'Subscribe to Appwrite events over one WebSocket connection. Realtime brings type-safe channels, server-side query filters, live presence, and permission-aware events to every Appwrite service.':
    'Inscreva-se em eventos do Appwrite por uma única conexão WebSocket. O Realtime leva a todos os serviços do Appwrite canais com segurança de tipos, filtros por consulta no servidor, presença ao vivo e eventos que respeitam as permissões.',
  'Subscribe to events from any Appwrite service and receive changes within milliseconds instead of polling for them. A single connection carries every subscription, filters events server-side, and only delivers what the signed-in user is allowed to read.':
    'Inscreva-se em eventos de qualquer serviço do Appwrite e receba as mudanças em milissegundos, sem polling. Uma única conexão carrega todas as inscrições, filtra os eventos no servidor e entrega apenas o que o usuário autenticado pode ler.',
  'Subscribe to events from any Appwrite service and get changes in milliseconds instead of polling. One connection carries every subscription and only delivers what the user is allowed to read.':
    'Inscreva-se em eventos de qualquer serviço do Appwrite e receba as mudanças em milissegundos, sem polling. Uma conexão carrega todas as inscrições e entrega apenas o que o usuário pode ler.',
  '1 socket': '1 socket',
  'Shared by all subscriptions': 'Compartilhado por todas as inscrições',
  'From write to subscriber': 'Da gravação ao inscrito',
  'Filtered server-side': 'Filtragem no servidor',
  'Live online status': 'Status online ao vivo',
  'Start building with Realtime': 'Comece a desenvolver com o Realtime',
  'Subscribe to your first channel and watch rows, files, and presence updates arrive as they happen.':
    'Inscreva-se no seu primeiro canal e veja atualizações de linhas, arquivos e presença chegarem no momento em que acontecem.',
  'What is Appwrite Realtime?': 'O que é o Appwrite Realtime?',
  'Realtime is a third protocol for talking to Appwrite, alongside REST and GraphQL. Instead of requesting new data over HTTP, you subscribe once and the server pushes new data to every connected client over a WebSocket as soon as it changes. Subscriptions cover events from all of Appwrite services, not just databases.':
    'O Realtime é um terceiro protocolo para se comunicar com o Appwrite, ao lado de REST e GraphQL. Em vez de pedir dados novos por HTTP, você se inscreve uma vez e o servidor envia os dados novos a todos os clientes conectados por um WebSocket assim que eles mudam. As inscrições cobrem eventos de todos os serviços do Appwrite, não só dos bancos de dados.',
  'How many WebSocket connections does my app open?':
    'Quantas conexões WebSocket meu app abre?',
  'Client SDKs use a single WebSocket per Realtime client for all subscriptions. Adding one with subscribe(), replacing its channels or queries with update(), and dropping it with unsubscribe() all apply on the existing socket where supported, so there is no full reconnect. The connection closes when you call realtime.disconnect().':
    'Os SDKs de cliente usam um único WebSocket por cliente do Realtime para todas as inscrições. Adicionar uma inscrição com subscribe(), trocar os canais ou as consultas com update() e removê-la com unsubscribe() acontece no socket já aberto, quando há suporte, sem reconexão completa. A conexão é fechada quando você chama realtime.disconnect().',
  'Which resources can I subscribe to?':
    'Em quais recursos posso me inscrever?',
  'Channels cover account events, rows, files, teams, memberships, executions, functions, and presences. The Channel helper class builds the channel string for you with a fluent API, so you can target one row or every row in a table. Leave an ID blank to subscribe with a wildcard, and append .create(), .update(), or .delete() to narrow the stream to a single event type.':
    'Os canais cobrem eventos de conta, linhas, arquivos, equipes, associações, execuções, funções e presenças. A classe auxiliar Channel monta a string do canal com uma API fluente, então você pode acompanhar uma linha ou todas as linhas de uma tabela. Deixe um ID em branco para se inscrever com um curinga e acrescente .create(), .update() ou .delete() para restringir o stream a um único tipo de evento.',
  'Can I filter events before they reach my callback?':
    'Posso filtrar eventos antes que eles cheguem ao meu callback?',
  'Yes. Pass queries as a third parameter when you subscribe and Appwrite filters events server-side, so your callback only runs for updates that match. Realtime supports Query.equal, Query.notEqual, the greater than and less than comparisons, Query.isNull, Query.isNotNull, Query.and, and Query.or.':
    'Sim. Passe consultas como terceiro parâmetro ao se inscrever e o Appwrite filtra os eventos no servidor, então o callback só é executado para as atualizações que correspondem. O Realtime aceita Query.equal, Query.notEqual, as comparações de maior que e menor que, Query.isNull, Query.isNotNull, Query.and e Query.or.',
  'What does a Realtime message look like?': 'Como é uma mensagem do Realtime?',
  'Every message carries four properties: events (the Appwrite events that triggered the update), channels (the channels that can receive it), timestamp (an ISO 8601 time in UTC from the server), and payload (the same data as the matching response model). Branch on the event names in events to decide how to update your UI.':
    'Toda mensagem traz quatro propriedades: events (os eventos do Appwrite que dispararam a atualização), channels (os canais que podem recebê-la), timestamp (um horário ISO 8601 em UTC, do servidor) e payload (os mesmos dados do modelo de resposta correspondente). Use os nomes dos eventos em events para decidir como atualizar a interface.',
  'Can a user receive updates for data they cannot read?':
    'Um usuário pode receber atualizações de dados que não pode ler?',
  'No. Every subscription is secured by the same permissions system used by rows, files, and presences, so a user only receives updates for resources they have permission to access. Granting read to Role.any() is what makes a resource stream to any client, including visitors who are not signed in.':
    'Não. Toda inscrição é protegida pelo mesmo sistema de permissões usado por linhas, arquivos e presenças, então o usuário só recebe atualizações dos recursos que tem permissão para acessar. Conceder leitura a Role.any() é o que transmite um recurso a qualquer cliente, incluindo visitantes sem login.',
  'What happens when the user signs in or out?':
    'O que acontece quando o usuário entra ou sai da conta?',
  'Realtime authenticates with the session that existed when the subscription was created. If you authenticate after subscribing, that subscription will not receive updates for the new user, so create the session first. When a user signs out and another signs in, call realtime.disconnect() and subscribe again for the new session.':
    'O Realtime autentica com a sessão que existia quando a inscrição foi criada. Se você autenticar depois de se inscrever, essa inscrição não receberá atualizações do novo usuário, então crie a sessão primeiro. Quando um usuário sair e outro entrar, chame realtime.disconnect() e inscreva-se de novo para a nova sessão.',
  'How does presence work?': 'Como funciona a presença?',
  'A presence is a short-lived record tied to a user, with a userId, a free-form status string, an optional metadata object, and an expiresAt timestamp. It is durable, so you can list presences at any time to see who is here, and live, so every change fires upsert, update, and delete events on the presences channels. Keep a record alive with a heartbeat, or use realtime.upsertPresence() so it is removed when the connection closes.':
    'Uma presença é um registro de curta duração vinculado a um usuário, com userId, uma string de status livre, um objeto metadata opcional e um timestamp expiresAt. Ela é durável, então você pode listar as presenças a qualquer momento para ver quem está aqui, e é ao vivo, então cada mudança dispara eventos de upsert, atualização e exclusão nos canais de presences. Mantenha o registro ativo com um heartbeat ou use realtime.upsertPresence() para que ele seja removido quando a conexão for fechada.',
  'A presence is a short-lived record tied to a user, with a userId, a free-form status, optional metadata, and an expiresAt timestamp. It is durable, so you can list presences at any time, and live, so every change fires upsert, update, and delete events. Keep a record alive with a heartbeat, or use realtime.upsertPresence() so it is removed when the connection closes.':
    'Uma presença é um registro de curta duração vinculado a um usuário, com userId, um status livre, metadados opcionais e um timestamp expiresAt. Ela é durável, então você pode listar as presenças a qualquer momento, e é ao vivo, então cada mudança dispara eventos de upsert, atualização e exclusão. Mantenha o registro ativo com um heartbeat ou use realtime.upsertPresence() para que ele seja removido quando a conexão for fechada.',
  'Can I use Realtime from a Server SDK with an API key?':
    'Posso usar o Realtime em um SDK de servidor com uma chave de API?',
  'Not today. Realtime subscriptions are a client SDK feature and are not offered for Server SDKs with an API key. Presence records are the exception: they are also a regular HTTP resource, so server code can write them with an API key that has the presences.write scope and clients will see the change live.':
    'Hoje, não. As inscrições do Realtime são um recurso dos SDKs de cliente e não estão disponíveis nos SDKs de servidor com chave de API. Os registros de presença são a exceção: eles também são um recurso HTTP comum, então o código do servidor pode gravá-los com uma chave de API que tenha o escopo presences.write, e os clientes veem a mudança ao vivo.',
  'Can I point the SDK at a custom WebSocket endpoint?':
    'Posso apontar o SDK para um endpoint WebSocket personalizado?',
  'Yes. The SDK derives the Realtime endpoint from your Appwrite endpoint, which is wss://<REGION>.cloud.appwrite.io/v1/realtime by default. If you run Appwrite behind a custom proxy and moved the Realtime route, call setEndpointRealtime on the client with your own value.':
    'Sim. O SDK deriva o endpoint do Realtime do seu endpoint do Appwrite. O padrão é wss://<REGION>.cloud.appwrite.io/v1/realtime. Se você roda o Appwrite atrás de um proxy próprio e mudou a rota do Realtime, chame setEndpointRealtime no cliente com o seu valor.',
  'One connection, many subscriptions': 'Uma conexão, muitas inscrições',
  'Create a Realtime client once and every subscription shares a single WebSocket. Add one with subscribe(), replace its channels or queries with update(), and drop it with unsubscribe() without reconnecting the client. Call disconnect() when you want to close everything at once, like on sign out or app teardown.':
    'Crie um cliente do Realtime uma vez e todas as inscrições compartilham um único WebSocket. Adicione uma com subscribe(), substitua os canais ou as consultas com update() e remova-a com unsubscribe(), sem reconectar o cliente. Chame disconnect() quando quiser fechar tudo de uma vez, como ao sair da conta ou encerrar o app.',
  'Create a Realtime client once and every subscription shares a single WebSocket. Add one with subscribe(), swap its channels or queries with update(), and drop it with unsubscribe(), all without reconnecting.':
    'Crie um cliente do Realtime uma vez e todas as inscrições compartilham um único WebSocket. Adicione uma com subscribe(), troque os canais ou as consultas com update() e remova-a com unsubscribe(), tudo sem reconectar.',
  'Channels decide which resources you listen to, and the Channel helper builds them with a fluent API instead of hand-written strings. Target account events, rows, files, teams, memberships, executions, functions, and presences. Leave an ID blank to subscribe with a wildcard, or append .create(), .update(), or .delete() to narrow the stream.':
    'Os canais definem quais recursos você acompanha, e a classe auxiliar Channel monta esses canais com uma API fluente, em vez de strings escritas à mão. Acompanhe eventos de conta, linhas, arquivos, equipes, associações, execuções, funções e presenças. Deixe um ID em branco para se inscrever com um curinga ou acrescente .create(), .update() ou .delete() para restringir o stream.',
  'The Channel helper builds channel strings with a fluent API instead of hand-written text. Target rows, files, teams, executions, and presences. Leave an ID blank for a wildcard, or append .create() to narrow the stream.':
    'A classe auxiliar Channel monta as strings dos canais com uma API fluente, em vez de texto escrito à mão. Acompanhe linhas, arquivos, equipes, execuções e presenças. Deixe um ID em branco para usar um curinga ou acrescente .create() para restringir o stream.',
  'Filter events before they reach you':
    'Filtre eventos antes que cheguem até você',
  'Pass queries when you subscribe and Appwrite filters events server-side, so your callback only runs for updates that match. The methods are the ones you already use for lists: equal, notEqual, the greater than and less than comparisons, isNull, isNotNull, and the and and or combinators.':
    'Passe consultas ao se inscrever e o Appwrite filtra os eventos no servidor, então o callback só é executado para as atualizações que correspondem. Os métodos são os que você já usa em listagens: equal, notEqual, as comparações de maior que e menor que, isNull, isNotNull e os combinadores and e or.',
  'Pass queries when you subscribe and Appwrite filters events on the server, so your callback only runs for updates that match. The methods are the ones you already use for lists, from equal to isNull and or.':
    'Passe consultas ao se inscrever e o Appwrite filtra os eventos no servidor, então o callback só é executado para as atualizações que correspondem. Os métodos são os que você já usa em listagens, de equal a isNull e or.',
  'Presence that is durable and live': 'Presença durável e ao vivo',
  'A presence record carries a userId, a free-form status, an optional metadata object, and an expiresAt timestamp. List presences at any time to see who is here right now, and subscribe to the presences channels for upsert, update, and delete events in milliseconds. Use it for online dots, typing indicators, and who is viewing a document.':
    'Um registro de presença traz um userId, um status livre, um objeto metadata opcional e um timestamp expiresAt. Liste as presenças a qualquer momento para ver quem está aqui agora e inscreva-se nos canais de presences para receber eventos de upsert, atualização e exclusão em milissegundos. Use em indicadores de online, em indicadores de digitação e para mostrar quem está vendo um documento.',
  'A presence record carries a user, a free-form status, optional metadata, and an expiry. List presences to see who is here, and subscribe for upsert, update, and delete events in milliseconds.':
    'Um registro de presença traz um usuário, um status livre, metadados opcionais e uma validade. Liste as presenças para ver quem está aqui e inscreva-se para receber eventos de upsert, atualização e exclusão em milissegundos.',
  'A predictable payload on every event':
    'Um payload previsível em cada evento',
  'Each message carries the events that triggered it, the channels that can receive it, an ISO 8601 timestamp from the server, and a payload that matches the response model of the resource. Branch on the event names to tell a create from an update or a delete, then apply the payload straight to your state.':
    'Cada mensagem traz os eventos que a dispararam, os canais que podem recebê-la, um timestamp ISO 8601 do servidor e um payload que corresponde ao modelo de resposta do recurso. Use os nomes dos eventos para distinguir uma criação de uma atualização ou exclusão e aplique o payload direto no seu estado.',
  'Every message carries the events that triggered it, the channels that can receive it, a server timestamp, and a payload matching the resource response model. Branch on the event names, then apply the payload.':
    'Toda mensagem traz os eventos que a dispararam, os canais que podem recebê-la, um timestamp do servidor e um payload que corresponde ao modelo de resposta do recurso. Use os nomes dos eventos para decidir o que fazer e aplique o payload.',
  'Permission-aware subscriptions': 'Inscrições que respeitam as permissões',
  'Subscriptions use the same permissions as the rest of Appwrite, so a user only receives updates for resources they can read. Realtime uses the session you had when you subscribed, so reconnect when it changes.':
    'As inscrições usam as mesmas permissões do restante do Appwrite, então o usuário só recebe atualizações dos recursos que pode ler. O Realtime usa a sessão ativa no momento da inscrição, então reconecte quando ela mudar.',
  'Subscriptions are secured by the same permissions system as the rest of Appwrite, so a user only receives updates for resources they can read. Granting read to Role.any() is what opens a stream to every client. Realtime uses the session that existed when you subscribed, so disconnect and subscribe again when the session changes.':
    'As inscrições são protegidas pelo mesmo sistema de permissões do restante do Appwrite, então o usuário só recebe atualizações dos recursos que pode ler. Conceder leitura a Role.any() é o que abre um stream para todos os clientes. O Realtime usa a sessão que existia no momento da inscrição, então desconecte e inscreva-se de novo quando a sessão mudar.',
  'Realtime overview': 'Visão geral do Realtime',
  'Subscribe docs': 'Documentação de inscrições',
  'Channels docs': 'Documentação de canais',
  'Events reference': 'Referência de eventos',
  'Realtime queries docs': 'Documentação de consultas do Realtime',
  'Payload docs': 'Documentação de payload',
  'Realtime authentication docs': 'Documentação de autenticação do Realtime',
  'Auth presences': 'Presences na Autenticação',
  'Custom endpoint docs': 'Documentação de endpoint personalizado',
  'Realtime client': 'Cliente do Realtime',
  '1 WebSocket': '1 WebSocket',
  'Add a subscription': 'Adicione uma inscrição',
  subscribed: 'inscrito',
  'Account and teams': 'Conta e equipes',
  'Files and functions': 'Arquivos e funções',
  'Create, update, and delete events on any team.':
    'Eventos de criação, atualização e exclusão de qualquer equipe.',
  'Create, update, and delete events on any membership.':
    'Eventos de criação, atualização e exclusão de qualquer associação.',
  'Update and delete events for one specific row.':
    'Eventos de atualização e exclusão de uma linha específica.',
  'Update and delete events on any file in one bucket.':
    'Eventos de atualização e exclusão de qualquer arquivo de um bucket.',
  'Upsert, update, and delete events on any presence the subscriber can read.':
    'Eventos de upsert, atualização e exclusão de qualquer presença que o inscrito possa ler.',
  'Upsert, update, and delete events on a single presence record.':
    'Eventos de upsert, atualização e exclusão de um único registro de presença.',
  'Leave an ID blank and the helper subscribes with a wildcard.':
    'Deixe um ID em branco e a classe auxiliar faz a inscrição com um curinga.',
  'Event filters': 'Filtros de eventos',
  'Events on the channel': 'Eventos no canal',
  match: 'corresponde',
  dropped: 'descartado',
  'Filtered on the server': 'Filtragem no servidor',
  'Your callback': 'Seu callback',
  'Who is here': 'Quem está aqui',
  'Presence record': 'Registro de presença',
  'Slides on heartbeat': 'Renovado a cada heartbeat',
  editing: 'editando',
  away: 'ausente',
  typing: 'digitando',
  'Every message carries': 'Toda mensagem traz',
  'The Appwrite events that triggered this update.':
    'Os eventos do Appwrite que dispararam esta atualização.',
  'Branch on the event name': 'Decida pelo nome do evento',
  'Member of team acme': 'Membro da equipe acme',
  'Not a member of team acme': 'Não é membro da equipe acme',
  'Event delivered': 'Evento entregue',
  'Nothing delivered': 'Nada entregue',
  'Disconnect and subscribe again when the session changes.':
    'Desconecte e inscreva-se de novo quando a sessão mudar.',
  'Appwrite events': 'Eventos do Appwrite',
  'Every subscription shares this connection.':
    'Todas as inscrições compartilham esta conexão.',
  'Web app': 'App web',
  'Mobile app': 'App mobile',
  'One WebSocket, filtered server-side.':
    'Um WebSocket, com filtros no servidor.',
  'Realtime WebSocket API': 'API WebSocket do Realtime',
  Presence: 'Presença',
  'REST API': 'API REST',
  'GraphQL API': 'API GraphQL',
  HTTP: 'HTTP',
  v18: 'v18',
  'Everything in Appwrite is realtime': 'No Appwrite, tudo é em tempo real',
  'Rows, files, function executions, sessions, teams, and presence all emit events on the same WebSocket. Subscribe once, get changes in milliseconds instead of polling, and only ever receive what the user can read.':
    'Linhas, arquivos, execuções de funções, sessões, equipes e presença emitem eventos no mesmo WebSocket. Inscreva-se uma vez e receba as mudanças em milissegundos, sem polling e sempre limitadas ao que o usuário pode ler.',
  'Every service': 'Todos os serviços',
  'Not just databases': 'Não só bancos de dados',
  'Every service publishes channels: account and sessions, teams and memberships, rows, files, function executions, and presences. The Channel helper class builds the channel string for you with a fluent API, so you can target one row or every row in a table. Leave an ID blank to subscribe with a wildcard, and append .create(), .update(), or .delete() to narrow the stream to a single event type.':
    'Cada serviço publica canais: conta e sessões, equipes e associações, linhas, arquivos, execuções de funções e presenças. A classe auxiliar Channel monta a string do canal com uma API fluente, então você pode acompanhar uma linha ou todas as linhas de uma tabela. Deixe um ID em branco para se inscrever com um curinga e acrescente .create(), .update() ou .delete() para restringir o stream a um único tipo de evento.',
  'Subscribe to your first channel and watch rows, files, executions, and presence updates arrive as they happen.':
    'Inscreva-se no seu primeiro canal e veja atualizações de linhas, arquivos, execuções e presença chegarem no momento em que acontecem.',
  'Every service publishes to a channel': 'Cada serviço publica em um canal',
  'Databases, Storage, Functions, Auth, teams, and presence all stream on the same socket. The Channel helper builds the string with a fluent API, so leave an ID blank for a wildcard or append .create() to narrow the stream.':
    'Bancos de dados, Armazenamento, Funções, Autenticação, equipes e presença transmitem pelo mesmo socket. A classe auxiliar Channel monta a string com uma API fluente: deixe um ID em branco para usar um curinga ou acrescente .create() para restringir o stream.',
  'Auth, teams, and presence': 'Autenticação, equipes e presença',
  'Built-in connection pooling': 'Pool de conexões integrado',
  'PostgreSQL spends a backend process per connection, so serverless functions and horizontally scaled app servers exhaust a specification fast. Point runtime traffic at the pooler, same hostname and credentials, and many clients share a small pool of server connections.':
    'O PostgreSQL usa um processo de backend por conexão, então funções serverless e servidores de aplicação escalados horizontalmente esgotam uma especificação rapidamente. Aponte o tráfego de runtime para o pooler, com o mesmo hostname e as mesmas credenciais, e muitos clientes compartilham um pequeno pool de conexões com o servidor.',
  'The limit comes from your specification, from 100 on the smallest tier up to a platform cap of 10,000. Since PostgreSQL spends a backend process per connection, point runtime traffic at the pooler, where many clients share a small pool of server connections. Keep migrations and long administrative sessions on a direct connection.':
    'O limite vem da especificação: de 100 no menor nível até o teto de 10.000 da plataforma. Como o PostgreSQL usa um processo de backend por conexão, aponte o tráfego de runtime para o pooler, onde muitos clientes compartilham um pequeno pool de conexões com o servidor. Mantenha migrações e sessões administrativas longas em uma conexão direta.',
  'Yes, with the standard PostgreSQL tooling you already use. Run your dump and restore over a direct connection, because tools like pg_dump expect one session for the whole run, then point your application runtime at the pooler. Any client that speaks the wire protocol works, including pgAdmin and DataGrip.':
    'Sim, com as ferramentas padrão do PostgreSQL que você já usa. Faça o dump e o restore por uma conexão direta, porque ferramentas como pg_dump esperam uma única sessão durante toda a execução, e depois aponte o runtime da aplicação para o pooler. Qualquer cliente que use o protocolo nativo do PostgreSQL funciona, incluindo pgAdmin e DataGrip.',
  'A full extension catalog, at no extra cost':
    'Um catálogo completo de extensões, sem custo extra',
  'Each database lists every extension its PostgreSQL version can install, from pgvector and PostGIS to pg_trgm, pgcrypto, and many more. Free to install, up to 50 per database.':
    'Cada banco de dados lista todas as extensões que a versão dele do PostgreSQL pode instalar, de pgvector e PostGIS a pg_trgm, pgcrypto e muitas outras. Instalação grátis, até 50 por banco de dados.',
  'The engine reports every extension this PostgreSQL version can install, so the catalog is the full set available to this database, not a short list. That includes pgvector, PostGIS, pg_trgm, pgcrypto, and many more. Installs are free, up to 50 per database. Uninstalling always cascades, so anything depending on the extension is dropped with it.':
    'O mecanismo informa todas as extensões que esta versão do PostgreSQL pode instalar, então o catálogo é o conjunto completo disponível para este banco de dados, não uma lista curta. Isso inclui pgvector, PostGIS, pg_trgm, pgcrypto e muitas outras. A instalação é grátis, até 50 por banco de dados. A desinstalação é sempre em cascata, então tudo o que depende da extensão é removido junto.',
  'Case-insensitive text type, so comparisons ignore letter case.':
    'Tipo de texto que não diferencia maiúsculas de minúsculas nas comparações.',
  'A sample of the catalog. Your database lists every extension it can install, including hstore, uuid-ossp, and many more.':
    'Uma amostra do catálogo. O seu banco de dados lista todas as extensões que pode instalar, incluindo hstore, uuid-ossp e muitas outras.',
  'Compute credits on every Pro plan':
    'Créditos de computação em todo plano Pro',
  'Specifications and pricing': 'Especificações e preços',
  'Specifications docs': 'Documentação de especificações',
  'Use the same hostname and credentials with Prisma, Drizzle, Sequelize, TypeORM, SQLAlchemy, psql, and the rest of your PostgreSQL toolchain. Copy DSN, .env, and ORM snippets from the Console Credentials tab, or follow integration guides in the docs.':
    'Use o mesmo hostname e as mesmas credenciais com Prisma, Drizzle, Sequelize, TypeORM, SQLAlchemy, psql e o restante das suas ferramentas PostgreSQL. Copie snippets de DSN, .env e ORM na aba Credenciais do Console ou siga os guias de integração na documentação.',
  'Stream video and audio with Appwrite Videos. Turn files in Storage into adaptive HLS, DASH, and CMAF streams with encoding profiles, subtitles, and scrubbing thumbnails.':
    'Transmita vídeo e áudio com o Appwrite Videos. Transforme arquivos do Armazenamento em streams adaptativos HLS, DASH e CMAF, com perfis de codificação, legendas e miniaturas na linha do tempo.',
  'Adaptive video streaming from your Storage files':
    'Streaming de vídeo adaptativo direto dos seus arquivos no Armazenamento',
  'Turn video and audio files into HLS, DASH, and CMAF streams with an encoding ladder, subtitles, and scrubbing thumbnails. First frame under 100 ms, by design. One API, in the same project as your Auth, Databases, and Storage.':
    'Transforme arquivos de vídeo e áudio em streams HLS, DASH e CMAF com uma escada de bitrates, legendas e miniaturas na linha do tempo. Projetado para exibir o primeiro quadro em menos de 100 ms. Uma única API, no mesmo projeto que Autenticação, Bancos de dados e Armazenamento.',
  'Start streaming with Videos': 'Comece a transmitir seus vídeos',
  'Upload a file to Storage, create a video, and get an adaptive stream URL for any HLS or DASH player.':
    'Envie um arquivo para o Armazenamento, crie um vídeo e receba uma URL de stream adaptativo para qualquer player HLS ou DASH.',
  'Which files can I turn into a video?':
    'Quais arquivos posso transformar em vídeo?',
  'Any video or audio file in an Appwrite Storage bucket. Create a video from the bucket and file IDs, and the source file stays in Storage untouched. Audio-only sources stream the same way but have no timeline thumbnails.':
    'Qualquer arquivo de vídeo ou áudio em um bucket do Appwrite Storage. Crie um vídeo com os IDs do bucket e do arquivo, e o arquivo de origem continua intacto no Armazenamento. Origens só de áudio são transmitidas da mesma forma, mas não têm miniaturas na linha do tempo.',
  'What is the difference between a profile and a rendition?':
    'Qual é a diferença entre um perfil e uma rendition?',
  'A profile is a reusable encoding target with a resolution, video and audio bitrate, and codec. A rendition is one encode of a video against a profile, packaged for one output. Each video has at most one rendition per profile and output. Updating a profile does not re-encode existing renditions.':
    'Um perfil é um alvo de codificação reutilizável, com resolução, bitrate de vídeo e de áudio e codec. Uma rendition é uma codificação de um vídeo com um perfil, empacotada para uma saída. Cada vídeo tem no máximo uma rendition por perfil e saída. Atualizar um perfil não recodifica as renditions existentes.',
  'Which streaming formats are supported?':
    'Quais formatos de streaming estão disponíveis?',
  'HLS, DASH, and CMAF. HLS uses MPEG-TS segments, DASH uses fMP4 segments, and CMAF encodes fMP4 once and exposes both an HLS and a DASH master manifest. Players request the master manifest and follow it to renditions, segments, and subtitles.':
    'HLS, DASH e CMAF. O HLS usa segmentos MPEG-TS, o DASH usa segmentos fMP4 e o CMAF codifica fMP4 uma única vez e expõe um manifesto mestre HLS e outro DASH. Os players pedem o manifesto mestre e, a partir dele, chegam às renditions, aos segmentos e às legendas.',
  'How do subtitles work?': 'Como funcionam as legendas?',
  'Upload a WebVTT or SubRip file to Storage and attach it to a video with a name and an ISO 639-2 language code. Uploads are converted to WebVTT and segmented for streaming. Subtitle tracks embedded in the source are extracted automatically during the first encoding job, and you can retag their language at any time.':
    'Envie um arquivo WebVTT ou SubRip para o Armazenamento e anexe-o a um vídeo com um nome e um código de idioma ISO 639-2. Os arquivos enviados são convertidos para WebVTT e segmentados para streaming. As faixas de legenda incorporadas na origem são extraídas automaticamente no primeiro job de codificação, e você pode trocar o idioma delas a qualquer momento.',
  'What happens when I delete a video?':
    'O que acontece quando excluo um vídeo?',
  'Deleting a video removes its renditions, captions, timeline thumbnails, and transcoded segments. Deleting a profile keeps the renditions that were already encoded with it.':
    'Excluir um vídeo remove as renditions, as legendas, as miniaturas da linha do tempo e os segmentos transcodificados. Excluir um perfil mantém as renditions que já foram codificadas com ele.',
  'How do you reach a first frame under 100 ms?':
    'Como vocês chegam ao primeiro quadro em menos de 100 ms?',
  'The pipeline is designed for that startup budget. Players load a small master manifest, pick a rendition from the ladder that the connection can fetch immediately, and request a short first segment instead of the source file. Use the inspector to watch time to first frame on a real session.':
    'O pipeline foi projetado para essa meta de tempo de início. Os players carregam um manifesto mestre pequeno, escolhem na escada uma rendition que a conexão consegue baixar imediatamente e pedem um primeiro segmento curto, em vez do arquivo de origem. Use o inspetor para acompanhar o tempo até o primeiro quadro em uma sessão real.',
  'Who can manage videos in my organization?':
    'Quem pode gerenciar vídeos na minha organização?',
  'Videos follows your organization roles. The videos.read and videos.write scopes control who can view and manage videos, renditions, and captions. The project.videos.profiles.read and project.videos.profiles.write scopes cover encoding profiles.':
    'O acesso aos vídeos segue os papéis da organização. Os escopos videos.read e videos.write controlam quem pode ver e gerenciar vídeos, renditions e legendas. Os escopos project.videos.profiles.read e project.videos.profiles.write cobrem os perfis de codificação.',
  'Start from any file in Storage':
    'Comece com qualquer arquivo do Armazenamento',
  'Create a video from a file that is already in a Storage bucket. The first encoding job probes codecs, resolution, frame rate, duration, and bitrate, so you never parse media metadata yourself.':
    'Crie um vídeo a partir de um arquivo que já está em um bucket do Armazenamento. O primeiro job de codificação identifica codecs, resolução, taxa de quadros, duração e bitrate, então você nunca precisa extrair metadados de mídia por conta própria.',
  'Encode an adaptive bitrate ladder':
    'Codifique uma escada de bitrates adaptativa',
  'Start from resolution presets or define your own encoding profiles. Renditions encode in the background and report status and progress until they are ready to stream.':
    'Comece com predefinições de resolução ou defina seus próprios perfis de codificação. As renditions são codificadas em segundo plano e informam status e progresso até ficarem prontas para streaming.',
  'HLS, DASH, and CMAF from one source':
    'HLS, DASH e CMAF a partir de uma única origem',
  'Package each rendition for the players you support. Every output has a master manifest that players follow to the right rendition for each viewer and connection.':
    'Empacote cada rendition para os players que você usa. Cada saída tem um manifesto mestre, que leva o player à rendition certa para cada espectador e conexão.',
  'Subtitles, uploaded or extracted': 'Legendas, enviadas ou extraídas',
  'Upload WebVTT or SubRip files from Storage, or use the tracks already embedded in the source. Tag each track with a language, choose a default, and players pick it up from the manifest.':
    'Use arquivos WebVTT ou SubRip do Armazenamento ou as faixas já incorporadas na origem. Marque cada faixa com um idioma e escolha a padrão: os players leem tudo do manifesto.',
  'Scrubbing thumbnails on the timeline':
    'Miniaturas ao percorrer a linha do tempo',
  'Generate sprite sheets with a WebVTT index so viewers see a preview frame while they scrub.':
    'Gere sprite sheets com um índice WebVTT para que os espectadores vejam um quadro de prévia enquanto percorrem o vídeo.',
  'Play anywhere': 'Reproduza em qualquer lugar',
  'Hand the master manifest URL to hls.js, dash.js, Shaka Player, AVPlayer, or ExoPlayer. Or copy an embed snippet from the Console and drop it into any page.':
    'Passe a URL do manifesto mestre para hls.js, dash.js, Shaka Player, AVPlayer ou ExoPlayer. Ou copie um snippet de incorporação do Console e cole em qualquer página.',
  'One rendition per profile and output. Encode the same profile for more than one output.':
    'Uma rendition por perfil e saída. Codifique o mesmo perfil para mais de uma saída.',
  'For Safari, iOS, tvOS, and hls.js on every other browser.':
    'Para Safari, iOS, tvOS e hls.js em todos os outros navegadores.',
  'For dash.js, Shaka Player, ExoPlayer, and smart TVs.':
    'Para dash.js, Shaka Player, ExoPlayer e smart TVs.',
  'Encode fMP4 segments once and serve both an HLS and a DASH master.':
    'Codifique os segmentos fMP4 uma única vez e sirva um manifesto mestre HLS e outro DASH.',
  'Uploads are converted to WebVTT and segmented for streaming. Retag an embedded track from und to its real language without replacing the file.':
    'Os arquivos enviados são convertidos para WebVTT e segmentados para streaming. Troque a tag de uma faixa incorporada de und para o idioma real sem substituir o arquivo.',
  English: 'Inglês',
  Hebrew: 'Hebraico',
  'Scrubbing preview': 'Prévia ao percorrer o vídeo',
  Encode: 'Codificar',
  Stream: 'Stream',
  'Probed metadata': 'Metadados detectados',
  '3 outputs': '3 saídas',
  'HLS, DASH, and CMAF': 'HLS, DASH e CMAF',
  Adaptive: 'Adaptativo',
  Timeline: 'Linha do tempo',
  'Scrubbing thumbnails': 'Miniaturas na linha do tempo',
  'Any player': 'Qualquer player',
  'Web, iOS, and Android': 'Web, iOS e Android',
  'From the first encode': 'Da primeira codificação',
  'Source stays in Storage': 'A origem fica no Armazenamento',
  'The original file is never replaced':
    'O arquivo original nunca é substituído',
  'Default project ladder': 'Escada padrão do projeto',
  'Add a profile for any other bitrate':
    'Adicione um perfil para qualquer outro bitrate',
  'Upload or extract': 'Envie ou extraia',
  'Retag an embedded track without replacing the file':
    'Troque o idioma de uma faixa incorporada sem substituir o arquivo',
  'Poster frame included': 'Imagem de capa inclusa',
  'Same sprites, same index': 'Mesmos sprites, mesmo índice',
  'Master manifest URL': 'URL do manifesto mestre',
  'Inspect quality as viewers play':
    'Inspecione a qualidade durante a reprodução',
  'Pop the inspector out beside any video in the Console. Watch a live experience score for that session, then drill into buffer, bitrate, dropped frames, and diagnostics when a stream misses the sub 100 ms first frame.':
    'Abra o inspetor em uma janela ao lado de qualquer vídeo no Console. Acompanhe ao vivo a nota da experiência daquela sessão e veja em detalhes buffer, bitrate, quadros perdidos e diagnósticos quando um stream não atingir o primeiro quadro em menos de 100 ms.',
  'Live experience score': 'Nota da experiência ao vivo',
  'Follows the playing video': 'Acompanha o vídeo em reprodução',
  'Pop out beside the player': 'Abra em uma janela ao lado do player',
  '100 ms': '100 ms',
  'To first frame': 'Até o primeiro quadro',
  'First frame': 'Primeiro quadro',
  'Web, mobile, and native': 'Web, mobile e nativo',
  'Embed a built-in player': 'Incorpore um player pronto',
  'Copy an iframe from the Console and drop the Appwrite player on any page. Set a start time, choose captions, lock a rendition, or leave quality on Auto. The stream is designed for a first frame in under 100 ms.':
    'Copie um iframe do Console e coloque o player do Appwrite em qualquer página. Defina o tempo de início, escolha as legendas, fixe uma rendition ou deixe a qualidade no automático. O stream foi projetado para exibir o primeiro quadro em menos de 100 ms.',
  'Use any player on any platform':
    'Use qualquer player em qualquer plataforma',
  'Prefer your own player? The same master manifest works with hls.js, Shaka Player, and Video.js on the web, AVPlayer on Apple platforms, ExoPlayer on Android, and the usual Flutter and React Native players.':
    'Prefere usar seu próprio player? O mesmo manifesto mestre funciona com hls.js, Shaka Player e Video.js na web, AVPlayer nas plataformas da Apple, ExoPlayer no Android e os players mais comuns de Flutter e React Native.',
  Autoplay: 'Reprodução automática',
  'Embed on any page': 'Incorpore em qualquer página',
  'Flutter · React Native': 'Flutter · React Native',
  'First frame under 100 ms': 'Primeiro quadro em menos de 100 ms',
  'Press play, see picture in under 100 ms':
    'Dê o play e veja a imagem em menos de 100 ms',
  'No waiting on the whole file. Manifests are built from metadata held in memory, and every segment comes from the nearest of 120+ CDN PoPs, so picture lands before anyone notices.':
    'Sem esperar o arquivo inteiro. Os manifestos são montados com metadados mantidos em memória, e cada segmento vem do mais próximo dos mais de 120 PoPs da CDN, então a imagem aparece antes que alguém perceba a espera.',
  'Master manifest': 'Manifesto mestre',
  'First segment': 'Primeiro segmento',
  'Appwrite stream': 'Stream do Appwrite',
  'Init segment': 'Segmento de init',
  'Progressive download': 'Download progressivo',
  'Whole file first': 'Arquivo inteiro primeiro',
  'Still downloading, no picture yet': 'Ainda baixando, sem imagem',
  budget: 'de meta',
  'to spare': 'de folga',
  'Segment to paint a frame': 'Segmento para exibir um quadro',
  'Picture on screen': 'Imagem na tela',
  'Climbs the ladder': 'Sobe de qualidade',
  'Demo video by McPix22': 'Vídeo de demonstração: McPix22',
  '[Water rushing]': '[Água correndo]',
  'Appwrite player': 'Player do Appwrite',
  'Manifests, from memory': 'Manifestos, da memória',
  'Segments, from the nearest PoP': 'Segmentos, do PoP mais próximo',
  'Manifest, built from metadata in memory':
    'Manifesto, montado com metadados em memória',
  'CDN PoPs keep every segment close to viewers':
    'PoPs da CDN mantêm cada segmento perto dos espectadores',
  'Encode on CPU, or on dedicated GPUs':
    'Codifique em CPU ou em GPUs dedicadas',
  'Every plan encodes renditions on CPU in the background. On Enterprise, dedicated GPUs get long and 4K videos ready in a fraction of the time.':
    'Todos os planos codificam renditions em CPU, em segundo plano. No Enterprise, GPUs dedicadas deixam vídeos longos e em 4K prontos em uma fração do tempo.',
  'CPU encoding': 'Codificação em CPU',
  'Every plan': 'Todos os planos',
  'Renditions encode in the background on every plan and report status and progress until each one is ready to stream.':
    'Em todos os planos, as renditions são codificadas em segundo plano e informam status e progresso até cada uma ficar pronta para streaming.',
  'Any profile, any output': 'Qualquer perfil, qualquer saída',
  'Status and progress on every rendition':
    'Status e progresso de cada rendition',
  'GPU encoding': 'Codificação em GPU',
  'Encode on dedicated GPUs to get long and 4K videos ready in a fraction of the time, with no queue behind other uploads.':
    'Codifique em GPUs dedicadas para ter vídeos longos e em 4K prontos em uma fração do tempo, sem fila atrás de outros uploads.',
  'Dedicated GPUs for your organization':
    'GPUs dedicadas para a sua organização',
  'Built for long and 4K sources': 'Feita para vídeos longos e em 4K',
  'Built for coding agents': 'Feito para agentes de programação',
  "Connect the Appwrite MCP server and your agent can create a database, install pgvector, branch it to test a migration, and run SQL without leaving the chat. Every change carries the agent's reason into your project's Activity log, so you can see what it did and why.":
    'Conecte o servidor MCP do Appwrite e seu agente pode criar um banco de dados, instalar o pgvector, abrir uma branch para testar uma migração e executar SQL sem sair do chat. Cada mudança registra o motivo informado pelo agente no log de Atividade do projeto, então você vê o que ele fez e por quê.',
  'MCP server docs': 'Documentação do servidor MCP',
  'Appwrite for agents': 'Appwrite para agentes',
  'Appwrite MCP server': 'Servidor MCP do Appwrite',
  Provisioned: 'Provisionado',
  'Reason saved to Activity': 'Motivo salvo em Atividade',
  'Can AI coding agents create and manage these databases?':
    'Agentes de programação com IA podem criar e gerenciar esses bancos de dados?',
  "Yes. The Appwrite MCP server exposes the whole PostgreSQL lifecycle as tools, so Claude Code, Cursor, Codex, or any MCP client can create a database, install extensions like pgvector, open a branch with its own expiry, run SQL, and take backups. Writes are marked as changes, so agents that read tool annotations ask before running them, and each one is logged with the agent's reason.":
    'Sim. O servidor MCP do Appwrite expõe todo o ciclo de vida do PostgreSQL como ferramentas, então Claude Code, Cursor, Codex ou qualquer cliente MCP pode criar um banco de dados, instalar extensões como pgvector, abrir uma branch com expiração própria, executar SQL e fazer backups. As operações de gravação são marcadas como alterações, então agentes que leem as anotações das ferramentas perguntam antes de executá-las, e cada uma é registrada com o motivo informado pelo agente.',
  'Beep: the Appwrite Cloud app for your phone':
    'Beep: o app do Appwrite Cloud para o seu celular',
  'Appwrite Beep is the free Appwrite Cloud app for iPhone, iPad, and Android. Get a push when a monitor fires, acknowledge it for your team, page the next person in line, and check usage across every project.':
    'O Appwrite Beep é o app gratuito do Appwrite Cloud para iPhone, iPad e Android. Receba um push quando um monitor disparar, reconheça o alerta em nome da equipe, acione a próxima pessoa da escala e acompanhe o uso de todos os projetos.',
  'Your projects, in your pocket': 'Seus projetos no bolso',
  'Appwrite Beep is the Appwrite Cloud app for iPhone, iPad, and Android. Get a push the moment a monitor fires, acknowledge it for your team, and check usage across every project. You choose what reaches you.':
    'O Appwrite Beep é o app do Appwrite Cloud para iPhone, iPad e Android. Receba um push no momento em que um monitor disparar, reconheça o alerta em nome da equipe e acompanhe o uso de todos os projetos. Você escolhe o que chega até você.',
  'On the App Store and Google Play': 'Na App Store e no Google Play',
  'All your organizations and projects':
    'Todas as suas organizações e projetos',
  'Acknowledge, snooze, or mute': 'Reconheça, adie ou silencie',
  '30 minutes to 24 hours': 'De 30 minutos a 24 horas',
  'Rings through silent mode on Android':
    'No Android, toca mesmo no modo silencioso',
  'What is Appwrite Beep?': 'O que é o Appwrite Beep?',
  'Beep is the Appwrite Cloud app for your phone. It pushes alerts from your monitors as they fire and resolve, lets you acknowledge, snooze, and escalate them, and shows usage, Appwrite Cloud status, and the changelog for every organization and project you belong to.':
    'O Beep é o app do Appwrite Cloud para o celular. Ele envia os alertas dos seus monitores quando disparam e quando são resolvidos, permite reconhecer, adiar e escalonar cada um e mostra o uso, o status do Appwrite Cloud e o changelog de todas as organizações e projetos de que você faz parte.',
  'Is Beep free?': 'O Beep é gratuito?',
  'Yes. Beep is free on the App Store and Google Play, with no ads or in-app purchases. Sign in with your Appwrite Cloud account. The monitors that send alerts follow your organization’s plan.':
    'Sim. O Beep é gratuito na App Store e no Google Play, sem anúncios nem compras no app. Entre com a sua conta do Appwrite Cloud. Os monitores que enviam alertas seguem o plano da organização.',
  'Which notifications reach my phone?':
    'Quais notificações chegam ao meu celular?',
  'Alerts from usage monitors, budget thresholds, and HTTP, DNS, TCP, and SMTP endpoint checks when they fire, and when they resolve if you want, plus a push when Appwrite publishes a changelog entry. Appwrite Cloud incidents show in the Updates tab.':
    'Alertas de monitores de uso, de orçamento e de verificações de endpoint HTTP, DNS, TCP e SMTP quando disparam e, se você quiser, quando são resolvidos, além de um push sempre que o Appwrite publica uma novidade no changelog. Os incidentes do Appwrite Cloud aparecem na aba Atualizações.',
  'Appwrite Monitors': 'Appwrite Monitors',
  'Who gets a push when a monitor fires?':
    'Quem recebe um push quando um monitor dispara?',
  'The organization roles the monitor notifies, Owners by default, on every phone where they are signed in to Beep. With an escalation, each step notifies its roles and people in turn until someone acknowledges the alert or it resolves. The same people also get an email and a Console notification.':
    'Os papéis da organização que o monitor notifica, por padrão os proprietários, em todos os celulares em que essas pessoas entraram no Beep. Com um escalonamento, cada etapa notifica os papéis e as pessoas dela, uma etapa por vez, até alguém reconhecer o alerta ou ele ser resolvido. As mesmas pessoas também recebem um e-mail e uma notificação no Console.',
  'Can I stop notifications without missing alerts?':
    'Posso parar as notificações sem perder alertas?',
  'Yes. Snooze one organization or all of them for 30 minutes, 1 hour, 4 hours, or 24 hours, turn off organizations and projects you don’t watch, or mute a single monitor. Snoozed alerts still fire and still show in Beep, the Console, and email. Muting a monitor also stops its emails to you.':
    'Sim. Adie as notificações de uma organização, ou de todas, por 30 minutos, 1 hora, 4 horas ou 24 horas, desative as organizações e os projetos que você não acompanha ou silencie um único monitor. Alertas adiados continuam disparando e aparecendo no Beep, no Console e no e-mail. Silenciar um monitor também interrompe os e-mails dele para você.',
  'Do critical alerts ring through silent mode?':
    'Os alertas críticos tocam mesmo no modo silencioso?',
  'On Android, yes. Monitors your team sets to Critical ring at alarm volume, even on silent, and in Do Not Disturb once you let Beep’s critical alerts override it. On iPhone, critical monitors arrive as normal notifications that follow your silent switch and Focus for now.':
    'No Android, sim. Os monitores que a equipe define como críticos tocam no volume do alarme, mesmo no silencioso, e também no Não perturbe, depois que você autoriza os alertas críticos do Beep a ignorar esse modo. No iPhone, por enquanto, os monitores críticos chegam como notificações normais, que seguem o botão de silencioso e o modo Foco.',
  'Can I create monitors in Beep?': 'Posso criar monitores no Beep?',
  'Monitors are created in the Console. In Beep you can acknowledge alerts, adjust a usage monitor’s threshold, pause or resume a monitor, and create and assign escalations.':
    'Os monitores são criados no Console. No Beep, você pode reconhecer alertas, ajustar o limite de um monitor de uso, pausar ou retomar um monitor e criar e atribuir escalonamentos.',
  'Does Beep work with self-hosted Appwrite?':
    'O Beep funciona com o Appwrite self-hosted?',
  'No. Beep signs in to Appwrite Cloud only.':
    'Não. O Beep se conecta apenas ao Appwrite Cloud.',
  'Put your projects in your pocket': 'Leve seus projetos no bolso',
  'Download Beep, sign in with your Appwrite account, and choose what reaches you.':
    'Baixe o Beep, entre com a sua conta Appwrite e escolha o que chega até você.',
  'Know the moment a monitor fires': 'Saiba na hora quando um monitor disparar',
  'Usage monitors, budget thresholds, and endpoint checks push to every phone you are signed in on, with the severity in the title and the reading in the body. Acknowledge, snooze for an hour, or mute the monitor right from the notification.':
    'Monitores de uso, alertas de orçamento e verificações de endpoint enviam um push para todos os celulares em que você entrou, com a gravidade no título e a leitura no corpo. Reconheça, adie por uma hora ou silencie o monitor direto na notificação.',
  'Know how bad it really is': 'Saiba o tamanho do problema',
  'Open an alert for the reading against its threshold, its peak, and the hours around it. Endpoint checks show the result, the response time, and when the certificate expires. Acknowledge it so your team sees you have it, adjust the threshold, or jump to the project.':
    'Abra um alerta para ver a leitura em relação ao limite, o pico e as horas em torno dele. As verificações de endpoint mostram o resultado, o tempo de resposta e quando o certificado expira. Reconheça o alerta para a equipe saber que você assumiu, ajuste o limite ou vá direto ao projeto.',
  'Page the next person in line': 'Acione a próxima pessoa da escala',
  'Give a monitor an escalation and Beep notifies each step’s roles and people in turn, right away or after a wait you choose, until someone acknowledges the alert or it resolves. Create, edit, and assign escalations from your phone.':
    'Atribua um escalonamento a um monitor e o Beep notifica os papéis e as pessoas de cada etapa, em ordem, imediatamente ou depois da espera que você escolher, até alguém reconhecer o alerta ou ele ser resolvido. Crie, edite e atribua escalonamentos pelo celular.',
  'Appwrite Cloud, at a glance': 'Um panorama do Appwrite Cloud',
  'Home shows what is firing, how Appwrite Cloud is doing, and two weeks of alerts by severity, with your projects one tap away. Switch organizations from the menu and everything follows.':
    'A tela Início mostra o que disparou, como está o Appwrite Cloud e duas semanas de alertas por gravidade, com os projetos a um toque de distância. Troque de organização pelo menu e tudo acompanha.',
  'Usage for every project': 'O uso de cada projeto',
  'Search and filter every project in the organization, with firing ones first. Open one for bandwidth, requests, storage, executions, and compute over the last day, week, or month, next to the databases, functions, sites, and users it holds.':
    'Busque e filtre todos os projetos da organização, com os que têm alertas disparados no topo. Abra um deles para ver largura de banda, requisições, armazenamento, execuções e computação do último dia, semana ou mês, ao lado dos bancos de dados, funções, sites e usuários do projeto.',
  'You choose what reaches you': 'Você escolhe o que chega até você',
  'Turn organizations and projects on or off, decide whether resolved alerts and Appwrite updates reach you, and mute a single noisy monitor. Your choices belong to your account, so they apply on every device and in the Console.':
    'Ative ou desative organizações e projetos, decida se quer receber alertas resolvidos e novidades do Appwrite e silencie só aquele monitor barulhento. As escolhas ficam na sua conta e valem em todos os dispositivos e no Console.',
  'Quiet the noise while you fix it': 'Menos barulho enquanto você resolve',
  'When one incident sends a burst of pushes, Home offers to snooze. Pause one organization or all of them for up to 24 hours. Alerts keep firing and showing in Beep, the Console, and email, and Beep tells you when notifications are back on.':
    'Quando um incidente gera uma enxurrada de pushes, a tela Início sugere adiar as notificações. Pause uma organização ou todas por até 24 horas. Os alertas continuam disparando e aparecendo no Beep, no Console e no e-mail, e o Beep avisa quando as notificações voltam.',
  'Ring through silent mode': 'Toca mesmo no modo silencioso',
  'On Android, monitors your team sets to Critical ring like an alarm, at alarm volume, even on silent, and in Do Not Disturb once you allow it. Everything else stays a normal notification.':
    'No Android, os monitores que a equipe define como críticos tocam como um alarme, no volume do alarme, mesmo no silencioso, e também no Não perturbe, depois que você autoriza. Todo o resto continua como notificação normal.',
  'Keep up with every release': 'Acompanhe cada lançamento',
  'The Updates tab shows Appwrite Cloud incidents as they happen and every changelog entry, with a push when something new ships. Read it in the app, or turn product updates off in settings.':
    'A aba Atualizações mostra os incidentes do Appwrite Cloud em tempo real e todas as novidades do changelog, com um push quando algo novo é lançado. Leia no app ou desative as novidades do produto nas configurações.',
  'On every device you carry': 'Em todos os seus dispositivos',
  'Beep runs on iPhone, iPad, Android phones and foldables, and Macs with Apple silicon. Sign in once with your Appwrite account and every device gets your alerts.':
    'O Beep roda em iPhone, iPad, celulares e dobráveis Android e Macs com Apple silicon. Entre uma vez com a sua conta Appwrite e todos os dispositivos recebem seus alertas.',
  'Now · Outbound bandwidth': 'Agora · Largura de banda de saída',
  '> 5 GB threshold · peak 6.9 GB': 'Limite > 5 GB · pico de 6,9 GB',
  Adjust: 'Ajustar',
  'Around this alert, per hour': 'Em torno deste alerta, por hora',
  Announced: 'Anunciado',
  'Open in console': 'Abrir no Console',
  'Mute this monitor': 'Silenciar este monitor',
  Budget: 'Orçamento',
  Home: 'Início',
  'Outbound bandwidth · storefront-prod':
    'Largura de banda de saída · storefront-prod',
  'Checkout API health': 'Saúde da API de checkout',
  'Budget at 100%': 'Orçamento em 100%',
  'Budget used · Organization budget':
    'Orçamento usado · Orçamento da organização',
  'Do Not Disturb': 'Não perturbe',
  'Critical alerts': 'Alertas críticos',
  'Open alert': 'Abrir alerta',
  'Ring for what matters': 'Toque só para o que importa',
  'Monitors your team sets to Critical ring this phone like an alarm, even on silent and in Do Not Disturb. Everything else stays a normal notification.':
    'Os monitores que a equipe define como críticos tocam neste celular como um alarme, mesmo no silencioso e no Não perturbe. Todo o resto continua como notificação normal.',
  'Set monitors to Critical': 'Defina monitores como críticos',
  'In the console, as a usage monitor’s severity or on a budget threshold.':
    'No Console, na gravidade de um monitor de uso ou em um alerta de orçamento.',
  'Let them override Do Not Disturb': 'Permita que ignorem o Não perturbe',
  'Android asks you to switch it on for the channel.':
    'O Android pede que você ative a opção no canal de notificações.',
  'Set the volume': 'Ajuste o volume',
  'They ring at your alarm volume.': 'Eles tocam no volume do seu alarme.',
  'iOS 16.4 or later, in light or dark mode with your system.':
    'iOS 16.4 ou posterior, no modo claro ou escuro, conforme o sistema.',
  'A dashboard layout with what is firing, usage, and projects side by side.':
    'Um layout de painel com alertas disparados, uso e projetos lado a lado.',
  'Phones and foldables, with critical alerts that ring through silent mode.':
    'Celulares e dobráveis, com alertas críticos que tocam mesmo no modo silencioso.',
  Mac: 'Mac',
  'Runs on Macs with Apple silicon, with a sidebar instead of tabs.':
    'Roda em Macs com Apple silicon, com barra lateral no lugar das abas.',
  'Your Appwrite account': 'Sua conta Appwrite',
  'Sign in with GitHub, Google, or email, with the same MFA as the Console.':
    'Entre com GitHub, Google ou e-mail, com a mesma MFA do Console.',
  'Works offline': 'Funciona offline',
  'Lose signal and Beep shows the last data it loaded, for up to 24 hours.':
    'Sem sinal, o Beep mostra os últimos dados carregados, por até 24 horas.',
  Shortcuts: 'Atalhos',
  'Long-press the app icon for firing alerts, or to snooze for an hour.':
    'Toque e segure o ícone do app para ver alertas disparados ou adiar por uma hora.',
  'Free on the App Store and Google Play, with no ads or in-app purchases.':
    'Grátis na App Store e no Google Play, sem anúncios nem compras no app.',
  'Who an alert notifies, step by step, until someone acknowledges it or it resolves.':
    'Quem um alerta notifica, etapa por etapa, até alguém reconhecer o alerta ou ele ser resolvido.',
  'Then repeats 2 more times': 'Depois, repete mais 2 vezes',
  'Your team sees that you have it, and the escalation stops.':
    'A equipe vê que você assumiu, e o escalonamento para.',
  'Create and edit escalations on the phone':
    'Crie e edite escalonamentos no celular',
  '3 firing': '3 disparados',
  '2 critical · 1 error · 2 acknowledged':
    '2 críticos · 1 erro · 2 reconhecidos',
  'Appwrite Cloud · Delayed Realtime events':
    'Appwrite Cloud · Atraso nos eventos do Realtime',
  'Alerts fired · last 14 days': 'Alertas disparados · últimos 14 dias',
  '4 critical · busiest day Nov 19, 8 alerts':
    '4 críticos · pico em 19 de nov., 8 alertas',
  'See all': 'Ver tudo',
  'Frankfurt · 379K requests in 24h': 'Frankfurt · 379 mil requisições em 24h',
  'New York · 432K requests in 24h': 'Nova York · 432 mil requisições em 24h',
  'Sydney · 58K requests in 24h': 'Sydney · 58 mil requisições em 24h',
  'Requests · 24h': 'Requisições · 24h',
  '375K previous 24h': '375 mil nas 24h anteriores',
  'In this project': 'Neste projeto',
  'Thursday, December 3': 'Quinta-feira, 3 de dezembro',
  'Your team sees you have it': 'A equipe vê que você assumiu',
  'Snooze 1 hour': 'Adiar por 1 hora',
  Snooze: 'Adiar',
  'Resolved alerts': 'Alertas resolvidos',
  'When an alert stops firing': 'Quando um alerta deixa de disparar',
  'When Appwrite publishes a changelog entry':
    'Quando o Appwrite publica uma novidade no changelog',
  'Acme Inc': 'Acme Inc',
  'Side projects': 'Projetos paralelos',
  '7 notifications in 30 minutes': '7 notificações em 30 minutos',
  'Snooze notifications while you look into it. Alerts keep showing here and in the console.':
    'Adie as notificações enquanto você investiga. Os alertas continuam aparecendo aqui e no Console.',
  'Snooze notifications': 'Adiar notificações',
  'All organizations': 'Todas as organizações',
  'No notifications from Acme Inc until then, critical alerts included, on all your devices. Alerts still fire and show here, in the console and in email.':
    'Até lá, nenhuma notificação da Acme Inc chega aos seus dispositivos, nem mesmo de alertas críticos. Os alertas continuam disparando e aparecem aqui, no Console e no e-mail.',
  'Cloud status': 'Status do Cloud',
  'Ongoing · Nov 19 at 4:14 PM': 'Em andamento · 19 de nov. às 16h14',
  'Delayed Realtime events': 'Atraso nos eventos do Realtime',
  Changelog: 'Changelog',
  'One-click APNs setup with the Appwrite CLI':
    'Configuração do APNs em um clique com a Appwrite CLI',
  'Set up APNs for an iOS app with one CLI command':
    'Configure o APNs de um app iOS com um comando da CLI',
  'Run appwrite init apns in your iOS project and the CLI sets up push notifications in one command.':
    'Execute appwrite init apns no projeto iOS e a CLI configura as notificações push em um só comando.',
  'Usage monitors for every project': 'Monitores de uso para todos os projetos',
  'Get notified when a project crosses a usage threshold, by email or on your phone.':
    'Receba um aviso quando um projeto ultrapassar um limite de uso, por e-mail ou no celular.',
  '[Critical] Egress spike on storefront-prod':
    '[Crítico] Pico de tráfego de saída em storefront-prod',
  '6.2 GB > 5 GB · storefront-prod · Acme Inc · Frankfurt':
    '6,2 GB > 5 GB · storefront-prod · Acme Inc · Frankfurt',
  '[Error] Checkout API health on checkout-api':
    '[Erro] Saúde da API de checkout em checkout-api',
  'The HTTP check of api.checkout.example.com/v1/health failed: unexpected status code (503).':
    'A verificação HTTP de api.checkout.example.com/v1/health falhou: código de status inesperado (503).',
  '[Critical] Budget at 100% on Acme Inc':
    '[Crítico] Orçamento em 100% na Acme Inc',
  '102% > 100% · Organization budget': '102% > 100% · Orçamento da organização',
  'Reviews: AI code review for every pull request':
    'Revisões: code review com IA em cada pull request',
  'Appwrite Reviews reviews every pull request on your Sites, Functions, and repositories on GitHub, GitLab, and Bitbucket. A summary, findings on the lines they concern, a verdict, and a merge confidence grade, on the same Git connection, Console, and bill as your deploys.':
    'O Appwrite Reviews revisa cada pull request dos seus sites, funções e repositórios no GitHub, GitLab e Bitbucket. Resumo, apontamentos direto nas linhas do código, veredito e nota de confiança para merge, com a mesma conexão Git, o mesmo Console e a mesma fatura dos seus deploys.',
  'Every pull request, reviewed': 'Todo pull request, revisado',
  'Appwrite Reviews reads each pull request on your Sites, Functions, and repositories, and posts a summary, findings on the lines they concern, a verdict, and a merge confidence grade. It runs on the same Git connection, Console, and bill as your deploys.':
    'O Appwrite Reviews lê cada pull request dos seus sites, funções e repositórios e publica um resumo, apontamentos direto nas linhas do código, um veredito e uma nota de confiança para merge. Tudo com a mesma conexão Git, o mesmo Console e a mesma fatura dos seus deploys.',
  'On GitHub, GitLab, and Bitbucket': 'No GitHub, GitLab e Bitbucket',
  'Merge confidence on every review': 'Confiança para merge em cada revisão',
  'Each finding checked before it posts':
    'Cada apontamento é verificado antes de ser publicado',
  'Credits from your Appwrite plan': 'Créditos do seu plano Appwrite',
  'For new Sites and Functions': 'Para novos sites e funções',
  'What is Appwrite Reviews?': 'O que é o Appwrite Reviews?',
  'Appwrite Reviews is AI code review built into Appwrite. It reviews every pull request on the repositories you turn it on for, and posts a summary, findings on the lines they concern, a verdict, and a merge confidence grade from S to F on the pull request, with the full review and its trace in the Console.':
    'O Appwrite Reviews é o code review com IA integrado ao Appwrite. Ele revisa cada pull request dos repositórios em que você o ativa e publica no próprio pull request um resumo, apontamentos direto nas linhas do código, um veredito e uma nota de confiança para merge, de S a F, com a revisão completa e o trace no Console.',
  'Which Git providers are supported?': 'Quais provedores Git são compatíveis?',
  'GitHub, GitLab, including self-managed GitLab, and Bitbucket. On GitHub the reviewer is the same Appwrite app that deploys your Sites and Functions. On GitLab and Bitbucket it comments as the account that connected the installation.':
    'GitHub, GitLab, inclusive o GitLab self-managed, e Bitbucket. No GitHub, o revisor é o mesmo app do Appwrite que faz o deploy dos seus sites e funções. No GitLab e no Bitbucket, ele comenta com a conta que conectou a instalação.',
  'When does a review run?': 'Quando uma revisão é executada?',
  'When a pull request is opened, reopened, or marked ready for review, and again when it gets new commits, which are reviewed incrementally. Mention the app with “review” to run it again. Drafts and closed pull requests are skipped.':
    'Quando um pull request é aberto, reaberto ou marcado como pronto para revisão, e de novo quando recebe novos commits, que são revisados de forma incremental. Mencione o app com “review” para executar outra vez. Rascunhos e pull requests fechados são ignorados.',
  'What does the reviewer read?': 'O que o revisor lê?',
  'The pull request and the repository: the diff, the code at the pull request’s head, the title and description, linked issues, failed checks from your other CI apps, dependency changes, and guideline files such as AGENTS.md, CLAUDE.md, and CONTRIBUTING.md. It doesn’t read your Appwrite project’s databases, files, logs, or secrets.':
    'O pull request e o repositório: o diff, o código no head do pull request, o título e a descrição, as issues vinculadas, os checks com falha dos seus outros apps de CI, as mudanças de dependências e arquivos de diretrizes como AGENTS.md, CLAUDE.md e CONTRIBUTING.md. Ele não lê os bancos de dados, os arquivos, os logs nem os segredos do seu projeto Appwrite.',
  'Does it approve pull requests?': 'Ele aprova pull requests?',
  'It posts a verdict with every review: approve, request changes, or comment. The verdict and the grade cap are decided by code from the findings, not by the model, and a pull request from someone without write access is not approved by default. Each review also posts a status check, so your branch rules can require it.':
    'Ele publica um veredito em cada revisão: aprovar, solicitar mudanças ou comentar. O veredito e o teto da nota são definidos por código, com base nos apontamentos, e não pelo modelo, e um pull request de alguém sem acesso de escrita não é aprovado por padrão. Cada revisão também publica um status check, que as regras da branch podem exigir.',
  'Can I talk to the reviewer?': 'Posso conversar com o revisor?',
  'Yes. Reply to any of its findings or mention the app with a question. It reads the code to answer, can resolve or dismiss a finding when the conversation settles it, and can save a learning for later reviews. An answer costs 1 credit, and resolving or dismissing a finding is free.':
    'Sim. Responda a qualquer apontamento ou mencione o app com uma pergunta. Ele lê o código para responder, pode resolver ou descartar um apontamento quando a conversa chega a uma conclusão e pode salvar um aprendizado para as próximas revisões. Uma resposta custa 1 crédito, e resolver ou descartar um apontamento é grátis.',
  'How is Reviews priced?': 'Como as revisões são cobradas?',
  'Reviews use credits from your Appwrite plan, with no per-seat fees. A Basic review uses 10 credits, Normal 50, and Expert 500. Free includes 100 credits a month for your organization, and Pro includes 2,000 a month per project. On paid plans, extra credits cost {price} per 100. An answer costs 1 credit. Failed reviews, skipped reviews, and replies that resolve or dismiss a finding are free.':
    'As revisões usam créditos do seu plano Appwrite, sem cobrança por licença. Uma revisão no nível Básico usa 10 créditos, no Normal, 50, e no Especialista, 500. O Free inclui 100 créditos por mês para a organização, e o Pro inclui 2.000 por mês por projeto. Nos planos pagos, créditos extras custam {price} a cada 100. Uma resposta custa 1 crédito. Revisões com falha, revisões ignoradas e respostas que resolvem ou descartam um apontamento são grátis.',
  'Does Reviews work with self-hosted Appwrite?':
    'As revisões funcionam no Appwrite self-hosted?',
  'Self-hosted instances can opt in by running the review service with their own model provider. Reviews there read the code without running commands in a sandbox.':
    'Instâncias self-hosted podem aderir rodando o serviço de revisão com o próprio provedor de modelos. Nelas, as revisões leem o código sem executar comandos em um sandbox.',
  'Review your next pull request': 'Revise seu próximo pull request',
  'Turn on Reviews for a repository, open a pull request, and get a summary, findings, and a merge confidence grade where you already work.':
    'Ative as revisões em um repositório, abra um pull request e receba um resumo, apontamentos e uma nota de confiança para merge onde você já trabalha.',
  'On where your code already ships': 'Já vem ativado onde você faz deploy',
  'Create a site or function from a repository and Review pull requests is already on. Turn it on for any other repository on GitHub, GitLab, or Bitbucket from the Repositories tab, one switch at a time or all at once.':
    'Crie um site ou uma função a partir de um repositório e a opção Revisar pull requests já vem ativada. Ative em qualquer outro repositório do GitHub, GitLab ou Bitbucket na aba Repositórios, um por vez ou todos de uma vez.',
  'A review on every pull request': 'Uma revisão em cada pull request',
  'When a pull request opens or gets new commits, the reviewer posts one summary that it edits in place: what changed, a verdict, and a merge confidence grade from S to F, with the findings, a walkthrough, and what was fixed since the last review. New commits get an incremental review of just what changed.':
    'Quando um pull request é aberto ou recebe novos commits, o revisor publica um único resumo e o atualiza no mesmo lugar: o que mudou, um veredito e uma nota de confiança para merge, de S a F, com os apontamentos, um passo a passo das mudanças e o que foi corrigido desde a última revisão. Novos commits recebem uma revisão incremental só do que mudou.',
  'Findings on the lines they concern':
    'Apontamentos direto nas linhas do código',
  'Each finding lands on the changed line with its severity, its category, and a plain explanation. When the fix is small, local, and certain, it comes as a suggested change, and every finding carries a prompt to fix it with AI.':
    'Cada apontamento fica na linha alterada, com a gravidade, a categoria e uma explicação clara. Quando a correção é pequena, local e certeira, ela vem como sugestão de mudança, e todo apontamento traz um prompt para corrigir com IA.',
  'Grounded in your code, checked before it posts':
    'Baseado no seu código, verificado antes de publicar',
  'The reviewer searches the whole repository at the pull request’s head for the code a change touches, and reads your team’s guideline files, linked issues, and failed checks from your other CI apps. On Normal and Expert it can run commands in an isolated sandbox to confirm a suspected bug, and a second model checks every finding before anything is posted.':
    'O revisor busca em todo o repositório, no head do pull request, o código que a mudança afeta e lê os arquivos de diretrizes da equipe, as issues vinculadas e os checks com falha dos seus outros apps de CI. Nos níveis Normal e Especialista, ele pode executar comandos em um sandbox isolado para confirmar uma suspeita de bug, e um segundo modelo verifica cada apontamento antes de qualquer publicação.',
  'Reply to a finding or mention the app with a question. It reads the code to answer, settles the thread when you are right, and holds its ground on bugs and security issues until the facts say otherwise. An answer costs 1 credit, and settling a finding is free.':
    'Responda a um apontamento ou mencione o app com uma pergunta. Ele lê o código para responder, encerra a conversa quando você tem razão e mantém a posição em bugs e problemas de segurança até que os fatos digam o contrário. Uma resposta custa 1 crédito, e encerrar um apontamento é grátis.',
  'It remembers how your team works': 'Ele lembra como a sua equipe trabalha',
  'Ask it to remember a preference in any pull request and it becomes a learning that later reviews and answers in that repository follow. See every learning in the Console, who asked for it, and remove the ones you no longer want.':
    'Peça para ele lembrar uma preferência em qualquer pull request e ela vira um aprendizado que as próximas revisões e respostas daquele repositório seguem. Veja no Console todos os aprendizados e quem pediu cada um, e remova os que não quer mais.',
  'Choose how hard it looks': 'Escolha o rigor da revisão',
  'Set a strength per repository. Basic reads the code with cheaper models, Normal runs commands in a sandbox, and Expert splits the work across subagents with stronger models. Each review costs credits from your plan, with no per-seat fees.':
    'Defina um nível por repositório. O Básico lê o código com modelos mais baratos, o Normal executa comandos em um sandbox e o Especialista divide o trabalho entre subagentes com modelos mais avançados. Cada revisão custa créditos do seu plano, sem cobrança por licença.',
  'Ready for your coding agents': 'Pronto para seus agentes de programação',
  'Pull requests from coding agents get reviewed like anyone else’s. The summary and every finding include a prompt to hand to your agent, and Appwrite agent skills read the review, push fixes, and ask again until the pull request reaches Tier S.':
    'Pull requests de agentes de programação são revisados como os de qualquer pessoa. O resumo e todos os apontamentos incluem um prompt para passar ao agente, e as skills de agente do Appwrite leem a revisão, enviam as correções e pedem outra até o pull request chegar ao Tier S.',
  'See what it catches': 'Veja o que ele encontra',
  'The Performance tab shows pull requests reviewed, how many were approved and how many on the first try, findings per pull request, how often findings were fixed rather than dismissed, and the median review time, by author, repository, and category.':
    'A aba Desempenho mostra os pull requests revisados, quantos foram aprovados e quantos de primeira, os apontamentos por pull request, com que frequência eles foram corrigidos em vez de descartados e a mediana do tempo de revisão, por autor, repositório e categoria.',
  'From pull request to production, on one platform':
    'Do pull request à produção, em uma só plataforma',
  'Reviews is part of the project that builds, hosts, and watches your app. The pull request it reviews deploys to Sites and Functions, Monitors watch what you merged, and Beep pages your phone when something needs you, all in one Console and on one bill.':
    'O Appwrite Reviews faz parte do mesmo projeto que compila, hospeda e monitora o seu app. O pull request revisado vai para o ar em Sites e Funções, os monitores acompanham o que passou pelo merge e o Beep aciona seu celular quando algo precisa de você, tudo em um só Console e em uma só fatura.',
  'Every finding includes a prompt to fix it with AI':
    'Cada apontamento inclui um prompt para corrigir com IA',
  'Get acme/storefront#482 to Tier S': 'Leve acme/storefront#482 ao Tier S',
  'Fix: a wrong password retries forever':
    'Corrigir: senha errada gera tentativas infinitas',
  'Edit src/auth/retry.ts: stop on 401, cap at 5 attempts':
    'Editar src/auth/retry.ts: parar em 401, limitar a 5 tentativas',
  'git push, then comment @appwrite review':
    'git push, depois comentar @appwrite review',
  Gitea: 'Gitea',
  'on src/mail/send.ts': 'em src/mail/send.ts',
  'Errors from sendEmail are swallowed':
    'Erros de sendEmail são ignorados em silêncio',
  'just now': 'agora mesmo',
  'this is fine, the queue retries failed sends.':
    'está certo assim, a fila tenta de novo os envios que falham.',
  'Confirmed in the mail queue: failed sends retry three times, then land in the dead-letter queue. Dismissing this finding.':
    'Confirmado na fila de e-mails: envios que falham são repetidos três vezes e depois vão para a dead-letter queue. Descartando este apontamento.',
  'Settling a finding is free': 'Encerrar um apontamento é grátis',
  'Reviews use your organization’s review credits.':
    'As revisões usam os créditos de revisão da sua organização.',
  'Suggested change': 'Mudança sugerida',
  'Prompt to fix with AI': 'Prompt para corrigir com IA',
  'Reply if this doesn’t apply.': 'Responda se isto não se aplica.',
  'Up to 15 inline findings per review':
    'Até 15 apontamentos inline por revisão',
  'on #491': 'em #491',
  'remember: we use early returns instead of nested ifs.':
    'lembre: usamos early returns em vez de ifs aninhados.',
  'Saved. Later reviews and answers in this repository will follow it.':
    'Salvo. As próximas revisões e respostas neste repositório vão seguir isso.',
  'Use early returns instead of nested ifs.':
    'Use early returns em vez de ifs aninhados.',
  'Never log tokens, even hashed ones.':
    'Nunca registre tokens em logs, nem mesmo com hash.',
  'Read rows with Query.select, not whole documents.':
    'Leia linhas com Query.select, não documentos inteiros.',
  'A learning can tell the reviewer to flag fewer of them.':
    'Um aprendizado pode orientar o revisor a sinalizar menos casos desse tipo.',
  'One Git connection': 'Uma só conexão Git',
  'The Appwrite Git app that deploys your Sites and Functions reviews their pull requests too.':
    'O app Git do Appwrite que faz o deploy dos seus sites e funções também revisa os pull requests deles.',
  'A summary, findings on the lines they concern, a verdict, and a grade on every pull request.':
    'Um resumo, apontamentos direto nas linhas do código, um veredito e uma nota em cada pull request.',
  'Sites and Functions': 'Sites e Funções',
  'A preview for the pull request, then production on merge, with rollbacks one click away.':
    'Um preview para o pull request e, no merge, produção, com rollback a um clique.',
  'Usage thresholds and endpoint checks tell you when what you merged misbehaves.':
    'Limites de uso e verificações de endpoint avisam quando algo que passou pelo merge dá problema.',
  'Appwrite Beep': 'Appwrite Beep',
  'The alert reaches your phone, and the next person in line if nobody acknowledges it.':
    'O alerta chega ao seu celular e, se ninguém reconhecer, à próxima pessoa da escala.',
  edited: 'editado',
  'Mergeable after minor fixes': 'Pronto para o merge após pequenas correções',
  'Sign-in now stops on a wrong password and caps retries at five. One minor finding is left: the backoff ignores the Retry-After header.':
    'O login agora para quando a senha está errada e limita as novas tentativas a cinco. Resta um apontamento leve: o backoff ignora o cabeçalho Retry-After.',
  'Latest changes': 'Últimas mudanças',
  'Stops retrying on 401 responses and adds a limit of five attempts.':
    'Deixa de tentar de novo em respostas 401 e adiciona um limite de cinco tentativas.',
  'To re-run it, comment:': 'Para executar de novo, comente:',
  'Merge confidence': 'Confiança para merge',
  'Fix with agent prompt': 'Prompt para corrigir com agente',
  Walkthrough: 'Passo a passo',
  'Fixed since the last review': 'Corrigido desde a última revisão',
  'Incremental review': 'Revisão incremental',
  'A second model checks every finding against the code before anything is posted.':
    'Um segundo modelo compara cada apontamento com o código antes de qualquer publicação.',
  'The diff and the repository': 'O diff e o repositório',
  'Read at the pull request’s head': 'Lidos no head do pull request',
  'Your team’s guidelines': 'As diretrizes da sua equipe',
  'AGENTS.md, CLAUDE.md, CONTRIBUTING.md':
    'AGENTS.md, CLAUDE.md, CONTRIBUTING.md',
  'Linked issues': 'Issues vinculadas',
  'What the change is for': 'Para que serve a mudança',
  'Failed checks': 'Checks com falha',
  'From your other CI apps': 'Dos seus outros apps de CI',
  'Dependency changes': 'Mudanças de dependências',
  'Versions bumped in the lockfile': 'Versões atualizadas no lockfile',
  'Rules your team asked it to keep':
    'Regras que a equipe pediu para ele seguir',
  'Kept 3 of 5 findings': '3 de 5 mantidos',
  Posted: 'Publicado',
  '3 comments and a summary': '3 comentários e um resumo',
  '2 min ago': 'há 2 min',
  '1 min ago': 'há 1 min',
  'Needs changes': 'Precisa de mudanças',
  'One Git app deploys and reviews': 'Um só app Git faz o deploy e a revisão',
  'Monitors: usage alerts and endpoint checks for your Appwrite project':
    'Monitores: alertas de uso e verificações de endpoint para o seu projeto Appwrite',
  'Appwrite Monitors watch your project usage and your endpoints and alert you by email, in the Console, and on your phone when a metric crosses your threshold or a check fails. Escalate, acknowledge, and act on alerts with webhooks, functions, and MCP.':
    'O Appwrite Monitors acompanha o uso do projeto e os seus endpoints e avisa por e-mail, no Console e no celular quando uma métrica ultrapassa o limite ou uma verificação falha. Escalone, reconheça e trate os alertas com webhooks, funções e MCP.',
  'Know when your project needs you':
    'Saiba quando o seu projeto precisa de você',
  'Appwrite Monitors watch your project usage and your endpoints, and tell you the moment a metric crosses your threshold or a check fails, by email, in the Console, and on your phone with Appwrite Beep.':
    'O Appwrite Monitors acompanha o uso do projeto e os seus endpoints e avisa no momento em que uma métrica ultrapassa o limite ou uma verificação falha, por e-mail, no Console e no celular com o Appwrite Beep.',
  'Usage metrics across every service': 'Métricas de uso em todos os serviços',
  'HTTP, DNS, TCP, and SMTP endpoints': 'Endpoints HTTP, DNS, TCP e SMTP',
  'Between usage checks on Pro': 'Entre as verificações de uso no Pro',
  'Until someone acknowledges': 'Até alguém reconhecer o alerta',
  'Ask your agent what is firing': 'Pergunte ao seu agente o que disparou',
  'What can Appwrite Monitors watch?':
    'O que o Appwrite Monitors pode acompanhar?',
  'Usage monitors compare one project metric with a threshold you set, such as outbound bandwidth, executions, database reads, storage, realtime connections, or webhook failures, for the whole project or a single resource. On Appwrite Cloud, endpoint checks also test an HTTP URL, a DNS record, a TCP port, or a mail server, and budget alerts watch your organization’s spend.':
    'Os monitores de uso comparam uma métrica do projeto com um limite que você define, como largura de banda de saída, execuções, leituras de banco de dados, armazenamento, conexões do Realtime ou falhas de webhook, no projeto inteiro ou em um único recurso. No Appwrite Cloud, as verificações de endpoint também testam uma URL HTTP, um registro DNS, uma porta TCP ou um servidor de e-mail, e os alertas de orçamento acompanham os gastos da organização.',
  'How are thresholds set?': 'Como os limites são definidos?',
  'A threshold is a value in the metric’s own unit, like 5 GB of outbound bandwidth or a million database reads, counted over a window from 5 minutes to 30 days or compared with the latest reading. The Console suggests one from your recent peak and shows how often it would have fired before you save.':
    'Um limite é um valor na unidade da própria métrica, como 5 GB de largura de banda de saída ou um milhão de leituras de banco de dados, somado em uma janela de 5 minutos a 30 dias ou comparado com a leitura mais recente. O Console sugere um limite com base no seu pico recente e mostra, antes de você salvar, quantas vezes ele teria disparado.',
  'Who gets notified when a monitor fires?':
    'Quem é notificado quando um monitor dispara?',
  'The organization roles a monitor notifies, Owners by default, by email, in the Console, and with a push on every phone signed in to Appwrite Beep. With an escalation, each step notifies its roles and people in turn until someone acknowledges the alert or it resolves. Members hear about an alert once when it fires and once when it resolves.':
    'Os papéis da organização que o monitor notifica, por padrão os proprietários, por e-mail, no Console e com um push em todos os celulares conectados ao Appwrite Beep. Com um escalonamento, cada etapa notifica os papéis e as pessoas dela, uma etapa por vez, até alguém reconhecer o alerta ou ele ser resolvido. Os membros são avisados uma vez quando o alerta dispara e outra quando ele é resolvido.',
  'What happens when usage recovers?':
    'O que acontece quando o uso volta ao normal?',
  'The alert resolves on its own when the condition stops holding or the next check passes, and everyone who was told it fired gets a resolved notice. Resolved alerts stay in the Alerts tab with how long they fired and how far past the threshold they went.':
    'O alerta é resolvido sozinho quando a condição deixa de valer ou a próxima verificação passa, e todos que souberam do disparo recebem um aviso de que ele foi resolvido. Os alertas resolvidos ficam na aba Alertas, com o tempo que duraram e o quanto passaram do limite.',
  'Can my code react to alerts?': 'Meu código pode reagir aos alertas?',
  'Yes. Every alert fires monitors.[monitorId].alerts.[alertId].create when it opens and an update event when it is acknowledged or resolves. Deliver them to webhooks and function triggers, or start from the Alerts to chat or Pause on usage spike function templates.':
    'Sim. Todo alerta dispara monitors.[monitorId].alerts.[alertId].create quando é aberto e um evento de update quando é reconhecido ou resolvido. Entregue esses eventos a webhooks e triggers de função, ou comece pelos templates de função Alertas no chat ou Pausar em pico de uso.',
  'Which plans include Monitors?': 'Quais planos incluem monitores?',
  'Free includes 3 usage monitors per project, checked every 15 minutes. Pro includes 25 usage monitors per project checked every minute, budget alerts, and 10 endpoint checks for your organization, with more at {price} a month each. Scale raises that to 100 usage monitors per project, 50 endpoint checks, and checks as often as every 30 seconds.':
    'O Free inclui 3 monitores de uso por projeto, verificados a cada 15 minutos. O Pro inclui 25 monitores de uso por projeto, verificados a cada minuto, alertas de orçamento e 10 verificações de endpoint para a organização, com verificações extras por {price} por mês cada. O Scale aumenta isso para 100 monitores de uso por projeto e 50 verificações de endpoint, com intervalos a partir de 30 segundos.',
  'Do Monitors work on self-hosted Appwrite?':
    'Os monitores funcionam no Appwrite self-hosted?',
  'Yes, for usage monitors, which self-hosted Appwrite evaluates every minute with the same API, SDKs, and project events. Endpoint checks, budget alerts, and pushes to Appwrite Beep run on Appwrite Cloud.':
    'Os monitores de uso, sim: o Appwrite self-hosted os avalia a cada minuto, com a mesma API, os mesmos SDKs e os mesmos eventos de projeto. Verificações de endpoint, alertas de orçamento e pushes para o Appwrite Beep rodam no Appwrite Cloud.',
  'Know before your users do': 'Saiba antes dos seus usuários',
  'Start from a monitor suggested by your own usage, and get the alert by email, in the Console, and on your phone.':
    'Comece com um monitor sugerido pelo seu próprio uso e receba o alerta por e-mail, no Console e no celular.',
  'Start from your own usage': 'Comece pelo seu próprio uso',
  'Monitors suggests its first monitors from your last 7 days of usage: an egress spike, a surge in database reads, storage growth, and failing webhooks, each with a threshold set from what your project really does. Pick one and the form opens filled in.':
    'As primeiras sugestões de monitores vêm dos seus últimos 7 dias de uso: um pico de tráfego de saída, uma disparada nas leituras de banco de dados, o crescimento do armazenamento e webhooks com falha, cada uma com um limite baseado no que o projeto realmente faz. Escolha uma e o formulário já abre preenchido.',
  'Drag the line, see what would have fired':
    'Arraste a linha e veja o que teria disparado',
  'Pick a metric and the Console charts its real history behind a dashed threshold. Drag the line, and before you save it tells you how often the monitor would have fired over the last 12 hours to 30 days, with every breach shaded red.':
    'Escolha uma métrica e o Console mostra o histórico real dela em um gráfico, com o limite em uma linha tracejada. Arraste a linha e veja, antes de salvar, quantas vezes o monitor teria disparado em um período de 12 horas a 30 dias, com cada violação destacada em vermelho.',
  'Watch any number your project produces':
    'Acompanhe qualquer número que seu projeto gera',
  'Requests, bandwidth, executions, realtime connections, active users, database reads and writes, storage, messages, webhooks, and more. Watch the whole project or a single database, bucket, function, or site, counted over 5 minutes to 30 days.':
    'Requisições, largura de banda, execuções, conexões do Realtime, usuários ativos, leituras e gravações de banco de dados, armazenamento, mensagens, webhooks e mais. Acompanhe o projeto inteiro ou um único banco de dados, bucket, função ou site, em janelas de 5 minutos a 30 dias.',
  'Know when an endpoint stops answering':
    'Saiba quando um endpoint para de responder',
  'On Appwrite Cloud, check an HTTP URL, a DNS record, a TCP port, or a mail server on the interval you choose. An HTTP check fails on any status outside 2xx, or when its certificate is about to expire, and you set the codes and the warning window.':
    'No Appwrite Cloud, verifique uma URL HTTP, um registro DNS, uma porta TCP ou um servidor de e-mail no intervalo que você escolher. Uma verificação HTTP falha com qualquer status fora de 2xx ou quando o certificado está prestes a expirar, e você define os códigos e a antecedência do aviso.',
  'Every alert says how bad it is': 'Cada alerta mostra o tamanho do problema',
  'An alert keeps the latest reading, its peak, and how far past the threshold it went. Open it for the timeline from the first firing to recovery, and acknowledge it so your team knows you have it. It resolves on its own when usage recovers or the next check passes.':
    'Um alerta guarda a leitura mais recente, o pico e o quanto passou do limite. Abra o alerta para ver a linha do tempo, do primeiro disparo à recuperação, e reconheça-o para a equipe saber que você assumiu. Ele é resolvido sozinho quando o uso volta ao normal ou a próxima verificação passa.',
  'Escalate until someone answers': 'Escalone até alguém responder',
  'Build an escalation once for your organization and pick it on any monitor. Each step notifies roles or named people, right away or after a wait, and repeats if nobody responds. It stops as soon as someone acknowledges the alert or it resolves.':
    'Crie um escalonamento uma vez para a organização e use em qualquer monitor. Cada etapa notifica papéis ou pessoas específicas, imediatamente ou depois de uma espera, e se repete se ninguém responder. O escalonamento para assim que o alerta é reconhecido ou resolvido.',
  'Email, the Console, and your phone': 'E-mail, Console e celular',
  'The people a monitor notifies get an email with a button to pause it, a notification in the Console, and a push in Appwrite Beep with Acknowledge, Snooze, and Mute. Monitors set to Critical ring Android phones through silent mode.':
    'As pessoas que um monitor notifica recebem um e-mail com um botão para pausar o monitor, uma notificação no Console e um push no Appwrite Beep com as ações Reconhecer, Adiar e Silenciar. Monitores definidos como críticos tocam em celulares Android mesmo no modo silencioso.',
  'Alerts your code can act on': 'Alertas que acionam o seu código',
  'Every alert fires a project event when it opens and again when it is acknowledged or resolves. Send it to a webhook, trigger a function, or start from a template that posts to Slack, Discord, Microsoft Teams, or Google Chat, or pauses a function or site on a usage spike.':
    'Todo alerta dispara um evento de projeto quando é aberto e outro quando é reconhecido ou resolvido. Envie o evento a um webhook, acione uma função ou comece com um template que publica no Slack, Discord, Microsoft Teams ou Google Chat, ou que pausa uma função ou um site em um pico de uso.',
  'Connect the Appwrite MCP server to Claude, Cursor, VS Code, or any MCP client. Your agent can create usage monitors and endpoint checks, list the alerts that are firing, and acknowledge them, and the same works from the server SDKs and the CLI.':
    'Conecte o servidor MCP do Appwrite ao Claude, Cursor, VS Code ou qualquer cliente MCP. Seu agente pode criar monitores de uso e verificações de endpoint, listar os alertas disparados e reconhecê-los, e o mesmo funciona com os SDKs de servidor e a CLI.',
  'Budget alerts before the bill': 'Alertas de orçamento antes da fatura',
  'Set budget alerts in your organization’s billing settings and Monitors watches how much of your budget cap this cycle has used, with up to four thresholds and the cap itself at 100%. They reach you by email and on your phone.':
    'Defina alertas de orçamento nas configurações de faturamento da organização e os monitores acompanham quanto do limite de orçamento já foi usado neste ciclo, com até quatro faixas de aviso, além do próprio limite, em 100%. Os alertas chegam por e-mail e no celular.',
  'Appwrite MCP · OAuth, no API keys':
    'Appwrite MCP · OAuth, sem chaves de API',
  'Is anything firing on storefront-prod? If it is bandwidth, acknowledge it for me.':
    'Algum alerta disparado em storefront-prod? Se for largura de banda, reconheça para mim.',
  'One alert is firing: outbound bandwidth reached 6.2 GB in the last hour, 1.2× its 5 GB threshold, for 18 minutes.':
    'Um alerta está disparado há 18 minutos: a largura de banda de saída chegou a 6,2 GB na última hora, 1,2× o limite de 5 GB.',
  'Acknowledged by Ana Silva': 'Reconhecido por Ana Silva',
  'within 1 hour': 'em 1 hora',
  '1.2× the threshold': '1,2× o limite',
  '1.4× the threshold': '1,4× o limite',
  'Email, push, and Console': 'E-mail, push e Console',
  'Budget used this cycle': 'Orçamento usado neste ciclo',
  Cap: 'Limite',
  'Over 75% of budget used · Acme Inc':
    'Mais de 75% do orçamento usado · Acme Inc',
  'Email to Owners': 'E-mail para os proprietários',
  'Update budget cap': 'Atualizar limite de orçamento',
  'HTTP check': 'Verificação HTTP',
  '14 days': '14 dias',
  '1 min': '1 min',
  '10 s': '10 s',
  'Appwrite Cloud, Pro and Scale': 'Appwrite Cloud, Pro e Scale',
  Storefront: 'Loja',
  'Storefront DNS': 'DNS da loja',
  Queue: 'Fila',
  'Mail server': 'Servidor de e-mail',
  'On call': 'Plantão',
  '2 times': '2 vezes',
  'Starts again from the first step, a monitor’s cooldown after the last one.':
    'Recomeça na primeira etapa depois do intervalo mínimo do monitor, contado a partir da última.',
  'Developers now → Ana, Ben after 10 m · repeats 2×':
    'Desenvolvedores agora → Ana, Ben após 10 min · repete 2×',
  'Owners now': 'Proprietários agora',
  'Ana Silva': 'Ana Silva',
  'Ben Okafor': 'Ben Okafor',
  'Project events': 'Eventos do projeto',
  'Function template': 'Template de função',
  'Alerts to chat': 'Alertas no chat',
  'Post alerts to Slack, Discord, Microsoft Teams, or Google Chat.':
    'Publique alertas no Slack, Discord, Microsoft Teams ou Google Chat.',
  'Pause on usage spike': 'Pausar em pico de uso',
  'Turn off a function or site when its monitor fires.':
    'Desative uma função ou um site quando o monitor correspondente disparar.',
  Cloud: 'Cloud',
  'Requests and bandwidth': 'Requisições e largura de banda',
  'Outbound bandwidth is above 5 GB':
    'A largura de banda de saída está acima de 5 GB',
  'Outbound bandwidth reached 6.2 GB in the last hour, 1.2× the threshold.':
    'A largura de banda de saída chegou a 6,2 GB na última hora, 1,2× o limite.',
  'Summed over 1 hour': 'Soma de 1 hora',
  'View alert': 'Ver alerta',
  'Pause this monitor': 'Pausar este monitor',
  'Console notification': 'Notificação no Console',
  'Twice your peak, rounded up': 'O dobro do seu pico, arredondado para cima',
  'HTTP monitor': 'Monitor HTTP',
  'DNS monitor': 'Monitor DNS',
  'TCP monitor': 'Monitor TCP',
  'SMTP monitor': 'Monitor SMTP',
  'Would have fired 2× in the last 24 hours':
    'Teria disparado 2× nas últimas 24 horas',
  'Fires when': 'Dispara quando',
  'Resolves on its own when usage recovers':
    'É resolvido sozinho quando o uso volta ao normal',
  '[Firing] Egress spike · storefront-prod':
    '[Disparado] Pico de tráfego de saída · storefront-prod',
  'Egress spike is firing': 'Pico de tráfego de saída disparou',
  '4 min ago': 'há 4 min',
  '12 min ago': 'há 12 min',
  '18 min ago': 'há 18 min',
  '12m ago': 'há 12 min',
  '18m ago': 'há 18 min',
  '2h ago': 'há 2 h',
  Frankfurt: 'Frankfurt',
  'Unexpected status code · HTTP 503': 'Código de status inesperado · HTTP 503',
  'Right away': 'Imediatamente',
  'After 10 min': 'Após 10 min',
  'After 30 min': 'Após 30 min',
  'Notified at 9:37': 'Notificados às 9h37',
  'Next, in 6 min': 'Próximo, em 6 min',
  '3 firing · 2 acknowledged': '3 disparados · 2 reconhecidos',
  'Projects in Acme Inc': 'Projetos da Acme Inc',
  'These settings belong to your console account and apply on all your devices. Emails are unaffected.':
    'Estas configurações são da sua conta no Console e valem em todos os seus dispositivos. Os e-mails não são afetados.',
  '4 hours': '4 horas',
  'Nov 19, 2026': '19 de nov. de 2026',
  'Nov 17, 2026': '17 de nov. de 2026',
  'The project, a function, or a site': 'O projeto, uma função ou um site',
  'The project or one database': 'O projeto ou um banco de dados',
  'The project, a bucket, a database, a function, or a site':
    'O projeto, um bucket, um banco de dados, uma função ou um site',
  'Read and write IOPS': 'IOPS de leitura e gravação',
  'One dedicated database': 'Um banco de dados dedicado',
  'Analytics events': 'Eventos do Analytics',
  'Analytics pageviews': 'Visualizações de página do Analytics',
  'The whole project, bot traffic excluded':
    'O projeto inteiro, sem o tráfego de bots',
  'Budget used': 'Orçamento usado',
  'Your organization, from billing settings':
    'A organização, nas configurações de faturamento',
  '5 min': '5 min',
  '15 min': '15 min',
  'After 10 minutes': 'Após 10 minutos',
  'Used by 4 monitors': 'Usado por 4 monitores',
  'Used by 1 monitor': 'Usado por 1 monitor',
  'Peak hour 2.4 GB': 'Hora de pico: 2,4 GB',
  'Peak hour 380K': 'Hora de pico: 380 mil',
  'Now 18 GB': 'Agora: 18 GB',
  'Peak hour 3': 'Hora de pico: 3',
  'Ready to merge': 'Pronto para o merge',
  'Needs changes before merging': 'Precisa de mudanças antes do merge',
  'Significant problems': 'Problemas significativos',
  'Serious problems': 'Problemas graves',
  'Do not merge': 'Não fazer merge',
  '4 files': '4 arquivos',
  '412 reviews': '412 revisões',
  '48% first try': '48% de primeira',
  '6 critical': '6 críticos',
  'Fixed, not dismissed': 'Corrigidos, não descartados',
  Respond: 'Resposta',
  'One organization bill': 'Uma só fatura da organização',
  'Same team and roles': 'Mesma equipe e mesmos papéis',
  'No per-seat fees': 'Sem cobrança por licença',
  'Retry sign-in with backoff': 'Repetir login com backoff',
  'A wrong password retries forever': 'Senha errada gera tentativas infinitas',
  'The loop has no exit when signIn rejects with invalid credentials. Stop on a 401 and cap the attempts.':
    'O loop não tem saída quando signIn rejeita com credenciais inválidas. Pare em um 401 e limite as tentativas.',
  'Token is logged before it is hashed':
    'Token é registrado no log antes do hash',
  'The raw session token reaches your logs on every sign-in. Log the session ID instead.':
    'O token de sessão bruto vai para os seus logs a cada login. Registre o ID da sessão no lugar dele.',
  '10 credits per review': '10 créditos por revisão',
  '50 credits per review': '50 créditos por revisão',
  '500 credits per review': '500 créditos por revisão',
  'Every org': 'Todas as orgs',
  'From the push': 'Direto no push',
  'Every PR': 'Todo PR',
  'S to F': 'De S a F',
  'No seats': 'Sem licenças',
  'On by default': 'Ativado por padrão',
  '4 checks': '4 verificações',
  'Free of charge': 'Sem custo',
  'Stop on a 401 and cap the attempts.':
    'Pare ao receber um 401 e limite as tentativas.',
  'of visitors signed in': 'dos visitantes fizeram login',
  'By plan': 'Por plano',
  'Custom events': 'Eventos personalizados',
  'One event stream': 'Um só fluxo de eventos',
  'Client and server events land in the same reports.':
    'Eventos de cliente e de servidor aparecem nos mesmos relatórios.',
  'One pageview': 'Uma visualização de página',
  Field: 'Campo',
  Stored: 'Armazenado',
  'Raw values are used in memory to derive what is stored, then dropped. Nothing personal reaches the database.':
    'Os valores brutos são usados na memória para derivar o que é armazenado e depois descartados. Nada pessoal chega ao banco de dados.',
  'open rate': 'de taxa de abertura',
  'Your order is on its way': 'Seu pedido está a caminho',
  delivered: 'entregues',
  'Agents: models and tools they call':
    'Agentes: modelos e ferramentas que eles chamam',
  'Top sources': 'Principais origens',
  'Which bots hit /pricing this week? Anything worth blocking?':
    'Quais bots acessaram /pricing esta semana? Vale a pena bloquear algum?',
  '3,740 bot visits on /pricing, 31% of its traffic. AggressiveScraper is up 340% on last week.':
    '3.740 visitas de bots em /pricing, 31% do tráfego da página. O AggressiveScraper subiu 340% em relação à semana passada.',
  'Block it with a Firewall rule?': 'Bloquear com uma regra do Firewall?',
  'Top agents': 'Principais agentes',
  'Your Site': 'Seu site',
  'Same project, no keys to copy': 'Mesmo projeto, sem chaves para copiar',
  'From CI': 'Via CI',
  'Spring campaign went live': 'Campanha de primavera no ar',
  People: 'Pessoas',
  'Source is github.com': 'Origem é github.com',
  'vs previous': 'vs. período anterior',
  '2 sync': '2 síncronas',
  'On from the moment you create a site':
    'Ativo desde o momento em que você cria um site',
  'Leave Enable analytics on when you create an Appwrite Site and every production page carries the tracker. No script to paste, no tag manager, nothing to redeploy. Preview deployments stay out of your numbers, and each site shows its visitors, top sources, and trend on its own page.':
    'Deixe a opção Ativar Analytics ligada ao criar um site no Appwrite Sites, e todas as páginas de produção já saem com o rastreador. Sem script para colar, sem gerenciador de tags e sem novo deploy. Os deploys de preview ficam fora dos números, e cada site mostra visitantes, principais origens e tendência na própria página.',
  'Your visitors, by name': 'Seus visitantes, pelo nome',
  'Turn on user identification and events from a signed-in session carry the user’s ID from Appwrite Auth. Analytics shows them as people, with photo and name, ranked by visits. See who is online right now, open any user to their pages and events, and find an Analytics tab on every user in Auth. Anonymous visitors stay anonymous.':
    'Ative a identificação de usuários, e os eventos de uma sessão autenticada passam a levar o ID do usuário no Appwrite Auth. O Analytics mostra essas pessoas com foto e nome, ordenadas por visitas. Veja quem está online agora, abra qualquer usuário para ver páginas e eventos e encontre uma aba Analytics em cada usuário na Autenticação. Visitantes anônimos continuam anônimos.',
  'Visitors docs': 'Documentação de visitantes',
  'Every number that matters, on one page':
    'Todos os números que importam, em uma página',
  'Visitors, visits, pageviews, bounce rate, visit duration, and engagement time over any range, compared with the previous period, with live visitors as they arrive. Break traffic down by page, source, campaign, location, and device, and click any value to filter the whole dashboard.':
    'Visitantes, visitas, visualizações de página, taxa de rejeição, duração da visita e tempo de engajamento em qualquer período, comparados com o período anterior, e visitantes ao vivo conforme chegam. Detalhe o tráfego por página, origem, campanha, localização e dispositivo, e clique em qualquer valor para filtrar o painel inteiro.',
  'Dashboard docs': 'Documentação do painel',
  'Notes that explain the spikes': 'Notas que explicam os picos',
  'Mark a release, a campaign, or an incident on the day it happened. Hover the chart and click to add a note, or post one from your deploy pipeline with an API key. Each note shows as a badge on the chart with its text in the tooltip, for everyone in the project, so a jump in traffic always has its reason next to it.':
    'Marque uma versão, uma campanha ou um incidente no dia em que aconteceu. Passe o cursor sobre o gráfico e clique para adicionar uma nota, ou envie uma pelo seu pipeline de deploy com uma chave de API. Cada nota aparece como um marcador no gráfico, com o texto na dica, para todos no projeto. Assim, um salto no tráfego sempre vem acompanhado do motivo.',
  'Notes docs': 'Documentação de notas',
  'Private by design, not by setting':
    'Privado desde a concepção, sem depender de configuração',
  'Nothing is stored in the browser, raw IP addresses never reach the database, and visitor identifiers expire every day. Signed-in users are linked only when you turn it on, and only by your project’s own user IDs.':
    'Nada é armazenado no navegador, endereços IP completos nunca chegam ao banco de dados e os identificadores de visitantes expiram todo dia. Usuários autenticados só são vinculados quando você ativa essa opção, e apenas pelos IDs de usuário do seu projeto.',
  'Privacy docs': 'Documentação de privacidade',
  'Websites, mobile apps, and AI agents': 'Sites, apps móveis e agentes de IA',
  'Pick a property type and the dashboard fits it. Websites get pages and sources. Mobile apps get screens, app versions, installs and updates, and a push funnel from received to opened, with each Appwrite Messaging message by name. Agents get the models and tools they call.':
    'Escolha um tipo de propriedade, e o painel se adapta a ele. Sites têm páginas e origens. Apps móveis têm telas, versões do app, instalações e atualizações, além de um funil de push do recebimento à abertura, com cada mensagem do Appwrite Messaging pelo nome. Agentes têm os modelos e as ferramentas que eles chamam.',
  'Properties docs': 'Documentação de propriedades',
  'See humans, bots, and AI side by side':
    'Veja humanos, bots e IA lado a lado',
  'Know how much of your traffic is people. Crawlers and agents are recognized and split by category, from GPTBot and ClaudeBot to search and social previews, while visits sent by ChatGPT, Claude, Gemini, or Perplexity land in their own AI channel. Click the humans or bots bar to filter the whole dashboard.':
    'Saiba quanto do seu tráfego vem de pessoas. Crawlers e agentes são reconhecidos e divididos por categoria, de GPTBot e ClaudeBot a buscadores e prévias de redes sociais, enquanto as visitas que chegam pelo ChatGPT, Claude, Gemini ou Perplexity ficam em um canal de IA próprio. Clique na barra de humanos ou de bots para filtrar o painel inteiro.',
  'Bots and AI docs': 'Documentação de bots e IA',
  'Custom events for the moments that matter':
    'Eventos personalizados para os momentos que importam',
  'Pageviews, outbound links, scroll depth, and engagement time are tracked automatically. Add your own events with properties for sign-ups, purchases, or any action, then plot them, filter by them, and break each property down by value like any other metric.':
    'Visualizações de página, links externos, profundidade de rolagem e tempo de engajamento são rastreados automaticamente. Adicione seus próprios eventos, com propriedades, para cadastros, compras ou qualquer ação. Depois, veja-os em gráficos, filtre por eles e detalhe cada propriedade por valor, como qualquer outra métrica.',
  'Custom events docs': 'Documentação de eventos personalizados',
  'One project, no glue code': 'Um só projeto, sem código de integração',
  'Analytics lives next to your Sites, Auth, Messaging, and Firewall, so they already know each other. Turn a suspicious country, path, or bot into a Firewall rule for your site in two clicks, and manage properties with the same API keys, SDKs, and webhooks you already use.':
    'O Analytics fica ao lado de Sites, Autenticação, Mensagens e Firewall, então tudo já está conectado. Transforme um país, caminho ou bot suspeito em regra do Firewall para o seu site em dois cliques e gerencie propriedades com as mesmas chaves de API, SDKs e webhooks que você já usa.',
  'Firewall docs': 'Documentação do Firewall',
  'Track from the browser, the app, or the server':
    'Rastreie pelo navegador, pelo app ou pelo servidor',
  'Track sites, mobile and desktop apps, and backends with Appwrite’s client and server SDKs, or send events over REST from anywhere, including an Appwrite Function. Server-side events can carry a user ID with an API key, while client code only ever sees a public property ID.':
    'Rastreie sites, apps móveis e desktop e backends com os SDKs de cliente e de servidor do Appwrite, ou envie eventos pela API REST de qualquer lugar, incluindo uma função do Appwrite. Eventos do servidor podem levar um ID de usuário com uma chave de API, enquanto o código do cliente só vê um ID de propriedade público.',
  'Server-side docs': 'Documentação de rastreamento no servidor',
  'Ask your analytics from your AI tools':
    'Consulte o seu analytics pelas ferramentas de IA',
  'Connect the Appwrite MCP server to Claude, Grok Build, VS Code, or any MCP client and ask about your traffic in plain language. Your agent pulls metrics for any range and filter, compares periods, spots which crawlers hit a page, and drafts the Firewall rule for you to approve.':
    'Conecte o servidor MCP do Appwrite ao Claude, Grok Build, VS Code ou qualquer cliente MCP e pergunte sobre o seu tráfego em linguagem natural. Seu agente busca métricas para qualquer período e filtro, compara períodos, identifica quais crawlers acessam uma página e prepara a regra do Firewall para você aprovar.',
  'Connect the Appwrite MCP server to Claude, Grok Build, VS Code, or any MCP client. Your agent can create usage monitors and endpoint checks, list the alerts that are firing, and acknowledge them, and the same works from the server SDKs and the CLI.':
    'Conecte o servidor MCP do Appwrite ao Claude, Grok Build, VS Code ou qualquer cliente MCP. Seu agente pode criar monitores de uso e verificações de endpoint, listar os alertas disparados e reconhecê-los, e o mesmo funciona com os SDKs de servidor e a CLI.',
  'Track requests, bandwidth, builds, and compute over time with breakdowns by path, asset type, or region. Inspect individual requests with status and headers, and read everything your SSR code writes to stdout and stderr in runtime logs.':
    'Acompanhe requisições, largura de banda, builds e computação ao longo do tempo, com detalhamento por caminho, tipo de asset ou região. Inspecione requisições individuais com status e cabeçalhos e leia nos logs de runtime tudo o que o seu código SSR escreve em stdout e stderr.',
  "Every deployment runs through Appwrite's build pipeline with logs you can inspect in the Console. Package manager stores for npm, pnpm, yarn, and bun are cached automatically between builds, so repeat installs skip duplicate work. Tune build and runtime CPU and memory separately when compilation needs more headroom than steady execution.":
    'Cada deploy passa pelo pipeline de build do Appwrite, com logs que você pode inspecionar no Console. Os stores dos gerenciadores de pacotes npm, pnpm, yarn e bun ficam em cache automaticamente entre os builds, então instalações repetidas não refazem trabalho. Ajuste CPU e memória de build e de runtime separadamente quando a compilação precisar de mais recursos do que a execução normal.',
  'Deploy with the framework your team already uses':
    'Faça deploy com o framework que sua equipe já usa',
  '13+ runtimes. Develop locally, deploy when ready.':
    'Mais de 13 runtimes. Desenvolva localmente e faça deploy quando estiver pronto.',
  'Analytics: built into your Appwrite hosting and auth':
    'Analytics: integrado à hospedagem e à autenticação do Appwrite',
  'Appwrite Analytics is built into Sites and Auth: turn it on when you create a site, no script to paste, and see signed-in users by name next to every visitor, bot, and AI agent. No cookies, no stored IP addresses.':
    'O Appwrite Analytics já vem integrado ao Sites e à Autenticação: ative ao criar um site, sem script para colar, e veja usuários autenticados pelo nome ao lado de cada visitante, bot e agente de IA. Sem cookies e sem endereços IP armazenados.',
  'Analytics built into your hosting and auth':
    'Analytics integrado à sua hospedagem e autenticação',
  'Turn it on when you create a site and Appwrite adds the tracker for you. Your signed-in users show up by name, next to every visitor, bot, and AI agent, without cookies or stored IP addresses.':
    'Ative ao criar um site, e o Appwrite adiciona o rastreador para você. Seus usuários autenticados aparecem pelo nome, ao lado de cada visitante, bot e agente de IA, sem cookies nem endereços IP armazenados.',
  'No script': 'Sem script',
  'Sites adds the tracker': 'O Sites adiciona o rastreador',
  'By name': 'Pelo nome',
  'Signed-in users from Auth': 'Usuários autenticados pelo Auth',
  'No cookies': 'Sem cookies',
  'Nothing stored in the browser': 'Nada armazenado no navegador',
  'Free events every month': 'Eventos grátis todo mês',
  'Ask your traffic from any AI tool':
    'Pergunte sobre o tráfego em qualquer ferramenta de IA',
  'Do I need to add a tracking script to my Appwrite Site?':
    'Preciso adicionar um script de rastreamento ao meu site no Appwrite Sites?',
  'No. Leave Enable analytics on when you create the site, or turn it on later in the site’s settings, and Appwrite adds the tracker to every page served from your production domains. Preview deployments aren’t tracked. Sites hosted anywhere else use the Web SDK or a script tag.':
    'Não. Deixe a opção Ativar Analytics ligada ao criar o site, ou ative-a depois nas configurações dele, e o Appwrite adiciona o rastreador a todas as páginas servidas nos seus domínios de produção. Os deploys de preview não são rastreados. Sites hospedados em outro lugar usam o SDK Web ou uma tag de script.',
  'Can I see which of my users visited?':
    'Consigo ver quais dos meus usuários acessaram?',
  'Yes, if they sign in with Appwrite Auth and you turn on user identification for the property. Events sent from a signed-in session then carry the user’s ID, and the Console shows those users by name and photo, ranks them by visits, lists who is online now, and adds an Analytics tab to each user in Auth. Anonymous visitors aren’t affected, and only your project’s user IDs are stored, never emails or names.':
    'Sim, se eles entram com o Appwrite Auth e você ativa a identificação de usuários na propriedade. Os eventos enviados de uma sessão autenticada passam a levar o ID do usuário, e o Console mostra esses usuários com nome e foto, ordena por visitas, lista quem está online agora e adiciona uma aba Analytics a cada usuário na Autenticação. Visitantes anônimos não são afetados, e só os IDs de usuário do seu projeto são armazenados, nunca e-mails ou nomes.',
  'Does Appwrite Analytics use cookies?': 'O Appwrite Analytics usa cookies?',
  'No. Nothing is written to the visitor’s browser: no cookies, no local storage, no session storage. Unique visitors are counted with an identifier derived on the server from the request, the site’s hostname, and a salt that rotates every 24 hours, so the same person can’t be followed from one day to the next.':
    'Não. Nada é gravado no navegador do visitante: nem cookies, nem local storage, nem session storage. Os visitantes únicos são contados com um identificador gerado no servidor a partir da requisição, do hostname do site e de um salt que muda a cada 24 horas, então não dá para acompanhar a mesma pessoa de um dia para o outro.',
  'Do I need a cookie banner or consent for Appwrite Analytics?':
    'Preciso de um banner de cookies ou de consentimento para usar o Appwrite Analytics?',
  'Appwrite Analytics is designed so you can measure traffic without one: it sets no cookies, stores no IP addresses or user agents, keeps no persistent identifiers for anonymous visitors, and honors Do Not Track. Whether a banner is required for your site depends on your jurisdiction and everything else you run, so confirm your setup with your own counsel.':
    'O Appwrite Analytics foi projetado para medir o tráfego sem isso: não grava cookies, não armazena endereços IP nem user agents, não mantém identificadores persistentes de visitantes anônimos e respeita o Do Not Track. A necessidade de um banner no seu site depende da sua jurisdição e de tudo o mais que você usa, então confirme com o seu jurídico.',
  'What data is stored for each event?':
    'Quais dados são armazenados em cada evento?',
  'The page path, hostname, referrer domain and campaign parameters, country, region and city, browser, operating system, device type, screen size bucket, and any custom properties you send. The raw IP address and user agent are used to derive location and device, then discarded. Query strings are stripped from stored URLs except for campaign parameters, so tokens and emails in links never reach your reports.':
    'O caminho da página, o hostname, o domínio de origem e os parâmetros de campanha, país, região e cidade, navegador, sistema operacional, tipo de dispositivo, faixa de tamanho de tela e as propriedades personalizadas que você enviar. O endereço IP completo e o user agent são usados para obter a localização e o dispositivo e depois descartados. As query strings são removidas das URLs armazenadas, exceto os parâmetros de campanha, então tokens e e-mails presentes em links nunca chegam aos seus relatórios.',
  'How does Appwrite Analytics handle bots and AI agents?':
    'Como o Appwrite Analytics trata bots e agentes de IA?',
  'Automated traffic is identified from its user agent and kept separate from people instead of silently dropped. You see the human versus bot split, named agents such as GPTBot, ClaudeBot, or Bingbot, and categories like AI crawler, AI assistant, and search crawler. Visits referred by AI assistants such as ChatGPT, Claude, Gemini, and Perplexity get their own AI channel, and any agent can be turned into a Firewall rule.':
    'O tráfego automatizado é identificado pelo user agent e fica separado das pessoas, em vez de ser descartado sem aviso. Você vê a divisão entre humanos e bots, agentes pelo nome, como GPTBot, ClaudeBot ou Bingbot, e categorias como crawler de IA, assistente de IA e crawler de busca. As visitas vindas de assistentes de IA, como ChatGPT, Claude, Gemini e Perplexity, têm um canal de IA próprio, e qualquer agente pode virar uma regra do Firewall.',
  'Can I mark releases and campaigns on the chart?':
    'Posso marcar versões e campanhas no gráfico?',
  'Yes. Add a note from the dashboard: hover the chart and click the day, or use Add note above it. Notes show as badges on the chart, with their text in the tooltip, for everyone in the project. To mark every deploy automatically, add notes from your pipeline over the REST API with an API key that has the analytics.write scope.':
    'Sim. Adicione uma nota pelo painel: passe o cursor sobre o gráfico e clique no dia, ou use Adicionar nota acima dele. As notas aparecem como marcadores no gráfico, com o texto na dica, para todos no projeto. Para marcar cada deploy automaticamente, adicione notas a partir do seu pipeline pela API REST, com uma chave de API que tenha o escopo analytics.write.',
  'Which platforms can I track?': 'Quais plataformas posso rastrear?',
  'Websites and web apps, mobile and desktop apps, AI agents, and backends, using Appwrite’s client and server SDKs or the REST API, including server-side tracking from an Appwrite Function. Each property has a type, web, mobile, or agent, that fits its dashboard to what you track. Client code only ever uses a public property ID, so it never needs an API key.':
    'Sites e apps web, apps móveis e desktop, agentes de IA e backends, com os SDKs de cliente e de servidor do Appwrite ou a API REST, incluindo rastreamento no servidor a partir de uma função do Appwrite. Cada propriedade tem um tipo, web, móvel ou agente, que adapta o painel ao que você rastreia. O código do cliente só usa um ID de propriedade público, então nunca precisa de uma chave de API.',
  'How long is data kept, and how do I delete it?':
    'Por quanto tempo os dados são mantidos e como posso excluí-los?',
  'Reports cover the last 30 days on Free, 90 days on Pro, and 180 days on Scale. Data older than 180 days is removed automatically. Deleting a property permanently purges all of its events.':
    'Os relatórios cobrem os últimos 30 dias no Free, 90 dias no Pro e 180 dias no Scale. Dados com mais de 180 dias são removidos automaticamente. Excluir uma propriedade apaga permanentemente todos os eventos dela.',
  'How is Appwrite Analytics priced?': 'Como o Appwrite Analytics é cobrado?',
  'Analytics is included in every Appwrite plan. Free covers one property and 50,000 events a month. Pro includes five properties and 100,000 events a month, and additional events cost {price} per 100,000.':
    'O Analytics está incluído em todos os planos do Appwrite. O Free cobre uma propriedade e 50.000 eventos por mês. O Pro inclui cinco propriedades e 100.000 eventos por mês, e os eventos adicionais custam {price} a cada 100.000.',
  'Built in, not bolted on': 'Integrado de verdade, não um acessório',
  'Create a site with analytics on, sign your users in with Auth, and see who’s visiting from the same project.':
    'Crie um site com o Analytics ativado, autentique seus usuários com o Auth e veja quem está visitando, tudo no mesmo projeto.',
  "Yes. The Appwrite MCP server exposes the whole PostgreSQL lifecycle as tools, so Claude Code, Codex, Grok Build, or any MCP client can create a database, install extensions like pgvector, open a branch with its own expiry, run SQL, and take backups. Writes are marked as changes, so agents that read tool annotations ask before running them, and each one is logged with the agent's reason.":
    'Sim. O servidor MCP do Appwrite expõe todo o ciclo de vida do PostgreSQL como ferramentas, então Claude Code, Codex, Grok Build ou qualquer cliente MCP pode criar um banco de dados, instalar extensões como pgvector, abrir uma branch com expiração própria, executar SQL e fazer backups. As operações de gravação são marcadas como alterações, então agentes que leem as anotações das ferramentas perguntam antes de executá-las, e cada uma é registrada com o motivo informado pelo agente.',
  Transforms: 'Transformações',
  Instant: 'Instantâneo',
  'Yes. Usage charts show requests, bandwidth, builds, and compute over selectable ranges, with breakdowns to see where traffic comes from. The Requests tab records every request with status code, method, path, and duration. Open a request for its request and response headers. The Logs tab keeps everything your SSR code writes to stdout and stderr, with levels, filters, search, and live tail.':
    'Sim. Os gráficos de uso mostram requisições, largura de banda, builds e computação no período que você escolher, com detalhamentos para ver de onde vem o tráfego. A aba Requisições registra cada requisição com código de status, método, caminho e duração. Abra uma requisição para ver os cabeçalhos dela e os da resposta. A aba Logs guarda tudo o que o seu código SSR escreve em stdout e stderr, com níveis, filtros, busca e acompanhamento em tempo real.',
  'Monitor traffic': 'Monitorar o tráfego',
  'Does Appwrite support passkeys?': 'O Appwrite aceita passkeys?',
  "Yes. Turn on Passkey in Auth settings and pick your app's domain. Users register a passkey after signing up, then sign in with Face ID, Touch ID, a fingerprint, or the device PIN, without an email or password. The same passkey works on your website and in your Android and iOS apps, and a passkey session also satisfies MFA.":
    'Sim. Ative Passkey nas configurações de Autenticação e escolha o domínio do seu app. Os usuários registram uma passkey depois de criar a conta e entram com Face ID, Touch ID, impressão digital ou o PIN do dispositivo, sem e-mail nem senha. A mesma passkey funciona no seu site e nos seus apps Android e iOS, e uma sessão com passkey também atende à MFA.',
  'Can users sign in with Active Directory or LDAP?':
    'Os usuários podem entrar com Active Directory ou LDAP?',
  'Yes, on Appwrite Cloud. Connect your project to an LDAP directory, such as Active Directory or OpenLDAP, under Settings > Identity servers, and users sign in with their directory username and password. The directory checks the password, so Appwrite never stores it. You can limit sign-in to one group, and each account keeps its name, email, and phone number in sync with the directory.':
    'Sim, no Appwrite Cloud. Conecte o projeto a um diretório LDAP, como Active Directory ou OpenLDAP, em Configurações > Servidores de identidade, e os usuários entram com o nome de usuário e a senha do diretório. É o diretório que confere a senha, então o Appwrite nunca a armazena. Você pode limitar o login a um grupo, e cada conta mantém nome, e-mail e telefone sincronizados com o diretório.',
  'LDAP login': 'Login com LDAP',
  'Open the Executions tab in the Console to review status, trigger, method, path, and duration for each run. Execution details include logs, errors, and headers. Request and response bodies are not logged by default for privacy. Use log() and error() in your handler for the output you want to retain. The Logs tab shows everything a deployment writes to stdout and stderr across executions, with levels, filters, and live tail.':
    'Abra a aba Execuções no Console para conferir status, trigger, método, caminho e duração de cada execução. Os detalhes incluem logs, erros e cabeçalhos. Por privacidade, os corpos de requisição e resposta não são registrados por padrão. Use log() e error() no handler para a saída que você quer manter. A aba Logs mostra tudo o que um deploy escreve em stdout e stderr em todas as execuções, com níveis, filtros e acompanhamento em tempo real.',
  'Runtime logs': 'Logs de runtime',
  'A typical function handler.': 'Um handler de função típico.',
  'Tracker added by Sites': 'Rastreador adicionado pelo Sites',
  'Users named by Auth': 'Usuários identificados pelo Auth',
  'No cookies set': 'Nenhum cookie gravado',
  'No cookies, no storage': 'Sem cookies, sem armazenamento',
  'Nothing is written to the browser, and no fingerprinting scripts run.':
    'Nada é gravado no navegador, e nenhum script de fingerprinting é executado.',
  'IP and user agent derive country and device, then are discarded.':
    'O IP e o user agent servem para obter o país e o dispositivo e depois são descartados.',
  'Identifiers expire daily': 'Identificadores expiram todo dia',
  'Visitor hashes use a salt that rotates every 24 hours.':
    'Os hashes de visitantes usam um salt que muda a cada 24 horas.',
  'Clean URLs': 'URLs limpas',
  'Query strings are stripped from pages and referrers, except campaign tags.':
    'As query strings são removidas das páginas e das origens, exceto as tags de campanha.',
  'Opt-outs respected': 'Recusas respeitadas',
  'Visitors who turn on Do Not Track are skipped by default.':
    'Visitantes com o Do Not Track ativado são ignorados por padrão.',
  'No profiles, no resale': 'Sem perfis, sem revenda',
  'No cross-site tracking or ad profiles. Your data is never sold.':
    'Sem rastreamento entre sites nem perfis para anúncios. Seus dados nunca são vendidos.',
  'Stays in your region': 'Fica na sua região',
  'Events live in the same Appwrite Cloud region as your project.':
    'Os eventos ficam na mesma região do Appwrite Cloud que o seu projeto.',
  'Retention you control': 'Retenção sob seu controle',
  'History follows your plan, and deleting a property purges it.':
    'O histórico segue o seu plano, e excluir uma propriedade apaga tudo.',
  'Location only': 'Somente a localização',
  'Device only': 'Somente o dispositivo',
  'Query stripped': 'Query string removida',
  'Domain only': 'Somente o domínio',
  'Expires at midnight': 'Expira à meia-noite',
  'cookie, device ID, fingerprint': 'cookie, ID do dispositivo, fingerprint',
  'Search crawler': 'Crawler de busca',
  'Social preview': 'Prévia para redes sociais',
  'Web SDK': 'SDK Web',
  'Mobile SDKs': 'SDKs móveis',
  'Server SDKs or REST': 'SDKs de servidor ou REST',
  'Appwrite · 9:23 AM': 'Appwrite · 9h23',
  '9:23 AM': '9h23',
  '9:41 AM': '9h41',
  'Mon, 9:00 AM · America/New_York': 'Seg., 9h · America/New_York',
  'Mon 9:00': 'Seg. 9h',
  '12 AM': '0h',
  '6 AM': '6h',
  '10 AM': '10h',
  '12 PM': '12h',
  '4 PM': '16h',
  '6 PM': '18h',
  '11 PM': '23h',
  'Nov 21': '21 nov',
  'Sep 26': '26 set',
  'Sep 27': '27 set',
  'Sep 28': '28 set',
  'Sep 29': '29 set',
  'Sep 30': '30 set',
  'Oct 1': '1º out',
  'Sep 30, 14:32:05 UTC': '30 de set., 14:32:05 UTC',
  'Sep 30, 03:00 UTC': '30 de set., 03:00 UTC',
  'Oct 1, 03:00 UTC': '1º de out., 03:00 UTC',
  'Oct 2, 03:00 UTC': '2 de out., 03:00 UTC',
  '[Warning] Budget at 75% on Acme Inc': '[Aviso] Orçamento em 75% na Acme Inc',
  '[Warning] Read surge on storefront-prod':
    '[Aviso] Pico de leituras em storefront-prod',
  '82% > 75% · Organization budget': '82% > 75% · Orçamento da organização',
  security: 'segurança',
  'Observe & protect': 'Observar e proteger',
  'Tools built for developers and agents':
    'Ferramentas feitas para desenvolvedores e agentes',
  'API-first by design. Use the Console, Realtime, SDKs, CLI, Terraform, MCP, and agent skills on the same project.':
    'API em primeiro lugar. Use o Console, o Realtime, os SDKs, a CLI, o Terraform, o MCP e as skills de agente no mesmo projeto.',
}
