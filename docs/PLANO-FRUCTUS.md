# Plano do Fructus: design novo, contas e plano pago

Estado: plano aprovado e implementado nas branches da seção 6, sem push e sem
deploy. O que ficou de fora está na seção 9. Passos de publicação em
[LANCAMENTO.md](LANCAMENTO.md).

## 1. Decisões em aberto

| #   | Decisão                               | Proposta                                                          |
| --- | ------------------------------------- | ----------------------------------------------------------------- |
| 1   | Nome dos planos                       | **Fructus Free** e **Fructus Pro** (alternativas: Plus, Colheita) |
| 2   | Onde ficam os dados financeiros       | No aparelho, como hoje. O Neon guarda só conta e assinatura       |
| 3   | O que é Free e o que é Pro            | Tabela da seção 4                                                 |
| 4   | Preço (mensal e anual) e teste grátis | A definir. O BJJ Champ usa 30 dias de teste                       |
| 5   | Web para clientes                     | Fica para depois (seção 2)                                        |

## 2. Arquitetura e hospedagem

O Fructus é local-first: um servidor Rust com SQLite em disco, feito para uma
pessoa ou família por instalação. O login web atual é uma senha única, sem
contas separadas de clientes.

| Parte                                           | Onde                                        | Por quê                                   |
| ----------------------------------------------- | ------------------------------------------- | ----------------------------------------- |
| Contas, login, e-mail, Stripe, página de planos | **Vercel + Neon**                           | Next.js, o mesmo formato do BJJ Champ     |
| App desktop e mobile (Tauri)                    | Aparelho do usuário                         | Já funciona assim, sem custo de servidor  |
| Versão web para uso próprio                     | **Railway** (ou um servidor seu) com volume | A Vercel não roda esse servidor como está |

**Vercel serve? Sim para contas e cobrança. Não para o servidor do Fructus.**

Oferecer a versão web a vários clientes exige uma de duas coisas, ambas fora
deste plano:

- um container e um volume por cliente, com provisionamento e backup; ou
- portar o armazenamento de SQLite para Postgres com isolamento por usuário, o
  que é uma reescrita grande.

### Impacto na arquitetura

- **Novo:** um serviço separado (`fructus-accounts`) e uma chamada de rede do
  app para consultar o plano.
- **Sem mudança:** banco SQLite, motor de carteira, provedores de cotação e
  sincronização Connect.
- **Regras:** o app continua funcionando offline. O último plano conhecido fica
  guardado no `SecretStore`, com validade. Nenhum dado financeiro vai para o
  Neon. Se o serviço cair, ninguém perde acesso aos próprios dados.
- **A validar:** app sem rede, serviço fora do ar, assinatura expirada e
  exportação de dados disponível também no Free.

## 3. Login (modelo Veni e BJJ Champ)

1. Cadastro com e-mail e senha.
2. Código de 6 dígitos por e-mail (Resend), válido por 15 minutos, com 5
   tentativas.
3. Código confirmado, a conta abre.
4. Sessão: token de acesso curto e token de renovação guardado no chaveiro do
   aparelho (como no Veni).
5. Também: reenviar código, esqueci a senha, sair e **excluir conta** (a Apple
   exige exclusão dentro do app).

Reaproveitar do `bjjchamp-platform`: `server/email-codes.ts`, o limite de
tentativas, o webhook do Stripe com idempotência e a tabela `Entitlement`. Do
`veni-app`: `lib/auth/session.ts`.

Banco (Neon, via Prisma): `User`, `EmailCode`, `RefreshToken`, `Entitlement`,
`WebhookEvent`.

## 4. Planos (proposta)

| Recurso                                        | Free     | Pro        |
| ---------------------------------------------- | -------- | ---------- |
| Carteira, atividades, importação CSV           | Sim      | Sim        |
| Contas                                         | Até 3    | Sem limite |
| Exportar seus dados                            | Sim      | Sim        |
| Desempenho e rankings                          | Básico   | Completo   |
| Metas e orçamento                              | Limitado | Sem limite |
| Tabelas de fundamentos (balanços, indicadores) | Resumo   | Completo   |
| Assistente de IA                               | Não      | Sim        |

O Fructus é AGPL-3.0: o código é aberto e um limite no app pode ser removido por
quem compilar o próprio. O Pro vende conveniência e serviço.

## 5. Design (referência: Fundamentei)

Usar a organização e a densidade como inspiração. Sem copiar marca, logotipo,
textos ou ilustrações. Manter `@wealthfolio/ui`, os temas, os idiomas (inclusive
RTL) e o nome Fructus.

