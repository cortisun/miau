# Lançador de compatibilidade Xbox

O executável usa a camada de compatibilidade do VIctory (GPL-3.0-or-later).
O código de carregamento veio da revisão 63bcca43c6a00a758510398fa43096ce7e4f7df0.
A interface de linha de comando e a telemetria de memória são desta integração.

No PowerShell, defina diretórios próprios e passe o caminho do executável Xbox
na pasta completa do jogo.

```powershell
$env:VICTORY_CACHE_DIR = Join-Path $PWD 'compat-cache'
$env:VICTORY_DATA_DIR = Join-Path $PWD 'compat-dados'
.\compat-launcher.exe 'C:\caminho\game_scarlett_master.exe' --memoria
```

Para iniciar o jogo, acrescente `--execute`. O perfil padrão é Series S.
A preparação resolve importações sem chamar o ponto de entrada do jogo.
A opção `--memoria` informa RAM residente, pico residente e commit privado
em MiB a cada dois segundos. Após a inicialização do D3D12, informa também o
uso e o orçamento de memória da GPU em MB, por segmento DXGI.
Para recompilar a variante com diagnósticos usada nos testes:

```powershell
cargo build --release --locked -p compat-launcher --features diagnostics
```

## Variante RTX
Base: VIctory-NVIDIA 2026.11.28.03. `--preparar` compila antes de jogar, `--framegen`
liga DLSS Frame Generation, `--sem-perfil-rtx` desliga os ajustes.

## Desempenho no mundo aberto (2026-12-02)

Medido no mesmo trecho de um save no mundo aberto (i5-10400F, RTX 4070 SUPER):
de cerca de 88 ms para 70,5 ms por quadro renderizado (~11 para ~14 fps; com
`--framegen`, ~28 fps na tela).

- Texturas: cada textura sem mudanças é conferida (hash) cada vez menos, até
  uma vez a cada 64 quadros, e volta a ser conferida com frequência se mudar
  sem a proteção ver. Texturas novas no mundo aberto começam "quentes" só por
  8 quadros. Antes: 37,7 MB lidos e conferidos por quadro, 0,1 MB mudado; agora
  ~5 MB. Para voltar ao antigo: `VICTORY_TEXTURE_HASH_MOST=8` e
  `VICTORY_TEXTURE_START_HOT=64`.
- Log: as linhas da janela são escritas por uma thread própria
  (`VICTORY_LOG_SYNC=1` volta ao antigo).
- Áudio: decodificar o Opus numa thread à parte ficou mais lento neste jogo;
  fica desligado, `VICTORY_APU_ASYNC=1` liga.

### Perfil de CPU

O lançador traz um amostrador de pilhas (não precisa de administrador):
`VICTORY_AMOSTRAS="inicio_s,duracao_s,C:\caminho\perfil.txt"` grava o relatório
e `perfil.txt.pilhas`, que `scripts/pilhas.py` analisa:

```powershell
python scripts\pilhas.py perfil.txt.pilhas .\compat-launcher.exe threads
python scripts\pilhas.py perfil.txt.pilhas .\compat-launcher.exe top victory-submit 40
python scripts\pilhas.py perfil.txt.pilhas .\compat-launcher.exe callers texture::digest
```
