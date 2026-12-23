# Plano: tabela de fundamentos, 5 pilares, dividendo e marca

## 1. Tabela (modelo Fundamentei)

Uma linha por ano (ou trimestre), mais a linha "12 meses", nesta ordem:

Ano · Receita Líq · EBITDA · Mrg EBITDA · D&A · EBIT · Res Fin · Impostos · Op
Desc · Lucro Líq · Mrg Líq · Patrimônio · ROE · Caixa · Dívida · Dív Líq · Dív
Líq/EBITDA

Valores em milhões, cabeçalho colorido por grupo, coluna do ano fixa. Tocar no
título de uma coluna de valores mostra a variação e o retorno anual.

## 2. Os 5 pilares

| Pilar                | Regra para passar                                           |
| -------------------- | ----------------------------------------------------------- |
| Receita líquida      | 5 anos: termina igual ou acima e nenhum ano cai mais de 10% |
| Lucro líquido        | 5 anos sempre positivo, com a mesma regra                   |
| ROE                  | 15% ou mais nos últimos 12 meses                            |
| Margem líquida       | 15% ou mais nos últimos 12 meses                            |
| Dív líquida / EBITDA | no máximo 3 vezes; caixa líquido passa                      |

"Estável" não tem definição na sua planilha: o limite de 10% é uma escolha minha
e está numa constante, fácil de mudar. Sem dado, o pilar fica "sem dados", nunca
aprovado.

## 3. Dividendo

- Dividendo por ação dos últimos 12 meses, da mesma fonte das cotações. Funciona
  para ações brasileiras e americanas.
- Yield atual e preço máximo para render 6%, 7%, 8% e 10% (preço máximo =
  dividendo ÷ yield), marcando os que o preço atual atende.
- O valor do dividendo pode ser editado, para usar uma média sua.
- O dividendo só é consultado quando o usuário pede.
- A tabela fica na própria página da ação, abaixo do gráfico e da posição, e os
  balanços são consultados ao abrir a página.

## 4. Marca

Verde escuro com dourado: telas de abertura, tema Fructus (claro e escuro) e
retoque no logo principal. Os ícones do app já são os novos.

## 5. Branches

| Branch                    | Entrega                  |
| ------------------------- | ------------------------ |
| `docs/plano-pilares`      | este plano               |
| `feat/tabela-fundamentos` | dados e tabela           |
| `feat/pilares-dividendos` | pilares e dividendo      |
| `feat/rebranding`         | marca (contém as demais) |

## 6. Fonte dos dados

| Mercado        | Fonte     | Situação                   |
| -------------- | --------- | -------------------------- |
| Estados Unidos | SEC EDGAR | neste plano                |
| Brasil         | CVM       | branch `feat/balancos-cvm` |

A CVM publica por ano um arquivo anual (DFP, cerca de 12 MB) e um trimestral
(ITR, cerca de 30 MB) com todas as empresas. O app baixa os DFP dos 6 últimos
anos, os ITR deste ano e do anterior e o cadastro de códigos quando o usuário
pede (cerca de 140 MB), guarda em cache por 7 dias e lê só a empresa consultada.
Os trimestres e os 12 meses saem por diferença entre os valores acumulados no
ano. Fundos imobiliários e ETFs não estão nesses arquivos. Bancos não têm EBITDA
nem dívida líquida, e esse pilar fica "sem dados".

## 7. Arquitetura

Sem banco novo e sem mudança nas cotações. Novo: cache em disco de arquivos
públicos da CVM (`cache/` nos dados do servidor, cache do app no desktop e iOS)
e acesso a `dados.cvm.gov.br`. A consulta à SEC passa a ler mais contas do mesmo
arquivo; o dividendo usa a consulta que já existe. Fora deste plano: as abas
"Gráficos" e "Comparativo".
