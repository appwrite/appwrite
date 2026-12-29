/**
 * Brazilian Portuguese translations: videos.
 * Keys are the exact English source strings (English is the source of truth).
 */
export const ptBrVideosDictionary: Record<string, string> = {
  Videos: 'Vídeos',
  'On demand and live': 'Sob demanda e ao vivo',
  Video: 'Vídeo',
  Profiles: 'Perfis',
  Renditions: 'Renditions',
  Rendition: 'Rendition',
  Subtitles: 'Legendas',
  Captions: 'Legendas',
  'Back to videos': 'Voltar para os vídeos',
  'Switch video': 'Trocar de vídeo',
  'No videos found': 'Nenhum vídeo encontrado',
  'Untitled video': 'Vídeo sem título',
  'Video not found': 'Vídeo não encontrado',
  "The video you're looking for doesn't exist or you don't have access to it.":
    'O vídeo que você procura não existe ou você não tem acesso a ele.',
  'Loading video...': 'Carregando vídeo...',
  'Loading videos...': 'Carregando vídeos...',
  'Loading profiles...': 'Carregando perfis...',
  'Search videos...': 'Buscar vídeos...',
  'Search profiles...': 'Buscar perfis...',
  'No profiles match your search': 'Nenhum perfil corresponde à busca',
  'No profiles match your filters': 'Nenhum perfil corresponde aos filtros',
  'Try a different search term or clear the search.':
    'Tente outro termo de busca ou limpe a busca.',
  profiles: 'perfis',
  video: 'vídeo',
  videos: 'vídeos',
  'this video': 'este vídeo',
  optional: 'opcional',
  'Create video': 'Criar vídeo',
  'Create a video from a Storage file to encode adaptive HLS, DASH, and CMAF streams.':
    'Crie um vídeo a partir de um arquivo do Armazenamento para codificar streams adaptativos em HLS, DASH e CMAF.',
  'Failed to load videos. Please try again.':
    'Não foi possível carregar os vídeos. Tente novamente.',
  "You don't have permission to create videos.":
    'Você não tem permissão para criar vídeos.',
  "You don't have permission to manage videos.":
    'Você não tem permissão para gerenciar vídeos.',
  'Delete videos': 'Excluir vídeos',
  'Delete video': 'Excluir vídeo',
  'Video deleted': 'Vídeo excluído',
  'Failed to delete videos': 'Não foi possível excluir os vídeos',
  'Failed to delete video': 'Não foi possível excluir o vídeo',
  'Are you sure you want to delete this video? Its renditions, subtitles, and previews are removed. The source file in Storage is kept.':
    'Tem certeza de que deseja excluir este vídeo? As renditions, legendas e prévias serão removidas. O arquivo de origem no Armazenamento é mantido.',
  'Source file': 'Arquivo de origem',
  'Defaults to the file name': 'Se vazio, usa o nome do arquivo',
  'Select source video': 'Selecionar vídeo de origem',
  'Failed to create video': 'Não foi possível criar o vídeo',
  Downloading: 'Baixando',
  Aborted: 'Interrompido',
  Encoding: 'Codificação',
  'Not encoded': 'Não codificado',
  Encoded: 'Codificado',
  Uploading: 'Enviando',
  'Create profile': 'Criar perfil',
  Presets: 'Predefinições',
  'Custom profile': 'Perfil personalizado',
  'Create custom profile': 'Criar perfil personalizado',
  'Choose a preset to add a rendition quality. Video codec is chosen by the server when encoding.':
    'Escolha uma predefinição para adicionar uma qualidade de rendition. O codec de vídeo é escolhido pelo servidor durante a codificação.',
  'Set the resolution and bitrate of the rendition. Video codec is chosen by the server when encoding.':
    'Defina a resolução e o bitrate da rendition. O codec de vídeo é escolhido pelo servidor durante a codificação.',
  'Update profile': 'Atualizar perfil',
  'Delete profile': 'Excluir perfil',
  'Profile created': 'Perfil criado',
  'Profile updated': 'Perfil atualizado',
  'Profile deleted': 'Perfil excluído',
  'Failed to save profile': 'Não foi possível salvar o perfil',
  'Failed to delete profile': 'Não foi possível excluir o perfil',
  'Failed to load profiles': 'Não foi possível carregar os perfis',
  'The console calls GET /project/profiles on your project API. A server error here usually means the Videos service failed to load or seed profiles for this project, not a problem with your browser.':
    'O Console chama GET /project/profiles na API do projeto. Um erro de servidor aqui geralmente indica que o serviço Vídeos não conseguiu carregar ou criar os perfis iniciais deste projeto, e não um problema no navegador.',
  'No profiles': 'Nenhum perfil',
  'Create a profile to choose the resolution and bitrate of your renditions.':
    'Crie um perfil para escolher a resolução e o bitrate das renditions.',
  'Profiles define the resolution and bitrate of each rendition. Use them when encoding a video into adaptive streams.':
    'Os perfis definem a resolução e o bitrate de cada rendition. Use-os ao codificar um vídeo em streams adaptativos.',
  'Profiles define the resolution and bitrate of each rendition. Video codec is chosen by the server when encoding. Use profiles when creating adaptive streams.':
    'Os perfis definem a resolução e o bitrate de cada rendition. O codec de vídeo é escolhido pelo servidor durante a codificação. Use perfis ao criar streams adaptativos.',
  'This video has no detected audio track after prepare. Adaptive streams and the original file will play without sound. Re-upload a file with an audio track or check the source in storage.':
    'Nenhuma faixa de áudio foi detectada neste vídeo após a preparação. Os streams adaptativos e o arquivo original serão reproduzidos sem som. Envie novamente um arquivo com faixa de áudio ou verifique a origem no Armazenamento.',
  'No audio track was found when the file was probed. Encoding profiles cannot add audio. Replace the storage file with one that includes audio and create a new video, or confirm the original plays with sound on your device.':
    'Nenhuma faixa de áudio foi encontrada na análise do arquivo. Os perfis de codificação não adicionam áudio. Substitua o arquivo do Armazenamento por um que tenha áudio e crie um novo vídeo, ou confirme se o original toca com som no seu dispositivo.',
  "You don't have permission to manage video profiles.":
    'Você não tem permissão para gerenciar perfis de vídeo.',
  'Renditions already encoded with this profile stay playable. This action cannot be undone.':
    'As renditions já codificadas com este perfil continuam disponíveis para reprodução. Esta ação não pode ser desfeita.',
  'Renditions already encoded with these profiles stay playable. This action cannot be undone.':
    'As renditions já codificadas com estes perfis continuam disponíveis para reprodução. Esta ação não pode ser desfeita.',
  'Delete profiles': 'Excluir perfis',
  'Failed to delete profiles': 'Não foi possível excluir os perfis',
  'Select all profiles': 'Selecionar todos os perfis',
  'Select profile': 'Selecionar perfil',
  '1 profile selected': '1 perfil selecionado',
  'profiles selected': 'perfis selecionados',
  profile: 'perfil',
  Width: 'Largura',
  Height: 'Altura',
  Resolution: 'Resolução',
  'Video bitrate': 'Bitrate de vídeo',
  'Audio bitrate': 'Bitrate de áudio',
  Bitrate: 'Bitrate',
  'Video codec': 'Codec de vídeo',
  'Audio codec': 'Codec de áudio',
  'Duration (ms)': 'Duração (ms)',
  'Size (bytes)': 'Tamanho (bytes)',
  'Create renditions': 'Criar renditions',
  'No renditions': 'Nenhuma rendition',
  'Encode the source into one rendition per profile. Progress updates live while the worker encodes.':
    'Codifique a origem em uma rendition por perfil. O progresso é atualizado ao vivo durante a codificação.',
  Output: 'Saída',
  'Manage profiles': 'Gerenciar perfis',
  'No profiles. Create a profile first.':
    'Nenhum perfil. Crie um perfil primeiro.',
  Exists: 'Já existe',
  Upscale: 'Upscale',
  '1 selected profile is larger than the source':
    '1 perfil selecionado é maior que a origem',
  'selected profiles are larger than the source':
    'perfis selecionados são maiores que a origem',
  'Upscaling adds size without adding detail.':
    'O upscale aumenta o tamanho sem acrescentar detalhes.',
  'MPEG-TS segments. Plays natively on Safari and iOS.':
    'Segmentos MPEG-TS. Reprodução nativa no Safari e no iOS.',
  'MPEG-DASH with fragmented MP4 segments.':
    'MPEG-DASH com segmentos MP4 fragmentados.',
  'Fragmented MP4 served as both HLS and DASH.':
    'MP4 fragmentado, servido tanto em HLS quanto em DASH.',
  'Rendition queued': 'Rendition na fila',
  'renditions queued': 'renditions na fila',
  'Failed to create renditions': 'Não foi possível criar as renditions',
  'Encoding time': 'Tempo de codificação',
  'Delete rendition': 'Excluir rendition',
  'Rendition deleted': 'Rendition excluída',
  'Failed to delete rendition': 'Não foi possível excluir a rendition',
  'Failed to retry rendition': 'Não foi possível repetir a rendition',
  'Its segments are removed and players stop receiving this quality. This action cannot be undone.':
    'Os segmentos são removidos e os players deixam de receber essa qualidade. Esta ação não pode ser desfeita.',
  'Their segments are removed and players stop receiving these qualities. This action cannot be undone.':
    'Os segmentos são removidos e os players deixam de receber essas qualidades. Esta ação não pode ser desfeita.',
  'Delete renditions': 'Excluir renditions',
  'Failed to delete renditions': 'Não foi possível excluir as renditions',
  'Failed to retry renditions': 'Não foi possível repetir as renditions',
  'Select all renditions': 'Selecionar todas as renditions',
  'Select rendition': 'Selecionar rendition',
  '1 rendition selected': '1 rendition selecionada',
  'renditions selected': 'renditions selecionadas',
  rendition: 'rendition',
  'Successfully deleted': 'Você excluiu',
  'Update subtitle': 'Atualizar legenda',
  'Delete subtitle': 'Excluir legenda',
  'Subtitle deleted': 'Legenda excluída',
  'Add WebVTT or SRT files from Storage. Every HLS, DASH, and CMAF manifest lists them as text tracks.':
    'Adicione arquivos WebVTT ou SRT do Armazenamento. Todos os manifestos HLS, DASH e CMAF os listam como faixas de texto.',
  'Attach a WebVTT or SRT file from Storage. Subtitles are segmented to match the stream and listed in every manifest.':
    'Anexe um arquivo WebVTT ou SRT do Armazenamento. As legendas são segmentadas para acompanhar o stream e listadas em todos os manifestos.',
  'Subtitle file': 'Arquivo de legenda',
  'Subtitle files must be WebVTT (text/vtt), SRT (application/x-subrip), or plain text.':
    'Arquivos de legenda devem ser WebVTT (text/vtt), SRT (application/x-subrip) ou texto simples.',
  'Select subtitle file': 'Selecionar arquivo de legenda',
  'Choose a bucket, then pick or upload a .vtt or .srt file.':
    'Escolha um bucket e depois selecione ou envie um arquivo .vtt ou .srt.',
  Language: 'Linguagem',
  'Select language': 'Selecionar idioma',
  'Search languages...': 'Buscar idiomas...',
  'No languages found': 'Nenhum idioma encontrado',
  "Shown in the player's subtitle menu. Letters, numbers, spaces, and - . , ( ) _ ' only.":
    "Aparece no menu de legendas do player. Use apenas letras, números, espaços e - . , ( ) _ '.",
  'Make default': 'Tornar padrão',
  Embedded: 'Incorporada',
  'Storage file': 'Arquivo do Armazenamento',
  'The Storage file is kept. This action cannot be undone.':
    'O arquivo no Armazenamento é mantido. Esta ação não pode ser desfeita.',
  'Shown in the Console and returned by the API.':
    'Aparece no Console e é retornado pela API.',
  'Video name updated': 'Nome do vídeo atualizado',
  'Failed to update video': 'Não foi possível atualizar o vídeo',
  'The Storage file this video was created from. Deleting the video keeps the file.':
    'O arquivo do Armazenamento a partir do qual este vídeo foi criado. O arquivo é mantido mesmo se você excluir o vídeo.',
  'Permanently delete this video with its renditions, subtitles, and previews. The source file in Storage is kept.':
    'Exclua permanentemente este vídeo com as renditions, legendas e prévias. O arquivo de origem no Armazenamento é mantido.',
  'Enter video name': 'Digite o nome do vídeo',
  'Available once a rendition is ready.':
    'Disponível quando uma rendition estiver pronta.',
  Source: 'Origem',
  'Stream format': 'Formato do stream',
  'Original file': 'Arquivo original',
  'No ready HLS renditions': 'Nenhuma rendition HLS pronta',
  'No ready DASH renditions': 'Nenhuma rendition DASH pronta',
  'No ready CMAF renditions': 'Nenhuma rendition CMAF pronta',
  'No ready renditions': 'Nenhuma rendition pronta',
  'Processing renditions': 'Processando renditions',
  'View renditions': 'Ver renditions',
  '{encoding} encoding · {ready} of {total} ready':
    '{encoding} em codificação · {ready} de {total} prontas',
  '{failed} failed · {ready} of {total} ready':
    '{failed} com falha · {ready} de {total} prontas',
  'Some renditions failed': 'Algumas renditions falharam',
  'Renditions are still encoding. Playback starts when one is ready.':
    'As renditions ainda estão sendo codificadas. A reprodução começa quando uma delas estiver pronta.',
  'No renditions are ready to play.':
    'Nenhuma rendition está pronta para reprodução.',
  'Private video. Only project members can watch it here.':
    'Vídeo privado. Só membros do projeto podem assistir aqui.',
  'The stream could not be loaded.': 'Não foi possível carregar o stream.',
  'The stream could not be played.': 'Não foi possível reproduzir o stream.',
  'Create a rendition to play this video.':
    'Crie uma rendition para reproduzir este vídeo.',
  'Auto quality': 'Qualidade automática',
  'New renditions are ready.': 'Há novas renditions prontas.',
  'Reload stream': 'Recarregar stream',
  Replay: 'Assistir novamente',
  'Exit picture in picture': 'Sair do picture-in-picture',
  'Player preview': 'Prévia do player',
  'Each option is a parameter in the player URL, so a link or embed that carries it plays the same way.':
    'Cada opção é um parâmetro na URL do player, então links e incorporações com esse parâmetro reproduzem o vídeo da mesma forma.',
  'Query string': 'Query string',
  'Where playback begins, in seconds.':
    'Onde a reprodução começa, em segundos.',
  'Plays as soon as the player loads. Browsers often allow it only when muted.':
    'Reproduz assim que o player carrega. Os navegadores costumam permitir isso apenas sem som.',
  'Start muted': 'Iniciar sem som',
  'Starts with the sound off.': 'Começa com o som desligado.',
  Loop: 'Repetir',
  'Plays again from the start when the video ends.':
    'Volta ao início quando o vídeo termina.',
  'Player controls': 'Controles do player',
  'Shows the control bar. Without it, viewers click the picture to play or pause.':
    'Mostra a barra de controles. Sem ela, quem assiste clica na imagem para reproduzir ou pausar.',
  'Accent color': 'Cor de destaque',
  'Colors the progress bar and the volume.':
    'Define a cor da barra de progresso e do volume.',
  'Custom color': 'Cor personalizada',
  'Seek 5 seconds': 'Avançar ou voltar 5 segundos',
  'Seek 10 seconds': 'Avançar ou voltar 10 segundos',
  'Change volume': 'Alterar volume',
  'Change playback speed': 'Alterar velocidade de reprodução',
  'Turn subtitles on or off': 'Ativar ou desativar legendas',
  'Jump to 0% to 90%': 'Ir para um ponto de 0% a 90%',
  'Go to start or end': 'Ir para o início ou o fim',
  'Show remaining time': 'Mostrar tempo restante',
  'Show elapsed time': 'Mostrar tempo decorrido',
  Mute: 'Desativar som',
  Unmute: 'Ativar som',
  Volume: 'Volume',
  Playback: 'Reprodução',
  Player: 'Player',
  'Native video element': 'Elemento de vídeo nativo',
  Position: 'Posição',
  Buffer: 'Buffer',
  'Buffered ahead': 'Buffer à frente',
  Stats: 'Estatísticas',
  Level: 'Nível',
  Lock: 'Fixar',
  Reload: 'Recarregar',
  Throughput: 'Taxa de transferência',
  'Waiting for the player': 'Aguardando o player',
  "The inspector follows the video playing on a video's Overview page. Open one to continue inspecting.":
    'O inspetor acompanha o vídeo em reprodução na página Visão geral. Abra um vídeo para continuar a inspeção.',
  'Go to overview': 'Ir para a visão geral',
  Inspector: 'Inspetor',
  'Close inspector': 'Fechar inspetor',
  'Show window': 'Mostrar janela',
  'The inspector is open in a separate window.':
    'O inspetor está aberto em uma janela separada.',
  'Your browser blocked the window. Allow pop-ups for this site to open the inspector.':
    'O navegador bloqueou a janela. Permita pop-ups neste site para abrir o inspetor.',
  'Fully buffered': 'Buffer completo',
  'Buffer ahead, last 60s': 'Buffer à frente, últimos 60 s',
  Audio: 'Áudio',
  Healthy: 'Saudável',
  'Low buffer': 'Buffer baixo',
  'Buffer critical': 'Buffer crítico',
  Played: 'Reproduzido',
  Buffered: 'Em buffer',
  'Adaptive bitrate': 'Bitrate adaptativo',
  Automatic: 'Automática',
  'Bandwidth estimate': 'Estimativa de largura de banda',
  Latency: 'Latência',
  'Dropped frames': 'Quadros perdidos',
  'Decoded resolution': 'Resolução decodificada',
  'Start playback to collect stream statistics.':
    'Inicie a reprodução para coletar estatísticas do stream.',
  Levels: 'Níveis',
  Playing: 'Em reprodução',
  'No levels parsed yet.': 'Nenhum nível identificado ainda.',
  'Quality levels are only available for adaptive streams.':
    'Níveis de qualidade só estão disponíveis em streams adaptativos.',
  Segments: 'Segmentos',
  'No segments loaded yet.': 'Nenhum segmento carregado ainda.',
  'Load time': 'Tempo de carregamento',
  'Event log': 'Log de eventos',
  'Player lifecycle events, level switches, and errors (newest first).':
    'Eventos do ciclo de vida do player, trocas de nível e erros (mais recentes primeiro).',
  'No events recorded yet.': 'Nenhum evento registrado ainda.',
  Manifests: 'Manifestos',
  'Master manifests': 'Manifestos mestres',
  Container: 'Contêiner',
  'Preview ID': 'ID da prévia',
  'Aspect ratio': 'Proporção',
  'Video stream': 'Stream de vídeo',
  'Audio stream': 'Stream de áudio',
  Codec: 'Codec',
  Codecs: 'Codecs',
  'Frame rate': 'Taxa de quadros',
  'Sample rate': 'Taxa de amostragem',
  Chunks: 'Partes',
  'Target duration': 'Duração-alvo',
  Elapsed: 'Decorrido',
  'No timeline yet. Generate sprite thumbnails for scrubbing previews and the video poster.':
    'Ainda não há linha do tempo. Gere miniaturas para a prévia ao percorrer o vídeo e para a capa.',
  'Select a thumbnail to seek the player.':
    'Selecione uma miniatura para ir até esse ponto no player.',
  thumbnails: 'miniaturas',
  'Time to first frame': 'Tempo até o primeiro quadro',
  'Data source': 'Fonte de dados',
  'Inspect live playback health: buffer, timing, dropped frames, and which variant Shaka is using.':
    'Inspecione a saúde da reprodução ao vivo: buffer, tempos, quadros perdidos e qual variante o Shaka está usando.',
  'Lists every adaptive variant from the manifest. Lock a row to disable ABR and pin playback to that variant.':
    'Lista todas as variantes adaptativas do manifesto. Fixe uma linha para desativar o ABR e manter a reprodução nessa variante.',
  'Shows the most recent media segments fetched for the current stream, with size and load timing.':
    'Mostra os segmentos de mídia mais recentes baixados para o stream atual, com tamanho e tempo de carregamento.',
  'Chronological log of player lifecycle, adaptation, and errors (newest first).':
    'Log cronológico do ciclo de vida, da adaptação e dos erros do player (mais recentes primeiro).',
  'Public manifest URLs for HLS and DASH outputs, plus raw playlist or MPD text for debugging clients.':
    'URLs públicas dos manifestos HLS e DASH, além do texto bruto da playlist ou do MPD para depurar clientes.',
  'Container and stream metadata from the Videos probe when the source file was ingested.':
    'Metadados do contêiner e dos streams obtidos quando o Vídeos analisou o arquivo de origem.',
  'Worker state for rendition and subtitle encoding jobs.':
    'Estado do worker nos jobs de codificação de renditions e legendas.',
  'Select codec': 'Selecionar codec',
  'Video created': 'Vídeo criado',
  'Choose a video file from Storage. Appwrite probes the file and lets you encode renditions for adaptive streaming.':
    'Escolha um arquivo de vídeo do Armazenamento. O Appwrite analisa o arquivo e permite codificar renditions para streaming adaptativo.',
  'All videos': 'Todos os vídeos',
  Breadcrumb: 'Breadcrumb',
  'Video sections': 'Seções do vídeo',
  Media: 'Mídia',
  Streaming: 'Streaming',
  Debugger: 'Depurador',
  'Encoding profiles': 'Perfis de codificação',
  'Select a video': 'Selecione um vídeo',
  'Stream video with Appwrite': 'Faça streaming de vídeo com o Appwrite',
  'Pick a video from the list to play it, encode renditions, add subtitles, and get streaming URLs.':
    'Escolha um vídeo da lista para reproduzi-lo, codificar renditions, adicionar legendas e obter URLs de streaming.',
  'Turn files in Storage into adaptive streams that play smoothly on any device and connection.':
    'Transforme arquivos do Armazenamento em streams adaptativos que rodam bem em qualquer dispositivo e conexão.',
  'Create a video': 'Crie um vídeo',
  'Pick a video or audio file you uploaded to Storage. The file stays in its bucket.':
    'Escolha um arquivo de vídeo ou áudio que você enviou para o Armazenamento. O arquivo continua no bucket.',
  'Give the manifest URL to any HLS or DASH player. Quality adapts to each viewer.':
    'Informe a URL do manifesto a qualquer player HLS ou DASH. A qualidade se adapta a quem assiste.',
  'Stream it': 'Faça o streaming',
  'Live streaming is coming soon. Ingest a live feed and deliver it with the same HLS and DASH outputs.':
    'A transmissão ao vivo chega em breve. Receba um feed ao vivo e entregue-o com as mesmas saídas HLS e DASH.',
  'Res.': 'Res.',
  Preparing: 'Preparando',
  'Source failed': 'Falha na origem',
  'Timeline generated': 'Linha do tempo gerada',
  'Time range': 'Intervalo de tempo',
  'Sprite region': 'Região do sprite',
  'Scroll through the thumbnails and hover one to see its time range and sprite region. Select one to use it as the preview image.':
    'Percorra as miniaturas e passe o mouse sobre uma para ver o intervalo de tempo e a região do sprite. Selecione uma para usá-la como imagem de prévia.',
  'Selected frame': 'Quadro selecionado',
  'Preview frame': 'Quadro da prévia',
  'Set as preview': 'Definir como prévia',
  'Sprite sheet': 'Sprite sheet',
  'Ready to stream': 'Pronto para streaming',
  'HLS manifest URL': 'URL do manifesto HLS',
  'Copy HLS manifest URL': 'Copiar URL do manifesto HLS',
  chunks: 'partes',
  'Choose a video or audio file from Storage. The file stays in its bucket, and you can encode renditions for adaptive streaming.':
    'Escolha um arquivo de vídeo ou áudio do Armazenamento. O arquivo continua no bucket, e você pode codificar renditions para streaming adaptativo.',
  'This file does not look like video or audio. The server may reject it.':
    'Este arquivo não parece ser de vídeo ou áudio. O servidor pode rejeitá-lo.',
  'Play the video, follow processing, and see what the source file contains.':
    'Reproduza o vídeo, acompanhe o processamento e veja o que o arquivo de origem contém.',
  'Source size': 'Tamanho da origem',
  'Source details': 'Detalhes da origem',
  'Encode renditions': 'Codifique renditions',
  'Pick profiles and an output format such as HLS.':
    'Escolha perfis e um formato de saída, como HLS.',
  'Add subtitles': 'Adicionar legendas',
  'Upload WebVTT or SRT files per language, or write them in the editor.':
    'Envie arquivos WebVTT ou SRT por idioma ou escreva as legendas no editor.',
  'Thumbnails for scrubbing and poster images.':
    'Miniaturas para percorrer o vídeo e imagens de capa.',
  'Copy a manifest URL into your player.':
    'Copie a URL de um manifesto para o seu player.',
  'No renditions match your filters':
    'Nenhuma rendition corresponde aos filtros',
  Profile: 'Perfil',
  'Segment length': 'Duração do segmento',
  'Media playlist URL': 'URL da playlist de mídia',
  'Copy media playlist URL': 'Copiar URL da playlist de mídia',
  'Open media playlist': 'Abrir playlist de mídia',
  renditions: 'renditions',
  'Rendition ID': 'ID da rendition',
  'Profile name': 'Nome do perfil',
  Progress: 'Progresso',
  'Started at': 'Iniciado em',
  'Ended at': 'Encerrado em',
  Started: 'Início',
  Ended: 'Encerrado',
  'Text tracks in any language. Every HLS, DASH, and CMAF manifest lists them, so viewers can pick one in the player.':
    'Faixas de texto em qualquer idioma. Todos os manifestos HLS, DASH e CMAF as listam, para que quem assiste possa escolher uma no player.',
  'Embedded in source': 'Incorporada na origem',
  'Remove default': 'Remover como padrão',
  'Copy HLS subtitle URL': 'Copiar URL da legenda HLS',
  'Copy DASH subtitle URL': 'Copiar URL da legenda DASH',
  'Copy CMAF subtitle URL': 'Copiar URL da legenda CMAF',
  'Embedded tracks are extracted only once, so this track will not come back. This action cannot be undone.':
    'As faixas incorporadas são extraídas uma única vez, então esta faixa não voltará. Esta ação não pode ser desfeita.',
  'Thumbnails sampled across the video. Players show them while scrubbing, and any frame works as a poster image.':
    'Miniaturas extraídas ao longo do vídeo. Os players as mostram enquanto a pessoa percorre o vídeo, e qualquer quadro serve como imagem de capa.',
  'Loading timeline...': 'Carregando linha do tempo...',
  'Generating timeline': 'Gerando linha do tempo',
  'Sampling frames into sprite sheets. Thumbnails appear here when ready.':
    'Extraindo quadros para as sprite sheets. As miniaturas aparecem aqui quando estiverem prontas.',
  'No timeline yet': 'Ainda não há linha do tempo',
  'Generate a timeline to get scrubbing thumbnails and a preview image for this video.':
    'Gere uma linha do tempo para ter miniaturas ao percorrer o vídeo e uma imagem de prévia.',
  Thumbnails: 'Miniaturas',
  'Sprite sheets': 'Sprite sheets',
  'Thumbnail size': 'Tamanho da miniatura',
  'Timeline file': 'Arquivo da linha do tempo',
  'A WebVTT file that maps time ranges to sprite sheet regions. Point your player thumbnail option at this URL.':
    'Um arquivo WebVTT que associa intervalos de tempo a regiões das sprite sheets. Aponte a opção de miniaturas do player para esta URL.',
  'Timeline URL': 'URL da linha do tempo',
  'Preview image': 'Imagem de prévia',
  'Give a master manifest URL to any HLS or DASH player. It lists every ready rendition and subtitle, and the player picks the best quality for each viewer.':
    'Informe a URL de um manifesto mestre a qualquer player HLS ou DASH. Ele lista todas as renditions e legendas prontas, e o player escolhe a melhor qualidade para cada pessoa.',
  'Nothing to stream yet': 'Ainda não há nada para transmitir',
  'Manifests become available as soon as the first rendition for that output is ready.':
    'Os manifestos ficam disponíveis assim que a primeira rendition daquela saída estiver pronta.',
  'Use HLS for Apple devices and most web players, DASH for Android and Shaka Player. CMAF serves both from one set of files.':
    'Use HLS para dispositivos Apple e a maioria dos players web, e DASH para Android e Shaka Player. O CMAF atende aos dois com um único conjunto de arquivos.',
  'No ready renditions for this output yet':
    'Ainda não há renditions prontas para esta saída',
  'Manifest, segment, and subtitle requests use the read permissions of the video. Turn on public playback in Settings to let anyone watch, or grant read access to signed-in users for private videos.':
    'As requisições de manifesto, segmento e legenda usam as permissões de leitura do vídeo. Ative a reprodução pública em Configurações para que qualquer pessoa possa assistir ou, para vídeos privados, conceda acesso de leitura a usuários autenticados.',
  'Native HTML': 'HTML nativo',
  'Install a player': 'Instalar um player',
  '{index} of {total}': '{index} de {total}',
  'Install {player}': 'Instalar {player}',
  '{player} documentation': 'Documentação do {player}',
  'All streaming URLs': 'Todas as URLs de streaming',
  'Add to build.gradle.kts (module)': 'Adicione ao build.gradle.kts (módulo)',
  'Allow network access in AndroidManifest.xml':
    'Permita o acesso à rede no AndroidManifest.xml',
  'Install the iOS pods': 'Instale os pods do iOS',
  'Nothing to install. Safari and iOS play HLS natively. Other browsers need a library such as hls.js.':
    'Nada para instalar. O Safari e o iOS reproduzem HLS nativamente. Outros navegadores precisam de uma biblioteca, como hls.js.',
  'Nothing to install. AVPlayer is part of AVKit on iOS, iPadOS, tvOS, visionOS, and macOS.':
    'Nada para instalar. O AVPlayer faz parte do AVKit no iOS, iPadOS, tvOS, visionOS e macOS.',
  'Subtitle tracks': 'Faixas de legenda',
  'Master manifests already include these. Use the direct URLs to load a track yourself. For DASH the URL returns the WebVTT file.':
    'Os manifestos mestres já as incluem. Use as URLs diretas para carregar uma faixa por conta própria. No DASH, a URL retorna o arquivo WebVTT.',
  'Track is still being packaged': 'A faixa ainda está sendo empacotada',
  'Individual streams and segments': 'Streams e segmentos individuais',
  'Advanced. Players reach these from the master manifest. Use them to debug one quality level or fetch a single segment.':
    'Avançado. Os players chegam a eles pelo manifesto mestre. Use-os para depurar um nível de qualidade ou buscar um único segmento.',
  'Stream index': 'Índice do stream',
  'Segment ID': 'ID do segmento',
  'From the media playlist': 'Da playlist de mídia',
  'Media playlist': 'Playlist de mídia',
  'DASH has no per-stream playlist. Segments are listed in the MPD.':
    'O DASH não tem playlist por stream. Os segmentos são listados no MPD.',
  Segment: 'Segmento',
  'Enter a segment ID': 'Digite o ID de um segmento',
  'Subtitle track': 'Faixa de legenda',
  'From the subtitle playlist': 'Da playlist de legendas',
  'Subtitle segment': 'Segmento de legenda',
  'Play each output the way a client would and inspect manifests, quality switches, buffer health, and player events.':
    'Reproduza cada saída como um cliente faria e inspecione manifestos, trocas de qualidade, saúde do buffer e eventos do player.',
  'Reusable presets for resolution and bitrate, shared by every video in this project. Pick one or more when you create renditions.':
    'Predefinições reutilizáveis de resolução e bitrate, compartilhadas por todos os vídeos deste projeto. Escolha uma ou mais ao criar renditions.',
  'Video bitrate (bps)': 'Bitrate de vídeo (bps)',
  'Audio bitrate (bps)': 'Bitrate de áudio (bps)',
  'One encoded copy of the video at a set resolution and bitrate. Players switch between renditions as bandwidth changes.':
    'Uma cópia codificada do vídeo com resolução e bitrate definidos. Os players alternam entre renditions conforme a largura de banda muda.',
  'A reusable encoding preset: resolution plus video and audio bitrate. Each rendition is encoded from one profile.':
    'Uma predefinição de codificação reutilizável: resolução e bitrates de vídeo e áudio. Cada rendition é codificada a partir de um perfil.',
  'The streaming format a rendition is packaged in: HLS, DASH, or CMAF.':
    'O formato de streaming em que a rendition é empacotada: HLS, DASH ou CMAF.',
  "HTTP Live Streaming. Apple's format: native on Safari and iOS, and works elsewhere with hls.js.":
    'HTTP Live Streaming. O formato da Apple: nativo no Safari e no iOS, e funciona nos demais com hls.js.',
  'MPEG-DASH. An open standard supported by most web and TV players, but not native Safari.':
    'MPEG-DASH. Um padrão aberto aceito pela maioria dos players de web e TV, mas não nativamente pelo Safari.',
  'Encodes once and serves the same segments as both HLS and DASH. Saves storage and encoding time.':
    'Codifica uma vez e serve os mesmos segmentos em HLS e DASH. Economiza armazenamento e tempo de codificação.',
  'The playlist a player loads first. It lists every rendition and subtitle so the player can pick the best one.':
    'A playlist que o player carrega primeiro. Ela lista todas as renditions e legendas para que o player escolha a melhor.',
  'A playlist for a single rendition stream. Players reach it from the master manifest.':
    'Uma playlist para o stream de uma única rendition. Os players chegam a ela pelo manifesto mestre.',
  'A short chunk of video, a few seconds long. Players download segments one after another.':
    'Um trecho curto do vídeo, com alguns segundos de duração. Os players baixam os segmentos um após o outro.',
  'Adaptive bitrate: the player picks a quality automatically based on network speed.':
    'Bitrate adaptativo: o player escolhe a qualidade automaticamente com base na velocidade da rede.',
  'Data per second of video. Higher bitrate means better quality and bigger files.':
    'Dados por segundo de vídeo. Quanto maior o bitrate, melhor a qualidade e maiores os arquivos.',
  'Thumbnail sprite sheets plus a WebVTT index. Players use it to show previews while scrubbing.':
    'Sprite sheets de miniaturas mais um índice WebVTT. Os players usam isso para mostrar prévias enquanto a pessoa percorre o vídeo.',
  'A single image that packs many thumbnails into a grid.':
    'Uma única imagem que reúne várias miniaturas em uma grade.',
  'An image cut from the timeline. The first one is used as the video poster.':
    'Uma imagem recortada da linha do tempo. A primeira é usada como capa do vídeo.',
  'Extracted automatically from the source file. Retag its language if it shows as und.':
    'Extraída automaticamente do arquivo de origem. Defina o idioma se ele aparecer como und.',
  'Players turn on the default subtitle automatically.':
    'Os players ativam a legenda padrão automaticamente.',
  'ISO 639-2 three-letter code, like eng or heb. und means undetermined.':
    'Código ISO 639-2 de três letras, como eng ou heb. und significa indeterminado.',
  'The longest segment in this rendition, in seconds.':
    'O segmento mais longo desta rendition, em segundos.',
  'The profile is larger than the source. Upscaling adds size without adding detail.':
    'O perfil é maior que a origem. O upscale aumenta o tamanho sem acrescentar detalhes.',
  'Position of a stream (track) inside the rendition, starting at 0.':
    'Posição de um stream (faixa) dentro da rendition, a partir de 0.',
  'The compression format of a stream, like H.264 for video or AAC for audio.':
    'O formato de compressão de um stream, como H.264 para vídeo ou AAC para áudio.',
  'The file format that wraps the audio and video streams, like MP4.':
    'O formato de arquivo que envolve os streams de áudio e vídeo, como MP4.',
  'Read from the file during the first encoding job.':
    'Lido do arquivo durante o primeiro job de codificação.',
  'Metadata appears once the first rendition or timeline job reads the file.':
    'Os metadados aparecem quando o primeiro job de rendition ou de linha do tempo lê o arquivo.',
  'Audio-only videos have no frames for a timeline.':
    'Vídeos só com áudio não têm quadros para uma linha do tempo.',
  'Choose encoding profiles and an output format. Each profile becomes one quality level, and Appwrite reads the file metadata on the first job.':
    'Escolha perfis de codificação e um formato de saída. Cada perfil vira um nível de qualidade, e o Appwrite lê os metadados do arquivo no primeiro job.',
  'The Storage file this video was created from. Each rendition or timeline job downloads its own copy and deletes it when done.':
    'O arquivo do Armazenamento a partir do qual este vídeo foi criado. Cada job de rendition ou de linha do tempo baixa a própria cópia e a exclui ao terminar.',
  'Bitrate ladder': 'Escada de bitrates',
  'Every rendition in the manifest. The marker shows the current bandwidth estimate: renditions to its left fit the connection.':
    'Todas as renditions do manifesto. O marcador mostra a estimativa atual de largura de banda: as renditions à esquerda cabem na conexão.',
  Average: 'Média',
  'Watch time': 'Tempo assistido',
  'Time per rendition': 'Tempo por rendition',
  'Share of watch time spent on each rendition.':
    'Parcela do tempo assistido em cada rendition.',
  'Play the video to measure time per rendition.':
    'Reproduza o vídeo para medir o tempo por rendition.',
  'Switch history': 'Histórico de trocas',
  'Every rendition change, newest first.':
    'Todas as trocas de rendition, das mais recentes às mais antigas.',
  'No rendition switches yet.': 'Ainda não houve trocas de rendition.',
  Playlists: 'Playlists',
  'Experience score': 'Nota da experiência',
  'How this session feels to a viewer, from 0 to 100.':
    'Como esta sessão é percebida por quem assiste, de 0 a 100.',
  Diagnostics: 'Diagnóstico',
  'Issues detected in this session and how to fix them.':
    'Problemas detectados nesta sessão e como corrigi-los.',
  Manifest: 'Manifesto',
  Rebuffering: 'Rebuffering',
  Stalls: 'Travamentos',
  'Average bitrate': 'Bitrate médio',
  'Share of top rendition': 'Em relação à maior rendition',
  'Quality switches': 'Trocas de qualidade',
  'Locked by you': 'Fixada por você',
  Upscaling: 'Upscale',
  Seeks: 'Saltos',
  'Media timeline': 'Linha do tempo da mídia',
  'How much video is downloaded ahead of the playhead, and the quality of every downloaded segment. Select a point on the buffer bar to seek.':
    'Quanto do vídeo já foi baixado à frente da posição atual e a qualidade de cada segmento baixado. Selecione um ponto na barra de buffer para ir até ele.',
  'The rest of the video is downloaded, so playback cannot stall.':
    'O restante do vídeo já foi baixado, então a reprodução não vai travar.',
  '{seconds} s is downloaded ahead of the playhead, enough to ride out network hiccups.':
    '{seconds} s já baixados à frente da posição atual, o suficiente para atravessar oscilações da rede.',
  'Only {seconds} s is downloaded ahead. Playback may stall if the network slows down.':
    'Só {seconds} s baixados à frente. A reprodução pode travar se a rede ficar lenta.',
  'Almost nothing is downloaded ahead of the playhead. Playback is likely to stall.':
    'Quase nada foi baixado à frente da posição atual. É provável que a reprodução trave.',
  'Ready to play': 'Pronto para reproduzir',
  'Not downloaded': 'Não baixado',
  'Segment quality': 'Qualidade dos segmentos',
  'Brighter means higher quality.': 'Quanto mais claro, maior a qualidade.',
  'Waiting for playback': 'Aguardando a reprodução',
  'Playback failed': 'Falha na reprodução',
  Excellent: 'Excelente',
  Good: 'Boa',
  Fair: 'Regular',
  Poor: 'Ruim',
  Startup: 'Início',
  'Time from the manifest to the first frame':
    'Tempo do manifesto até o primeiro quadro',
  'Manifest (not counted)': 'Manifesto (não contabilizado)',
  'Metadata (not counted)': 'Metadados (não contabilizados)',
  Smoothness: 'Fluidez',
  'Stalls and time spent rebuffering': 'Travamentos e tempo em rebuffering',
  'Picture quality': 'Qualidade da imagem',
  'Bitrate played and upscaling': 'Bitrate reproduzido e upscale',
  Stability: 'Estabilidade',
  'Frames dropped while decoding': 'Quadros perdidos na decodificação',
  'Slow startup': 'Início lento',
  'Viewers wait too long for the first frame. Shorter segments or a lower starting rendition help.':
    'Quem assiste espera demais pelo primeiro quadro. Segmentos mais curtos ou uma rendition inicial menor ajudam.',
  'Playback stalled': 'A reprodução travou',
  'The buffer ran empty. Compare bandwidth with the bitrate below to see if the ladder needs a lower rung.':
    'O buffer esvaziou. Compare a largura de banda com o bitrate abaixo para ver se falta um degrau mais baixo na escada de bitrates.',
  'Bandwidth below the lowest rendition':
    'Largura de banda abaixo da menor rendition',
  'Even the smallest rendition barely fits this connection. Add a lower bitrate rendition for slow networks.':
    'Até a menor rendition mal cabe nesta conexão. Adicione uma rendition com bitrate mais baixo para redes lentas.',
  'The player is larger than the rendition it receives, so the picture looks soft. Quality is locked; switch to Auto quality to play a larger rendition.':
    'O player é maior que a rendition que recebe, então a imagem perde nitidez. A qualidade está fixada; mude para Qualidade automática para reproduzir uma rendition maior.',
  'Video is upscaled': 'O vídeo está ampliado',
  'The player is larger than the rendition it receives, so the picture looks soft. Add a higher resolution rendition.':
    'O player é maior que a rendition que recebe, então a imagem perde nitidez. Adicione uma rendition de resolução mais alta.',
  'Frames are being dropped': 'Quadros estão sendo perdidos',
  'This device struggles to decode the stream. A lower frame rate or a lighter codec helps.':
    'Este dispositivo tem dificuldade para decodificar o stream. Uma taxa de quadros menor ou um codec mais leve ajudam.',
  'Quality keeps dropping': 'A qualidade continua caindo',
  'The player switched down several times. Closer bitrate steps between renditions make switches less visible.':
    'O player reduziu a qualidade várias vezes. Intervalos menores de bitrate entre as renditions deixam as trocas menos visíveis.',
  'Single rendition': 'Rendition única',
  'With one rendition the player cannot adapt to the network. Add more renditions for adaptive streaming.':
    'Com uma só rendition, o player não consegue se adaptar à rede. Adicione mais renditions para ter streaming adaptativo.',
  'Progressive playback': 'Reprodução progressiva',
  'The original file plays as a single download, without adaptive bitrate.':
    'O arquivo original é reproduzido como um único download, sem bitrate adaptativo.',
  'No issues detected': 'Nenhum problema detectado',
  'Startup, smoothness, and picture quality all look healthy.':
    'Início, fluidez e qualidade da imagem estão em ordem.',
  'Playing bitrate': 'Bitrate em reprodução',
  'Bandwidth and bitrate': 'Largura de banda e bitrate',
  'Network throughput against the rendition being played. Dashed lines are your renditions; red marks stalls.':
    'Taxa de transferência da rede em comparação com a rendition em reprodução. As linhas tracejadas são as renditions; as marcas vermelhas indicam travamentos.',
  'Collecting samples...': 'Coletando amostras...',
  'Buffer health': 'Saúde do buffer',
  'Seconds of video ready ahead of the playhead. Below the target line, stalls become likely.':
    'Segundos de vídeo prontos à frente da posição atual. Abaixo da linha de referência, os travamentos se tornam prováveis.',
  'Rendered height': 'Altura exibida',
  'Playback rate': 'Velocidade de reprodução',
  'Live latency': 'Latência ao vivo',
  'Audio tracks': 'Faixas de áudio',
  'Session details': 'Detalhes da sessão',
  Transferred: 'Transferido',
  'Average throughput': 'Taxa de transferência média',
  'Median time to first byte': 'Tempo mediano até o primeiro byte',
  'Slowest 5% load time': 'Tempo de carregamento dos 5% mais lentos',
  'Waiting for first byte': 'Aguardando o primeiro byte',
  'Media time': 'Tempo da mídia',
  'Time to first byte': 'Tempo até o primeiro byte',
  Waterfall: 'Cascata',
  'Request URL': 'URL da requisição',
  Playlist: 'Playlist',
  'Select a manifest to view it.': 'Selecione um manifesto para visualizá-lo.',
  Lines: 'Linhas',
  'Copy contents': 'Copiar conteúdo',
  'Filter events...': 'Filtrar eventos...',
  Info: 'Info',
  Warnings: 'Avisos',
  'Copy log': 'Copiar log',
  'No events match your filters.': 'Nenhum evento corresponde aos filtros.',
  'This stream on this device': 'Este stream neste dispositivo',
  'The browser decoder checks each rendition: whether it can play it, play it without dropping frames, and play it with hardware acceleration.':
    'O decodificador do navegador verifica cada rendition: se consegue reproduzi-la, se a reproduz sem perder quadros e se usa aceleração de hardware.',
  'Rendition checks are only available for adaptive streams.':
    'A verificação de renditions só está disponível em streams adaptativos.',
  'Some renditions cannot be decoded here. The player skips them, so viewers on this device never get that quality.':
    'Algumas renditions não podem ser decodificadas aqui. O player as ignora, então quem usa este dispositivo nunca recebe essa qualidade.',
  'Some renditions may drop frames on this device. Consider a lighter codec profile or a lower frame rate.':
    'Algumas renditions podem perder quadros neste dispositivo. Considere um perfil de codec mais leve ou uma taxa de quadros menor.',
  Supported: 'Compatível',
  Smooth: 'Fluida',
  'Hardware decoding': 'Decodificação por hardware',
  'Fits player': 'Cabe no player',
  'Larger than the player': 'Maior que o player',
  'Codec support': 'Suporte a codecs',
  'Playback capabilities': 'Recursos de reprodução',
  'Media Source Extensions': 'Media Source Extensions',
  'Native HLS': 'HLS nativo',
  'Picture in picture': 'Picture-in-picture',
  'Display and network': 'Tela e rede',
  Screen: 'Tela',
  'HDR display': 'Tela HDR',
  'Wide color (P3)': 'Ampla gama de cores (P3)',
  'Downlink estimate': 'Estimativa de downlink',
  'Round trip time': 'Tempo de ida e volta',
  'Data saver': 'Economia de dados',
  Browser: 'Navegador',
  Buffering: 'Buffering',
  'Experience score, diagnostics, and live charts for this playback session.':
    'Nota da experiência, diagnóstico e gráficos ao vivo desta sessão de reprodução.',
  'The bitrate ladder, which rendition is playing, and every adaptive switch.':
    'A escada de bitrates, a rendition em reprodução e todas as trocas adaptativas.',
  'Every segment request with timing, throughput, and a waterfall.':
    'Todas as requisições de segmentos com tempos, taxa de transferência e gráfico em cascata.',
  'The player event log, newest first.':
    'O log de eventos do player, dos mais recentes aos mais antigos.',
  'Master and media playlists as the player fetched them, with syntax highlighting.':
    'Playlists mestre e de mídia como o player as recebeu, com destaque de sintaxe.',
  'What this browser and screen can decode and display, checked against this stream.':
    'O que este navegador e esta tela conseguem decodificar e exibir, em comparação com este stream.',
  'Copy summary': 'Copiar resumo',
  'Export session': 'Exportar sessão',
  Native: 'Nativo',
  'Press 1 to 6 to switch sections': 'Pressione de 1 a 6 para trocar de seção',
  Snapshot: 'Snapshot',
  Seek: 'Posição do vídeo',
  Play: 'Reproduzir',
  'Reset session data': 'Redefinir dados da sessão',
  'Clear collected data': 'Limpar dados coletados',
  'Empties charts, segments, and events. Playback continues.':
    'Esvazia gráficos, segmentos e eventos. A reprodução continua.',
  'Restart session': 'Reiniciar sessão',
  'Reloads the stream and measures everything from startup.':
    'Recarrega o stream e mede tudo desde o início.',
  'Bandwidth is far above your highest rendition, so it runs along the top of the chart. Hover to see exact values.':
    'A largura de banda está muito acima da maior rendition, então aparece no topo do gráfico. Passe o mouse para ver os valores exatos.',
  'Start from a preset': 'Comece por uma predefinição',
  'Pick a ready-made rung like 1080p or 720p, or set the width, height, and bitrates yourself.':
    'Escolha um nível pronto, como 1080p ou 720p, ou defina largura, altura e bitrates por conta própria.',
  'Each profile produces one rendition of a video. Combine several to build a quality ladder.':
    'Cada perfil gera uma rendition do vídeo. Combine vários para montar uma escada de qualidade.',
  'Stream adaptively': 'Transmita com qualidade adaptativa',
  'Players switch between renditions as bandwidth changes, so playback stays smooth on any network.':
    'Os players alternam entre renditions conforme a largura de banda muda, então a reprodução continua fluida em qualquer rede.',
  'Define your quality ladder': 'Defina sua escada de qualidade',
  'Encoding profiles set the resolution and bitrate of every rendition, so each viewer gets the best quality their connection can handle.':
    'Os perfis de codificação definem a resolução e o bitrate de cada rendition, para que cada pessoa receba a melhor qualidade que a conexão permite.',
  'Video player': 'Player de vídeo',
  'Loading video': 'Carregando vídeo',
  'This video does not exist or was removed. Check the link and try again.':
    'Este vídeo não existe ou foi removido. Verifique o link e tente novamente.',
  'This video is private': 'Este vídeo é privado',
  'Its owner has not made it public.':
    'O proprietário não tornou este vídeo público.',
  'Access denied': 'Acesso negado',
  'Your account cannot play this video. The owner may need to update bucket or video permissions.':
    'Sua conta não pode reproduzir este vídeo. Talvez o proprietário precise atualizar as permissões do bucket ou do vídeo.',
  'Unable to play': 'Não foi possível reproduzir',
  'Something went wrong while loading this video. Try again later.':
    'Algo deu errado ao carregar este vídeo. Tente novamente mais tarde.',
  'Missing project': 'Projeto não informado',
  'Add a project query parameter to this URL, for example ?project=yourProjectId.':
    'Adicione o parâmetro de consulta project a esta URL, por exemplo ?project=yourProjectId.',
  'Not ready to play': 'Ainda não está pronto para reprodução',
  'This video is still being prepared. Try again in a few minutes.':
    'Este vídeo ainda está sendo preparado. Tente novamente em alguns minutos.',
  Embed: 'Incorporar',
  'Embed code': 'Código de incorporação',
  'Embed code copied': 'Código de incorporação copiado',
  'Embed video': 'Incorporar vídeo',
  'Copy the iframe snippet below. Optionally set a start time for playback.':
    'Copie o snippet de iframe abaixo. Se quiser, defina um ponto de início para a reprodução.',
  'Start time': 'Início',
  'Custom start time': 'Início personalizado',
  'Embed plays from the beginning.': 'O vídeo incorporado começa do início.',
  'Playback begins at this time when the embed loads.':
    'A reprodução começa neste ponto quando o vídeo incorporado carrega.',
  'Copy embed code': 'Copiar código de incorporação',
  'Subtitle size': 'Tamanho das legendas',
  'Compact subtitles': 'Legendas compactas',
  'Standard subtitles': 'Legendas normais',
  'Large subtitles': 'Legendas grandes',
  'The source file is still being probed. Try again when encoding starts or finishes.':
    'O arquivo de origem ainda está sendo analisado. Tente novamente quando a codificação começar ou terminar.',
  Upload: 'Enviar',
  Demo: 'Demo',
  'Advanced settings': 'Configurações avançadas',
  'Serves both HLS and DASH.': 'Compatível com HLS e DASH.',
  'Plays natively on Safari and iOS.': 'Reprodução nativa no Safari e no iOS.',
  'Not supported natively on Safari.': 'Sem suporte nativo no Safari.',
  'Uploaded from your computer': 'Enviado do seu computador',
  'File in Storage': 'Arquivo no Armazenamento',
  'Demo video by Blender Studio': 'Vídeo de demonstração do Blender Studio',
  'Bucket created': 'Bucket criado',
  'Video created with issues': 'Vídeo criado com problemas',
  'Open the video to retry the steps that failed.':
    'Abra o vídeo para repetir as etapas que falharam.',
  'Video creation continues in the background.':
    'A criação do vídeo continua em segundo plano.',
  'Open video': 'Abrir vídeo',
  'Choose a source': 'Escolha uma origem',
  'Sprite sheet thumbnails and a WebVTT track for previews while scrubbing. Also sets the video poster.':
    'Sprite sheets de miniaturas e uma faixa WebVTT para mostrar prévias ao percorrer o vídeo. Também define a capa do vídeo.',
  'Clear every profile to skip encoding. You can create renditions later from the video page.':
    'Desmarque todos os perfis para pular a codificação. Você pode criar renditions depois, na página do vídeo.',
  'Review and create': 'Revisar e criar',
  'Name your video and confirm the details. You can rename it later.':
    'Dê um nome ao vídeo e confirme os detalhes. Você pode renomeá-lo depois.',
  'Destination bucket': 'Bucket de destino',
  'Too large for this bucket.': 'Grande demais para este bucket.',
  'Maximum file size:': 'Tamanho máximo do arquivo:',
  'This bucket does not accept this file type.':
    'Este bucket não aceita este tipo de arquivo.',
  'Drop a file here or click to browse':
    'Solte um arquivo aqui ou clique para escolher',
  'MP4, MOV, WebM, MKV, and audio files':
    'Arquivos MP4, MOV, WebM, MKV e de áudio',
  'Up to': 'Até',
  'Choose a video or audio file.': 'Escolha um arquivo de vídeo ou áudio.',
  'The file stays in its bucket. Nothing is copied.':
    'O arquivo continua no bucket. Nada é copiado.',
  'Loading file...': 'Carregando arquivo...',
  'Too large for the selected bucket.':
    'Grande demais para o bucket selecionado.',
  'Open movies by Blender Studio, served from Wikimedia Commons. The file is downloaded in your browser and uploaded to the selected bucket.':
    'Filmes de licença aberta do Blender Studio, hospedados no Wikimedia Commons. O arquivo é baixado no navegador e enviado para o bucket selecionado.',
  'Create Videos bucket': 'Criar bucket Videos',
  'The source file is stored in a Storage bucket. Create one to continue.':
    'O arquivo de origem fica em um bucket do Armazenamento. Crie um para continuar.',
  'The uploaded file is stored here and stays in Storage.':
    'O arquivo enviado fica neste bucket e continua no Armazenamento.',
  'Drop a video or audio file from your computer.':
    'Solte um arquivo de vídeo ou áudio do seu computador.',
  'Choose from Storage': 'Escolher do Armazenamento',
  'Use a file that is already in a bucket.':
    'Use um arquivo que já está em um bucket.',
  'Import an open movie to explore Videos.':
    'Importe um filme de licença aberta para conhecer o Vídeos.',
  'No source selected': 'Nenhuma origem selecionada',
  'Preview unavailable': 'Prévia indisponível',
  'Audio only': 'Só áudio',
  'New video': 'Novo vídeo',
  'Choose a source to see a preview.':
    'Escolha uma origem para ver uma prévia.',
  'Creating your video': 'Criando o vídeo',
  'Encoding renditions': 'Codificando renditions',
  'You can leave this screen. Encoding continues on the video.':
    'Você pode sair desta tela. A codificação continua na página do vídeo.',
  'The source is saved first. Renditions start after that.':
    'A origem é salva primeiro. As renditions começam depois disso.',
  'The upload ended before the whole file was stored.':
    'O envio terminou antes de o arquivo ser armazenado por completo.',
  'The demo download ended before the whole file was received.':
    'O download da demo terminou antes de o arquivo ser recebido por completo.',
  'Saving the source and registering the video.':
    'Salvando a origem e registrando o vídeo.',
  'Open the video when you are ready.': 'Abra o vídeo quando quiser.',
  '{ready} of {total} ready': '{ready} de {total} prontas',
  'Video could not be created': 'Não foi possível criar o vídeo',
  'Keep this window open while the file uploads. Once the video exists, you can open it and the remaining steps continue in the background.':
    'Mantenha esta janela aberta enquanto o arquivo é enviado. Quando o vídeo existir, você poderá abri-lo, e as etapas restantes continuam em segundo plano.',
  'The video was not created. Go back to adjust the source or try again.':
    'O vídeo não foi criado. Volte para ajustar a origem ou tente novamente.',
  'Download demo video': 'Baixar vídeo de demonstração',
  'Fetch the open movie in your browser.':
    'Baixe no navegador o filme de licença aberta.',
  'Upload to Storage': 'Enviar para o Armazenamento',
  'Store the source file in your bucket.':
    'Guarde o arquivo de origem no bucket.',
  'Register video': 'Registrar vídeo',
  'Create the video from the source file.':
    'Crie o vídeo a partir do arquivo de origem.',
  'Download, probe, and extract embedded subtitles.':
    'Baixe, analise e extraia as legendas incorporadas.',
  'Queue renditions': 'Colocar renditions na fila',
  'Start encoding one rendition per selected profile.':
    'Inicie a codificação de uma rendition por perfil selecionado.',
  'Short and light. The fastest way to try encoding.':
    'Curto e leve. A forma mais rápida de testar a codificação.',
  'Bright 16:9 cartoon with fast camera moves.':
    'Desenho animado colorido em 16:9 com movimentos rápidos de câmera.',
  'Longer 16:9 short with detailed outdoor scenes.':
    'Curta mais longo em 16:9 com cenas externas detalhadas.',
  'Ultrawide frame. Shows letterboxed renditions.':
    'Quadro ultrawide. Mostra renditions com tarjas pretas.',
  'Fast action and rich color for bitrate tests.':
    'Ação rápida e cores vivas para testes de bitrate.',
  'Ultrawide hybrid of 2D and 3D animation.':
    'Animação ultrawide que mistura 2D e 3D.',
  'Open in editor': 'Abrir no editor',
  'Loading cues...': 'Carregando blocos de legenda...',
  "Couldn't load this track": 'Não foi possível carregar esta faixa',
  'Embedded tracks can be read once they are packaged.':
    'As faixas incorporadas podem ser lidas depois de empacotadas.',
  'Start from an empty track': 'Começar com uma faixa vazia',
  Cues: 'Blocos',
  'No cues': 'Nenhum bloco',
  'No cues match your search': 'Nenhum bloco corresponde à busca',
  'Search cues...': 'Buscar blocos...',
  'Only cues with issues': 'Só blocos com problemas',
  'No cues yet. Play the video and press N to add a cue at the playhead, or import a WebVTT or SRT file.':
    'Ainda não há blocos. Reproduza o vídeo e pressione N para adicionar um bloco na posição atual ou importe um arquivo WebVTT ou SRT.',
  'Select a cue in the list or on the timeline to update it.':
    'Selecione um bloco na lista ou na linha do tempo para atualizá-lo.',
  '{count} cues selected': '{count} blocos selecionados',
  'Cue {index} of {total}': 'Bloco {index} de {total}',
  'Merge with next cue': 'Mesclar com o próximo bloco',
  'Delete cue': 'Excluir bloco',
  'Set start to playhead': 'Definir início na posição atual',
  'Set end to playhead': 'Definir fim na posição atual',
  'Use playhead': 'Usar posição atual',
  'Cue text': 'Texto do bloco',
  '{value} chars/sec': '{value} caracteres/s',
  'Longest line: {value}': 'Linha mais longa: {value}',
  'Lines: {value}': 'Linhas: {value}',
  'Empty cue': 'Bloco vazio',
  'Has errors': 'Contém erros',
  'Has warnings': 'Contém avisos',
  'Showing now': 'Em exibição',
  'End time must be after the start time.': 'O fim deve ser depois do início.',
  'Cue has no text.': 'O bloco não tem texto.',
  'Overlaps the previous cue.': 'Sobrepõe o bloco anterior.',
  'Ends after the video does.': 'Termina depois do fim do vídeo.',
  'Reading speed is above 20 characters per second.':
    'A velocidade de leitura passa de 20 caracteres por segundo.',
  'A line is longer than 42 characters.':
    'Uma linha tem mais de 42 caracteres.',
  'More than 2 lines.': 'Mais de 2 linhas.',
  'Add cue at playhead': 'Adicionar bloco na posição atual',
  'Split cue at playhead': 'Dividir bloco na posição atual',
  'Move the playhead inside a cue to split it.':
    'Mova a posição atual para dentro de um bloco para dividi-lo.',
  'Back 1 second': 'Voltar 1 segundo',
  'Forward 1 second': 'Avançar 1 segundo',
  'Playback speed': 'Velocidade de reprodução',
  'Drag cues to move them, drag their edges to retime. Hold Alt to turn off snapping.':
    'Arraste os blocos para movê-los e as bordas para ajustar os tempos. Segure Alt para desativar o encaixe automático.',
  Zoom: 'Zoom',
  'Shift timings': 'Deslocar tempos',
  'Move cues earlier or later to fix a track that is out of sync. Cues never move before 0:00.':
    'Adiante ou atrase os blocos para corrigir uma faixa fora de sincronia. Os blocos nunca ficam antes de 0:00.',
  Offset: 'Deslocamento',
  'Seconds or a timestamp. Use a negative value to show cues earlier, e.g. -1.5 or -0:02.000.':
    'Segundos ou um timestamp. Use um valor negativo para exibir os blocos antes, por exemplo -1.5 ou -0:02.000.',
  'All cues': 'Todos os blocos',
  'Selected cues': 'Blocos selecionados',
  Shift: 'Deslocar',
  'Cue timings shifted': 'Tempos dos blocos deslocados',
  'Fix overlaps': 'Corrigir sobreposições',
  'No overlapping cues': 'Nenhum bloco sobreposto',
  'Trimmed {count} overlapping cues': '{count} blocos sobrepostos ajustados',
  'Remove empty cues': 'Remover blocos vazios',
  'No empty cues': 'Nenhum bloco vazio',
  'Removed {count} empty cues': '{count} blocos vazios removidos',
  'From your computer': 'Do seu computador',
  'From Storage': 'Do Armazenamento',
  'Choose a .vtt or .srt file. Its cues replace the cues in the editor.':
    'Escolha um arquivo .vtt ou .srt. Os blocos dele substituem os do editor.',
  'No cues found in this file': 'Nenhum bloco encontrado neste arquivo',
  'Imported {count} cues. Undo to restore the previous cues.':
    '{count} blocos importados. Desfaça para restaurar os blocos anteriores.',
  'Download WebVTT': 'Baixar WebVTT',
  'Download SRT': 'Baixar SRT',
  'Add at least one cue.': 'Adicione pelo menos um bloco.',
  'Fix {count} cues with errors before saving.':
    'Corrija {count} blocos com erros antes de salvar.',
  'Choose a language in Settings.': 'Escolha um idioma em Configurações.',
  'Enter a valid name in Settings.': 'Digite um nome válido em Configurações.',
  'Choose a Storage bucket in Settings.':
    'Escolha um bucket do Armazenamento em Configurações.',
  'The selected bucket does not accept .vtt files.':
    'O bucket selecionado não aceita arquivos .vtt.',
  'Storage bucket': 'Bucket de armazenamento',
  'This bucket only allows specific file extensions and .vtt is not one of them. Choose another bucket or allow .vtt in the bucket settings.':
    'Este bucket só permite extensões de arquivo específicas, e .vtt não é uma delas. Escolha outro bucket ou permita .vtt nas configurações do bucket.',
  'Embedded tracks have no file in Storage. Saving uploads the cues as a new WebVTT file to this bucket and links the track to it.':
    'Faixas incorporadas não têm arquivo no Armazenamento. Ao salvar, os blocos são enviados para este bucket como um novo arquivo WebVTT, e a faixa é vinculada a ele.',
  'Saving uploads a new WebVTT file to this bucket and re-packages the track. The previous file is kept.':
    'Ao salvar, um novo arquivo WebVTT é enviado para este bucket e a faixa é empacotada novamente. O arquivo anterior é mantido.',
  'Discard unsaved changes?': 'Descartar alterações não salvas?',
  'Play or pause': 'Reproduzir ou pausar',
  'Seek 1 second (Shift: 5 seconds)':
    'Avançar ou voltar 1 segundo (Shift: 5 segundos)',
  'Step one frame': 'Avançar ou voltar um quadro',
  'Previous or next cue': 'Bloco anterior ou próximo',
  'Update cue text': 'Atualizar texto do bloco',
  'Delete selected cues': 'Excluir blocos selecionados',
  'Read-only': 'Somente leitura',
  'Empty cues are left out of the file.':
    'Blocos vazios não entram no arquivo.',
  'Previous cue': 'Bloco anterior',
  'Next cue': 'Próximo bloco',
  'Add cue': 'Adicionar bloco',
  '+{count} more': '+{count}',
  'Split cue': 'Dividir bloco',
  'More actions': 'Mais ações',
  'Mute or unmute': 'Ativar ou desativar som',
  Milliseconds: 'Milissegundos',
  'Drag to adjust. Hold Shift for bigger steps or Alt for smaller ones.':
    'Arraste para ajustar. Segure Shift para passos maiores ou Alt para passos menores.',
  'Click a cue to split it at the pointer. Hold Shift to keep splitting, press Esc to stop.':
    'Clique em um bloco para dividi-lo no ponto do cursor. Segure Shift para continuar dividindo e pressione Esc para parar.',
  'Encode this video for streaming': 'Codifique este vídeo para streaming',
  'Renditions are the quality levels a player switches between. Encode a few to stream this video smoothly on any device and connection.':
    'Renditions são os níveis de qualidade entre os quais o player alterna. Codifique algumas para transmitir este vídeo sem travamentos em qualquer dispositivo e conexão.',
  'Pick encoding profiles': 'Escolha perfis de codificação',
  'Each profile you select becomes one rendition at its own resolution and bitrate.':
    'Cada perfil selecionado vira uma rendition com resolução e bitrate próprios.',
  'Choose an output format': 'Escolha um formato de saída',
  'Package the renditions as HLS, DASH, or CMAF. Appwrite encodes them in the background.':
    'Empacote as renditions em HLS, DASH ou CMAF. O Appwrite faz a codificação em segundo plano.',
  'Stream the manifest': 'Transmita pelo manifesto',
  'Point any player at the manifest URL. It switches renditions as bandwidth changes.':
    'Aponte qualquer player para a URL do manifesto. Ele troca de rendition conforme a largura de banda muda.',
  'Make this video accessible in every language your viewers speak. Players show the tracks you add here alongside the stream.':
    'Torne este vídeo acessível em todos os idiomas do seu público. Os players mostram as faixas que você adiciona aqui junto com o stream.',
  'Write in the editor': 'Escreva no editor',
  'Type captions while the video plays, then drag cues on the timeline to fine-tune their timing.':
    'Digite as legendas enquanto o vídeo é reproduzido e arraste os blocos na linha do tempo para ajustar os tempos.',
  'Or import a file': 'Ou importe um arquivo',
  'Bring WebVTT or SRT files from Storage. Tracks embedded in the source are extracted automatically.':
    'Traga arquivos WebVTT ou SRT do Armazenamento. As faixas incorporadas na origem são extraídas automaticamente.',
  'Ship with every stream': 'Entregue em todos os streams',
  'Create caption': 'Criar legenda',
  'Update caption': 'Atualizar legenda',
  'Delete caption': 'Excluir legenda',
  'Caption added': 'Legenda adicionada',
  'Caption updated': 'Legenda atualizada',
  'Caption deleted': 'Legenda excluída',
  'Default caption updated': 'Legenda padrão atualizada',
  'Failed to save caption': 'Não foi possível salvar a legenda',
  'Failed to delete caption': 'Não foi possível excluir a legenda',
  'Failed to download captions': 'Não foi possível baixar as legendas',
  'Upload caption': 'Enviar legenda',
  'Add captions': 'Adicionar legendas',
  'Add captions to this video': 'Adicione legendas a este vídeo',
  'Back to captions': 'Voltar para as legendas',
  'Caption editor': 'Editor de legendas',
  'New caption': 'Nova legenda',
  'Caption created': 'Legenda criada',
  'Caption saved. The track is re-packaged in the background.':
    'Legenda salva. A faixa é empacotada novamente em segundo plano.',
  'Caption not found': 'Legenda não encontrada',
  'This caption may have been deleted. Go back to the list to pick another track.':
    'Esta legenda pode ter sido excluída. Volte para a lista e escolha outra faixa.',
  'The caption file could not be read.':
    'Não foi possível ler o arquivo de legenda.',
  'Failed to import captions': 'Não foi possível importar as legendas',
  'Import caption file': 'Importar arquivo de legenda',
  'Your caption changes have not been saved. Leaving this page discards them.':
    'As alterações na legenda não foram salvas. Se você sair desta página, elas serão descartadas.',
  'Default caption': 'Legenda padrão',
  'Players turn this caption on automatically.':
    'Os players ativam esta legenda automaticamente.',
  'Select caption file': 'Selecionar arquivo de legenda',
  'Attach a WebVTT or SRT file from Storage. Captions are segmented to match the stream and listed in every manifest.':
    'Anexe um arquivo WebVTT ou SRT do Armazenamento. As legendas são segmentadas para acompanhar o stream e listadas em todos os manifestos.',
  'Caption URL': 'URL da legenda',
  'Copy HLS caption URL': 'Copiar URL da legenda HLS',
  'Copy DASH caption URL': 'Copiar URL da legenda DASH',
  'Copy CMAF caption URL': 'Copiar URL da legenda CMAF',
  'Open caption file': 'Abrir arquivo de legenda',
  'No caption tracks. Add them from the Captions page.':
    'Nenhuma faixa de legenda. Adicione faixas na página Legendas.',
  'Captions are listed in the manifest, so viewers can pick a language in any player.':
    'As legendas são listadas no manifesto, então quem assiste pode escolher um idioma em qualquer player.',
  'No profiles yet. Add a few presets to encode this video.':
    'Ainda não há perfis. Adicione algumas predefinições para codificar este vídeo.',
  'Create profiles': 'Criar perfis',
  'Choose presets to add rendition qualities.':
    'Escolha predefinições para adicionar qualidades de rendition.',
  'profiles created': 'perfis criados',
  'Choose a preset to add a rendition quality.':
    'Escolha uma predefinição para adicionar uma qualidade de rendition.',
  'Profiles define the codec, resolution, and bitrate of each rendition. A profile keeps the codec it was created with.':
    'Os perfis definem o codec, a resolução e o bitrate de cada rendition. Um perfil mantém o codec com que foi criado.',
  'Set the resolution and bitrate of the rendition.':
    'Defina a resolução e o bitrate da rendition.',
  'Timeline generation failed': 'Falha ao gerar a linha do tempo',
  'The worker could not sample frames from this video.':
    'O worker não conseguiu extrair quadros deste vídeo.',
  'No timeline for this video': 'Este vídeo não tem linha do tempo',
  'A timeline is generated when a video is created. Thumbnails appear here once it is ready.':
    'A linha do tempo é gerada quando o vídeo é criado. As miniaturas aparecem aqui quando ela estiver pronta.',
  'Scroll through the thumbnails and hover one to see its time range and sprite region.':
    'Percorra as miniaturas e passe o mouse sobre uma para ver o intervalo de tempo e a região do sprite.',
  'Public playback': 'Reprodução pública',
  "The video's own permissions decide who can watch it: its stream, captions, thumbnails and timeline. Permissions on the source file don't apply. Project members and API keys always have full access.":
    'As permissões do próprio vídeo definem quem pode acessar o stream, as legendas, as miniaturas e a linha do tempo. As permissões do arquivo de origem não se aplicam. Membros do projeto e chaves de API sempre têm acesso total.',
  'Anyone can watch, including visitors on the player page and in embeds. Turning this on adds read access for Any.':
    'Qualquer pessoa pode assistir, inclusive visitantes na página do player e em incorporações. Ativar esta opção adiciona acesso de leitura para Qualquer pessoa.',
  'Visitors get an error on the player page and in embeds. Turning this on adds read access for Any.':
    'Visitantes veem um erro na página do player e em incorporações. Ativar esta opção adiciona acesso de leitura para Qualquer pessoa.',
  'Read lets a role watch the video. Users, teams and labels need a session for this project, so they can watch in your app but not on the player page. Update and delete let a role rename or delete the video with a client SDK.':
    'A leitura permite que um papel assista ao vídeo. Usuários, equipes e rótulos precisam de uma sessão neste projeto, então podem assistir no seu app, mas não na página do player. Atualização e exclusão permitem que um papel renomeie ou exclua o vídeo com um SDK de cliente.',
  'Permissions updated': 'Permissões atualizadas',
  'Only signed-in users with read access can watch it in your app. Visitors get an error on the player page and in embeds.':
    'Só usuários autenticados com acesso de leitura podem assistir no seu app. Visitantes veem um erro na página do player e em incorporações.',
  'Only project members and API keys can watch it. Visitors get an error on the player page and in embeds.':
    'Só membros do projeto e chaves de API podem assistir. Visitantes veem um erro na página do player e em incorporações.',
  'Video is now public': 'O vídeo agora é público',
  'Video is now private': 'O vídeo agora é privado',
  'Visitors get an error here. You can watch because you are a project member.':
    'Visitantes veem um erro aqui. Você pode assistir porque é membro do projeto.',
  'Open access settings': 'Abrir configurações de acesso',
  'Failed to download thumbnails': 'Não foi possível baixar as miniaturas',
  'Faster renditions on GPU compute':
    'Renditions mais rápidas com computação em GPU',
  'Subtitle language': 'Idioma da legenda',
  'Subtitle issues': 'Problemas na legenda',
  Abkhazian: 'Abcázio',
  Afar: 'Afar',
  Afrikaans: 'Africâner',
  Akan: 'Akan',
  Albanian: 'Albanês',
  Amharic: 'Amárico',
  Arabic: 'Árabe',
  Aragonese: 'Aragonês',
  Armenian: 'Armênio',
  Assamese: 'Assamês',
  Avar: 'Avar',
  Aymara: 'Aimará',
  Azerbaijani: 'Azerbaijano',
  Bambara: 'Bambara',
  Bashkir: 'Basquir',
  Basque: 'Basco',
  Belarusian: 'Bielorrusso',
  Bengali: 'Bengali',
  Bihari: 'Biari',
  Bislama: 'Bislamá',
  Bosnian: 'Bósnio',
  Breton: 'Bretão',
  Bulgarian: 'Búlgaro',
  Burmese: 'Birmanês',
  Catalan: 'Catalão',
  Chamorro: 'Chamorro',
  Chechen: 'Checheno',
  Chichewa: 'Chichewa',
  'Chinese (Simplified)': 'Chinês (simplificado)',
  Chuvash: 'Tchuvache',
  Cornish: 'Córnico',
  Corsican: 'Corso',
  Cree: 'Cree',
  Croatian: 'Croata',
  Czech: 'Tcheco',
  Danish: 'Dinamarquês',
  Divehi: 'Divehi',
  Dutch: 'Holandês',
  Dzongkha: 'Dzonga',
  Esperanto: 'Esperanto',
  Estonian: 'Estoniano',
  Ewe: 'Ewe',
  Faroese: 'Feroês',
  Fijian: 'Fijiano',
  Finnish: 'Finlandês',
  French: 'Francês',
  Galician: 'Galego',
  Ganda: 'Luganda',
  Georgian: 'Georgiano',
  German: 'Alemão',
  Greek: 'Grego',
  Greenlandic: 'Groenlandês',
  Guarani: 'Guarani',
  Gujarati: 'Guzerate',
  Haitian: 'Haitiano',
  Hausa: 'Hauçá',
  Herero: 'Herero',
  Hindi: 'Híndi',
  'Hiri Motu': 'Hiri Motu',
  Hungarian: 'Húngaro',
  Icelandic: 'Islandês',
  Ido: 'Ido',
  Igbo: 'Igbo',
  Indonesian: 'Indonésio',
  Interlingua: 'Interlíngua',
  Interlingue: 'Interlingue',
  Inuktitut: 'Inuktitut',
  Inupiak: 'Inupiaque',
  Irish: 'Irlandês',
  Italian: 'Italiano',
  Japanese: 'Japonês',
  Javanese: 'Javanês',
  Kannada: 'Canarim',
  Kanuri: 'Canúri',
  Kashmiri: 'Caxemira',
  Kazakh: 'Cazaque',
  Khmer: 'Khmer',
  Kikuyu: 'Quicuio',
  Kirghiz: 'Quirguiz',
  Kirundi: 'Rundi',
  Komi: 'Komi',
  Kongo: 'Congolês',
  Korean: 'Coreano',
  Kuanyama: 'Cuanhama',
  Kurdish: 'Curdo',
  Laotian: 'Laosiano',
  Latin: 'Latim',
  Latvian: 'Letão',
  Limburgian: 'Limburguês',
  Lingala: 'Lingala',
  Lithuanian: 'Lituano',
  'Luba-Katanga': 'Luba-catanga',
  Luxembourgish: 'Luxemburguês',
  Macedonian: 'Macedônio',
  Malagasy: 'Malgaxe',
  Malay: 'Malaio',
  Malayalam: 'Malaiala',
  Maltese: 'Maltês',
  Manx: 'Manx',
  Maori: 'Maori',
  Marathi: 'Marati',
  Marshallese: 'Marshalês',
  Moldovan: 'Moldávio',
  Mongolian: 'Mongol',
  Nauruan: 'Nauruano',
  Navajo: 'Navajo',
  Ndonga: 'Dongo',
  Nepali: 'Nepalês',
  'North Ndebele': 'Ndebele do norte',
  'Northern Sami': 'Sami do norte',
  'Norwegian Bokmål': 'Norueguês (bokmål)',
  'Norwegian Nynorsk': 'Norueguês (nynorsk)',
  Occitan: 'Occitano',
  Ojibwa: 'Ojibwa',
  'Old Church Slavonic / Old Bulgarian': 'Eslavo eclesiástico / Búlgaro antigo',
  Oriya: 'Oriá',
  Oromo: 'Oromo',
  'Ossetian / Ossetic': 'Osseto',
  Pali: 'Páli',
  'Panjabi / Punjabi': 'Panjabi',
  Pashto: 'Pashto',
  Persian: 'Persa',
  Peul: 'Fula',
  Polish: 'Polonês',
  Portuguese: 'Português',
  Quechua: 'Quíchua',
  'Raeto Romance': 'Romanche',
  Romanian: 'Romeno',
  Russian: 'Russo',
  Rwandi: 'Quiniaruanda',
  Samoan: 'Samoano',
  Sango: 'Sango',
  Sanskrit: 'Sânscrito',
  Sardinian: 'Sardo',
  'Scottish Gaelic': 'Gaélico escocês',
  Serbian: 'Sérvio',
  'Serbo-Croatian': 'Servo-croata',
  Shona: 'Xona',
  'Sichuan Yi': 'Sichuan yi',
  Sindhi: 'Sindi',
  Sinhalese: 'Cingalês',
  Slovak: 'Eslovaco',
  Slovenian: 'Esloveno',
  'South Ndebele': 'Ndebele do sul',
  'Southern Sotho': 'Soto do sul',
  Spanish: 'Espanhol',
  Sundanese: 'Sundanês',
  Swahili: 'Suaíli',
  Swati: 'Suázi',
  Swedish: 'Sueco',
  'Tagalog / Filipino': 'Tagalo / Filipino',
  Tahitian: 'Taitiano',
  Tajik: 'Tadjique',
  Tamil: 'Tâmil',
  Tatar: 'Tártaro',
  Telugu: 'Télugo',
  Thai: 'Tailandês',
  Tibetan: 'Tibetano',
  Tigrinya: 'Tigrínia',
  Tsonga: 'Tsonga',
  Tswana: 'Tswana',
  Turkish: 'Turco',
  Turkmen: 'Turcomeno',
  Twi: 'Twi',
  Ukrainian: 'Ucraniano',
  Urdu: 'Urdu',
  Uyghur: 'Uigur',
  Uzbek: 'Uzbeque',
  Venda: 'Venda',
  Vietnamese: 'Vietnamita',
  Volapük: 'Volapuque',
  Walloon: 'Valão',
  Welsh: 'Galês',
  'West Frisian': 'Frísio ocidental',
  Wolof: 'Uolofe',
  Xhosa: 'Xhosa',
  Yiddish: 'Iídiche',
  Yoruba: 'Iorubá',
  Zhuang: 'Zhuang',
  Zulu: 'Zulu',
  'Bandwidth served by the Videos API during the selected period, including manifests, segments, subtitles, and previews.':
    'Largura de banda servida pela API Videos no período selecionado, incluindo manifestos, segmentos, legendas e prévias.',
  'Requests to the Videos API during the selected period. Players fetch a manifest and then one request per segment.':
    'Requisições à API Videos no período selecionado. Os players buscam um manifesto e depois fazem uma requisição por segmento.',
  'Renditions encoded and packaged during the selected period. Each rendition is one profile encoded for one output.':
    'Renditions codificadas e empacotadas no período selecionado. Cada rendition é um perfil codificado para uma saída.',
  'Renditions that failed or were aborted during the selected period.':
    'Renditions que falharam ou foram canceladas no período selecionado.',
  'Videos in your project.': 'Vídeos no seu projeto.',
  'Profile ID': 'ID do perfil',
  'Adaptive streaming is not supported in this browser.':
    'Este navegador não é compatível com streaming adaptativo.',
  'HLS playback is not supported in this browser.':
    'Este navegador não é compatível com reprodução HLS.',
  'Media Source Extensions are unavailable; segment requests use browser cookies only.':
    'As Media Source Extensions não estão disponíveis; as requisições de segmentos usam apenas cookies do navegador.',
}
