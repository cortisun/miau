# Compat Launcher

Lançador experimental para estudar a compatibilidade de executáveis Xbox Series x64 no Windows e medir o custo de renderização e memória. O projeto usa a camada do VIctory e inclui uma variante com o trabalho do VIctory-NVIDIA.

| Pasta | Conteúdo |
| --- | --- |
| `rtx-runtime` | Variante NVIDIA com o lançador, perfis e telemetria |
| `runtime-original` | Primeira integração, com o carregador otimizado e telemetria D3D12 |
| `compat-prototype` | Bancada independente para streaming, inventário de importações e teste de compute D3D12 |

## Compilação

Em Windows x64, com Rust e as ferramentas de compilação MSVC instaladas:

```powershell
Set-Location rtx-runtime
cargo build --release --locked -p compat-launcher
.\target\release\compat-launcher.exe --help
```

A preparação resolve as importações do executável fornecido pelo usuário. A opção `--execute` inicia o código do jogo e `--memoria` registra RAM, commit privado e VRAM. O README de cada variante tem os detalhes de compilação e execução.

## Estado dos testes

A bancada independente verificou leitura com memória limitada e executou um shader de teste na RTX 4070 Super. A primeira integração abriu o jogo e chegou à renderização do mundo. Nessa variante, a saída do mundo permaneceu preta e a taxa caiu para cerca de 1 FPS. A variante NVIDIA reúne os ajustes posteriores de renderização e desempenho. Os resultados dependem do perfil, do driver e do trecho do jogo.

O repositório contém o código e a documentação. Cada pessoa fornece seus próprios arquivos do jogo e configura seus diretórios de dados e cache localmente.

## Créditos e licença

- [VIctory](https://github.com/Marvisak/VIctory)
- [VIctory-NVIDIA](https://github.com/trustno1-coder/VIctory-NVIDIA)

As duas variantes mantêm as licenças e os avisos originais nos respectivos diretórios.
