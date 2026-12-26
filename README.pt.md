# PELICULA

**Gravação de ecrã, capturas de ecrã anotadas e partilha alojada por si, em Rust, sem conta, sem nuvem e sem rastreio.**

<!-- langbar -->
[Română](README.md) · [English](README.en.md) · [Français](README.fr.md) · [Italiano](README.it.md) · [Español](README.es.md) · Português · [Deutsch](README.de.md) · [Magyar](README.hu.md) · [Українська](README.uk.md) · [Romani čhib](README.rmy.md) · [Türkçe](README.tr.md) · [Qırımtatarca](README.crh.md) · [Русский](README.ru.md) · [Српски](README.sr.md) · [Slovenčina](README.sk.md) · [Български](README.bg.md) · [Hrvatski](README.hr.md) · [Ελληνικά](README.el.md) · [ייִדיש](README.yi.md) · [Čeština](README.cs.md) · [Polski](README.pl.md) · [Հայերեն](README.hy.md) · [Русинська](README.rue.md) · [Shqip](README.sq.md) · [Македонски](README.mk.md) · [Esperanto](README.eo.md) · [Latina](README.la.md)
<!-- /langbar -->

A PELICULA é uma implementação «clean-room», escrita de raiz, da categoria de
ferramentas do género «grava o meu ecrã e envia já uma ligação». A diferença
essencial: a ligação aponta para **o seu próprio computador ou servidor**, e não
para a nuvem de outra pessoa.

