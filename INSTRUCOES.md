# Lançador RTX: instruções

Este lançador roda o jogo de Xbox (`game_scarlett_master.exe`) no PC, através da
camada de compatibilidade VIctory, com DLSS e geração de quadros na RTX.

Medido num save no mundo aberto (i5-10400F, RTX 4070 SUPER):

- **Sem geração de quadros:** cerca de 14 fps.
- **Com geração de quadros:** cerca de 28 fps na tela.

---

## 1. O que tem nesta pasta

| Arquivo | Para que serve |
|---|---|
| `jogar-framegen.cmd` | Abre o jogo com DLSS e geração de quadros. **É o recomendado.** |
| `jogar.cmd` | Abre o jogo com DLSS, sem geração de quadros. |
| `preparar.cmd` | Compila os shaders antes de jogar. Só é preciso depois de trocar o `.exe`. |
| `compat-launcher.exe` | O lançador. |
| `compat_launcher.pdb` | Símbolos para diagnóstico. Pode ficar aqui sem problema. |
| `cache\` | Shaders já compilados. Não apague: sem ele, o jogo engasga e pode aparecer tela preta. |
| `dados\` | A **cópia** do seu save. O jogo grava aqui. |
| `configuracoes-f1.txt` | O que você mudou no menu F1. Ele é criado na primeira mudança. Apague o arquivo para voltar ao padrão. |

Os `.cmd` apontam para o jogo num caminho como este (troque pelo seu):

```
C:\caminho\do\jogo\game_scarlett_master.exe
```

Se o jogo estiver em outro lugar, abra o `.cmd` no Bloco de Notas e corrija a linha
`set "JOGO=..."`.

---

## 2. Jogar

1. Dê dois cliques em **`jogar-framegen.cmd`**.
2. Espere o jogo abrir. A primeira tela pode demorar alguns segundos.
3. Uma janela preta de texto (o log) fica aberta junto com o jogo. Não feche essa
   janela enquanto estiver jogando.
4. Para sair, feche o jogo. Depois aperte uma tecla na janela de texto.

Se a geração de quadros der problema, use `jogar.cmd`.

### Menu de opções (F1)

Aperte **F1** no jogo. Use as setas para cima e para baixo para escolher e as
setas para os lados para mudar. Cada mudança é salva na hora em
`configuracoes-f1.txt` e vale toda vez que você abrir o jogo, por cima das opções
do `.cmd`. As opções marcadas com LIVE mudam na hora. As outras valem depois de
**SAVE AND RESTART NOW**, ou da próxima vez que você abrir o jogo. **RESET ALL TO
PLAY DEFAULTS** apaga o arquivo.

---

## 3. Quando trocar o `compat-launcher.exe` por uma versão nova

1. Feche o jogo.
2. Coloque o `.exe` novo **nesta mesma pasta**, com o mesmo nome. O cache do
   driver de vídeo depende do caminho do `.exe`.
3. Dê dois cliques em **`preparar.cmd`** e espere terminar. Pode levar alguns
   minutos.
4. Jogue normalmente.

---

## 4. Save game

- O jogo usa a cópia que está em `dados\7952987A`. **O save original não é mexido.**
- Para fazer backup, copie a pasta `dados` inteira para outro lugar.
- Para voltar a um backup, feche o jogo e substitua a pasta `dados` pela cópia.

---

## 5. Opções do lançador (para quem quer ajustar)

Para mudar uma opção, use o menu F1 (seção 2), ou edite a linha do
`compat-launcher.exe ...` no `.cmd`. O que foi salvo pelo F1 vale por cima do `.cmd`.

| Opção | O que faz |
|---|---|
| `--execute` | Inicia o jogo. Sem esta opção, o lançador só confere os arquivos. |
| `--framegen` | Liga a geração de quadros DLSS 2x. Precisa de RTX 40 ou mais nova. |
| `--dlss quality` | Modo do DLSS. Valores: `off`, `dlaa`, `quality` (padrão), `balanced`, `performance`. |
| `--fps 60` | Limite de quadros por segundo. |
| `--console series-s` | Perfil de console. Valores: `series-s` (padrão) ou `series-x`. O `series-x` pesa mais. |
| `--preparar` | Compila shaders e sai. Esta opção é o que o `preparar.cmd` usa. |
| `--memoria` | Mostra no log o uso de RAM e de memória de vídeo a cada 2 segundos. |
| `--sem-perfil-rtx` | Desliga os ajustes RTX, para comparar. |

Exemplo, com DLSS em modo desempenho e geração de quadros:

```
"%~dp0compat-launcher.exe" "%JOGO%" --execute --framegen --dlss performance
```

---

## 6. Problemas comuns

| Sintoma | O que fazer |
|---|---|
| Tela preta ou engasgos fortes no começo | Rode o `preparar.cmd` e confira se a pasta `cache` existe. |
| "Arquivo não encontrado" na janela de texto | O caminho do jogo no `.cmd` está errado. Corrija a linha `set "JOGO=..."`. |
| Geração de quadros não liga | Faltam os arquivos da NVIDIA (veja a seção 7). Enquanto isso, use `jogar.cmd`. |
| Névoa forte em interiores escuros | Já corrigido na versão de 2026-12-02. Se ainda incomodar, ponha `set "VICTORY_AMBIENT_AIR=0.5"` (ou `0.25`) no `.cmd`, como na seção 8. |
| Alguma textura não atualiza (fica parada ou velha) | Use os ajustes da seção 8 para voltar ao comportamento antigo das texturas. |
| O jogo fecha sozinho | Abra de novo. Se repetir, guarde o texto da janela preta para análise. |

---

## 7. Arquivos da NVIDIA (DLSS e geração de quadros)

Eles ficam em `%LOCALAPPDATA%\victory\nvidia-sdk`. Para instalar, rode uma vez o `Get-NVIDIA-DLSS.cmd`, que vem no código-fonte
(pasta `rtx-runtime`). Ele baixa uns 70 MB do GitHub oficial da NVIDIA. Sem esses
arquivos, o jogo roda mesmo assim, com o upscaling dele e sem geração de quadros.

---

## 8. Voltar a comportamentos antigos (se algo der errado)

As otimizações de 2026-12-02 podem ser desligadas. Para isso, coloque estas
linhas no `.cmd`, antes da linha do `compat-launcher.exe`:

```
rem Texturas conferidas como antes (a cada 8 quadros, novas "quentes" por 64)
set "VICTORY_TEXTURE_HASH_MOST=8"
set "VICTORY_TEXTURE_START_HOT=64"

