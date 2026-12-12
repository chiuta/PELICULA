# Guias, provas e orientação em direto (alpha.6)

<!-- langbar -->
[Română](GHIDURI.md) · [English](GUIDES.en.md) · [Français](GUIDES.fr.md) · [Italiano](GUIDES.it.md) · [Español](GUIDES.es.md) · Português · [Deutsch](GUIDES.de.md) · [Magyar](GUIDES.hu.md) · [Українська](GUIDES.uk.md) · [Romani čhib](GUIDES.rmy.md) · [Türkçe](GUIDES.tr.md) · [Qırımtatarca](GUIDES.crh.md) · [Русский](GUIDES.ru.md) · [Српски](GUIDES.sr.md) · [Slovenčina](GUIDES.sk.md) · [Български](GUIDES.bg.md) · [Hrvatski](GUIDES.hr.md) · [Ελληνικά](GUIDES.el.md) · [ייִדיש](GUIDES.yi.md) · [Čeština](GUIDES.cs.md) · [Polski](GUIDES.pl.md) · [Հայերեն](GUIDES.hy.md) · [Русинська](GUIDES.rue.md) · [Shqip](GUIDES.sq.md) · [Македонски](GUIDES.mk.md) · [Esperanto](GUIDES.eo.md) · [Latina](GUIDES.la.md)
<!-- /langbar -->

Tudo o que se segue corre no teu próprio computador; nada é enviado para lado nenhum. Grava com os cliques e as teclas anotados e depois usa os comandos abaixo sobre a gravação (`a1b2` é o identificador da biblioteca ou o caminho do clip).

```bash
pelicula record --clicks --keys --duration 60
```

## Guias

| Comando | O que faz |
|---|---|
| `guide a1b2` | guia passo a passo (HTML ou `--markdown`), legendado com o texto do ecrã; os dados sensíveis encontrados são tapados |
| `guide-quiz a1b2` | questionário «depois do passo X, o que se segue?», pontuação local, sem modelo de linguagem |
| `guide-hotspot a1b2` | demo interativa: o leitor clica no sítio certo da imagem; os erros são contados |
| `guide-scorm a1b2` | pacote SCORM 1.2 (ZIP) com o guia e o questionário; não experimentado com um LMS real |
| `guide-track a1b2` + `heatmap f1.json f2.json` | um guia que anota localmente até onde o leitor chegou; os ficheiros de progresso juntam-se com `heatmap` |
| `guide-branch a1 a2` | guia com ramos a partir de várias gravações do mesmo processo |
| `guide-versions snapshot\|history\|show\|publish\|diff a1b2` | histórico de versões encadeado por hash; uma versão antiga modificada é detetada |
| `guide-policy a1b2 rules.txt` | regras `interzis:`, `obligatoriu:`, `maxim-pasi:`, `ordine: A < B`; código de saída diferente de zero em caso de violação |
| `guide-access guide.html` | verifica idioma, título, h1, viewport e texto alternativo; não verifica o contraste de cor |
| `guide --check [--replay] [--raport r.json]` | verifica o guia num ecrã X11 ativo e escreve um relatório |
| `guide-heal old new [--raport r.json]` | substitui os passos estragados pelos da nova gravação |
| `audio-description a1b2` | texto (e voz, se existir um motor local) que diz o que se faz em cada passo |
| `coach a1b2 --display :0` | guia em direto: lê o ecrã e diz em que passo estás; não mexe no rato |

### Pronúncia

`--pronuntie ficheiro.txt` (ou `pronuntie.txt` na pasta de dados) aplica um dicionário antes da voz na narração, na dobragem e na audiodescrição. Uma regra por linha, `termo = pronúncia`, apenas palavras inteiras:

```text
CNRED = see en ar ee dee
```

## Provas

| Comando | O que demonstra |
|---|---|
| `sign` / `verify` | assinatura Ed25519 local sobre a impressão digital SHA-256 (não é C2PA) |
| `seal` / `verify-chain` | cadeia de blocos assinada; um bloco retirado ou movido vê-se, com a sua posição |
| `anchor` / `verify-anchor` | âncora de tempo RFC 3161 numa autoridade externa (são enviados 32 bytes) |
| `cosign-key`, `cosign --key k --name Ana`, `verify-cosign --prag 2` | aprovação de várias pessoas, cada uma com a sua chave |
| `fingerprint` + `match-copy original copy` | uma impressão percetual que reconhece uma cópia recodificada ou reduzida |
| `c2pa-manifest a1b2 [--cert c.pem --cheie k.pem]` | escreve a definição C2PA e executa `c2patool` se estiver instalado |
| `marker` | congela o ecrã e permite desenhar sobre ele (caneta, marcador, formas, visto, texto, borracha, lupa, zoom; guardar, área de transferência, imprimir) |
| `marker-render in.png note.json out.png` | aplica a uma imagem as anotações de um ficheiro JSON, sem a interface |

**Limites.** A impressão não consegue decidir em ecrãs quase vazios ou com pouco texto: nas medições, dois guias diferentes tinham impressões que diferiam em 2 bits de 256, por isso essas imagens não contam e o comando diz que não consegue decidir. Um resultado «cópia» é um indício, não uma prova. `c2pa-manifest` não assina por si só e não foi experimentada com `c2patool`. A cossignatura prova que as mesmas chaves assinaram este ficheiro, não quem está por trás de uma chave.

## Acesso para um assistente de IA

```bash
pelicula mcp --dir ~/PELICULA
```

Um servidor MCP local, só de leitura, por stdin/stdout, com as ferramentas `list_guides`, `get_guide` e `check_policy`. O nome pedido tem de ser um ficheiro `*.ghid*.html` diretamente na pasta indicada. O texto dos passos vem dos teus ficheiros e o cliente deve tratá-lo como dados, não como instruções. Foi verificado com mensagens JSON-RPC escritas à mão, não com um cliente MCP real.