> Estado: `0.1.0-alpha.11`. Verificado de ponta a ponta em Linux/X11. O código
> para Windows e macOS está escrito e testado com testes unitários, mas **ainda
> não foi executado em máquinas reais**; veja [Limitações conhecidas](#limitações-conhecidas).

## Funcionalidades

| Funcionalidade | Como a PELICULA a realiza |
|---|---|
| Gravação com um clique, sem limite de tempo | `pelicula record` / o botão da interface gráfica; a duração máxima é opcional |
| Ecrã inteiro, um monitor, uma região selecionada com o rato, uma janela | seletor de região sobre uma captura congelada; `--region`, `--monitor`, `--window` |
| Microfone + áudio do computador, misturados | escolha as fontes na interface gráfica ou com `--mic`, `--system` |
| Só webcam, ou ecrã + webcam (imagem sobre imagem) | canto e tamanho ajustáveis |
| Capturas de ecrã anotadas | seta, linha, retângulo, elipse, realce, pixelização, caneta, texto, passos numerados |
| Ligação de partilha copiada para a área de transferência | servidor HTTP integrado, token aleatório de 128 bits |
| Acesso privado | palavra-passe por ligação (Argon2id), validade, revogação |
| Quem viu, quando e durante quanto tempo | estatísticas locais por ligação |
| Código de incorporação | `<iframe>` para a página do leitor |
| Etiquetas e coleções | biblioteca local com pesquisa |
| Cifragem | XChaCha20-Poly1305 por blocos, com frase-passe, para os ficheiros da biblioteca |
| Ditado / transcrição | legendas `.vtt` locais através de um executável do whisper.cpp (opcional) |
| Windows, macOS, Linux; 27 idiomas | ro, en, fr, it, es, pt, de, hu + 19 idiomas acrescentados na alpha.5 (ver abaixo) |

### Para além do básico

Pausa/retoma · memória de repetição («guardar os últimos N segundos») ·
transmissão em direto por RTMP para o seu próprio servidor · exportação de GIF
otimizada · corte sem perdas · conversão para MP4/WebM/MKV · extração de áudio ·
alteração de velocidade · contagem decrescente · codificadores por hardware com
recurso automático · gravação só de áudio · envio para o seu próprio WebDAV ou
para um ponto de acesso HTTP personalizado · controlo a partir de outro processo
(`pelicula stop|pause|resume|toggle|cancel`, associável a atalhos de todo o
sistema) · ficheiro intermédio Matroska resistente a falhas · modo portátil
(pasta `Data/` junto ao executável).

Novidades da alpha.2: 16 **efeitos de câmara** combináveis · qualquer
**ficheiro de vídeo, imagem ou fluxo de rede como câmara** · bolha de câmara
redonda · **fotografias com a câmara** · **câmara de rede** (MJPEG em direto
sobre HTTP para navegadores e VLC) · **câmara virtual** em Linux através de
v4l2loopback · transmissão para **vários destinos RTMP** em simultâneo ·
**recuperação após falhas** (`pelicula recover`) · corte com precisão ao
fotograma.

Novidades da alpha.3: **atalhos globais** (Ctrl+Alt+F8/F9/F10) · redução de
ruído do microfone, **faixas de áudio separadas**, ficheiros como fontes de
áudio · desfocagem de região, marca de água, **legendas gravadas no vídeo**,
limpeza de áudio, enquadramento do fundo, junção de clipes, APNG/WebP ·
ferramentas de **ocultação** opaca e de foco · **códigos QR**, ligações com
limite de visualizações, velocidade de reprodução e uma página de visualização
localizada · ficheiros de saída privados (0600), proteção contra disco cheio,
início agendado, câmara com chroma key verde.

Novidades da alpha.4: **HTTPS** integrado para a partilha (`serve --tls`) ·
**cenas** (ecrã, várias câmaras, imagens e texto numa tela) · **realce de
cliques e atalhos** · captura com deslocamento · **OCR** através do tesseract ·
um **editor de corte** visual · um **motor nativo** que dispensa o FFmpeg em
Linux (só vídeo) · scripts de empacotamento AppImage / em formato PortableApps /
DMG · um caminho pelo portal do Wayland por testar e captura de áudio do
sistema com WASAPI em Windows. Todo o espaço de trabalho passa agora a
verificação de tipos para Windows e macOS, mas ainda nunca foi executado nesses
sistemas.

### Novidade no alpha.6: guias e provas

Grave um procedimento uma só vez. O PELICULA transforma-o em guia passo a passo, questionário, demonstração interativa ou pacote SCORM e mantém-no atualizado, tudo no seu próprio computador.

- **Guias, questionários e demonstrações interativas.** Passos tirados dos seus cliques e teclas, etiquetados com o texto do ecrã; guia HTML, questionário, demonstração «clique no sítio certo», pacote SCORM, histórico de versões, verificações de acessibilidade e audiodescrição.
- **A prova de que uma gravação é sua.** Proveniência assinada, cadeia de blocos selada, âncora de tempo, várias assinaturas de pessoas diferentes, uma impressão digital percetual que reconhece uma cópia recodificada e um manifesto C2PA para o c2patool. O PELICULA não assina C2PA por si só.
- **Guia em direto e acesso local para a IA.** O coach lê o seu ecrã real e diz em que passo está; um servidor MCP local, só de leitura, deixa um assistente de IA ler os seus guias sem que saiam do computador.

📖 Documentação: [GUIDES.pt.md](docs/GUIDES.pt.md)

🔒 A versão 0.1.0-alpha.8 segue-se a uma auditoria de segurança adversarial: verificação rigorosa de assinaturas nas cossignaturas, novo sal de chave em cada transferência com bilhete, limites no relay, proteção contra força bruta nos links partilhados e ocultação mais completa de IBANs e palavras-passe.

⬇️ [Baixar PELICULA](https://github.com/chiuta/PELICULA/releases/latest) · Linux · Windows · macOS · Android

🔎 **Nova versão:** `pelicula check-update` ou o botão «Procurar nova versão» em Definições. Contacta `api.github.com` (que vê o seu endereço IP) apenas quando o pede, nunca no arranque; não transfere nem instala nada. No telemóvel, o botão só abre a página de versões no navegador.

### Idiomas (alpha.5)

A interface, este README e a página de apresentação existem em 27 idiomas: ro,
en, fr, it, es, pt, de, hu e, acrescentados na alpha.5, os idiomas das
minorias nacionais da Roménia: uk, rmy, tr, crh, ru, sr (cirílico), sk, bg, hr,
el, yi (da direita para a esquerda), cs, pl, hy, rue, sq, mk, além do
esperanto (eo) e do latim (la). A interface gráfica incorpora o tipo de letra
DejaVu Sans para que o arménio e o ídiche se apresentem corretamente em
qualquer sistema.

## Instalação

O [FFmpeg](https://ffmpeg.org) tem de estar no `PATH`, junto ao executável, ou indicado nas Definições.

```bash
git clone https://github.com/chiuta/PELICULA && cd PELICULA
cargo build --release
pelicula doctor
```

## Início rápido

```bash
pelicula record                                   # whole screen until Ctrl+C
pelicula record --region 100,50,1280x720 --mic default --system default
pelicula record --mode screen-cam --duration 60 --share
pelicula shot --delay 3
pelicula share a1b2 --hours 48 --password secret && pelicula serve
pelicula links
```

Atalhos da interface gráfica: **F9** iniciar/parar, **F10** pausar, **F8** captura de ecrã.

As ligações são servidas pela própria PELICULA na rede local (porta 7878 por
omissão). Para o acesso a partir da internet, coloque à frente o seu próprio
proxy inverso HTTPS ou um túnel; as palavras-passe das ligações viajam como
autenticação Basic, pelo que **deve usar HTTPS fora da sua rede local**.

## Limitações conhecidas

- **Windows e macOS não foram testados em hardware real.** Os respetivos comandos de captura são gerados e testados com testes unitários, e a integração contínua compila os três sistemas, mas a primeira execução real fica a seu cargo; os relatos são bem-vindos.
- **Wayland**: a captura normal usa X11. Existe um caminho através do portal do sistema (`pelicula record --wayland`, apenas em compilações com `--features wayland`, requer GStreamer), mas **nunca foi executado**; até ser confirmado, use uma sessão Xorg.
- O **áudio do computador** funciona de origem em Linux; o Windows precisa de «Mistura estéreo» ou de um cabo de áudio virtual, e o macOS de um dispositivo de loopback como o BlackHole.
- **As webcams reais, o microfone, o áudio do sistema, a câmara virtual e a transcrição** não puderam ser testados no ambiente de compilação (sem dispositivos). Os efeitos e a imagem sobre imagem foram verificados usando um ficheiro como câmara, e o RTMP com um servidor local.
- Os atalhos globais da interface gráfica são registados no sistema, mas não foi possível verificar se disparam no ambiente de compilação; como alternativa, associe `pelicula toggle` e `pelicula stop` nas definições do seu ambiente de trabalho.
- A lista completa de problemas conhecidos está em [AUDIT.md](AUDIT.md) (em romeno).
- As traduções (interface, README, página de apresentação) para todos os idiomas que não sejam o romeno e o inglês foram feitas com apoio de IA e **não foram revistas por falantes nativos**; as menos seguras: rmy, crh, yi, rue, eo, la. As correções são bem-vindas.

## Licença e proveniência

[Apache-2.0](LICENSE). Consulte [CLEANROOM.md](CLEANROOM.md) para as regras de
proveniência e [NOTICE](NOTICE) para os componentes de terceiros. Os nomes de
produtos de outras empresas são marcas comerciais dos respetivos proprietários
e são mencionados apenas para efeitos de comparação.
