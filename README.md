<img src="docs/marca/capa.png" alt="magpie: Guarda e acha as suas referências." width="100%">

**O Magpie guarda e encontra imagens, vídeos, áudios, fontes e modelos 3D.** Você solta o arquivo, organiza se quiser e acha depois pelo que ele mostra, mesmo sem etiqueta.

A pega é preta e branca, com azul nas asas, e tem fama de juntar objetos brilhantes.

## <picture><source media="(prefers-color-scheme: dark)" srcset="docs/marca/icones/mosaico-escuro.svg"><img src="docs/marca/icones/mosaico-claro.svg" width="20" height="20" alt=""></picture>&nbsp; O que ele vai fazer

| Parte | O que faz |
| :- | :- |
| <picture><source media="(prefers-color-scheme: dark)" srcset="docs/marca/icones/importar-escuro.svg"><img src="docs/marca/icones/importar-claro.svg" width="20" height="20" alt=""></picture> **Guardar** | Soltar, colar, trazer do Firefox ou do Eagle |
| <picture><source media="(prefers-color-scheme: dark)" srcset="docs/marca/icones/pasta-escuro.svg"><img src="docs/marca/icones/pasta-claro.svg" width="20" height="20" alt=""></picture> **Organizar** | Pastas, pastas inteligentes, etiquetas e notas |
| <picture><source media="(prefers-color-scheme: dark)" srcset="docs/marca/icones/significado-escuro.svg"><img src="docs/marca/icones/significado-claro.svg" width="20" height="20" alt=""></picture> **Encontrar** | "gatos" acha fotos de gatos que não têm essa palavra em lugar nenhum |
| <picture><source media="(prefers-color-scheme: dark)" srcset="docs/marca/icones/mosaico-escuro.svg"><img src="docs/marca/icones/mosaico-claro.svg" width="20" height="20" alt=""></picture> **Ver** | Mosaico, grade e lista, com prévia de cada tipo |
| <picture><source media="(prefers-color-scheme: dark)" srcset="docs/marca/icones/codigo-escuro.svg"><img src="docs/marca/icones/codigo-claro.svg" width="20" height="20" alt=""></picture> **Trabalhar com o seu agente** | Uma CLI diz ao agente de IA o que você selecionou |
| <picture><source media="(prefers-color-scheme: dark)" srcset="docs/marca/icones/lixeira-escuro.svg"><img src="docs/marca/icones/lixeira-claro.svg" width="20" height="20" alt=""></picture> **Proteger** | Lixeira de 30 dias, com aviso se uma página usa o arquivo |

Tudo fica no seu computador.

## <picture><source media="(prefers-color-scheme: dark)" srcset="docs/marca/icones/tarefa-escuro.svg"><img src="docs/marca/icones/tarefa-claro.svg" width="20" height="20" alt=""></picture>&nbsp; Situação

Em construção, em cima do [Rookery](https://github.com/PHMFG/rookery), a base dos apps. Já dá para soltar arquivos e pastas na janela, escolher com Importar ou colar uma imagem copiada, e ver os itens no mosaico ou na lista, no claro e no escuro. O arquivo original fica onde estava. O que você exclui passa 30 dias na lixeira, e dá para trazer de volta. As pastas ficam na barra, uma dentro da outra, e um item pode estar em várias sem ocupar mais espaço. Etiquetas e pesquisa vêm a seguir: [o que falta](https://github.com/PHMFG/magpie/issues).

<picture><source media="(prefers-color-scheme: dark)" srcset="docs/imagens/biblioteca-escuro.jpg"><img src="docs/imagens/biblioteca-claro.jpg" alt="Janela do Magpie com 2.481 itens de teste no mosaico, a barra lateral com as pastas e o resumo à direita" width="100%"></picture>

## <picture><source media="(prefers-color-scheme: dark)" srcset="docs/marca/icones/codigo-escuro.svg"><img src="docs/marca/icones/codigo-claro.svg" width="20" height="20" alt=""></picture>&nbsp; Rodar no seu Mac

Ainda não há app pronto para baixar. Para montar a partir do código:

```bash
git clone https://github.com/PHMFG/magpie
```

```bash
cd magpie && cargo run --release -p magpie -- --library PASTA_DA_BIBLIOTECA
```

Sem `--library`, o Magpie abre a última biblioteca usada. Se não houver nenhuma, ele cria uma em `Imagens/Biblioteca by ph` quando você escolhe ou solta os primeiros arquivos.

Já tinha uma biblioteca antes do Rookery `v0.2.0`? Na primeira abertura ela passa para o formato novo, com uma cópia do banco antes. As miniaturas antigas de fotos do iPhone continuam com a cor um pouco errada até você fechar o app e rodar, com o programa [`rookery`](https://github.com/PHMFG/rookery) instalado:

```bash
rookery rebuild --library PASTA_DA_BIBLIOTECA
```

Para conferir o código antes de enviar uma mudança:

```bash
git config core.hooksPath .githooks && cargo xtask verificar
```

## <picture><source media="(prefers-color-scheme: dark)" srcset="docs/marca/icones/cor-escuro.svg"><img src="docs/marca/icones/cor-claro.svg" width="20" height="20" alt=""></picture>&nbsp; A marca

Uma cor só, sempre chapada. No claro, a janela inteira é azul. No escuro, o azul fica na placa atrás do nome.

<img src="docs/marca/paleta.png" alt="Azul #005DFF, branco #FFFFFF e azul no escuro #7DA9FF" width="432">

<a href="https://github.com/PHMFG/rookery"><img src="docs/marca/feito-com-rookery.svg" alt="feito com rookery" width="209"></a>

## A família

<table><tr><td width="33%"><a href="https://github.com/PHMFG/rookery"><img src="docs/marca/familia/rookery.png" alt="rookery"></a><br>A base em Rust</td><td width="33%"><a href="https://github.com/PHMFG/magpie"><img src="docs/marca/capa.png" alt="magpie"></a><br>Guarda e acha as suas referências</td><td width="33%"><a href="https://github.com/PHMFG/weaver"><img src="docs/marca/familia/weaver.png" alt="weaver"></a><br>Notas que você tece do seu jeito</td></tr></table>

## Licença

O código é público, mas não é aberto. Uma pessoa pode usar e modificar só para uso pessoal. Uma empresa pode instalar e hospedar para uso próprio, sem modificar. Ninguém pode distribuir, vender nem oferecer como serviço. O texto que vale está em [LICENSE](LICENSE).
