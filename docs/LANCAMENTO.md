# Lançamento do Fructus

Passos que dependem das suas contas. Nenhum foi executado. Chaves vão só nos
painéis dos serviços ou no seu `.env.web`, nunca no Git.

## 1. Banco (Neon)

1. Crie um projeto no Neon.
2. Copie a conexão com pool (`DATABASE_URL`) e a direta (`DIRECT_URL`).
3. No repositório `fructus-accounts`, com as duas no `.env`:

```bash
pnpm db:deploy
```

## 2. E-mail (Resend)

Verifique um domínio seu e crie a chave. Sem domínio verificado, o Resend só
entrega para o seu próprio endereço.

## 3. Cobrança (Stripe, modo de teste primeiro)

1. Um produto "Fructus Pro" com preço mensal e anual.
2. Ative o portal do cliente.
3. Depois do deploy, crie o webhook em `<URL>/api/stripe/webhook` com
   `customer.subscription.created`, `.updated` e `.deleted`.

## 4. Vercel (`fructus-accounts`)

Importe o repositório e preencha as variáveis de `.env.example`. O build já roda
`prisma generate`. Antes de abrir a clientes:

- [ ] Pagamento de teste (cartão `4242 4242 4242 4242`) muda o plano para Pro.
- [ ] Cancelar pelo portal volta para Free no fim do período.
- [ ] Revisar o texto de `/privacy` e escrever os termos de uso.

Limite conhecido: o limite de requisições é por instância. Para tráfego alto,
mover para um armazenamento compartilhado.

## 5. Apontar o app para o serviço

| Onde                   | Como                                              |
| ---------------------- | ------------------------------------------------- |
| Web e desktop em dev   | `FRUCTUS_ACCOUNTS_URL` no `.env.web` ou no shell  |
| Build de desktop e iOS | a mesma variável definida **na hora de compilar** |

Sem ela o app não mostra conta nem aplica limites.

Os balanços usam `FRUCTUS_SEC_USER_AGENT="Fructus seu-email"`, do mesmo jeito. A
SEC exige um contato; ele vai no cabeçalho de cada consulta. Use um endereço
criado para o app.

## 6. Web para uso próprio (Railway)

Opcional. O Railway não aceita a instrução `VOLUME` do `Dockerfile`: remova a
linha `VOLUME ["/data"]` numa branch só para esse deploy (no Docker comum ela
continua útil), crie um volume em `/data`, defina `RAILWAY_RUN_UID=0` e use uma
só réplica. As demais variáveis estão em `.env.web.example`.

## 7. iOS e TestFlight

O Team ID do projeto agora é `XCV4Q6JP6U`. Falta:

1. No Xcode, entrar com sua conta Apple e deixar a assinatura automática criar o
   perfil para `com.ismaelsilva.fructus`.
2. Conferir as capacidades do App ID (grupo de chaveiro e as demais de
   `apps/tauri/Entitlements.plist`).
3. Subir o número da versão, gerar o build e enviar ao TestFlight.
4. Para assinar no macOS, definir `APPLE_SIGNING_IDENTITY` com o seu certificado
   Developer ID.

Antes de enviar à revisão:

- A versão iOS só faz login: os botões de assinar e gerenciar ficam escondidos.
  Reconfira as diretrizes 3.1.1 e 3.1.3, porque a Apple pode exigir compra
  dentro do app para liberar recursos pagos.
- Excluir a conta já funciona dentro do app.
- Informe uma conta de demonstração para a revisão.
- Nas respostas de privacidade, declare o e-mail ligado à conta.

## 8. Textos da loja

**Nome:** Fructus Finance

**Subtítulo (pt):** Investimentos e finanças **Subtitle (en):** Investments and
money

**Descrição (pt):**

> Acompanhe investimentos e finanças pessoais num só lugar, com os dados no seu
> aparelho. Carteira, atividades, importação de CSV, desempenho, metas e
> orçamento. Consulte balanços de empresas americanas publicados na SEC.

**Description (en):**

> Track your investments and personal finances in one place, with your data on
> your device. Portfolio, activities, CSV import, performance, goals and budget.
> Look up statements US companies file with the SEC.

**Palavras-chave:** investimentos,carteira,ações,finanças,orçamento,patrimônio
