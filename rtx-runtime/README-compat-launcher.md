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
