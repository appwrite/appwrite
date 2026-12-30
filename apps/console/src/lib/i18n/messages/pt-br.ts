import { enCatalog, type EnCatalog } from './en'

export const ptBrCatalog: EnCatalog = {
  ...enCatalog,
  app: {
    ...enCatalog.app,
    header: {
      ...enCatalog.app.header,
      centerSearchPlaceholder: 'Buscar na documentação...',
      marketingNav: {
        ...enCatalog.app.header.marketingNav,
        products: 'Produtos',
        docs: 'Docs',
        pricing: 'Preços',
        solutions: 'Soluções',
        solutionStartups: 'Startups',
        solutionStartupsDescription: 'Lance um produto com um único backend.',
        solutionAgencies: 'Agências',
        solutionAgenciesDescription:
          'A mesma stack em todos os projetos de clientes.',
        solutionInnovationTeams: 'Equipes de inovação',
        solutionInnovationTeamsDescription:
          'Piloto no Cloud e, se der certo, Enterprise.',
        solutionEnterpriseDescription: 'Limites, suporte e deploy sob medida.',
        enterprise: 'Enterprise',
        customers: 'Clientes',
        blog: 'Blog',
        changelog: 'Changelog',
        websiteNavigation: 'Navegação do site',
        changelogNewUpdatesAria: 'Changelog, novidades',
      },
      actions: {
        ...enCatalog.app.header.actions,
        openNavigation: 'Abrir navegação',
        openWebsiteNavigation: 'Abrir navegação do site',
        create: 'Criar',
        connect: 'Conectar',
        docs: 'Docs',
        assistant: 'Agente',
        upgrade: 'Fazer upgrade',
        signIn: 'Entrar',
        signUp: 'Criar conta',
        signOut: 'Sair',
        backToOrganization: 'Voltar à organização',
      },
      createMenu: {
        ...enCatalog.app.header.createMenu,
        newProject: 'Novo projeto',
        newOrganization: 'Nova organização',
        newAgent: 'Novo agente',
        buildSection: 'Desenvolvimento',
        deploySection: 'Deploy',
        observeSection: 'Observabilidade',
        protectSection: 'Proteção',
        newDatabase: 'Novo banco de dados',
        newUser: 'Novo usuário',
        newBucket: 'Novo bucket',
        newFunction: 'Nova função',
        newSandbox: 'Novo sandbox',
        newMessage: 'Nova mensagem',
        newVideo: 'Novo vídeo',
        newAnalyticsProperty: 'Nova propriedade do Analytics',
        newMonitor: 'Novo monitor',
        newFirewallRule: 'Nova regra de firewall',
        reviewRepository: 'Revisar um repositório',
        newSite: 'Novo site',
      },
      permissions: {
        ...enCatalog.app.header.permissions,
        createProjects: 'Você não tem permissão para criar projetos.',
        createDatabases: 'Você não tem permissão para criar bancos de dados.',
        createUsers: 'Você não tem permissão para criar usuários.',
        createBuckets: 'Você não tem permissão para criar buckets.',
        createFunctions: 'Você não tem permissão para criar funções.',
        createTopics: 'Você não tem permissão para criar tópicos de mensagens.',
        createFirewallRules:
          'Você não tem permissão para criar regras de firewall.',
        createSites: 'Você não tem permissão para criar sites.',
        createSandboxes: 'Você não tem permissão para criar sandboxes.',
        createVideos: 'Você não tem permissão para criar vídeos.',
        createAnalyticsProperties:
          'Você não tem permissão para criar propriedades do Analytics.',
        createMonitors: 'Você não tem permissão para gerenciar monitores.',
        addReviewRepositories:
          'Você não tem permissão para adicionar repositórios.',
      },
      accountMenu: {
        ...enCatalog.app.header.accountMenu,
        user: 'Usuário',
        goToConsole: 'Ir para o Console',
        memberSince: 'Membro desde',
        accountId: 'ID da conta',
        copyAccountId: 'Copiar ID da conta',
        copied: 'Copiado!',
        twoFactorEnabled: '2FA ativado',
        twoFactorDisabled: '2FA desativado',
        passwordBreached: 'Altere sua senha',
        home: 'Início',
        docs: 'Docs',
        changelog: 'Changelog',
        admin: 'Admin',
        dashboard: 'Painel',
        impersonate: 'Acessar como usuário',
        hideHolidayDecorations: 'Ocultar decoração de fim de ano',
      },
      search: {
        ...enCatalog.app.header.search,
        compactPlaceholder: 'Buscar...',
      },
    },
    footer: {
      ...enCatalog.app.footer,
      groups: {
        ...enCatalog.app.footer.groups,
        quickStarts: 'Primeiros passos',
        products: 'Produtos',
        learn: 'Aprenda',
        programs: 'Soluções',
        about: 'Sobre',
        compare: 'Um contra todos',
      },
      links: {
        ...enCatalog.app.footer.links,
        docs: 'Docs',
        store: 'Loja',
        status: 'Status',
        cookieSettings: 'Configurações de cookies',
        soc2: 'Certificação SOC 2 Type II',
      },
      social: {
        ...enCatalog.app.footer.social,
        youtubeChannels: 'Canais no YouTube',
      },
      expanded: {
        ...enCatalog.app.footer.expanded,
        products: {
          ...enCatalog.app.footer.expanded.products,
          auth: 'Autenticação',
          databases: 'Bancos de dados',
          storage: 'Armazenamento',
          functions: 'Funções',
          messaging: 'Mensagens',
          videos: 'Vídeos',
          agent: 'Agente',
          hosting: 'Hospedagem',
          domains: 'Domínios',
          network: 'Rede',
          monitors: 'Monitores',
          reviews: 'Revisões',
        },
        learn: {
          ...enCatalog.app.footer.expanded.learn,
          blog: 'Blog',
          docs: 'Docs',
          integrations: 'Integrações',
          community: 'Comunidade',
          changelog: 'Changelog',
          roadmap: 'Roadmap',
          sourceCode: 'Código-fonte',
          techNews: 'Notícias de tecnologia',
        },
        programs: {
          ...enCatalog.app.footer.expanded.programs,
          startups: 'Startups',
          agencies: 'Agências',
          innovationTeams: 'Equipes de inovação',
          enterprise: 'Enterprise',
          education: 'Educação',
          partners: 'Parceiros',
          affiliates: 'Afiliados',
        },
        about: {
          ...enCatalog.app.footer.expanded.about,
          company: 'Empresa',
          pricing: 'Preços',
          careers: 'Carreiras',
          contactUs: 'Fale conosco',
          assets: 'Materiais da marca',
          security: 'Segurança',
        },
        compare: {
          ...enCatalog.app.footer.expanded.compare,
          postgresqlHosting: 'Hospedagem de PostgreSQL',
          nextjsHosting: 'Hospedagem de Next.js',
          reactHosting: 'Hospedagem de React',
          vueHosting: 'Hospedagem de Vue.js',
          baas: 'Backend as a service (BaaS)',
        },
      },
    },
    sidebar: {
      ...enCatalog.app.sidebar,
      sections: {
        ...enCatalog.app.sidebar.sections,
        connect: 'Conexão',
        build: 'Desenvolvimento',
        deploy: 'Deploy',
        observe: 'Observabilidade',
        protect: 'Proteção',
      },
      items: {
        ...enCatalog.app.sidebar.items,
        overview: 'Visão geral',
        apps: 'Apps',
        agents: 'Agentes',
        apiKeys: 'Chaves de API',
        playground: 'Playground',
        auth: 'Autenticação',
        databases: 'Bancos de dados',
        storage: 'Armazenamento',
        functions: 'Funções',
        messaging: 'Mensagens',
        videos: 'Vídeos',
        sandboxes: 'Sandboxes',
        ai: 'IA',
        reviews: 'Revisões',
        sites: 'Sites',
        distribution: 'Distribution',
        activity: 'Atividade',
        logs: 'Logs',
        usage: 'Uso',
        monitors: 'Monitores',
        analytics: 'Analytics',
        errors: 'Erros',
        firewall: 'Firewall',
        advisor: 'Advisor',
        settings: 'Configurações',
      },
      badges: {
        ...enCatalog.app.sidebar.badges,
        soon: 'Em breve',
        new: 'Novo',
      },
      accessibility: {
        ...enCatalog.app.sidebar.accessibility,
        mainNavigation: 'Navegação principal',
        mobileNavigation: 'Navegação para celular',
        closeNavigation: 'Fechar navegação',
        expandSidebar: 'Expandir barra lateral',
        collapseSidebar: 'Recolher barra lateral',
        comingSoonSuffix: '(em breve)',
      },
      onboarding: {
        ...enCatalog.app.sidebar.onboarding,
        getStarted: 'Começar',
        progress: 'Progresso',
        loading: 'Carregando...',
        of: 'de',
        completed: 'concluídos',
      },
    },
    nativeAppBar: {
      ...enCatalog.app.nativeAppBar,
      back: 'Voltar',
      forward: 'Avançar',
      history: 'Histórico',
      recentPages: 'Páginas recentes',
      noRecentPages: 'Nenhuma página recente',
      searchPlaceholder: 'Buscar...',
    },
  },
  website: {
    ...enCatalog.website,
    home: {
      ...enCatalog.website.home,
      seoDescription:
        'O Appwrite é uma plataforma open source para desenvolvedores, com autenticação, bancos de dados, armazenamento, funções, mensagens e sites. A nuvem open source para agentes e desenvolvedores.', // pragma: allowlist secret
      heroTitleLineOne: 'A nuvem open source',
      heroTitleLineTwo: 'para agentes e devs',
      heroTitleVariants: {
        ...enCatalog.website.home.heroTitleVariants,
        team: { lineOne: 'Desenvolva como uma', lineTwo: 'equipe de centenas' },
        backend: {
          lineOne: 'Backend e hospedagem',
          lineTwo: 'para tudo o que você cria',
        },
        agent: {
          lineOne: 'Coloque no ar o que',
          lineTwo: 'seu agente de IA cria',
        },
        factory: { lineOne: 'Sua fábrica de software', lineTwo: 'começa aqui' },
        'open-factory': {
          lineOne: 'A fábrica de software',
          lineTwo: 'open source',
        },
      },
      heroDescriptionLineOne:
        'O Appwrite é uma plataforma de nuvem pensada para MCP e agentes, para criar, fazer deploy e escalar apps na velocidade do pensamento.', // pragma: allowlist secret
      heroDescriptionLineTwo:
        'Dê aos seus agentes autenticação, bancos de dados, armazenamento, funções, mensagens, Realtime e hospedagem, tudo em um só lugar.',
      heroPreviewProject: 'Primeiro projeto no Appwrite', // pragma: allowlist secret
      heroImageAlt:
        'Visão geral do Console do Appwrite com gráficos de uso, apps e chaves de API', // pragma: allowlist secret
      startProject: 'Criar projeto',
      viewDocs: 'Ver docs',
      toolsHeading:
        'Otimizado para os frameworks, linguagens e agentes que você já usa',
      securityHeading: 'Segurança integrada em todas as camadas da arquitetura',
      securityDescription:
        'Com a segurança em primeiro lugar, o Appwrite ajuda a manter produtos e usuários protegidos por padrão e facilita o cumprimento de políticas de segurança rigorosas.', // pragma: allowlist secret
      productBento: {
        ...enCatalog.website.home.productBento,
        authTitle: 'Autenticação',
        databasesTitle: 'Bancos de dados',
        storageTitle: 'Armazenamento',
        functionsTitle: 'Funções',
        sitesTitle: 'Sites',
        messagingTitle: 'Mensagens',
        firewallTitle: 'Firewall',
        realtimeTitle: 'Realtime',
        authDescription:
          'Autentique usuários com segurança por e-mail, SMS, OAuth, sessões anônimas e Magic URL.',
        databasesDescription:
          'Modele, consulte e escale com os bancos de dados do Appwrite ou com PostgreSQL e MySQL gerenciados, conforme o caso de uso e a equipe.', // pragma: allowlist secret
        storageDescription:
          'Armazene arquivos com compressão, criptografia, transformação de imagens e controle de acesso.',
        functionsDescription:
          'Faça deploy de funções serverless com runtimes isolados e seguros e execução orientada a eventos.',
        sitesDescription:
          'Faça deploy de frontends estáticos, SSR e CSR a partir do Git, com previews instantâneos e o Appwrite por trás.', // pragma: allowlist secret
        messagingDescription:
          'Envie e-mails, SMS e notificações push por um único serviço de mensagens.',
        firewallDescription:
          'Proteja apps com regras de tráfego, controles contra abuso e segurança na edge em todos os projetos.',
        realtimeDescription:
          'Assine os eventos do projeto e reaja no momento em que eles acontecem.',
      },
      productBoard: {
        ...enCatalog.website.home.productBoard,
        headingLineOne: 'Todo o resto',
        headingLineTwo: 'é só uma parte',
        description:
          'Da primeira tabela ao alerta das 3h da manhã, todos os produtos fazem parte da mesma plataforma. Um console, uma fatura e nada para costurar.',
        newLabel: 'Novo',
        videosTitle: 'Vídeos',
        domainsTitle: 'Domínios',
        analyticsTitle: 'Analytics',
        monitorsTitle: 'Monitores',
        reviewsTitle: 'Revisões',
        videosDescription:
          'Envie uma vez e transmita em HLS, DASH e CMAF adaptativos, com legendas, em um player que você incorpora onde quiser.',
        domainsDescription:
          'Busque, compre e transfira domínios em mais de 160 TLDs, com DNS do Appwrite e certificados emitidos para você.',
        analyticsDescription:
          'Analytics sem cookies integrado aos seus sites e à autenticação. Acompanhe cada usuário conectado pelo nome, página a página e evento a evento, com bots e agentes de IA também identificados.',
        monitorsDescription:
          'Alertas de limites de uso e de endpoints com falha. Receba no celular com o Beep, por e-mail ou por webhook.',
        reviewsDescription:
          'Revisão de código com IA em cada pull request do GitHub, GitLab, Gitea e Bitbucket, ao lado dos seus deploys.',
      },
      agentZero: {
        ...enCatalog.website.home.agentZero,
        question: 'Você é um agente?',
        action: 'Comece sem login',
      },
      securityItems: {
        ...enCatalog.website.home.securityItems,
        ddosTitle: 'Proteção contra DDoS',
        ddosDescription:
          'Detecte e mitigue automaticamente ataques distribuídos de negação de serviço.',
        encryptionTitle: 'Criptografia',
        encryptionDescription:
          'Criptografia de dados integrada, em repouso e em trânsito, para cargas de trabalho sensíveis.',
        abuseTitle: 'Proteção contra abuso',
        abuseDescription:
          'Proteja suas APIs contra abuso com as salvaguardas integradas da plataforma.',
        migrationsTitle: 'Migração de dados',
        migrationsDescription:
          'Mova dados de outros serviços ou entre o Cloud e ambientes self-hosted.',
        gdprTitle: 'GDPR',
        gdprDescription:
          'Atenda a fluxos de privacidade de dados e salvaguardas exigidos pelo GDPR.',
        soc2Title: 'SOC 2',
        soc2Description:
          'Opere em uma infraestrutura projetada para padrões elevados de segurança e privacidade.',
        hipaaTitle: 'HIPAA',
        hipaaDescription:
          'Proteja dados de saúde sensíveis com controles de produto que priorizam a segurança.',
        ccpaTitle: 'CCPA',
        ccpaDescription:
          'Desenvolva com controles que ajudam a proteger dados sensíveis dos usuários.',
      },
    },
    products: {
      ...enCatalog.website.products,
      pageLayout: {
        ...enCatalog.website.products.pageLayout,
        startBuilding: 'Começar a criar',
        viewDocs: 'Ver docs',
        viewPricing: 'Ver preços',
        appStore: 'Baixar na App Store',
        googlePlay: 'Disponível no Google Play',
      },
      productNames: {
        ...enCatalog.website.products.productNames,
        auth: 'Autenticação',
        databases: 'Bancos de dados',
        storage: 'Armazenamento',
        functions: 'Funções',
        messaging: 'Mensagens',
        videos: 'Vídeos',
        monitors: 'Monitores',
        reviews: 'Revisões',
      },
      explore: {
        ...enCatalog.website.products.explore,
        title: 'Conheça o Appwrite', // pragma: allowlist secret
        description:
          'Serviços de backend modulares que compartilham o mesmo projeto, o mesmo modelo de permissões e o mesmo console.',
      },
      navigation: {
        ...enCatalog.website.products.navigation,
        triggerLabel: 'Produtos',
        desktopTitle: 'Produtos da plataforma',
        desktopSubtitle:
          'Crie, faça deploy e escale em uma única plataforma de backend',
        newLabel: 'Novo',
        categories: {
          ...enCatalog.website.products.navigation.categories,
          build: 'Desenvolvimento',
          deploy: 'Deploy',
          protect: 'Proteção',
          observeAndProtect: 'Observabilidade e proteção',
          observe: 'Observabilidade',
        },
        items: {
          ...enCatalog.website.products.navigation.items,
          authTagline: 'E-mail, OAuth, SMS, MFA, equipes e sessões.',
          databasesTagline:
            'PostgreSQL gerenciado, TablesDB, DocumentsDB, VectorsDB e MySQL.',
          postgresTagline:
            'PostgreSQL gerenciado com pooling, réplicas e PITR.',
          storageTagline: 'Envie, transforme e distribua arquivos na CDN.',
          functionsTagline:
            'APIs, tarefas cron e handlers de eventos em escala.',
          messagingTagline: 'E-mail, SMS e push com tópicos e destinos.',
          videosTagline: 'Streams HLS, DASH e CMAF adaptativos com legendas.',
          sitesTagline: 'Deploys estáticos, SSR e CSR a partir do Git.',
          realtimeName: 'Realtime',
          realtimeTagline: 'Eventos ao vivo, canais e presença.',
          agentName: 'Agente',
          agentTagline:
            'Converse para inspecionar o projeto e executar ações aprovadas.',
          zeroTagline:
            'Um projeto de verdade para você ou seu agente, sem criar conta.',
          domainsName: 'Domínios',
          domainsTagline: 'Busque, compre, transfira e gerencie domínios.',
          analyticsTagline:
            'Analytics sem cookies integrado aos sites e à autenticação.',
          monitorsTagline:
            'Alertas de limites de uso e de endpoints com falha.',
          beepTagline: 'Alertas e uso de todos os projetos, no seu celular.',
          firewallName: 'Firewall',
          firewallTagline:
            'Regras do projeto para bloquear, limitar e redirecionar tráfego.',
          reviewsTagline:
            'Revisão de código com IA em cada pull request, ao lado dos deploys.',
          advisorName: 'Advisor',
          advisorTagline: 'Insights de segurança e desempenho.',
        },
      },
      tools: {
        ...enCatalog.website.products.tools,
        headingTitle: 'Ferramentas feitas para desenvolvedores e agentes',
        headingDescription:
          'API-first por natureza. Use o Console, o Realtime, os SDKs, a CLI, o Terraform, o MCP e as skills para agentes no mesmo projeto.',
        developerExperienceTitle: 'Experiência para desenvolvedores e agentes',
        developerExperienceFallbackCaption:
          'Uma integração típica em TypeScript.',
        everythingApiTitle: 'Tudo é uma API',
        everythingApiDescription:
          'REST, GraphQL e SDKs para todos os serviços. Automatize e integre sem depender do Console.',
        consoleTitle: 'Console',
        consoleDescription:
          'Gerencie todos os serviços do projeto em um único Console. Atalhos de teclado otimizados e o Command Center mantêm você no ritmo.',
        commandCenter: 'Command Center',
        realtimeTitle: 'Realtime',
        realtimeDescription:
          'Assine eventos ao vivo e reaja às mudanças no momento em que acontecem.',
        mcpTitle: 'MCP',
        mcpDescription:
          'Conecte agentes de IA ao projeto, às APIs e à documentação do Appwrite por um único servidor MCP remoto.', // pragma: allowlist secret
        terraformTitle: 'Terraform',
        terraformDescription:
          'Gerencie a infraestrutura do Appwrite como código com o provider oficial.', // pragma: allowlist secret
        agentSkillsTitle: 'Skills para agentes',
        agentSkillsDescription:
          'Dê aos agentes de IA conhecimento dos serviços e APIs do Appwrite com a precisão dos SDKs.', // pragma: allowlist secret
        sdksTitle: 'SDKs',
        sdksDescriptionPrefix:
          'SDKs de cliente e servidor para as plataformas que sua equipe já usa.',
        sdksDescriptionSuffix:
          'SDKs oficiais disponíveis para runtimes de cliente e servidor.',
        cliTitle: 'CLI',
        cliDescription:
          'Faça deploy de recursos, gerencie projetos e gere SDKs tipados direto do terminal.',
      },
    },
  },
}
