# Hono — Web 標準だけで書き、どこでも動く

> **位置**: サーバーフレームワーク。型推論（L1）を強く使い、`Request → Response` の関数として書く。
> **前提ノート**: [TypeScript](01-typescript.md)（`ledger.ts`）→ [Node.js](10-nodejs.md) → [Express](20-express.md)（`schema.ts` を使う）
> **注記**: 例文は未実行。Hono 5 系、Zod 4 系を想定。

---

## 目次

1. [何者か](#1-何者か)
2. [変遷](#2-変遷)
3. [文法](#3-文法)
4. [会計の例](#4-会計の例)
5. [比較と選びどころ](#5-比較と選びどころ)
6. [理解度チェック](#6-理解度チェック)

---

## 1. 何者か

| 項目 | 内容 |
|---|---|
| 分類 | サーバーフレームワーク（軽量） |
| 登場 | 2021 年、和田裕介（Yusuke Wada） |
| 名前 | 日本語の「炎」 |
| 土台 | Web 標準の `Request` / `Response` だけ |

特徴:

1. **動く場所を選ばない**: Cloudflare Workers・Deno・Bun・Node.js・AWS Lambda など
2. **小さい**: 本体は他のパッケージに依存しない
3. **型がつながる**: パスの文字列や検査のスキーマから型が決まり、クライアント側まで届く
4. **Express に似た書き方**: 覚え直しが少ない

---

## 2. 変遷

### なぜ生まれたか

2020 年頃から、世界各地の拠点で短い処理を動かす「エッジ」環境が広まった。代表が Cloudflare Workers。ところが、

- Workers は当時 Node.js ではなく、`node:http` の `req` / `res` に依存する [Express](20-express.md) は動かなかった
- 起動の速さとコードの小ささが大事で、大きなフレームワークは向かない

作者は Workers でアプリを作るために、Web 標準の API だけを使う小さなフレームワークを書いた。

その後 [Deno](11-deno.md) も [Bun](12-bun.md) も `Request` / `Response` を採用したため、「Workers 用」に作ったものが結果的に**どこでも動く**ものになった。特定の環境ではなく**標準**を土台にした利点がよく分かる例。

### その後の流れ

| 時期 | 出来事 |
|---|---|
| 2021 | 開発開始 |
| 2022〜23 | Deno・Bun・Node.js（アダプター経由）に対応。RPC の登場 |
| 2024 | 4.0 |
| 2026 | **5.0**。ESM のみになり、環境ごとの機能を `@hono/*` に分離。`c.req.json()` の戻り値が `any` から `unknown` に |

---

## 3. 文法

### Step 1: ルートとコンテキスト

```ts
import { Hono } from "hono"

const app = new Hono()

app.get("/", (c) => c.text("仕訳 API"))
app.get("/journals/:id", (c) => c.json({ id: c.req.param("id") }))

export default app
```

引数は `c`（コンテキスト）1 つ。読むものは `c.req`、返すものは `c.json()` / `c.text()` / `c.html()`。

- **`return` が必要**: `c.json(...)` は `Response` を作るだけ。返して初めて応答になる
- `c.req.param("id")` は型でも守られる。パスに無い名前（`"idd"`）を書くとエラーになる

### Step 2: 状態コード

```ts
return c.json({ errors }, 422)      // 第 2 引数が状態コード
return c.notFound()
```

### Step 3: ミドルウェア

```ts
import { logger } from "hono/logger"

app.use(logger())

app.use(async (c, next) => {
  const start = performance.now()
  await next()                                   // ここで内側の処理が全部終わる
  c.header("X-Response-Time", `${performance.now() - start}ms`)
})
```

`await next()` の**前が行き、後が帰り**。玉ねぎの皮のように包む形で、Express の `next()` と違い、応答ができた後の処理を自然に書ける。

### Step 4: 検査と型

```ts
import { zValidator } from "@hono/zod-validator"

app.post("/journals", zValidator("json", journalSchema), (c) => {
  const journal = c.req.valid("json")            // 型はスキーマから決まる
  return c.json(journal, 201)
})
```

`zValidator` を付けずに `c.req.valid("json")` を呼ぶと型エラー。**検査していない値を使えない**ようになっている。

### Step 5: RPC — 型をクライアントへ渡す

```ts
// サーバー
const routes = app.get("/count", (c) => c.json({ count: 3 }))
export type AppType = typeof routes

// クライアント
import { hc } from "hono/client"
import type { AppType } from "./app"

const client = hc<AppType>("http://localhost:3000")
const res = await client.count.$get()
const { count } = await res.json()               // count: number
```

渡しているのは**型だけ**で、サーバーのコードはクライアントに入らない。サーバー側で `count` を `total` に変えると、クライアントがその場でコンパイルエラーになる。

ルートを**つなげて書く**（`app.get(...).post(...)`）と、型が積み重なる。ばらばらに書くと `AppType` に載らない。

---

## 4. 会計の例

### サーバー: `app.ts`

```ts
import { zValidator } from "@hono/zod-validator"
import { Hono } from "hono"
import { JOURNALS, findErrors, trialBalance, type Journal } from "./ledger.ts"
import { journalSchema } from "./schema.ts"

const journals: Journal[] = [...JOURNALS]          // 学習用にメモリ上に置く

export const app = new Hono()
  .get("/trial-balance", (c) => c.json(trialBalance(journals)))
  .post(
    "/journals",
    zValidator("json", journalSchema, (result, c) => {
      if (!result.success) {
        const errors = result.error.issues.map((i) => `${i.path.join(".")}: ${i.message}`)
        return c.json({ errors }, 400)
      }
    }),
    (c) => {
      const journal = c.req.valid("json")
      const errors = findErrors(journal)
      if (errors.length > 0) return c.json({ errors }, 422)

      journals.push(journal)
      return c.json(journal, 201)
    },
  )

export type AppType = typeof app
```

### 起動: 環境ごとに数行だけ

```ts
// Node.js: main.node.ts
import { serve } from "@hono/node-server"
import { app } from "./app.ts"
serve({ fetch: app.fetch, port: 3000 })

// Deno: main.deno.ts
import { app } from "./app.ts"
Deno.serve({ port: 3000 }, app.fetch)

// Bun / Cloudflare Workers: main.ts
import { app } from "./app.ts"
export default app
```

`app.ts` は同じまま。どの環境も「`Request` を受け取り `Response` を返す関数」を求めていて、`app.fetch` がまさにそれだから。

> エッジ環境では、メモリ上の `journals` は使えない。リクエストごとに別の場所で動くことがあり、内容が保たれない。Cloudflare なら D1 などの DB に置く。

### クライアント: 型付きの呼び出し

```ts
import { hc } from "hono/client"
import type { AppType } from "./app.ts"
import { sumOf, yen } from "./ledger.ts"

const client = hc<AppType>("http://localhost:3000")

const res = await client.journals.$post({
  json: {
    date: "2026-12-28",
    memo: "現金売上（打ち間違い）",
    lines: [
      { code: "100", side: "debit", amount: 10_000 },
      { code: "400", side: "credit", amount: 1_000 },
    ],
  },
})
console.log(res.status)      // 422

const rows = await (await client["trial-balance"].$get()).json()
console.log(yen(sumOf(rows, "debit")))   // 550,000（登録は拒否されたので変わらない）
```

`side: "debt"` と書けば、送る前にコンパイルエラーになる。API の仕様書を見ながら `fetch` を書く作業が要らない。

### テスト

```ts
const res = await app.request("/journals", {
  method: "POST",
  headers: { "Content-Type": "application/json" },
  body: JSON.stringify({ date: "2026-12-28", memo: "", lines: [] }),
})
// res.status は 400（memo が空、lines が 2 行未満）
```

---

## 5. 比較と選びどころ

### サーバーフレームワークの中で

| | [Express](20-express.md) | [Fastify](21-fastify.md) | [NestJS](22-nestjs.md) | Hono |
|---|---|---|---|---|
| 土台 | `node:http` | `node:http` | Express / Fastify | Web 標準 |
| エッジで動くか | 基本は Node.js 向け | 基本は Node.js 向け | 基本は Node.js 向け | 動く |
| 応答の作り方 | `res` を操作する | 値を返す | 値を返す | `Response` を返す |
| 型の強さ | 弱い | 中 | 中 | 強い（クライアントまで） |
| 重視するもの | 自由・実績 | 速さ・スキーマ | 構造 | 軽さ・移植性 |

### Next.js の Route Handler と

[Next.js](03-nextjs.md) の `route.ts` も `Request → Response` の関数なので、中に Hono を組み込める。API が数本なら Route Handler で足り、増えてきて共通処理や検査をまとめたくなったら Hono を載せる、という使い分けができる。

### 選ばれる場面 / 選ばれない場面

- **向く**: エッジ環境、小〜中規模の API、画面側も TypeScript で型を共有したいとき、動かす場所を後で変えるかもしれないとき
- **向かない**: 構造を強く決めたい大人数の開発（NestJS）、Node.js 専用のミドルウェア資産に頼るとき

---

## 6. 理解度チェック

1. Express が当時の Cloudflare Workers で動かなかったのはなぜか。
2. Hono が Deno や Bun でも動くのはなぜか。
3. `c.json({ ok: true })` と書いて `return` を忘れるとどうなるか。
4. RPC でサーバーの処理がブラウザに漏れないのはなぜか。
5. `await next()` の前と後に書いた処理は、それぞれいつ動くか。
6. エッジ環境で、仕訳をメモリ上の配列に置いてはいけないのはなぜか。

### Rust ではどうか

axum でもハンドラーは「リクエストから取り出した値を受け取り、応答にできる値を返す」関数で、考え方が近い。Rust は WebAssembly にして Cloudflare Workers で動かすこともできる。サーバーとクライアントで型を共有するには、両方を Rust で書いて共通の crate に `struct` を置く。