rem Log escrito direto, como antes
set "VICTORY_LOG_SYNC=1"
```

A névoa dos interiores é limitada pela luz típica do ambiente. O padrão é `1`;
quanto menor o número, menos névoa (`0.5`, `0.25`). Para mudar:

```
set "VICTORY_AMBIENT_AIR=0.5"
```

O áudio numa thread à parte é experimental e vem desligado. Neste jogo ele
deixou tudo mais lento. Para testar mesmo assim:

```
set "VICTORY_APU_ASYNC=1"
```

---

## 9. Código-fonte e compilação

- Repositório: https://github.com/cortisun/miau (pasta `rtx-runtime`). Também há
  uma cópia em `outputs\compat-launcher-rtx-source.zip`.
- Para compilar, você precisa de Rust (a versão vem em `rust-toolchain.toml`) e do
  Visual Studio Build Tools. Na pasta `rtx-runtime`, rode:

```powershell
cargo build --release -p compat-launcher
```

- O `.exe` sai em `target\release\compat-launcher.exe`. Copie-o para esta pasta e
  depois siga a seção 3.
- Para a variante com diagnósticos (captura de tela e estatísticas), acrescente
  `--features diagnostics`. Ela é mais lenta: use só para testes.

### Medir onde a CPU gasta tempo

O lançador tem um amostrador próprio, que não precisa de administrador. Defina a
variável antes de abrir o jogo:

```
set "VICTORY_AMOSTRAS=95,35,C:\caminho\perfil.txt"
```

Os três valores são o início (em segundos depois de abrir), a duração (em
segundos) e o arquivo. O amostrador grava `perfil.txt` e `perfil.txt.pilhas`.
Para analisar, rode:

```powershell
python scripts\pilhas.py perfil.txt.pilhas .\compat-launcher.exe threads
python scripts\pilhas.py perfil.txt.pilhas .\compat-launcher.exe top victory-submit 40
python scripts\pilhas.py perfil.txt.pilhas .\compat-launcher.exe callers texture::digest
```

---

**Regra de ouro:** nunca coloque arquivos do jogo, saves ou o cache no GitHub.
O `.gitignore` do repositório já bloqueia esses arquivos.