| Tela                  | Web                                                                 | Mobile                                   |
| --------------------- | ------------------------------------------------------------------- | ---------------------------------------- |
| Navegação             | Barra superior com busca e menus                                    | Abas inferiores e busca no topo          |
| Lista de ativos       | Grade de cartões e filtros por classe na lateral                    | Cartões em uma coluna e filtros em faixa |
| Página do ativo       | Abas com ícones: Sobre, Eventos, Cotação, Balanços, KPIs, Valuation | Mesmas abas, com rolagem lateral         |
| Resumo do ativo       | Cartões de indicadores (valor de mercado, IPO, bolsa, país)         | Grade 2 x N                              |
| Tabela de fundamentos | Primeira coluna fixa, cabeçalhos coloridos, anual e trimestral      | Rolagem lateral e detalhe ao tocar       |

**Dados:** o Fructus não tem hoje balanços nem indicadores de empresas. As abas
Balanços, KPIs e Valuation precisam de uma fonte. Candidatas: CVM (Brasil) e SEC
EDGAR (EUA), ambas públicas. É uma fase própria, porque exige importação,
armazenamento e conferência dos números.

## 6. Fases

Cada fase tem a sua branch, commits pequenos e termina com os testes. Sem push:
a revisão final e o push são seus. Sem coautor nos commits.

| Fase | Branch                  | Entrega                                     | Pronto quando                              |
| ---- | ----------------------- | ------------------------------------------- | ------------------------------------------ |
| 0    | `docs/plano-fructus`    | Este plano e as decisões                    | Seção 1 respondida                         |
| 1    | `feat/design-base`      | Cores, tipografia, navegação web e mobile   | `pnpm check`, testes, claro, escuro e RTL  |
| 2    | `feat/design-ativos`    | Lista e página do ativo                     | Fluxo conferido em 375 px e desktop        |
| 3    | repo `fructus-accounts` | Cadastro, código por e-mail, login, Neon    | Testes do fluxo completo                   |
| 4    | repo `fructus-accounts` | Stripe: checkout, portal, webhook           | Pagamento em modo de teste muda o plano    |
| 5    | `feat/conta-no-app`     | Login no app, plano e limites               | Funciona offline e com o serviço fora      |
| 6    | `feat/fundamentos`      | Fonte de dados e tabelas                    | Números conferidos com o relatório oficial |
| 7    | `chore/lancamento`      | Deploy, Team ID, TestFlight, textos da loja | Build instalada no iPhone                  |

O repositório `fructus-accounts` segue as mesmas regras de commit.

## 7. Riscos antes de lançar

- **Apple:** assinatura digital vendida dentro do app iOS normalmente exige
  compra pela App Store (diretriz 3.1.1). Há exceções para links externos que
  variam por país. Conferir a regra vigente antes da fase 5. Proposta: a
  primeira versão iOS só faz login, sem botão nem link de compra.
- **AGPL:** quem usar uma versão web modificada sua tem direito ao código dela.
- **Marca:** não usar nome nem logotipo do Wealthfolio (`TRADEMARKS.md`).
- **Privacidade:** guardar e-mail e assinatura exige política de privacidade e
  exclusão de conta.
- **Chaves:** as do Stripe, Neon e Resend ficam só no painel da Vercel, nunca no
  Git nem dentro do app.

## 8. O que você precisa fornecer

- Projeto no Neon, conta Stripe (modo de teste primeiro) e domínio para o
  Resend.
- Projeto na Vercel. As chaves você cola direto no painel.

## 9. O que ficou de fora

| Item                                      | Situação                                                      |
| ----------------------------------------- | ------------------------------------------------------------- |
| Preço e teste grátis                      | Seu. Preços vêm do Stripe; teste por `STRIPE_TRIAL_DAYS`      |
| Balanços de empresas brasileiras (CVM)    | Não feito: exige baixar e guardar arquivos anuais grandes     |
| Empresas que reportam em IFRS             | Não coberto, só US GAAP em dólar                              |
| Aba de eventos do ativo                   | Não feita: falta fonte de dados                               |
| Limites de "desempenho" e "metas" no Free | Não aplicados: a tabela não define o limite                   |
| Limites no Free                           | Aplicados na interface: 3 contas, IA, KPIs, valuation, 2 anos |
| Deploy, TestFlight                        | Dependem das suas contas                                      |

### Mudanças de arquitetura

- O app pode falar com dois serviços novos, ambos desligados sem configuração: o
  de contas (e-mail, senha e códigos) e o SEC EDGAR (número da empresa, ao abrir
  a página de uma ação).
- A sessão da conta fica no `SecretStore` do perfil, fora da API genérica de
  segredos.
- Sem mudança no banco SQLite, no motor de carteira, nas cotações e no Connect.
